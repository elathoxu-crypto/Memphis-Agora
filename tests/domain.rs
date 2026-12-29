use memphis_agora::{DemoActor, Error, Job, Outcome, Receipt, Store};
fn fixture(s: &mut Store) -> Job {
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    let q = s.quote("a", DemoActor::Alice, "Q", "SKU", 2).unwrap();
    s.create_order("a", DemoActor::Alice, "O", &q.id).unwrap();
    s.simulate_payment("a", "O", "PAY", q.total_minor, &q.currency)
        .unwrap()
}
fn receipt(j: &Job) -> Receipt {
    Receipt {
        version: j.version,
        tenant: j.tenant.clone(),
        job_id: j.job_id.clone(),
        order_id: j.order_id.clone(),
        kind: j.kind.clone(),
        outcome: Outcome::Prepared,
    }
}
#[test]
fn complete_and_replay() {
    let mut s = Store::in_memory().unwrap();
    let j = fixture(&mut s);
    assert_eq!(s.pending("a").unwrap(), vec![j.clone()]);
    assert_eq!(s.simulate_payment("a", "O", "PAY", 200, "PLN").unwrap(), j);
    let r = receipt(&j);
    let x = s.accept_receipt(&r).unwrap();
    assert_eq!(x.state, "prepared");
    assert_eq!(s.accept_receipt(&r).unwrap(), x);
    assert!(s.pending("a").unwrap().is_empty());
    let review = s.collective_review("a", "O").unwrap();
    assert!(review.requires_operator_review);
    assert_eq!(review.evidence_state, "prepared");
}
#[test]
fn reopens_with_pending_and_receipt() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("demo.sqlite");
    let j = {
        let mut s = Store::open(&path).unwrap();
        fixture(&mut s)
    };
    {
        let mut s = Store::open(&path).unwrap();
        assert_eq!(s.pending("a").unwrap(), vec![j.clone()]);
        s.accept_receipt(&receipt(&j)).unwrap();
    }
    let mut s = Store::open(&path).unwrap();
    assert_eq!(s.order("a", "O").unwrap().state, "prepared");
    assert!(s.pending("a").unwrap().is_empty());
    assert_eq!(s.simulate_payment("a", "O", "PAY", 200, "PLN").unwrap(), j);
}
#[test]
fn tenant_scoped_reuse_of_ids() {
    let mut s = Store::in_memory().unwrap();
    let a = fixture(&mut s);
    s.set_catalog("b", "SKU", 700, "EUR", 1).unwrap();
    let q = s.quote("b", DemoActor::Bob, "Q", "SKU", 2).unwrap();
    s.create_order("b", DemoActor::Bob, "O", "Q").unwrap();
    let b = s
        .simulate_payment("b", "O", "PAY", q.total_minor, "EUR")
        .unwrap();
    assert_ne!(a.tenant, b.tenant);
    s.accept_receipt(&receipt(&a)).unwrap();
    assert_eq!(s.order("b", "O").unwrap().state, "demo_paid");
    assert_eq!(s.order("b", "O").unwrap().total_minor, 1400);
    assert!(s.order("unknown", "O").is_err());
}
#[test]
fn quote_is_pinned_to_catalog_revision() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    let q = s.quote("a", DemoActor::Alice, "Q", "SKU", 1).unwrap();
    s.set_catalog("a", "SKU", 200, "PLN", 2).unwrap();
    assert_eq!(s.quote("a", DemoActor::Alice, "Q", "SKU", 1).unwrap(), q);
    assert_eq!(
        s.quote("a", DemoActor::Alice, "Q2", "SKU", 1)
            .unwrap()
            .total_minor,
        200
    );
    assert!(matches!(
        s.quote("a", DemoActor::Alice, "Q", "SKU", 2),
        Err(Error::Conflict(_))
    ));
    assert!(s.set_catalog("a", "SKU", 999, "PLN", 1).is_err());
}
#[test]
fn wrong_payment_does_not_create_job() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    s.quote("a", DemoActor::Alice, "Q", "SKU", 1).unwrap();
    s.create_order("a", DemoActor::Alice, "O", "Q").unwrap();
    assert!(s.simulate_payment("a", "O", "P", 101, "PLN").is_err());
    assert!(s.simulate_payment("a", "O", "P", 100, "EUR").is_err());
    assert!(s.pending("a").unwrap().is_empty());
    assert_eq!(s.order("a", "O").unwrap().state, "quoted");
    s.simulate_payment("a", "O", "P", 100, "PLN").unwrap();
    assert_eq!(s.pending("a").unwrap().len(), 1);
    assert!(s.simulate_payment("a", "O", "P2", 100, "PLN").is_err());
    assert!(s.simulate_payment("a", "O", "P", 101, "PLN").is_err());
}
#[test]
fn quote_can_be_used_by_one_order() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    s.quote("a", DemoActor::Alice, "Q", "SKU", 1).unwrap();
    s.create_order("a", DemoActor::Alice, "O1", "Q").unwrap();
    assert!(s.create_order("a", DemoActor::Alice, "O2", "Q").is_err());
    assert_eq!(
        s.create_order("a", DemoActor::Alice, "O1", "Q").unwrap().id,
        "O1"
    );
}
#[test]
fn malformed_receipt_does_not_modify_order() {
    let mut s = Store::in_memory().unwrap();
    let j = fixture(&mut s);
    let mut r = receipt(&j);
    r.order_id = "wrong".into();
    assert!(s.accept_receipt(&r).is_err());
    r.order_id = j.order_id.clone();
    r.version = 2;
    assert!(s.accept_receipt(&r).is_err());
    assert_eq!(s.pending("a").unwrap().len(), 1);
    assert_eq!(s.order("a", "O").unwrap().state, "demo_paid");
}
#[test]
fn rejects_invalid_and_overflow() {
    let mut s = Store::in_memory().unwrap();
    assert!(s.set_catalog("a", "wrong id", 1, "PLN", 1).is_err());
    assert!(s.set_catalog("a", "X", 0, "PLN", 1).is_err());
    s.set_catalog("a", "X", i64::MAX, "PLN", 1).unwrap();
    assert!(s.quote("a", DemoActor::Alice, "Q", "X", 2).is_err());
    assert!(s.quote("a", DemoActor::Alice, "Q", "X", 0).is_err());
}
#[test]
fn fixture_contract_roundtrip() {
    let mut s = Store::in_memory().unwrap();
    let j = fixture(&mut s);
    let raw = serde_json::to_value(&j).unwrap();
    assert_eq!(raw["version"], 1);
    assert_eq!(raw["kind"], "prepare_production");
    let r:Receipt=serde_json::from_str(r#"{"version":1,"tenant":"a","job_id":"O","order_id":"O","kind":"prepare_production","outcome":"prepared"}"#).unwrap();
    assert_eq!(s.accept_receipt(&r).unwrap().state, "prepared");
}

#[test]
fn two_existing_did_fixtures_in_one_merchant() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "SKU", 100, "PLN", 1).unwrap();
    let alice = s.quote("a", DemoActor::Alice, "QA", "SKU", 1).unwrap();
    let bob = s.quote("a", DemoActor::Bob, "QB", "SKU", 1).unwrap();
    assert_ne!(alice.buyer_did, bob.buyer_did);
    assert!(s.quote("a", DemoActor::Bob, "QA", "SKU", 1).is_err());
    assert!(s.create_order("a", DemoActor::Bob, "OA", "QA").is_err());
    let order = s.create_order("a", DemoActor::Alice, "OA", "QA").unwrap();
    assert!(s.order_for_demo_actor("a", DemoActor::Bob, "OA").is_err());
    assert_eq!(
        s.order_for_demo_actor("a", DemoActor::Alice, "OA").unwrap(),
        order
    );
}
#[test]
fn unrelated_database_is_not_initialized() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("other.sqlite");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE original (name TEXT); INSERT INTO original VALUES ('keep');")
            .unwrap();
    }
    let before = std::fs::read(&path).unwrap();
    assert!(Store::open(&path).is_err());
    assert_eq!(before, std::fs::read(&path).unwrap());
}

