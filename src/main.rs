//! Isolated demo CLI: all events are synthetic and local.
use memphis_agora::{DemoActor, Receipt, Store};
use std::io::{self, Read};
fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.as_slice() == ["--version"] {
        println!(
            "memphis-agora {} (synthetic prototype)",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if a.len() == 2 && matches!(a[0].as_str(), "init-empty" | "inspect-store") {
        let path = std::path::Path::new(&a[1]);
        let summary = if a[0] == "init-empty" {
            memphis_agora::starter::initialize_empty(path)?
        } else {
            memphis_agora::starter::inspect(path)?
        };
        println!("{}", serde_json::to_string(&summary)?);
        return Ok(());
    }
    if a.as_slice() == ["catalogue-demo"] {
        // Fixed, invented catalogue only; no file, tenant argument or external service.
        let mut s = Store::in_memory()?;
        s.set_catalog("demo-a", "cover-a", 12000, "PLN", 1)?;
        s.set_catalog("demo-a", "cover-b", 15000, "PLN", 2)?;
        s.set_catalog("demo-b", "other-merchant", 24000, "EUR", 1)?;
        println!(
            "{}",
            serde_json::json!({"synthetic":true,"catalogue":s.catalogue("demo-a")?})
        );
        return Ok(());
    }
    if a.len() < 2 {
        return Err("usage: memphis-agora <init-empty|inspect-store|prepare-demo|pending|accept-demo|status|collective-review> <db> [tenant] [order]".into());
    }
    let mut s = Store::open(&a[1])?;
    match a[0].as_str() {
        "prepare-demo" if a.len() == 2 => {
            s.set_catalog("demo-a", "cover-a", 12000, "PLN", 1)?;
            s.set_catalog("demo-b", "cover-a", 24000, "EUR", 1)?;
            let q = s.quote("demo-a", DemoActor::Alice, "Q-1", "cover-a", 2)?;
            s.create_order("demo-a", DemoActor::Alice, "O-1", &q.id)?;
            let job = s.simulate_payment(
                "demo-a",
                "O-1",
                "DEMO-PAYMENT-1",
                q.total_minor,
                &q.currency,
            )?;
            println!("{}", serde_json::to_string(&job)?);
        }
        "pending" if a.len() == 3 => println!("{}", serde_json::to_string(&s.pending(&a[2])?)?),
        "accept-demo" if a.len() == 2 => {
            let mut b = Vec::new();
            io::stdin().take(65537).read_to_end(&mut b)?;
            if b.len() > 65536 {
                return Err("receipt too large".into());
            }
            let r: Receipt = serde_json::from_slice(&b)?;
            println!("{}", serde_json::to_string(&s.accept_receipt(&r)?)?);
        }
        "status" if a.len() == 4 => println!("{}", serde_json::to_string(&s.order(&a[2], &a[3])?)?),
        "collective-review" if a.len() == 4 => println!(
            "{}",
            serde_json::to_string(&s.collective_review(&a[2], &a[3])?)?
        ),
        _ => return Err("unknown command or wrong argument count".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(2)
    }
}
