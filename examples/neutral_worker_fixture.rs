//! Emit one invented neutral job for cross-binary testing, never a dispatch.
use memphis_agora::{DemoActor, Store, offers::*};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let case = std::env::args()
        .nth(1)
        .ok_or("choose fixture chess/hotel/software/food/custom")?;
    let (a, u, f, q, basis, rate) = match case.as_str() {
        "chess" => (
            Availability::Stock,
            Unit::Item,
            Fulfillment::Shipment,
            2,
            1,
            10000,
        ),
        "hotel" => (
            Availability::ScheduledCapacity,
            Unit::Night,
            Fulfillment::Reservation,
            3,
            1,
            20000,
        ),
        "software" => (
            Availability::Entitlement,
            Unit::Seat,
            Fulfillment::DigitalDelivery,
            4,
            1,
            5000,
        ),
        "food" => (
            Availability::Stock,
            Unit::Gram,
            Fulfillment::Pickup,
            250,
            1000,
            1200,
        ),
        "custom" => (
            Availability::MadeToOrder,
            Unit::Item,
            Fulfillment::CustomPreparation,
            1,
            1,
            40000,
        ),
        _ => return Err("unknown synthetic fixture".into()),
    };
    let mut store = Store::in_memory()?;
    let x = OfferTerms {
        merchant: "fixture-merchant".into(),
        offer_id: case,
        variant_id: "standard".into(),
        revision: 1,
        unit: u,
        basis_units: basis,
        price_minor: rate,
        currency: "PLN".into(),
        availability: a,
        fulfillment: f,
    };
    let stored = store.record_offer_revision(&x)?;
    store.record_neutral_quote(
        &stored.merchant,
        DemoActor::Alice,
        "fixture-quote",
        &stored.offer_id,
        &stored.variant_id,
        stored.revision,
        q,
        stored.unit,
    )?;
    let draft = store.create_neutral_draft(
        &stored.merchant,
        DemoActor::Alice,
        "fixture-order",
        "fixture-quote",
    )?;
    if draft.order.state != "quoted" {
        return Err("unexpected fixture draft state".into());
    }
    let job = store.neutral_job_fixture(
        &stored.merchant,
        DemoActor::Alice,
        "fixture-order",
        "fixture-job",
    )?;
    println!("{}", serde_json::to_string(&job)?);
    Ok(())
}
