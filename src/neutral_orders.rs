//! Neutral draft order references an exact stored offer in the SAME legacy
//! quote/orders ledger. Only synthetic buyer identities; no external effects.
use crate::{
    DemoActor, Error, Order, Result, Store, ids,
    offers::{self, QuotePreview, Unit},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NeutralQuote {
    pub id: String,
    pub buyer_did: String,
    pub preview: QuotePreview,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NeutralDraft {
    pub order: Order,
    pub quote: NeutralQuote,
    pub fixture_only: bool,
}
pub(crate) fn is_neutral_quote(c: &Connection, tenant: &str, q: &str) -> Result<bool> {
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM quote_neutral_ref WHERE tenant=?1 AND quote_id=?2)",
        params![tenant, q],
        |r| r.get(0),
    )?)
}
fn read_quote(c: &Connection, tenant: &str, q: &str) -> Result<Option<NeutralQuote>> {
    #[allow(clippy::type_complexity)]
    let row: Option<(String,String,u32,i64,i64,String,u32,String,String,u32)> = c.query_row("SELECT q.buyer_did,q.sku,q.quantity,q.unit,q.total,q.currency,q.revision,n.offer_id,n.variant_id,n.revision FROM quote q JOIN quote_neutral_ref n ON n.tenant=q.tenant AND n.quote_id=q.id WHERE q.tenant=?1 AND q.id=?2",params![tenant,q],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?,r.get(8)?,r.get(9)?))).optional()?;
    let Some((buyer, sku, quantity, rate, total, currency, revision, offer, variant, pin)) = row
    else {
        return Ok(None);
    };
    let terms = offers::read_revision(c, tenant, &offer, &variant, pin)?
        .ok_or(Error::Conflict("neutral quote missing offer revision"))?;
    let preview = terms.preview(quantity, terms.unit)?;
    if sku != offer
        || revision != pin
        || rate != preview.price_minor
        || total != preview.total_minor
        || currency != preview.currency
    {
        return Err(Error::Conflict("neutral quote terms mismatch"));
    }
    Ok(Some(NeutralQuote {
        id: q.into(),
        buyer_did: buyer,
        preview,
    }))
}
impl Store {
    #[allow(clippy::too_many_arguments)]
    pub fn record_neutral_quote(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        q: &str,
        offer: &str,
        variant: &str,
        revision: u32,
        quantity: u32,
        unit: Unit,
    ) -> Result<NeutralQuote> {
        ids(&[tenant, q, offer, variant])?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let terms = offers::read_revision(&tx, tenant, offer, variant, revision)?
            .ok_or(Error::Missing("offer revision"))?;
        let preview = terms.preview(quantity, unit)?;
        let next = NeutralQuote {
            id: q.into(),
            buyer_did: actor.did_ref().into(),
            preview,
        };
        if let Some(old) = read_quote(&tx, tenant, q)? {
            if old != next {
                return Err(Error::Conflict("neutral quote id reused"));
            }
            tx.commit()?;
            return Ok(old);
        }
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM quote WHERE tenant=?1 AND id=?2)",
            params![tenant, q],
            |r| r.get(0),
        )?;
        if exists {
            return Err(Error::Conflict("quote id already used by legacy fixture"));
        }
        tx.execute("INSERT INTO quote (tenant,id,buyer_did,sku,quantity,unit,total,currency,revision) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![tenant,q,next.buyer_did,offer,quantity,next.preview.price_minor,next.preview.total_minor,next.preview.currency,revision])?;
        tx.execute(
            "INSERT INTO quote_neutral_ref VALUES (?1,?2,?3,?4,?5)",
            params![tenant, q, offer, variant, revision],
        )?;
        tx.commit()?;
        Ok(next)
    }
    pub fn neutral_quote(&self, tenant: &str, actor: DemoActor, q: &str) -> Result<NeutralQuote> {
        ids(&[tenant, q])?;
        let v = read_quote(&self.conn, tenant, q)?.ok_or(Error::Missing("quote"))?;
        if v.buyer_did != actor.did_ref() {
            return Err(Error::Missing("quote"));
        }
        Ok(v)
    }
    pub fn create_neutral_draft(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        o: &str,
        q: &str,
    ) -> Result<NeutralDraft> {
        ids(&[tenant, o, q])?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let quote = read_quote(&tx, tenant, q)?.ok_or(Error::Missing("neutral quote"))?;
        if quote.buyer_did != actor.did_ref() {
            return Err(Error::Missing("quote"));
        }
        if let Some(old) = Self::order_at(&tx, tenant, o)? {
            if old.quote_id != q
                || old.buyer_did != quote.buyer_did
                || old.total_minor != quote.preview.total_minor
                || old.currency != quote.preview.currency
                || old.state != "quoted"
            {
                return Err(Error::Conflict(
                    "order id reused or neutral draft inconsistent",
                ));
            }
            tx.commit()?;
            return Ok(NeutralDraft {
                order: old,
                quote,
                fixture_only: true,
            });
        }
        let used: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM orders WHERE tenant=?1 AND quote_id=?2)",
            params![tenant, q],
            |r| r.get(0),
        )?;
        if used {
            return Err(Error::Conflict("quote already used"));
        }
        tx.execute(
            "INSERT INTO orders VALUES (?1,?2,?3,?4,?5,?6,'quoted')",
            params![
                tenant,
                o,
                quote.buyer_did,
                q,
                quote.preview.total_minor,
                quote.preview.currency
            ],
        )?;
        let order =
            Self::order_at(&tx, tenant, o)?.ok_or(Error::Conflict("draft was not recorded"))?;
        tx.commit()?;
        Ok(NeutralDraft {
            order,
            quote,
            fixture_only: true,
        })
    }
    pub fn neutral_draft(&self, tenant: &str, actor: DemoActor, o: &str) -> Result<NeutralDraft> {
        Self::neutral_draft_at(&self.conn, tenant, actor, o)
    }
    /// Also used inside the transaction that checks and holds capacity.
    pub(crate) fn neutral_draft_at(
        conn: &Connection,
        tenant: &str,
        actor: DemoActor,
        o: &str,
    ) -> Result<NeutralDraft> {
        ids(&[tenant, o])?;
        let order = Self::order_at(conn, tenant, o)?
            .filter(|order| order.buyer_did == actor.did_ref())
            .ok_or(Error::Missing("order"))?;
        ids(&[&order.quote_id])?;
        let quote = read_quote(conn, tenant, &order.quote_id)?
            .filter(|quote| quote.buyer_did == actor.did_ref())
            .ok_or(Error::Missing("quote"))?;
        if order.total_minor != quote.preview.total_minor
            || order.currency != quote.preview.currency
            || order.state != "quoted"
        {
            return Err(Error::Conflict("neutral draft inconsistent"));
        }
        Ok(NeutralDraft {
            order,
            quote,
            fixture_only: true,
        })
    }
    /// A v2 validation fixture can be derived from a draft. It is not queued,
    /// persisted as completion or authorized for any real fulfillment.
    pub fn neutral_job_fixture(
        &self,
        tenant: &str,
        actor: DemoActor,
        o: &str,
        j: &str,
    ) -> Result<crate::fulfillment_v2::Job> {
        let d = self.neutral_draft(tenant, actor, o)?;
        let p = d.quote.preview;
        let terms = self
            .offer_revision(tenant, &p.offer_id, &p.variant_id, p.revision)?
            .ok_or(Error::Missing("offer revision"))?;
        offers::fulfillment_fixture(&terms, j, o, p.quantity)
    }
}
