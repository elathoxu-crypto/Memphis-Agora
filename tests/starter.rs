use memphis_agora::{Store, starter};
#[test]
fn new_starter_is_empty_and_reopens_without_seed() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("starter.sqlite");
    let x = starter::initialize_empty(&db).unwrap();
    assert!(x.empty && !x.live_ready);
    assert_eq!(
        (x.schema_version, x.offer_revisions, x.fixture_night_holds),
        (5, 0, 0)
    );
    assert_eq!(starter::inspect(&db).unwrap(), x);
    assert_eq!(
        (
            x.catalogue_items,
            x.quotes,
            x.orders,
            x.synthetic_payments,
            x.jobs
        ),
        (0, 0, 0, 0, 0)
    );
}
#[test]
fn existing_store_never_reinitialized() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("starter.sqlite");
    starter::initialize_empty(&db).unwrap();
    let mut store = Store::open(&db).unwrap();
    store
        .set_catalog("sample", "chess-set", 5000, "PLN", 1)
        .unwrap();
    drop(store);
    let before = std::fs::read(&db).unwrap();
    assert!(starter::initialize_empty(&db).is_err());
    assert_eq!(before, std::fs::read(&db).unwrap());
    let report = starter::inspect(&db).unwrap();
    assert!(!report.empty && !report.live_ready);
    assert_eq!(report.catalogue_items, 1);
}
#[test]
fn read_only_inspection_does_not_create_or_modify_foreign_db() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.sqlite");
    assert!(starter::inspect(&missing).is_err() && !missing.exists());
    let db = dir.path().join("other.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("CREATE TABLE original (value TEXT); INSERT INTO original VALUES ('keep');")
        .unwrap();
    drop(conn);
    let before = std::fs::read(&db).unwrap();
    assert!(starter::inspect(&db).is_err());
    assert!(starter::initialize_empty(&db).is_err());
    assert_eq!(before, std::fs::read(&db).unwrap());
}
#[test]
fn cli_starts_blank_not_a_demo_store() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("store.sqlite");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_memphis-agora"))
        .arg("init-empty")
        .arg(&db)
        .output()
        .unwrap();
    assert!(out.status.success());
    let x: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(x["empty"], true);
    assert_eq!(x["catalogue_items"], 0);
    assert_eq!(x["fixture_night_holds"], 0);
    assert_eq!(x["active_fixture_night_holds"], 0);
    assert_eq!(x["expired_fixture_night_holds"], 0);
    assert_eq!(x["released_fixture_night_holds"], 0);
    assert_eq!(x["live_ready"], false);
}

#[test]
fn fixture_v1_to_v5_preserves_existing_legacy_records() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("legacy.sqlite");
    // Construct V1-compatible fixture using verified legacy schema, then
    // remove only the later empty tables and set the prior version.
    {
        let mut s = Store::open(&db).unwrap();
        s.set_catalog("fixture", "legacy", 100, "PLN", 1).unwrap();
    }
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch(
            "DROP TABLE fixture_night_hold; DROP TABLE quote_neutral_ref;
             DROP TABLE offer_revision; PRAGMA user_version=1;",
        )
        .unwrap();
    }
    assert!(starter::inspect(&db).is_err());
    {
        let s = Store::open(&db).unwrap();
        assert_eq!(s.catalogue("fixture").unwrap()[0].unit_minor, 100);
    }
    let x = starter::inspect(&db).unwrap();
    assert_eq!(x.schema_version, 5);
    assert_eq!(x.fixture_night_holds, 0);
    assert_eq!(x.catalogue_items, 1);
    assert_eq!(x.offer_revisions, 0);
    assert!(!x.empty);
}
