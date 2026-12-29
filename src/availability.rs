//! Read-only, single-capacity previews over caller-supplied fixture dates.
use crate::{
    Error, Result,
    offers::{OfferTerms, QuotePreview, Unit},
};

/// A nonempty interval of calendar nights, including arrival and excluding departure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightRange {
    arrival: u32,
    departure: u32,
}

impl NightRange {
    /// Both dates must be Gregorian YYYY-MM-DD, with years 0001 through 9999.
    pub fn new(arrival: &str, departure: &str) -> Result<Self> {
        let arrival = day_number(arrival)?;
        let departure = day_number(departure)?;
        if departure <= arrival {
            return Err(Error::Invalid("departure must follow arrival"));
        }
        Ok(Self { arrival, departure })
    }

    pub fn nights(self) -> u32 {
        self.departure - self.arrival
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.arrival < other.departure && other.arrival < self.departure
    }
}

// Count civil days from 0001-01-01. Four-digit years fit comfortably in u32.
fn day_number(date: &str) -> Result<u32> {
    let mut parts = date.split('-');
    let mut component = |width| {
        parts
            .next()
            .filter(|s| s.len() == width && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or(Error::Invalid("expected YYYY-MM-DD"))
    };
    let year = component(4)?;
    let month = component(2)?;
    let day = component(2)?;
    if parts.next().is_some() || year == 0 || !(1..=12).contains(&month) {
        return Err(Error::Invalid("calendar date"));
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let february = if leap { 29 } else { 28 };
    let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let index = (month - 1) as usize;
    if day == 0 || day > lengths[index] {
        return Err(Error::Invalid("calendar date"));
    }
    let y = year - 1;
    let prior_years = 365 * y + y / 4 - y / 100 + y / 400;
    Ok(prior_years + lengths[..index].iter().sum::<u32>() + day - 1)
}

/// One fixture resource per merchant, offer and variant. Repricing shares the
/// same unavailable nights across revisions. A preview never holds capacity.
#[derive(Debug)]
pub struct NightCalendar {
    merchant: String,
    offer_id: String,
    variant_id: String,
    unavailable: Vec<NightRange>,
}

impl NightCalendar {
    pub fn for_variant(terms: &OfferTerms, mut unavailable: Vec<NightRange>) -> Result<Self> {
        terms.validate()?;
        if terms.unit != Unit::Night {
            return Err(Error::Invalid("expected a nightly offer"));
        }
        unavailable.sort_unstable_by_key(|range| range.arrival);
        if unavailable.windows(2).any(|pair| pair[0].overlaps(pair[1])) {
            return Err(Error::Conflict("overlapping fixture ranges"));
        }
        Ok(Self {
            merchant: terms.merchant.clone(),
            offer_id: terms.offer_id.clone(),
            variant_id: terms.variant_id.clone(),
            unavailable,
        })
    }

    pub fn is_available(&self, requested: NightRange) -> bool {
        // Disjoint ranges sorted by arrival are also sorted by departure.
        // If the first remaining range starts too late, all later ones do too.
        let next = self
            .unavailable
            .partition_point(|range| range.departure <= requested.arrival);
        self.unavailable
            .get(next)
            .is_none_or(|range| !range.overlaps(requested))
    }

    /// Price the exact number of available nights under the supplied revision.
    pub fn preview(&self, terms: &OfferTerms, requested: NightRange) -> Result<QuotePreview> {
        if terms.merchant != self.merchant
            || terms.offer_id != self.offer_id
            || terms.variant_id != self.variant_id
        {
            return Err(Error::Invalid("calendar and offer variant mismatch"));
        }
        let quote = terms.preview(requested.nights(), Unit::Night)?;
        if !self.is_available(requested) {
            return Err(Error::Conflict("unavailable nights"));
        }
        Ok(quote)
    }
}
