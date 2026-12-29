//! Durable test occupancy for one resource per merchant, offer and variant.
//! A hold leaves the neutral draft quoted and has no external effects.
use crate::{
    DemoActor, Error, Result, Store,
    availability::NightRange,
    ids,
    neutral_orders::NeutralDraft,
    offers::{Availability, Fulfillment, Unit},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

// Each tenant/quote pair identifies exactly one order and one pinned
// neutral revision. Keep both references without copying prices or actors.
pub(crate) const SCHEMA: &str = "
    CREATE TABLE fixture_night_hold (
        tenant TEXT NOT NULL,
        id TEXT NOT NULL,
        quote_id TEXT NOT NULL,
        arrival TEXT NOT NULL CHECK(length(arrival) = 10 AND arrival >= '0001-01-01'
                                    AND date(arrival, '+0 days') IS arrival),
        departure TEXT NOT NULL CHECK(length(departure) = 10
                                      AND date(departure, '+0 days') IS departure),
        CHECK(arrival < departure),
        PRIMARY KEY (tenant, id),
        UNIQUE (tenant, quote_id),
        FOREIGN KEY (tenant, quote_id) REFERENCES orders(tenant, quote_id),
        FOREIGN KEY (tenant, quote_id) REFERENCES quote_neutral_ref(tenant, quote_id)
    ) STRICT;
    CREATE INDEX neutral_quotes_by_variant
        ON quote_neutral_ref(tenant, offer_id, variant_id, quote_id);
";

// Keep the initial request and its single terminal transition on one row.
// V4 has no creation time or expiry evidence. NULL preserves that distinction.
pub(crate) const LIFECYCLE_SCHEMA: &str = "
    ALTER TABLE fixture_night_hold ADD COLUMN created_at INTEGER
        CHECK(created_at IS NULL OR created_at >= 0);
    ALTER TABLE fixture_night_hold ADD COLUMN expires_at INTEGER
        CHECK(expires_at IS NULL OR (created_at IS NOT NULL AND expires_at > created_at));
    ALTER TABLE fixture_night_hold ADD COLUMN ended_at INTEGER
        CHECK(ended_at IS NULL OR
              (ended_at >= coalesce(created_at, 0) AND (expires_at IS NULL OR ended_at <= expires_at)));
    CREATE INDEX fixture_holds_due ON fixture_night_hold(tenant, expires_at)
        WHERE ended_at IS NULL AND expires_at IS NOT NULL;
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldState {
    Active,
    Released,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixtureNightHold {
    pub id: String,
    pub arrival: String,
    pub departure: String,
    pub draft: NeutralDraft,
    pub state: HoldState,
    /// Unix seconds. Creation time is unknown for migrated v4 holds.
    pub created_at: Option<i64>,
    /// Absolute, exclusive hold deadline in Unix seconds, independent of the quote.
    pub expires_at: Option<i64>,
    /// The release instant or the original deadline, even when observed later.
    pub ended_at: Option<i64>,
    pub fixture_only: bool,
}

pub(crate) fn unix_seconds(time: SystemTime) -> Result<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .ok_or(Error::Invalid("fixture clock"))
}

// An explicit release or replay may only finalize the named hold.
fn expire_if_due(conn: &Connection, tenant: &str, id: &str, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE fixture_night_hold SET ended_at=expires_at
         WHERE tenant=?1 AND id=?2 AND ended_at IS NULL AND expires_at<=?3",
        params![tenant, id, now],
    )?;
    Ok(())
}

fn validate_stay(draft: &NeutralDraft, arrival: &str, departure: &str) -> Result<()> {
    let stay = NightRange::new(arrival, departure)?;
    let terms = &draft.quote.preview;
    if terms.availability != Availability::ScheduledCapacity
        || terms.unit != Unit::Night
        || terms.fulfillment != Fulfillment::Reservation
        || terms.quantity != stay.nights()
    {
        return Err(Error::Invalid("night range does not match draft"));
    }
    Ok(())
}

