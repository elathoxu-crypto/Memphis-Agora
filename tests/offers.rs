use memphis_agora::offers::*;
fn offer(kind: Availability, unit: Unit, action: Fulfillment, rate: i64, basis: u32) -> OfferTerms {
    OfferTerms {
        merchant: "fixture-shop".into(),
        offer_id: "fixture-offer".into(),
        variant_id: "standard".into(),
        revision: 1,
        unit,
        basis_units: basis,
        price_minor: rate,
        currency: "PLN".into(),
        availability: kind,
        fulfillment: action,
    }
}
#[test]
fn chess_goods_are_counted() {
    let x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Shipment,
        12500,
        1,
    );
    let q = x.preview(2, Unit::Item).unwrap();
    assert_eq!(q.total_minor, 25000);
    assert!(q.preview_only);
}
#[test]
fn hotel_rate_is_nights_not_inventory() {
    let x = offer(
        Availability::ScheduledCapacity,
        Unit::Night,
        Fulfillment::Reservation,
        32000,
        1,
    );
    assert_eq!(x.preview(3, Unit::Night).unwrap().total_minor, 96000);
    assert!(x.preview(3, Unit::Item).is_err());
}
#[test]
fn software_entitlement_seats_are_distinct() {
    let x = offer(
        Availability::Entitlement,
        Unit::Seat,
        Fulfillment::DigitalDelivery,
        5000,
        1,
    );
    assert_eq!(x.preview(4, Unit::Seat).unwrap().total_minor, 20000);
    assert!(x.preview(4, Unit::Night).is_err());
}
#[test]
fn food_price_per_kg_can_quote_exact_grams() {
    let x = offer(
        Availability::Stock,
        Unit::Gram,
        Fulfillment::Pickup,
        1200,
        1000,
    );
    assert_eq!(x.preview(250, Unit::Gram).unwrap().total_minor, 300);
    assert!(x.preview(1, Unit::Gram).is_err());
}
#[test]
fn made_to_order_is_optional_not_default() {
    let x = offer(
        Availability::MadeToOrder,
        Unit::Item,
        Fulfillment::CustomPreparation,
        69900,
        1,
    );
    assert_eq!(x.preview(1, Unit::Item).unwrap().total_minor, 69900);
}
#[test]
fn rejects_mismatched_fulfillment_and_units() {
    let x = offer(
        Availability::ScheduledCapacity,
        Unit::Item,
        Fulfillment::Shipment,
        100,
        1,
    );
    assert!(x.validate().is_err());
    let x = offer(
        Availability::Stock,
        Unit::Seat,
        Fulfillment::DigitalDelivery,
        100,
        1,
    );
    assert!(x.validate().is_err());
}
#[test]
fn quote_pins_offer_revision_and_variant() {
    let mut x = offer(Availability::Stock, Unit::Item, Fulfillment::Pickup, 100, 1);
    let q = x.preview(1, Unit::Item).unwrap();
    x.revision = 2;
    x.variant_id = "new".into();
    x.price_minor = 200;
    assert_eq!(
        (q.revision, q.variant_id.as_str(), q.total_minor),
        (1, "standard", 100)
    );
    assert_eq!(x.preview(1, Unit::Item).unwrap().total_minor, 200);
}
#[test]
fn invalid_amount_revision_or_fraction_fails() {
    let mut x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Pickup,
        i64::MAX,
        1,
    );
    assert!(x.preview(2, Unit::Item).is_err());
    assert!(x.preview(0, Unit::Item).is_err());
    x.revision = 0;
    assert!(x.validate().is_err());
    x.revision = 1;
    x.basis_units = 0;
    assert!(x.validate().is_err());
}
#[test]
fn wire_terms_are_strict_and_roundtrip() {
    let x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Shipment,
        100,
        1,
    );
    let value = serde_json::to_value(&x).unwrap();
    assert_eq!(
        serde_json::from_value::<OfferTerms>(value.clone()).unwrap(),
        x
    );
    let mut extra = value;
    extra["private_chain"] = "not-a-domain-field".into();
    assert!(serde_json::from_value::<OfferTerms>(extra).is_err());
}

