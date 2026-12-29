//! Blank, industry-neutral starter. No seeded catalogue, demo actor, shop,
//! payment provider, credentials or industry extension is selected by default.
use crate::{APP_ID, Error, Result, SCHEMA_VERSION, Store};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::{fs::OpenOptions, path::Path, time::SystemTime};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StarterSummary {
    pub schema_version: i64,
    pub catalogue_items: u64,
    pub offer_revisions: u64,
    pub quotes: u64,
    pub orders: u64,
    pub fixture_night_holds: u64,
    pub active_fixture_night_holds: u64,
    pub released_fixture_night_holds: u64,
    pub expired_fixture_night_holds: u64,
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
    inspect_with_clock(path, SystemTime::now)
}

/// Inspect the current fixture rows using the same clock as a synthetic store.
pub fn inspect_with_clock(
    path: &Path,
    clock: impl FnOnce() -> SystemTime,
) -> Result<StarterSummary> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let app: i64 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if app != APP_ID || version != SCHEMA_VERSION {
        return Err(Error::Conflict("not a compatible Agora store"));
    }
    let now = crate::night_holds::unix_seconds(clock())?;
    Ok(db.query_row(
        "SELECT (SELECT count(*) FROM catalog),
                (SELECT count(*) FROM quote),
                (SELECT count(*) FROM orders),
                (SELECT count(*) FROM demo_payment),
                (SELECT count(*) FROM job),
                (SELECT count(*) FROM offer_revision),
                count(*),
                count(*) FILTER (WHERE ended_at IS NULL AND (expires_at IS NULL OR expires_at > ?1)),
                count(*) FILTER (WHERE ended_at IS NOT NULL AND ended_at IS NOT expires_at)
         FROM fixture_night_hold",
        [now],
        |r| {
            let catalogue_items = r.get(0)?;
            let quotes = r.get(1)?;
            let orders = r.get(2)?;
            let synthetic_payments = r.get(3)?;
            let jobs = r.get(4)?;
            let offer_revisions = r.get(5)?;
            let fixture_night_holds = r.get(6)?;
            let active_fixture_night_holds = r.get(7)?;
            let released_fixture_night_holds = r.get(8)?;
            let expired_fixture_night_holds =
                fixture_night_holds - active_fixture_night_holds - released_fixture_night_holds;
            Ok(StarterSummary {
                schema_version: version,
                catalogue_items,
                offer_revisions,
                quotes,
                orders,
                synthetic_payments,
                jobs,
                fixture_night_holds,
                active_fixture_night_holds,
                released_fixture_night_holds,
                expired_fixture_night_holds,
                empty: offer_revisions == 0
                    && catalogue_items == 0
                    && quotes == 0
                    && orders == 0
                    && fixture_night_holds == 0
                    && synthetic_payments == 0
                    && jobs == 0,
                live_ready: false,
            })
        },
    )?)
}
