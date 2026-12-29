use memphis_agora::{
    DemoActor, Store,
    offers::{Availability, Fulfillment, OfferTerms, Unit},
    starter,
};
fn fixture(merchant: &str) -> OfferTerms {
    OfferTerms {
        merchant: merchant.into(),
        offer_id: "food".into(),
        variant_id: "standard".into(),
        revision: 1,
        unit: Unit::Gram,
        basis_units: 1000,
        price_minor: 1200,
        currency: "PLN".into(),
        availability: Availability::Stock,
        fulfillment: Fulfillment::Pickup,
    }
}
#[test]
fn same_ledger_draft_reopens_and_pins_exact_offer_revision() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("db.sqlite");
    let mut x = fixture("a");
    let draft;
    {
        let mut s = Store::open(&path).unwrap();
        s.record_offer_revision(&x).unwrap();
        let q = s
            .record_neutral_quote(
                "a",
                DemoActor::Alice,
                "Q",
                "food",
                "standard",
                1,
                250,
                Unit::Gram,
            )
            .unwrap();
        assert_eq!(q.preview.total_minor, 300);
        draft = s
            .create_neutral_draft("a", DemoActor::Alice, "O", "Q")
            .unwrap();
        assert_eq!(
            s.create_neutral_draft("a", DemoActor::Alice, "O", "Q")
                .unwrap(),
            draft
        );
        x.revision = 2;
        x.price_minor = 2000;
        s.record_offer_revision(&x).unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.neutral_draft("a", DemoActor::Alice, "O").unwrap(), draft);
    let j = s
        .neutral_job_fixture("a", DemoActor::Alice, "O", "J")
        .unwrap();
    assert_eq!(j.offer_revision, 1);
    assert!(j.clone().validate_fixture().unwrap().matches_fixture(&j));
    assert_eq!(s.order("a", "O").unwrap().state, "quoted");
    let inspect = starter::inspect(&path).unwrap();
    assert_eq!(
        (
            inspect.quotes,
            inspect.orders,
            inspect.jobs,
            inspect.synthetic_payments
        ),
        (1, 1, 0, 0)
    );
}
#[test]
fn conflicting_replays_and_cross_actor_are_refused() {
    let mut s = Store::in_memory().unwrap();
    s.record_offer_revision(&fixture("a")).unwrap();
    let q = s
        .record_neutral_quote(
            "a",
            DemoActor::Alice,
            "Q",
            "food",
            "standard",
            1,
            250,
            Unit::Gram,
        )
        .unwrap();
    assert_eq!(
        s.record_neutral_quote(
            "a",
            DemoActor::Alice,
            "Q",
            "food",
            "standard",
            1,
            250,
            Unit::Gram
        )
        .unwrap(),
        q
    );
    assert!(
        s.record_neutral_quote(
            "a",
            DemoActor::Alice,
            "Q",
            "food",
            "standard",
            1,
            500,
            Unit::Gram
        )
        .is_err()
    );
    assert!(
        s.record_neutral_quote(
            "a",
            DemoActor::Bob,
            "Q",
            "food",
            "standard",
            1,
            250,
            Unit::Gram
        )
        .is_err()
    );
    assert!(
        s.create_neutral_draft("a", DemoActor::Bob, "O", "Q")
            .is_err()
    );
    s.create_neutral_draft("a", DemoActor::Alice, "O", "Q")
        .unwrap();
    assert!(
        s.create_neutral_draft("a", DemoActor::Alice, "OTHER", "Q")
            .is_err()
    );
    assert!(s.neutral_draft("a", DemoActor::Bob, "O").is_err());
    assert!(s.neutral_quote("other", DemoActor::Alice, "Q").is_err());
}
#[test]
fn legacy_payment_does_not_consume_neutral_draft_and_no_legacy_collision() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    s.quote("a", DemoActor::Alice, "LEGACY", "SKU", 1).unwrap();
    s.record_offer_revision(&fixture("a")).unwrap();
    assert!(
        s.record_neutral_quote(
            "a",
            DemoActor::Alice,
            "LEGACY",
            "food",
            "standard",
            1,
            250,
            Unit::Gram
        )
        .is_err()
    );
    s.record_neutral_quote(
        "a",
        DemoActor::Alice,
        "Q",
        "food",
        "standard",
        1,
        250,
        Unit::Gram,
    )
    .unwrap();
    assert!(s.quote("a", DemoActor::Alice, "Q", "SKU", 1).is_err());
    assert!(s.create_order("a", DemoActor::Alice, "O", "Q").is_err());
    s.create_neutral_draft("a", DemoActor::Alice, "O", "Q")
        .unwrap();
    assert!(s.create_order("a", DemoActor::Alice, "O", "Q").is_err());
    assert!(s.simulate_payment("a", "O", "PAY", 300, "PLN").is_err());
    assert!(s.pending("a").unwrap().is_empty());
    assert_eq!(s.order("a", "O").unwrap().state, "quoted");
    s.create_order("a", DemoActor::Alice, "L", "LEGACY")
        .unwrap();
    assert!(s.simulate_payment("a", "L", "PAY", 100, "PLN").is_ok());
}
#[test]
fn v2_fixture_upgrade_preserves_orders_without_guessing_neutral_refs() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("old.sqlite");
    {
        let mut s = Store::open(&path).unwrap();
        s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
        s.quote("a", DemoActor::Alice, "Q", "SKU", 1).unwrap();
        s.create_order("a", DemoActor::Alice, "O", "Q").unwrap();
        s.record_offer_revision(&fixture("a")).unwrap();
    }
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "DROP TABLE fixture_night_hold; DROP TABLE quote_neutral_ref; PRAGMA user_version=2;",
        )
        .unwrap();
    }
    assert!(starter::inspect(&path).is_err());
    let mut s = Store::open(&path).unwrap();
    assert_eq!(s.order("a", "O").unwrap().total_minor, 100);
    assert!(s.neutral_draft("a", DemoActor::Alice, "O").is_err());
    assert!(s.latest_offer("a", "food", "standard").unwrap().is_some());
    assert!(s.simulate_payment("a", "O", "PAY", 100, "PLN").is_ok());
    assert_eq!(starter::inspect(&path).unwrap().schema_version, 4);
}