#[test]
fn existing_memphis_codec_fixture_matches_store_references() {
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("../memphis/did-fixtures.json")).unwrap();
    let rows = fixtures["fixtures"].as_array().unwrap();
    assert_eq!(rows[0]["did"].as_str().unwrap(), DemoActor::Alice.did_ref());
    assert_eq!(rows[1]["did"].as_str().unwrap(), DemoActor::Bob.did_ref());
    assert_ne!(DemoActor::Alice.did_ref(), DemoActor::Bob.did_ref());
}

#[test]
fn catalogue_read_is_tenant_local_ordered_and_revisioned() {
    let mut s = Store::in_memory().unwrap();
    s.set_catalog("a", "B", 200, "PLN", 1).unwrap();
    s.set_catalog("a", "A", 300, "PLN", 1).unwrap();
    s.set_catalog("b", "B", 900, "EUR", 1).unwrap();
    s.set_catalog("a", "A", 400, "PLN", 2).unwrap();
    let rows = s.catalogue("a").unwrap();
    assert_eq!(
        rows.iter()
            .map(|x| (x.sku.as_str(), x.unit_minor, x.revision))
            .collect::<Vec<_>>(),
        vec![("A", 400, 2), ("B", 200, 1)]
    );
    assert_eq!(s.catalogue("b").unwrap()[0].unit_minor, 900);
    assert!(s.catalogue("other").unwrap().is_empty());
}
#[test]
fn catalogue_refuses_unbounded_fixture_instead_of_truncating() {
    let mut s = Store::in_memory().unwrap();
    for i in 0..101 {
        s.set_catalog("a", &format!("sku-{i:03}"), 100, "PLN", 1)
            .unwrap();
    }
    assert!(s.catalogue("a").is_err());
}
#[test]
fn catalogue_demo_binary_returns_only_fixed_fixture() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_memphis-agora"))
        .arg("catalogue-demo")
        .output()
        .unwrap();
    assert!(out.status.success());
    let x: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(x["synthetic"], true);
    assert_eq!(x["catalogue"].as_array().unwrap().len(), 2);
    assert_eq!(x["catalogue"][1]["revision"], 2);
    assert!(!String::from_utf8_lossy(&out.stdout).contains("other-merchant"));
}
