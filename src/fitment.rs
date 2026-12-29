//! Local product-fitment evidence projection. No approval or external action.
//! Synthetic fixtures until an operator-owned catalogue adapter is reviewed.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub make: String,
    pub model: String,
    pub generation: String,
    pub year_from: u16,
    pub year_to: u16,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub pattern_id: String,
    pub revision: String,
    pub sha256: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    pub vehicle: Vehicle,
    pub pattern: Pattern,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    MeasurementPending,
    SamplePending,
    Approved,
    Retired,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaRights {
    Unknown,
    Owned,
    Licensed,
    PermissionGranted,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryEvidence {
    // Immutable exact subject from the evidence fixture, not the current catalogue.
    pub subject: Subject,
    pub sample_id: String,
    pub checked_by: String,
    pub evidence_ref: String,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub record_id: String,
    pub status: Status,
    pub subject: Subject,
    pub media_rights: MediaRights,
    pub media_evidence_ref: Option<String>,
    pub geometry: Option<GeometryEvidence>,
}
/// Redacted read-only result: no internal sample, person or evidence references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub vehicle_valid: bool,
    pub pattern_valid: bool,
    pub media_evidenced: bool,
    pub geometry_matches: bool,
    pub declared_approved: bool,
    pub fitment_evidence_complete: bool,
    pub production_ready: bool,
}
fn field(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn identifier(s: &str) -> bool {
    (3..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
impl Record {
    /// A declaration plus evidence consistency is never production authorization.
    pub fn inspect(&self) -> Report {
        let v = &self.subject.vehicle;
        let p = &self.subject.pattern;
        let vehicle_valid = field(&v.make, 80)
            && field(&v.model, 100)
            && field(&v.generation, 100)
            && (1900..=2100).contains(&v.year_from)
            && (v.year_from..=2100).contains(&v.year_to);
        let pattern_valid = field(&p.pattern_id, 100) && field(&p.revision, 40) && hash(&p.sha256);
        let media_evidenced = self.media_rights != MediaRights::Unknown
            && self
                .media_evidence_ref
                .as_deref()
                .is_some_and(|s| field(s, 200));
        let geometry_matches = vehicle_valid
            && pattern_valid
            && self.geometry.as_ref().is_some_and(|g| {
                g.passed
                    && g.subject == self.subject
                    && field(&g.sample_id, 100)
                    && field(&g.checked_by, 100)
                    && field(&g.evidence_ref, 200)
            });
        let declared_approved = self.status == Status::Approved;
        Report {
            vehicle_valid,
            pattern_valid,
            media_evidenced,
            geometry_matches,
            declared_approved,
            fitment_evidence_complete: identifier(&self.record_id)
                && declared_approved
                && vehicle_valid
                && pattern_valid
                && media_evidenced
                && geometry_matches,
            production_ready: false,
        }
    }
}
