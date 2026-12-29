use super::{draft, room};
use memphis_agora::{
    DemoActor::{Alice, Bob},
    Error, Result, Store,
    night_holds::{FixtureNightHold, HoldState},
    starter,
};
use rusqlite::Connection;
use std::{
    path::Path,
    process::Command,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Default)]
struct Clock(Arc<AtomicU64>);

impl Clock {
    fn set(&self, seconds: u64) {
        self.0.store(seconds, Ordering::SeqCst);
    }

    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
    }

    fn open(&self, path: &Path) -> Store {
        let clock = self.clone();
        Store::open(path)
            .unwrap()
            .with_fixture_clock(move || clock.now())
    }

    fn counts(&self, path: &Path) -> (u64, u64, u64, u64) {
        let s = starter::inspect_with_clock(path, || self.now()).unwrap();
        (
            s.fixture_night_holds,
            s.active_fixture_night_holds,
            s.released_fixture_night_holds,
            s.expired_fixture_night_holds,
        )
    }
}

const START: &str = "2028-02-28";
const END: &str = "2028-03-01";

fn place(store: &mut Store, key: &str, deadline: i64) -> Result<FixtureNightHold> {
    store.hold_fixture_nights_until("inn", Alice, key, key, START, END, deadline)
}

#[test]
fn expired_while_closed_next_draft_claims_room_without_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("restart.sqlite");
    let clock = Clock::default();
    clock.set(100);
    let a = {
        let mut store = clock.open(&path);
        let original = draft(&mut store, &room(), "a", 2);
        draft(&mut store, &room(), "b", 2);
        let a = place(&mut store, "a", 200).unwrap();
        assert_eq!(a.draft, original);
        assert_eq!(a.state, HoldState::Active);
        assert_eq!(
            (a.created_at, a.expires_at, a.ended_at),
            (Some(100), Some(200), None)
        );
        clock.set(199);
        assert_eq!(place(&mut store, "a", 200).unwrap(), a);
        assert!(matches!(
            place(&mut store, "b", 300),
            Err(Error::Conflict("unavailable nights"))
        ));
        assert_eq!(clock.counts(&path), (1, 1, 0, 0));
        a
    };

    // All connections have closed. The very first operation at expiry is B's write.
    clock.set(200);
    let (b, expired) = {
        let mut store = clock.open(&path);
        let b = place(&mut store, "b", 300).unwrap();
        assert_eq!((b.state, b.created_at), (HoldState::Active, Some(200)));
        clock.set(201);
        let expired = place(&mut store, "a", 200).unwrap();
        assert_eq!(
            expired,
            FixtureNightHold {
                state: HoldState::Expired,
                ended_at: Some(200),
                ..a
            }
        );
        assert!(matches!(
            place(&mut store, "a", 400),
            Err(Error::Conflict(_))
        ));
        assert!(
            store
                .hold_fixture_nights("inn", Alice, "a", "a", START, END)
                .is_err()
        );
        assert_eq!(
            store.release_fixture_night_hold("inn", Alice, "a").unwrap(),
            expired
        );
        (b, expired)
    };

    let mut store = clock.open(&path);
    assert_eq!(clock.counts(&path), (2, 1, 0, 1));
    assert_eq!(
        store.fixture_night_hold("inn", Alice, "a").unwrap(),
        expired
    );
    assert_eq!(store.fixture_night_hold("inn", Alice, "b").unwrap(), b);
    assert_eq!(
        store.neutral_draft("inn", Alice, "a").unwrap(),
        expired.draft
    );
    assert_eq!(store.neutral_draft("inn", Alice, "b").unwrap(), b.draft);
    assert!(store.pending("inn").unwrap().is_empty());
    // A stale request clock must not bring A back over B.
    clock.set(199);
    assert_eq!(place(&mut store, "a", 200).unwrap(), expired);
    assert_eq!(clock.counts(&path), (2, 1, 0, 1));
}