#[test]
fn offer_revision_persists_and_pins_history() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("test.sqlite");
    let mut x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Shipment,
        100,
        1,
    );
    {
        let mut s = memphis_agora::Store::open(&path).unwrap();
        assert_eq!(s.record_offer_revision(&x).unwrap(), x);
        assert_eq!(s.record_offer_revision(&x).unwrap(), x);
        x.revision = 2;
        x.price_minor = 250;
        s.record_offer_revision(&x).unwrap();
    }
    let s = memphis_agora::Store::open(&path).unwrap();
    let prior = s
        .offer_revision(&x.merchant, &x.offer_id, &x.variant_id, 1)
        .unwrap()
        .unwrap();
    assert_eq!(prior.preview(2, Unit::Item).unwrap().total_minor, 200);
    assert_eq!(
        s.latest_offer(&x.merchant, &x.offer_id, &x.variant_id)
            .unwrap()
            .unwrap(),
        x
    );
    let summary = memphis_agora::starter::inspect(&path).unwrap();
    assert_eq!(summary.offer_revisions, 2);
    assert!(!summary.empty);
    assert_eq!(summary.orders, 0);
}
#[test]
fn revision_conflict_gap_and_invalid_data_do_not_overwrite() {
    let mut s = memphis_agora::Store::in_memory().unwrap();
    let mut x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Shipment,
        100,
        1,
    );
    s.record_offer_revision(&x).unwrap();
    let old = x.clone();
    x.price_minor = 200;
    assert!(s.record_offer_revision(&x).is_err());
    x.revision = 3;
    assert!(s.record_offer_revision(&x).is_err());
    x.revision = 2;
    x.basis_units = 0;
    assert!(s.record_offer_revision(&x).is_err());
    assert_eq!(
        s.latest_offer(&old.merchant, &old.offer_id, &old.variant_id)
            .unwrap()
            .unwrap(),
        old
    );
}
#[test]
fn merchants_and_variants_have_independent_versions() {
    let mut s = memphis_agora::Store::in_memory().unwrap();
    let mut x = offer(
        Availability::Stock,
        Unit::Item,
        Fulfillment::Shipment,
        100,
        1,
    );
    s.record_offer_revision(&x).unwrap();
    let old = x.clone();
    x.merchant = "another-shop".into();
    x.price_minor = 900;
    s.record_offer_revision(&x).unwrap();
    x.merchant = old.merchant.clone();
    x.variant_id = "different".into();
    s.record_offer_revision(&x).unwrap();
    assert_eq!(
        s.latest_offer(&old.merchant, &old.offer_id, &old.variant_id)
            .unwrap()
            .unwrap(),
        old
    );
    assert!(
        s.latest_offer("unknown", &old.offer_id, &old.variant_id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn neutral_fulfillment_references_exact_stored_offer() {
    use memphis_agora::fulfillment_v2::{Kind, Measure, Outcome};
    let mut s = memphis_agora::Store::in_memory().unwrap();
    let mut x = offer(
        Availability::ScheduledCapacity,
        Unit::Night,
        Fulfillment::Reservation,
        8000,
        1,
    );
    s.record_offer_revision(&x).unwrap();
    x.revision = 2;
    x.price_minor = 10000;
    s.record_offer_revision(&x).unwrap();
    let old = s
        .offer_revision(&x.merchant, &x.offer_id, &x.variant_id, 1)
        .unwrap()
        .unwrap();
    let j = fulfillment_fixture(&old, "J", "O", 2).unwrap();
    assert_eq!(
        (j.offer_revision, j.kind, j.unit),
        (1, Kind::Reservation, Measure::Night)
    );
    assert_eq!(j.quantity, 2);
    let r = j.clone().validate_fixture().unwrap();
    assert_eq!(r.outcome, Outcome::ValidatedFixture);
    assert!(r.matches_fixture(&j));
    assert!(!r.matches_fixture(&fulfillment_fixture(&x, "J", "O", 2).unwrap()));
    assert!(s.order(&x.merchant, "O").is_err());
}
#[test]
fn no_invalid_or_unpriced_fixture() {
    let x = offer(
        Availability::Stock,
        Unit::Gram,
        Fulfillment::Pickup,
        1200,
        1000,
    );
    assert!(fulfillment_fixture(&x, "J", "O", 1).is_err());
    assert!(fulfillment_fixture(&x, "bad id", "O", 250).is_err());
    assert!(fulfillment_fixture(&x, "J", "O", 0).is_err());
}
