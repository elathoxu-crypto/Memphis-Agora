#![cfg(feature = "dsmx-example")]
use memphis_agora::extensions::dsmx_fitment::*;
fn fixture() -> Record {
    let subject = Subject {
        vehicle: Vehicle {
            make: "Test".into(),
            model: "Model A".into(),
            generation: "G1".into(),
            year_from: 2020,
            year_to: 2024,
        },
        pattern: Pattern {
            pattern_id: "pattern-a".into(),
            revision: "1".into(),
            sha256: "a".repeat(64),
        },
    };
    Record {
        record_id: "fixture-a".into(),
        status: Status::Approved,
        subject: subject.clone(),
        media_rights: MediaRights::Licensed,
        media_evidence_ref: Some("fixture-license".into()),
        geometry: Some(GeometryEvidence {
            subject,
            sample_id: "private-sample".into(),
            checked_by: "private-operator".into(),
            evidence_ref: "private-evidence".into(),
            passed: true,
        }),
    }
}
#[test]
fn coherent_fixture_is_not_production_authority() {
    let report = fixture().inspect();
    assert!(report.fitment_evidence_complete);
    assert!(!report.production_ready);
}
#[test]
fn changed_pattern_or_vehicle_invalidates_evidence() {
    for i in 0..3 {
        let mut r = fixture();
        match i {
            0 => r.subject.pattern.revision = "2".into(),
            1 => r.subject.pattern.sha256 = "b".repeat(64),
            _ => r.subject.vehicle.year_to = 2025,
        }
        assert!(!r.inspect().geometry_matches);
        assert!(!r.inspect().fitment_evidence_complete);
    }
}
#[test]
fn draft_and_retired_do_not_pass() {
    for status in [
        Status::Draft,
        Status::MeasurementPending,
        Status::SamplePending,
        Status::Retired,
    ] {
        let mut r = fixture();
        r.status = status;
        assert!(!r.inspect().fitment_evidence_complete);
    }
}
#[test]
fn unsupported_media_never_passes() {
    let mut r = fixture();
    r.media_rights = MediaRights::Unknown;
    assert!(!r.inspect().fitment_evidence_complete);
    r.media_rights = MediaRights::Owned;
    r.media_evidence_ref = Some(" ".into());
    assert!(!r.inspect().fitment_evidence_complete);
}
#[test]
fn invalid_fields_are_not_accepted() {
    let mut r = fixture();
    r.subject.vehicle.year_from = 2025;
    assert!(!r.inspect().vehicle_valid);
    let mut r = fixture();
    r.subject.pattern.sha256 = "A".repeat(64);
    assert!(!r.inspect().pattern_valid);
    let mut r = fixture();
    r.record_id = "bad id".into();
    assert!(!r.inspect().fitment_evidence_complete);
}
#[test]
fn reports_do_not_export_private_evidence() {
    let output = serde_json::to_string(&fixture().inspect()).unwrap();
    for private in [
        "private-sample",
        "private-operator",
        "private-evidence",
        "fixture-license",
    ] {
        assert!(!output.contains(private));
    }
}
#[test]
fn geometry_failure_or_missing_evidence_is_incomplete() {
    let mut r = fixture();
    r.geometry.as_mut().unwrap().passed = false;
    assert!(!r.inspect().fitment_evidence_complete);
    r.geometry = None;
    assert!(!r.inspect().fitment_evidence_complete);
}
