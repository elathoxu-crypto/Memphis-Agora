use memphis_agora::{
    DemoActor::{Alice, Bob},
    Error, Store,
    neutral_orders::NeutralDraft,
    offers::{Availability, Fulfillment, OfferTerms, Unit},
    starter,
};
use rusqlite::Connection;
use std::{sync::Barrier, thread};

#[path = "night_holds/lifecycle.rs"]
mod lifecycle;

fn room() -> OfferTerms {
    OfferTerms {
        merchant: "inn".into(),
        offer_id: "stay".into(),
        variant_id: "a".into(),
        revision: 1,
        unit: Unit::Night,
        basis_units: 1,
        price_minor: 12000,
        currency: "PLN".into(),
        availability: Availability::ScheduledCapacity,
        fulfillment: Fulfillment::Reservation,
    }
}

fn draft(s: &mut Store, terms: &OfferTerms, id: &str, quantity: u32) -> NeutralDraft {
    s.record_offer_revision(terms).unwrap();
    let quote = s
        .record_neutral_quote(
            &terms.merchant,
            Alice,
            &format!("q-{id}"),
            &terms.offer_id,
            &terms.variant_id,
            terms.revision,
            quantity,
            terms.unit,
        )
        .unwrap();
    s.create_neutral_draft(&terms.merchant, Alice, id, &quote.id)
        .unwrap()
}

