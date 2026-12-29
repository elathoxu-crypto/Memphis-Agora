//! Industry-neutral, side-effect-free offer and quotation terms.
//! No inventory reservation, booking, payment, integration or entitlement is performed.
use crate::{Error, Result, currency, ids};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Item,
    Gram,
    Night,
    Seat,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Availability {
    Stock,
    ScheduledCapacity,
    Entitlement,
    MadeToOrder,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fulfillment {
    Shipment,
    Pickup,
    Reservation,
    DigitalDelivery,
    CustomPreparation,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferTerms {
    pub merchant: String,
    pub offer_id: String,
    pub variant_id: String,
    pub revision: u32,
    pub unit: Unit,
    pub basis_units: u32,
    pub price_minor: i64,
    pub currency: String,
    pub availability: Availability,
    pub fulfillment: Fulfillment,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QuotePreview {
    pub merchant: String,
    pub offer_id: String,
    pub variant_id: String,
    pub revision: u32,
    pub quantity: u32,
    pub unit: Unit,
    pub basis_units: u32,
    pub price_minor: i64,
    pub total_minor: i64,
    pub currency: String,
    pub availability: Availability,
    pub fulfillment: Fulfillment,
    /// A preview has no reservation or payment authority.
    pub preview_only: bool,
}
impl OfferTerms {
    pub fn validate(&self) -> Result<()> {
        ids(&[&self.merchant, &self.offer_id, &self.variant_id])?;
        currency(&self.currency)?;
        if self.revision == 0 || self.price_minor <= 0 || self.basis_units == 0 {
            return Err(Error::Invalid("offer revision, amount or price basis"));
        }
        // Explicit semantic boundaries. A night's rate is not a stock item,
        // and a seat entitlement does not by itself reserve physical capacity.
        let compatible = matches!(
            (self.availability, self.unit, self.fulfillment),
            (
                Availability::Stock,
                Unit::Item | Unit::Gram,
                Fulfillment::Shipment | Fulfillment::Pickup
            ) | (
                Availability::ScheduledCapacity,
                Unit::Night,
                Fulfillment::Reservation
            ) | (
                Availability::Entitlement,
                Unit::Seat | Unit::Item,
                Fulfillment::DigitalDelivery
            ) | (
                Availability::MadeToOrder,
                Unit::Item,
                Fulfillment::CustomPreparation
            )
        );
        if !compatible {
            return Err(Error::Invalid("incompatible offer semantics"));
        }
        Ok(())
    }
    pub fn preview(&self, quantity: u32, unit: Unit) -> Result<QuotePreview> {
        self.validate()?;
        if quantity == 0 || unit != self.unit {
            return Err(Error::Invalid("quote quantity or unit"));
        }
        // Use exact arithmetic first; do not silently round fractional minor units.
        let numerator = i128::from(self.price_minor) * i128::from(quantity);
        let basis = i128::from(self.basis_units);
        if numerator % basis != 0 {
            return Err(Error::Invalid("price requires explicit rounding policy"));
        }
        let total_minor =
            i64::try_from(numerator / basis).map_err(|_| Error::Invalid("total overflow"))?;
        if total_minor <= 0 {
            return Err(Error::Invalid("quote total"));
        }
        Ok(QuotePreview {
            merchant: self.merchant.clone(),
            offer_id: self.offer_id.clone(),
            variant_id: self.variant_id.clone(),
            revision: self.revision,
            quantity,
            unit,
            basis_units: self.basis_units,
            price_minor: self.price_minor,
            total_minor,
            currency: self.currency.clone(),
            availability: self.availability,
            fulfillment: self.fulfillment,
            preview_only: true,
        })
    }
}

// Neutral catalogue lives in the same application database as the fixture.
// This is an additive prototype schema; no real store migration or purchase.
use crate::Store;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

fn decode_terms(
    raw: String,
    merchant: &str,
    offer: &str,
    variant: &str,
    revision: u32,
) -> Result<OfferTerms> {
    let terms: OfferTerms =
        serde_json::from_str(&raw).map_err(|_| Error::Conflict("invalid stored offer"))?;
    terms.validate()?;
    if terms.merchant != merchant
        || terms.offer_id != offer
        || terms.variant_id != variant
        || terms.revision != revision
    {
        return Err(Error::Conflict("stored offer identity mismatch"));
    }
    Ok(terms)
}
pub(crate) fn read_revision(
    conn: &Connection,
    merchant: &str,
    offer: &str,
    variant: &str,
    revision: u32,
) -> Result<Option<OfferTerms>> {
    let row: Option<String> = conn.query_row("SELECT terms FROM offer_revision WHERE merchant=?1 AND offer_id=?2 AND variant_id=?3 AND revision=?4",params![merchant,offer,variant,revision],|r|r.get(0)).optional()?;
    row.map(|raw| decode_terms(raw, merchant, offer, variant, revision))
        .transpose()
}
fn latest_revision(
    conn: &Connection,
    merchant: &str,
    offer: &str,
    variant: &str,
) -> Result<Option<OfferTerms>> {
    let row: Option<(u32,String)> = conn.query_row("SELECT revision,terms FROM offer_revision WHERE merchant=?1 AND offer_id=?2 AND variant_id=?3 ORDER BY revision DESC LIMIT 1",params![merchant,offer,variant],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    row.map(|(rev, raw)| decode_terms(raw, merchant, offer, variant, rev))
        .transpose()
}
impl Store {
    /// Append immutable terms. Exact replays are accepted, conflicting reuse
    /// or skipped revisions are refused. Merchant references are fixture IDs,
    /// not verified permissions or authorization to expose a live catalogue.
    pub fn record_offer_revision(&mut self, terms: &OfferTerms) -> Result<OfferTerms> {
        terms.validate()?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(old) = read_revision(
            &tx,
            &terms.merchant,
            &terms.offer_id,
            &terms.variant_id,
            terms.revision,
        )? {
            if old != *terms {
                return Err(Error::Conflict("offer revision already recorded"));
            }
            tx.commit()?;
            return Ok(old);
        }
        let next = match latest_revision(&tx, &terms.merchant, &terms.offer_id, &terms.variant_id)?
        {
            Some(prior) => prior
                .revision
                .checked_add(1)
                .ok_or(Error::Conflict("revision exhausted"))?,
            None => 1,
        };
        if terms.revision != next {
            return Err(Error::Conflict("expected next offer revision"));
        }
        let json = serde_json::to_string(terms).map_err(|_| Error::Invalid("offer encoding"))?;
        tx.execute("INSERT INTO offer_revision(merchant,offer_id,variant_id,revision,terms) VALUES (?1,?2,?3,?4,?5)",params![terms.merchant,terms.offer_id,terms.variant_id,terms.revision,json])?;
        tx.commit()?;
        Ok(terms.clone())
    }
    pub fn offer_revision(
        &self,
        merchant: &str,
        offer: &str,
        variant: &str,
        revision: u32,
    ) -> Result<Option<OfferTerms>> {
        ids(&[merchant, offer, variant])?;
        if revision == 0 {
            return Err(Error::Invalid("revision"));
        }
        read_revision(&self.conn, merchant, offer, variant, revision)
    }
    pub fn latest_offer(
        &self,
        merchant: &str,
        offer: &str,
        variant: &str,
    ) -> Result<Option<OfferTerms>> {
        ids(&[merchant, offer, variant])?;
        latest_revision(&self.conn, merchant, offer, variant)
    }
}

/// Produce a neutral contract fixture tied to persisted terms. This function
/// deliberately does not create, confirm, reserve or dispatch a real order.
pub fn fulfillment_fixture(
    terms: &OfferTerms,
    job_id: &str,
    order_id: &str,
    quantity: u32,
) -> Result<crate::fulfillment_v2::Job> {
    use crate::fulfillment_v2::{Job, Kind, Measure};
    let p = terms.preview(quantity, terms.unit)?;
    let kind = match p.fulfillment {
        Fulfillment::Shipment => Kind::Shipment,
        Fulfillment::Pickup => Kind::Pickup,
        Fulfillment::Reservation => Kind::Reservation,
        Fulfillment::DigitalDelivery => Kind::DigitalDelivery,
        Fulfillment::CustomPreparation => Kind::CustomPreparation,
    };
    let unit = match p.unit {
        Unit::Item => Measure::Item,
        Unit::Gram => Measure::Gram,
        Unit::Night => Measure::Night,
        Unit::Seat => Measure::Seat,
    };
    let j = Job {
        version: 2,
        merchant: p.merchant,
        job_id: job_id.into(),
        order_id: order_id.into(),
        offer_id: p.offer_id,
        variant_id: p.variant_id,
        offer_revision: p.revision,
        quantity: p.quantity,
        unit,
        kind,
    };
    j.validate().map_err(Error::Invalid)?;
    Ok(j)
}
