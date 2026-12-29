use memphis_agora::{
    Error, Store,
    availability::{NightCalendar, NightRange},
    offers::{Availability, Fulfillment, OfferTerms, Unit},
};

fn offer() -> OfferTerms {
    OfferTerms {
        merchant: "fixture-inn".into(),
        offer_id: "stay".into(),
        variant_id: "room-a".into(),
        revision: 1,
        unit: Unit::Night,
        basis_units: 1,
        price_minor: 12500,
        currency: "PLN".into(),
        availability: Availability::ScheduledCapacity,
        fulfillment: Fulfillment::Reservation,
    }
}

fn span(start: &str, end: &str) -> NightRange {
    NightRange::new(start, end).unwrap()
}

#[test]
fn counts_civil_nights_across_calendar_boundaries() {
    for (start, end, nights) in [
        ("0001-01-01", "0001-01-02", 1),
        ("1900-02-28", "1900-03-01", 1),
        ("2000-02-28", "2000-03-01", 2),
        ("2028-02-29", "2028-03-01", 1),
        ("2026-03-28", "2026-03-30", 2),
        ("2026-10-24", "2026-10-26", 2),
        ("2027-12-31", "2028-01-02", 2),
        ("2000-01-01", "2400-01-01", 146097),
        ("9999-12-30", "9999-12-31", 1),
    ] {
        assert_eq!(span(start, end).nights(), nights, "{start} to {end}");
    }
}

#[test]
fn rejects_invalid_dates_and_nonpositive_stays() {
    for invalid in [
        "",
        "0000-01-01",
        "10000-01-01",
        "1900-02-29",
        "2027-02-29",
        "2028-00-01",
        "2028-13-01",
        "2028-01-00",
        "2028-04-31",
        "2028-2-01",
        "2028-02-1",
        "2028-+2-01",
        "2028-02-01-",
        "2028-02-01T00:00:00Z",
        " 2028-02-01",
        "2028-02-01 ",
        "2028-02-ą",
    ] {
        assert!(NightRange::new(invalid, "9999-12-31").is_err(), "{invalid}");
        assert!(NightRange::new("0001-01-01", invalid).is_err(), "{invalid}");
    }
    assert!(NightRange::new("2028-01-03", "2028-01-03").is_err());
    assert!(NightRange::new("2028-01-03", "2028-01-02").is_err());
}

#[test]
fn adjacency_is_free_but_any_shared_night_conflicts() {
    let terms = offer();
    let busy = span("2028-05-10", "2028-05-14");
    let calendar = NightCalendar::for_variant(&terms, vec![busy]).unwrap();
    for free in [
        span("2028-05-08", "2028-05-10"),
        span("2028-05-14", "2028-05-16"),
    ] {
        assert!(calendar.is_available(free));
        assert_eq!(calendar.preview(&terms, free).unwrap().quantity, 2);
    }
    for conflict in [
        busy,
        span("2028-05-09", "2028-05-11"),
        span("2028-05-13", "2028-05-17"),
        span("2028-05-11", "2028-05-12"),
        span("2028-05-09", "2028-05-15"),
    ] {
        assert!(busy.overlaps(conflict) && conflict.overlaps(busy));
        assert!(!calendar.is_available(conflict));
        assert!(matches!(
            calendar.preview(&terms, conflict),
            Err(Error::Conflict(_))
        ));
    }
}

#[test]
fn unsorted_fixture_allows_exact_gap_and_rejects_double_occupancy() {
    let terms = offer();
    let first = span("2028-05-01", "2028-05-03");
    let second = span("2028-05-03", "2028-05-04");
    let last = span("2028-05-07", "2028-05-10");
    let calendar = NightCalendar::for_variant(&terms, vec![last, first, second]).unwrap();
    assert!(calendar.is_available(span("2028-05-04", "2028-05-07")));
    assert!(!calendar.is_available(span("2028-05-04", "2028-05-08")));
    assert!(!calendar.is_available(span("2028-05-02", "2028-05-09")));
    let collision = span("2028-05-02", "2028-05-04");
    assert!(NightCalendar::for_variant(&terms, vec![collision, last, first]).is_err());
    assert!(NightCalendar::for_variant(&terms, vec![last, last]).is_err());
}

#[test]
fn stored_revisions_share_capacity_but_keep_their_own_prices() {
    let mut store = Store::in_memory().unwrap();
    let old = store.record_offer_revision(&offer()).unwrap();
    let updated = store
        .record_offer_revision(&OfferTerms {
            revision: 2,
            price_minor: 16000,
            ..old.clone()
        })
        .unwrap();
    let busy = span("2028-03-02", "2028-03-04");
    let free = span("2028-02-28", "2028-03-02");
    let calendar = NightCalendar::for_variant(&old, vec![busy]).unwrap();
    for terms in [&old, &updated] {
        assert!(matches!(
            calendar.preview(terms, busy),
            Err(Error::Conflict(_))
        ));
        let quote = calendar.preview(terms, free).unwrap();
        assert_eq!(quote, terms.preview(3, Unit::Night).unwrap());
        assert!(quote.preview_only);
        assert_eq!(calendar.preview(terms, free).unwrap(), quote);
    }
}

#[test]
fn calendars_do_not_cross_merchant_offer_or_variant() {
    let terms = offer();
    let requested = span("2028-05-10", "2028-05-12");
    let calendar = NightCalendar::for_variant(&terms, vec![]).unwrap();
    for other in [
        OfferTerms {
            merchant: "other".into(),
            ..terms.clone()
        },
        OfferTerms {
            offer_id: "other".into(),
            ..terms.clone()
        },
        OfferTerms {
            variant_id: "other".into(),
            ..terms.clone()
        },
    ] {
        assert!(matches!(
            calendar.preview(&other, requested),
            Err(Error::Invalid(_))
        ));
    }
}

#[test]
fn existing_offer_semantics_and_exact_pricing_still_apply() {
    let mut terms = offer();
    let calendar = NightCalendar::for_variant(&terms, vec![]).unwrap();
    let single = span("2028-05-01", "2028-05-02");
    terms.basis_units = 3;
    assert!(calendar.preview(&terms, single).is_err());
    terms.basis_units = 1;
    terms.price_minor = i64::MAX;
    assert!(
        calendar
            .preview(&terms, span("2028-05-01", "2028-05-03"))
            .is_err()
    );
    terms.fulfillment = Fulfillment::Pickup;
    assert!(NightCalendar::for_variant(&terms, vec![]).is_err());
    terms.availability = Availability::Stock;
    terms.unit = Unit::Item;
    terms.validate().unwrap();
    assert!(NightCalendar::for_variant(&terms, vec![]).is_err());
    assert!(calendar.preview(&terms, single).is_err());
}