#[test]
fn release_is_scoped_final_and_preserves_original_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("release.sqlite");
    let clock = Clock::default();
    clock.set(10);
    let mut store = clock.open(&path);
    draft(&mut store, &room(), "a", 2);
    draft(&mut store, &room(), "b", 2);
    let a = place(&mut store, "a", 40).unwrap();
    clock.set(15);
    for (tenant, actor) in [("inn", Bob), ("other", Alice)] {
        assert!(matches!(
            store.release_fixture_night_hold(tenant, actor, "a"),
            Err(Error::Missing(_))
        ));
    }
    assert_eq!(store.fixture_night_hold("inn", Alice, "a").unwrap(), a);
    let released = store.release_fixture_night_hold("inn", Alice, "a").unwrap();
    assert_eq!(
        released,
        FixtureNightHold {
            state: HoldState::Released,
            ended_at: Some(15),
            ..a
        }
    );
    let b = place(&mut store, "b", 60).unwrap();
    drop(store);

    clock.set(50);
    let mut store = clock.open(&path);
    assert_eq!(
        store.release_fixture_night_hold("inn", Alice, "a").unwrap(),
        released
    );
    assert_eq!(place(&mut store, "a", 40).unwrap(), released);
    assert_eq!(store.fixture_night_hold("inn", Alice, "b").unwrap(), b);
    assert_eq!(clock.counts(&path), (2, 1, 1, 0));
}

#[test]
fn retry_release_and_new_claim_leave_unrelated_expired_rows_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scope.sqlite");
    let clock = Clock::default();
    clock.set(10);
    let mut store = clock.open(&path);
    for key in ["a", "b", "later"] {
        draft(&mut store, &room(), key, 2);
    }
    let mut other = room();
    other.variant_id = "other".into();
    draft(&mut store, &other, "other", 2);
    let a = place(&mut store, "a", 80).unwrap();
    place(&mut store, "other", 20).unwrap();
    store
        .hold_fixture_nights_until("inn", Alice, "later", "later", END, "2028-03-03", 20)
        .unwrap();
    clock.set(25);
    assert_eq!(place(&mut store, "a", 80).unwrap(), a);
    store.release_fixture_night_hold("inn", Alice, "a").unwrap();
    place(&mut store, "b", 90).unwrap();
    assert_eq!(clock.counts(&path), (4, 1, 1, 2));
    let unmodified: u32 = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM fixture_night_hold
             WHERE id IN ('other','later') AND ended_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(unmodified, 2);
}

#[test]
fn deadline_is_exclusive_even_for_read_only_inspection_and_release() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("boundary.sqlite");
    let clock = Clock::default();
    clock.set(100);
    let mut store = clock.open(&path);
    draft(&mut store, &room(), "a", 2);
    for invalid in [-1, 99, 100] {
        assert!(matches!(
            place(&mut store, "a", invalid),
            Err(Error::Invalid(_))
        ));
    }
    assert_eq!(clock.counts(&path), (0, 0, 0, 0));
    place(&mut store, "a", 101).unwrap();
    assert!(matches!(
        place(&mut store, "a", 102),
        Err(Error::Conflict(_))
    ));
    clock.set(101);
    let before = std::fs::read(&path).unwrap();
    let expired = store.fixture_night_hold("inn", Alice, "a").unwrap();
    assert_eq!(
        (expired.state, expired.ended_at),
        (HoldState::Expired, Some(101))
    );
    assert_eq!(clock.counts(&path), (1, 0, 0, 1));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(
        store.release_fixture_night_hold("inn", Alice, "a").unwrap(),
        expired
    );
    assert_eq!(clock.counts(&path), (1, 0, 0, 1));
}

