//! Blank, industry-neutral starter. No seeded catalogue, demo actor, shop,
//! payment provider, credentials or industry extension is selected by default.
use crate::{APP_ID, Error, Result, SCHEMA_VERSION, Store};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{fs::OpenOptions, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarterSummary {
    pub schema_version: i64,
    pub catalogue_items: u64,
    pub offer_revisions: u64,
    pub quotes: u64,
    pub orders: u64,
    pub fixture_night_holds: u64,
    pub synthetic_payments: u64,
    pub jobs: u64,
    pub empty: bool,
    pub live_ready: bool,
}
/// Creates only a new file, never reinitializes an existing store.
/// The starter has no default configuration or industry data.
pub fn initialize_empty(path: &Path) -> Result<StarterSummary> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| Error::Conflict("starter path must be a new writable file"))?;
    drop(file);
    // Existing schema initializer creates tables without seeding any records.
    let store = Store::open(path)?;
    drop(store);
    inspect(path)
}
/// Read-only inspection of a compatible, already-existing starter database.
pub fn inspect(path: &Path) -> Result<StarterSummary> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let app: i64 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if app != APP_ID || version != SCHEMA_VERSION {
        return Err(Error::Conflict("not a compatible Agora store"));
    }
    let (
        catalogue_items,
        quotes,
        orders,
        synthetic_payments,
        jobs,
        offer_revisions,
        fixture_night_holds,
    ) = db.query_row(
        "SELECT (SELECT count(*) FROM catalog),
                (SELECT count(*) FROM quote),
                (SELECT count(*) FROM orders),
                (SELECT count(*) FROM demo_payment),
                (SELECT count(*) FROM job),
                (SELECT count(*) FROM offer_revision),
                (SELECT count(*) FROM fixture_night_hold)",
        [],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        },
    )?;
    Ok(StarterSummary {
        schema_version: version,
        catalogue_items,
        offer_revisions,
        quotes,
        orders,
        fixture_night_holds,
        synthetic_payments,
        jobs,
        empty: offer_revisions == 0
            && catalogue_items == 0
            && quotes == 0
            && orders == 0
            && fixture_night_holds == 0
            && synthetic_payments == 0
            && jobs == 0,
        live_ready: false,
    })
}
