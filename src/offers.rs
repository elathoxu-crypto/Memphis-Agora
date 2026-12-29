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