fn read_hold(
    conn: &Connection,
    tenant: &str,
    actor: DemoActor,
    id: &str,
    now: i64,
) -> Result<FixtureNightHold> {
    let (order_id, arrival, departure, created_at, expires_at, stored_end) = conn
        .query_row(
            "SELECT o.id, h.arrival, h.departure, h.created_at, h.expires_at, h.ended_at
             FROM fixture_night_hold h
             JOIN orders o ON o.tenant=h.tenant AND o.quote_id=h.quote_id
             WHERE h.tenant=?1 AND h.id=?2 AND o.buyer_did=?3",
            params![tenant, id, actor.did_ref()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::Missing("fixture night hold"))?;
    let draft = Store::neutral_draft_at(conn, tenant, actor, &order_id)?;
    validate_stay(&draft, &arrival, &departure)?;
    // Read-only callers observe expiry immediately, including after downtime.
    // A prior release always wins over a subsequently elapsed deadline.
    let ended_at = stored_end.or(expires_at.filter(|&deadline| deadline <= now));
    let state = match ended_at {
        None => HoldState::Active,
        Some(end) if Some(end) == expires_at => HoldState::Expired,
        Some(_) => HoldState::Released,
    };
    Ok(FixtureNightHold {
        id: id.into(),
        arrival,
        departure,
        draft,
        state,
        created_at,
        expires_at,
        ended_at,
        fixture_only: true,
    })
}

impl Store {
    /// Inject a controlled clock for synthetic holds on this connection only.
    pub fn with_fixture_clock(mut self, clock: impl Fn() -> SystemTime + Send + 'static) -> Self {
        self.hold_clock = Box::new(clock);
        self
    }

    /// Read a synthetic hold together with the original priced draft.
    pub fn fixture_night_hold(
        &self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
    ) -> Result<FixtureNightHold> {
        ids(&[tenant, id])?;
        let tx = self.conn.unchecked_transaction()?;
        let hold = read_hold(&tx, tenant, actor, id, unix_seconds((self.hold_clock)())?)?;
        tx.commit()?;
        Ok(hold)
    }

    /// The v4 fixture entry point has no implicit expiry policy.
    pub fn hold_fixture_nights(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
        order_id: &str,
        arrival: &str,
        departure: &str,
    ) -> Result<FixtureNightHold> {
        self.place_hold(tenant, actor, id, order_id, arrival, departure, None)
    }

    /// The caller supplies an absolute Unix second. An exact retry returns
    /// the current state without extending the original deadline.
    #[allow(clippy::too_many_arguments)]
    pub fn hold_fixture_nights_until(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
        order_id: &str,
        arrival: &str,
        departure: &str,
        expires_at: i64,
    ) -> Result<FixtureNightHold> {
        self.place_hold(
            tenant,
            actor,
            id,
            order_id,
            arrival,
            departure,
            Some(expires_at),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn place_hold(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
        order_id: &str,
        arrival: &str,
        departure: &str,
        expires_at: Option<i64>,
    ) -> Result<FixtureNightHold> {
        ids(&[tenant, id, order_id])?;
        // Take SQLite's writer lock before reading either the draft or
        // occupancy, including when another connection is racing this one.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = unix_seconds((self.hold_clock)())?;
        let draft = Self::neutral_draft_at(&tx, tenant, actor, order_id)?;
        validate_stay(&draft, arrival, departure)?;
        let replay: Option<bool> = tx
            .query_row(
                "SELECT id=?2 AND quote_id=?3 AND arrival=?4 AND departure=?5 AND expires_at IS ?6
                 FROM fixture_night_hold
                 WHERE tenant=?1 AND (id=?2 OR quote_id=?3)",
                params![tenant, id, draft.quote.id, arrival, departure, expires_at],
                |r| r.get(0),
            )
            .optional()?;
        if replay == Some(false) {
            return Err(Error::Conflict("fixture hold id or draft reused"));
        }
        if replay == Some(true) {
            expire_if_due(&tx, tenant, id, now)?;
        } else {
            if expires_at.is_some_and(|deadline| deadline <= now) {
                return Err(Error::Invalid("hold deadline must be in the future"));
            }
            // Canonical YYYY-MM-DD values sort by civil day. All price
            // revisions compete for the same half-open interval.
            let terms = &draft.quote.preview;
            // Finalize only overlapping expired predecessors, in the same
            // transaction as the successor. A stale clock cannot revive them.
            tx.execute(
                "UPDATE fixture_night_hold SET ended_at=expires_at
                 WHERE tenant=?1 AND ended_at IS NULL AND expires_at<=?6
                   AND arrival < ?5 AND ?4 < departure
                   AND quote_id IN (
                       SELECT quote_id FROM quote_neutral_ref
                       WHERE tenant=?1 AND offer_id=?2 AND variant_id=?3
                   )",
                params![
                    tenant,
                    terms.offer_id,
                    terms.variant_id,
                    arrival,
                    departure,
                    now
                ],
            )?;
            let occupied: bool = tx.query_row(
                "SELECT EXISTS (
                    SELECT 1 FROM quote_neutral_ref n
                    JOIN fixture_night_hold h ON h.tenant=n.tenant AND h.quote_id=n.quote_id
                    WHERE n.tenant=?1 AND n.offer_id=?2 AND n.variant_id=?3
                      AND h.ended_at IS NULL
                      AND h.arrival < ?5 AND ?4 < h.departure
                )",
                params![tenant, terms.offer_id, terms.variant_id, arrival, departure],
                |r| r.get(0),
            )?;
            if occupied {
                return Err(Error::Conflict("unavailable nights"));
            }
            let inserted = tx.execute(
                "INSERT INTO fixture_night_hold (tenant, id, quote_id, arrival, departure, created_at, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![tenant, id, draft.quote.id, arrival, departure, now, expires_at],
            )?;
            if inserted != 1 {
                return Err(Error::Conflict("fixture night hold was not recorded"));
            }
        }
        let hold = read_hold(&tx, tenant, actor, id, now)?;
        tx.commit()?;
        Ok(hold)
    }

    /// Release only the named fixture hold. Terminal states are final,
    /// including when cancellation arrives at the exact expiry boundary.
    pub fn release_fixture_night_hold(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
    ) -> Result<FixtureNightHold> {
        ids(&[tenant, id])?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = unix_seconds((self.hold_clock)())?;
        expire_if_due(&tx, tenant, id, now)?;
        let mut hold = read_hold(&tx, tenant, actor, id, now)?;
        if hold.state == HoldState::Active {
            if hold.created_at.is_some_and(|created| created > now) {
                return Err(Error::Conflict("release predates hold"));
            }
            if tx.execute(
                "UPDATE fixture_night_hold SET ended_at=?3
                 WHERE tenant=?1 AND id=?2 AND ended_at IS NULL",
                params![tenant, id, now],
            )? != 1
            {
                return Err(Error::Conflict("fixture hold was not released"));
            }
            hold = read_hold(&tx, tenant, actor, id, now)?;
        }
        tx.commit()?;
        Ok(hold)
    }
}
