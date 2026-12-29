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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixtureNightHold {
    pub id: String,
    pub arrival: String,
    pub departure: String,
    pub draft: NeutralDraft,
    pub fixture_only: bool,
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
) -> Result<Option<FixtureNightHold>> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT o.id, h.arrival, h.departure FROM fixture_night_hold h
             JOIN orders o ON o.tenant=h.tenant AND o.quote_id=h.quote_id
             WHERE h.tenant=?1 AND h.id=?2 AND o.buyer_did=?3",
            params![tenant, id, actor.did_ref()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((order_id, arrival, departure)) = row else {
        return Ok(None);
    };
    let draft = Store::neutral_draft_at(conn, tenant, actor, &order_id)?;
    validate_stay(&draft, &arrival, &departure)?;
    Ok(Some(FixtureNightHold {
        id: id.into(),
        arrival,
        departure,
        draft,
        fixture_only: true,
    }))
}

impl Store {
    /// Read a synthetic hold together with the original priced draft.
    pub fn fixture_night_hold(
        &self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
    ) -> Result<FixtureNightHold> {
        ids(&[tenant, id])?;
        let tx = self.conn.unchecked_transaction()?;
        let hold =
            read_hold(&tx, tenant, actor, id)?.ok_or(Error::Missing("fixture night hold"))?;
        tx.commit()?;
        Ok(hold)
    }

    /// Place one test hold for an existing draft. Exact replays return the
    /// original result. No settlement, job, expiry or real booking is implied.
    pub fn hold_fixture_nights(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        id: &str,
        order_id: &str,
        arrival: &str,
        departure: &str,
    ) -> Result<FixtureNightHold> {
        ids(&[tenant, id, order_id])?;
        // Take SQLite's writer lock before reading either the draft or
        // occupancy, including when another connection is racing this one.
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let draft = Self::neutral_draft_at(&tx, tenant, actor, order_id)?;
        validate_stay(&draft, arrival, departure)?;
        let prior: Option<(String, String, String, String)> = tx
            .query_row(
                "SELECT id, quote_id, arrival, departure FROM fixture_night_hold
                 WHERE tenant=?1 AND (id=?2 OR quote_id=?3)",
                params![tenant, id, draft.quote.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        if let Some((old_id, quote, start, end)) = prior {
            if old_id != id || quote != draft.quote.id || start != arrival || end != departure {
                return Err(Error::Conflict("fixture hold id or draft reused"));
            }
        } else {
            // Canonical YYYY-MM-DD values sort by civil day. All price
            // revisions compete for the same half-open interval.
            let terms = &draft.quote.preview;
            let occupied: bool = tx.query_row(
                "SELECT EXISTS (
                    SELECT 1 FROM quote_neutral_ref n
                    JOIN fixture_night_hold h ON h.tenant=n.tenant AND h.quote_id=n.quote_id
                    WHERE n.tenant=?1 AND n.offer_id=?2 AND n.variant_id=?3
                      AND h.arrival < ?5 AND ?4 < h.departure
                )",
                params![tenant, terms.offer_id, terms.variant_id, arrival, departure],
                |r| r.get(0),
            )?;
            if occupied {
                return Err(Error::Conflict("unavailable nights"));
            }
            let inserted = tx.execute(
                "INSERT INTO fixture_night_hold (tenant, id, quote_id, arrival, departure)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![tenant, id, draft.quote.id, arrival, departure],
            )?;
            if inserted != 1 {
                return Err(Error::Conflict("fixture night hold was not recorded"));
            }
        }
        tx.commit()?;
        Ok(FixtureNightHold {
            id: id.into(),
            arrival: arrival.into(),
            departure: departure.into(),
            draft,
            fixture_only: true,
        })
    }
}