#[test]
fn v4_migration_preserves_undated_lifetime_until_explicit_release() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v4.sqlite");
    let clock = Clock::default();
    let original = {
        let mut store = clock.open(&path);
        let original = draft(&mut store, &room(), "a", 2);
        draft(&mut store, &room(), "b", 2);
        original
    };
    // Write a v4 row with exactly the original five columns.
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "DROP INDEX fixture_holds_due;
         ALTER TABLE fixture_night_hold DROP COLUMN ended_at;
         ALTER TABLE fixture_night_hold DROP COLUMN expires_at;
         ALTER TABLE fixture_night_hold DROP COLUMN created_at;
         INSERT INTO fixture_night_hold VALUES ('inn', 'a', 'q-a', '2028-02-28', '2028-03-01');
         PRAGMA user_version=4;",
        )
        .unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(starter::inspect(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    clock.set(1000);
    let mut store = clock.open(&path);
    let a = store.fixture_night_hold("inn", Alice, "a").unwrap();
    assert_eq!(a.draft, original);
    assert_eq!(a.state, HoldState::Active);
    assert_eq!((a.created_at, a.expires_at, a.ended_at), (None, None, None));
    assert_eq!(
        store
            .hold_fixture_nights("inn", Alice, "a", "a", START, END)
            .unwrap(),
        a
    );
    assert!(matches!(
        place(&mut store, "a", 1020),
        Err(Error::Conflict(_))
    ));
    assert!(matches!(
        place(&mut store, "b", 1020),
        Err(Error::Conflict("unavailable nights"))
    ));
    store.release_fixture_night_hold("inn", Alice, "a").unwrap();
    place(&mut store, "b", 1020).unwrap();
    drop(store);
    assert_eq!(clock.counts(&path), (2, 1, 1, 0));
    assert_eq!(
        clock.open(&path).neutral_draft("inn", Alice, "a").unwrap(),
        original
    );
}

#[test]
fn only_one_of_two_connections_inherits_expired_capacity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("race.sqlite");
    let clock = Clock::default();
    let mut left = clock.open(&path);
    for key in ["a", "b", "c"] {
        draft(&mut left, &room(), key, 2);
    }
    place(&mut left, "a", 50).unwrap();
    let mut right = clock.open(&path);
    clock.set(50);
    let start = Barrier::new(2);
    let winner = thread::scope(|scope| {
        let b = scope.spawn(|| {
            start.wait();
            place(&mut left, "b", 90)
        });
        let c = scope.spawn(|| {
            start.wait();
            place(&mut right, "c", 90)
        });
        match (b.join().unwrap(), c.join().unwrap()) {
            (Ok(held), Err(Error::Conflict("unavailable nights")))
            | (Err(Error::Conflict("unavailable nights")), Ok(held)) => held,
            other => panic!("expected exactly one successor, got {other:?}"),
        }
    });
    drop((left, right));
    assert_eq!(winner.state, HoldState::Active);
    let mut store = clock.open(&path);
    assert_eq!(
        place(&mut store, "a", 50).unwrap().state,
        HoldState::Expired
    );
    assert_eq!(
        store.fixture_night_hold("inn", Alice, &winner.id).unwrap(),
        winner
    );
    assert_eq!(clock.counts(&path), (2, 1, 0, 1));
}

#[test]
fn failed_successor_insert_rolls_back_expiry_and_releases_writer_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fault.sqlite");
    let clock = Clock::default();
    let mut left = clock.open(&path);
    for key in ["a", "b", "c"] {
        draft(&mut left, &room(), key, 2);
    }
    place(&mut left, "a", 50).unwrap();
    let mut right = clock.open(&path);
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER refuse_b AFTER INSERT ON fixture_night_hold
         WHEN NEW.id='b' BEGIN SELECT RAISE(FAIL, 'fixture failure'); END;",
    )
    .unwrap();
    let persisted_end = || {
        conn.query_row(
            "SELECT ended_at FROM fixture_night_hold WHERE tenant='inn' AND id='a'",
            [],
            |r| r.get::<_, Option<i64>>(0),
        )
        .unwrap()
    };
    clock.set(55);
    assert!(matches!(place(&mut left, "b", 90), Err(Error::Sql(_))));
    assert_eq!(persisted_end(), None);
    assert_eq!(clock.counts(&path), (1, 0, 0, 1));
    place(&mut right, "c", 90).unwrap();
    assert_eq!(persisted_end(), Some(50));
    assert_eq!(clock.counts(&path), (2, 1, 0, 1));
}

#[test]
fn inspect_store_cli_reports_active_released_and_expired_without_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cli.sqlite");
    let clock = Clock::default();
    {
        let mut store = clock.open(&path);
        for key in ["a", "b", "c"] {
            draft(&mut store, &room(), key, 2);
        }
        place(&mut store, "a", 10).unwrap();
        clock.set(10);
        place(&mut store, "b", 20).unwrap();
        clock.set(11);
        store.release_fixture_night_hold("inn", Alice, "b").unwrap();
        store
            .hold_fixture_nights("inn", Alice, "c", "c", START, END)
            .unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_memphis-agora"))
        .arg("inspect-store")
        .arg(&path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let s: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(s["schema_version"], 5);
    assert_eq!(s["fixture_night_holds"], 3);
    assert_eq!(s["active_fixture_night_holds"], 1);
    assert_eq!(s["released_fixture_night_holds"], 1);
    assert_eq!(s["expired_fixture_night_holds"], 1);
    assert_eq!(s["orders"], 3);
    assert_eq!(s["quotes"], 3);
    assert_eq!(s["jobs"], 0);
    assert_eq!(s["synthetic_payments"], 0);
    assert_eq!(s["live_ready"], false);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}