#[test]
fn two_connections_compete_for_one_room_across_price_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("race.sqlite");
    let mut left = Store::open(&path).unwrap();
    let first = draft(&mut left, &room(), "one", 3);
    let repriced = OfferTerms {
        revision: 2,
        price_minor: 15000,
        ..room()
    };
    let second = draft(&mut left, &repriced, "two", 3);
    assert_eq!(
        (first.order.total_minor, second.order.total_minor),
        (36000, 45000)
    );

    // Both connections are open before either thread can enter the hold API.
    let mut right = Store::open(&path).unwrap();
    let start = Barrier::new(2);
    let results = thread::scope(|scope| {
        let a = scope.spawn(|| {
            start.wait();
            left.hold_fixture_nights("inn", Alice, "h1", "one", "2028-02-28", "2028-03-02")
        });
        let b = scope.spawn(|| {
            start.wait();
            right.hold_fixture_nights("inn", Alice, "h2", "two", "2028-03-01", "2028-03-04")
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    drop((left, right));
    let (winner, expected, loser, other) = match results {
        (Ok(h), Err(Error::Conflict("unavailable nights"))) => (h, first, "h2", second),
        (Err(Error::Conflict("unavailable nights")), Ok(h)) => (h, second, "h1", first),
        pair => panic!("expected exactly one hold and one availability refusal, got {pair:?}"),
    };
    assert!(winner.fixture_only);
    assert_eq!(winner.draft, expected);
    let original_request = match expected.order.id.as_str() {
        "one" => ("h1", "2028-02-28", "2028-03-02"),
        "two" => ("h2", "2028-03-01", "2028-03-04"),
        _ => unreachable!(),
    };
    assert_eq!(
        (
            winner.id.as_str(),
            winner.arrival.as_str(),
            winner.departure.as_str()
        ),
        original_request
    );
    let mut reopened = Store::open(&path).unwrap();
    let before = starter::inspect(&path).unwrap();
    assert_eq!(
        (before.fixture_night_holds, before.quotes, before.orders),
        (1, 2, 2)
    );
    assert_eq!((before.jobs, before.synthetic_payments), (0, 0));
    assert!(!before.live_ready);
    assert_eq!(
        reopened
            .fixture_night_hold("inn", Alice, &winner.id)
            .unwrap(),
        winner
    );
    assert!(matches!(
        reopened.fixture_night_hold("inn", Alice, loser),
        Err(Error::Missing(_))
    ));
    assert_eq!(
        reopened
            .neutral_draft("inn", Alice, &other.order.id)
            .unwrap(),
        other
    );

    let retry = reopened
        .hold_fixture_nights(
            "inn",
            Alice,
            &winner.id,
            &expected.order.id,
            &winner.arrival,
            &winner.departure,
        )
        .unwrap();
    assert_eq!(retry, winner);
    // Equally long free dates cannot replace the original range. Neither
    // the request key nor the bound draft can be remapped.
    for (hold, order) in [
        (winner.id.as_str(), &expected.order.id),
        (winner.id.as_str(), &other.order.id),
        ("another", &expected.order.id),
    ] {
        assert!(matches!(
            reopened.hold_fixture_nights("inn", Alice, hold, order, "2028-07-01", "2028-07-04"),
            Err(Error::Conflict("fixture hold id or draft reused"))
        ));
    }
    assert_eq!(
        reopened
            .fixture_night_hold("inn", Alice, &winner.id)
            .unwrap(),
        winner
    );
    assert_eq!(starter::inspect(&path).unwrap(), before);
}

#[test]
fn adjacent_stays_share_checkout_dates_and_a_refusal_leaves_the_draft_free() {
    let mut store = Store::in_memory().unwrap();
    for order in ["middle", "before", "after"] {
        draft(&mut store, &room(), order, 2);
    }
    store
        .hold_fixture_nights("inn", Alice, "m", "middle", "2026-03-28", "2026-03-30")
        .unwrap();
    assert!(matches!(
        store.hold_fixture_nights("inn", Alice, "b", "before", "2026-03-27", "2026-03-29"),
        Err(Error::Conflict("unavailable nights"))
    ));
    store
        .hold_fixture_nights("inn", Alice, "b", "before", "2026-03-26", "2026-03-28")
        .unwrap();
    store
        .hold_fixture_nights("inn", Alice, "a", "after", "2026-03-30", "2026-04-01")
        .unwrap();
    assert!(store.pending("inn").unwrap().is_empty());
}

#[test]
fn occupancy_is_local_to_merchant_offer_and_variant() {
    let mut store = Store::in_memory().unwrap();
    for (terms, id) in [
        (room(), "same"),
        (
            OfferTerms {
                merchant: "other".into(),
                ..room()
            },
            "same",
        ),
        (
            OfferTerms {
                variant_id: "b".into(),
                ..room()
            },
            "variant",
        ),
        (
            OfferTerms {
                offer_id: "suite".into(),
                ..room()
            },
            "offer",
        ),
    ] {
        let expected = draft(&mut store, &terms, id, 1);
        let held = store
            .hold_fixture_nights(&terms.merchant, Alice, id, id, "2028-02-29", "2028-03-01")
            .unwrap();
        assert_eq!(held.draft, expected);
    }
    for tenant in ["inn", "other"] {
        let hold = store.fixture_night_hold(tenant, Alice, "same").unwrap();
        assert_eq!(hold.draft.quote.preview.merchant, tenant);
        assert!(store.fixture_night_hold(tenant, Bob, "same").is_err());
    }
}

#[test]
fn only_matching_neutral_night_drafts_can_claim_dates() {
    let mut store = Store::in_memory().unwrap();
    draft(&mut store, &room(), "night", 1);
    let stock = OfferTerms {
        offer_id: "item".into(),
        unit: Unit::Item,
        availability: Availability::Stock,
        fulfillment: Fulfillment::Pickup,
        ..room()
    };
    draft(&mut store, &stock, "stock", 1);
    store.set_catalog("inn", "sku", 12000, "PLN", 1).unwrap();
    store.quote("inn", Alice, "old", "sku", 1).unwrap();
    store.create_order("inn", Alice, "legacy", "old").unwrap();
    for (actor, order) in [
        (Bob, "night"),
        (Alice, "legacy"),
        (Alice, "stock"),
        (Alice, "missing"),
    ] {
        assert!(
            store
                .hold_fixture_nights("inn", actor, "h", order, "2028-01-01", "2028-01-02")
                .is_err()
        );
    }
    for departure in [
        "2028-01-03",
        "2028-01-01",
        "2027-12-31",
        "2028-02-30",
        "2028-01-2",
    ] {
        assert!(matches!(
            store.hold_fixture_nights("inn", Alice, "h", "night", "2028-01-01", departure),
            Err(Error::Invalid(_))
        ));
    }
    let hold = store
        .hold_fixture_nights("inn", Alice, "h", "night", "2028-01-01", "2028-01-02")
        .unwrap();
    assert_eq!(hold.draft.order.state, "quoted");
    assert!(
        store
            .hold_fixture_nights("inn", Bob, "h", "night", "2028-01-01", "2028-01-02")
            .is_err()
    );
    assert_eq!(store.fixture_night_hold("inn", Alice, "h").unwrap(), hold);
}

#[test]
fn v3_upgrade_preserves_pinned_draft_and_never_guesses_occupancy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v3.sqlite");
    let original = {
        let mut store = Store::open(&path).unwrap();
        let original = draft(&mut store, &room(), "original", 2);
        store
            .record_offer_revision(&OfferTerms {
                revision: 2,
                price_minor: 19000,
                ..room()
            })
            .unwrap();
        original
    };
    // Dropping the hold table also removes its v5 timing columns and index.
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "DROP TABLE fixture_night_hold; DROP INDEX neutral_quotes_by_variant;
             PRAGMA user_version=3;",
        )
        .unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(starter::inspect(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let mut store = Store::open(&path).unwrap();
    let summary = starter::inspect(&path).unwrap();
    assert_eq!(
        (summary.schema_version, summary.fixture_night_holds),
        (5, 0)
    );
    assert_eq!(
        (summary.offer_revisions, summary.quotes, summary.orders),
        (2, 1, 1)
    );
    assert_eq!(
        store.neutral_draft("inn", Alice, "original").unwrap(),
        original
    );
    let hold = store
        .hold_fixture_nights("inn", Alice, "h", "original", "2027-12-31", "2028-01-02")
        .unwrap();
    assert_eq!(hold.draft, original);
    assert_eq!(
        (
            hold.draft.quote.preview.revision,
            hold.draft.order.total_minor
        ),
        (1, 24000)
    );
    drop(store);
    let reopened = Store::open(&path).unwrap();
    assert_eq!(
        reopened.fixture_night_hold("inn", Alice, "h").unwrap(),
        hold
    );
}

#[test]
fn failed_insert_rolls_back_before_the_next_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rollback.sqlite");
    let mut store = Store::open(&path).unwrap();
    draft(&mut store, &room(), "order", 1);
    let mut other = Store::open(&path).unwrap();
    // FAIL preserves earlier writes in the transaction until it rolls back.
    Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_after_hold AFTER INSERT ON fixture_night_hold
             WHEN NEW.id='fail' BEGIN SELECT RAISE(FAIL, 'fixture fault'); END;
             CREATE TRIGGER skip_hold BEFORE INSERT ON fixture_night_hold
             WHEN NEW.id='skip' BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
    assert!(matches!(
        store.hold_fixture_nights("inn", Alice, "fail", "order", "2028-05-01", "2028-05-02"),
        Err(Error::Sql(_))
    ));
    assert!(matches!(
        store.hold_fixture_nights("inn", Alice, "skip", "order", "2028-05-01", "2028-05-02"),
        Err(Error::Conflict("fixture night hold was not recorded"))
    ));
    assert_eq!(starter::inspect(&path).unwrap().fixture_night_holds, 0);
    other
        .hold_fixture_nights("inn", Alice, "ok", "order", "2028-05-01", "2028-05-02")
        .unwrap();
    assert_eq!(starter::inspect(&path).unwrap().fixture_night_holds, 1);
}

#[test]
fn missing_v4_hold_table_is_not_recreated_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("incomplete.sqlite");
    starter::initialize_empty(&path).unwrap();
    Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE fixture_night_hold;")
        .unwrap();
    assert!(matches!(
        Store::open(&path),
        Err(Error::Conflict("missing fixture night holds"))
    ));
    assert!(starter::inspect(&path).is_err());
}
