use serde::{Deserialize, Serialize};

use super::KeptError;

pub const MAX_KEEP_CARD_CANDIDATES: usize = 3;
pub const MAX_KEPT_ID_LEN: usize = 128;
pub const MAX_KEPT_TITLE_CHARS: usize = 512;
pub const MAX_KEPT_BODY_CHARS: usize = 32_768;
pub const MAX_EXTERNAL_URL_LEN: usize = 2_048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeptKind {
    Explanation,
    Critique,
    Discovery,
    Concept,
}

impl KeptKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Explanation => "explanation",
            Self::Critique => "critique",
            Self::Discovery => "discovery",
            Self::Concept => "concept",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicStatus {
    Demonstrated,
    Asserted,
    Reconstructed,
    Inferred,
    Hypothetical,
}

impl EpistemicStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Demonstrated => "demonstrated",
            Self::Asserted => "asserted",
            Self::Reconstructed => "reconstructed",
            Self::Inferred => "inferred",
            Self::Hypothetical => "hypothetical",
        }
    }

    /// Ordering used only to detect an unapproved promotion during a Known
    /// Ground diff. It is not a claim that one form of evidence always
    /// outranks another; it simply makes upward moves explicit.
    pub const fn promotion_rank(self) -> u8 {
        match self {
            Self::Hypothetical => 0,
            Self::Inferred => 1,
            Self::Reconstructed => 2,
            Self::Asserted => 3,
            Self::Demonstrated => 4,
        }
    }

    pub const fn is_promotion_from(self, previous: Self) -> bool {
        self.promotion_rank() > previous.promotion_rank()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WordRange {
    pub start: u32,
    pub end: u32,
}

impl WordRange {
    pub fn validate(self) -> Result<(), KeptError> {
        if self.start == 0 || self.end < self.start || self.end - self.start > 100_000 {
            return Err(KeptError::InvalidWordRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalCitation {
    pub url: String,
    pub date: String,
}

impl ExternalCitation {
    pub fn validate(&self) -> Result<(), KeptError> {
        validate_external_url(&self.url)?;
        validate_iso_date(&self.date)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub document_id: String,
    pub edition_id: Option<String>,
    pub beat_id: Option<String>,
    pub source_page: Option<u32>,
    pub word_range: Option<WordRange>,
    pub citation: Option<ExternalCitation>,
}

impl Provenance {
    pub fn validate(&self) -> Result<(), KeptError> {
        validate_identifier(&self.document_id, "document_id")?;
        if let Some(edition_id) = &self.edition_id {
            validate_identifier(edition_id, "edition_id")?;
        }
        if let Some(beat_id) = &self.beat_id {
            validate_identifier(beat_id, "beat_id")?;
        }
        if self.source_page == Some(0) {
            return Err(KeptError::InvalidField {
                field: "source_page",
                reason: "must be 1-based",
            });
        }
        if let Some(range) = self.word_range {
            if self.source_page.is_none() {
                return Err(KeptError::InvalidField {
                    field: "word_range",
                    reason: "requires a source page",
                });
            }
            range.validate()?;
        }
        if let Some(citation) = &self.citation {
            citation.validate()?;
        }
        Ok(())
    }

    /// Source identity used to detect a changed anchor on the same stable id.
    /// Citation retrieval dates are deliberately excluded so updating a date is
    /// a refinement, not an identity break.
    pub(crate) fn anchor_matches(&self, other: &Self) -> bool {
        self.document_id == other.document_id
            && self.edition_id == other.edition_id
            && self.beat_id == other.beat_id
            && self.source_page == other.source_page
            && self.word_range == other.word_range
            && self.citation.as_ref().map(|c| c.url.as_str())
                == other.citation.as_ref().map(|c| c.url.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptCandidate {
    pub id: String,
    pub kind: KeptKind,
    pub title: String,
    pub body: String,
    pub provenance: Provenance,
    pub epistemic_status: EpistemicStatus,
}

impl KeptCandidate {
    pub fn validate(&self) -> Result<(), KeptError> {
        validate_kept_fields(&self.id, &self.title, &self.body, &self.provenance)
    }

    pub fn into_item(self) -> KeptItem {
        KeptItem {
            id: self.id,
            kind: self.kind,
            title: self.title,
            body: self.body,
            provenance: self.provenance,
            epistemic_status: self.epistemic_status,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptItem {
    pub id: String,
    pub kind: KeptKind,
    pub title: String,
    pub body: String,
    pub provenance: Provenance,
    pub epistemic_status: EpistemicStatus,
}

impl KeptItem {
    pub fn validate(&self) -> Result<(), KeptError> {
        validate_kept_fields(&self.id, &self.title, &self.body, &self.provenance)
    }
}

impl From<KeptCandidate> for KeptItem {
    fn from(candidate: KeptCandidate) -> Self {
        candidate.into_item()
    }
}

fn validate_kept_fields(
    id: &str,
    title: &str,
    body: &str,
    provenance: &Provenance,
) -> Result<(), KeptError> {
    validate_identifier(id, "id")?;
    if title.trim().is_empty() {
        return Err(KeptError::InvalidField {
            field: "title",
            reason: "must not be empty",
        });
    }
    if title.chars().count() > MAX_KEPT_TITLE_CHARS {
        return Err(KeptError::InvalidField {
            field: "title",
            reason: "is too long",
        });
    }
    if title.chars().any(|c| c.is_control()) {
        return Err(KeptError::InvalidField {
            field: "title",
            reason: "must not contain control characters",
        });
    }
    if contains_script_tag(title) {
        return Err(KeptError::InvalidField {
            field: "title",
            reason: "must not contain script tags",
        });
    }
    if body.trim().is_empty() {
        return Err(KeptError::InvalidField {
            field: "body",
            reason: "must not be empty",
        });
    }
    if body.chars().count() > MAX_KEPT_BODY_CHARS {
        return Err(KeptError::InvalidField {
            field: "body",
            reason: "is too long",
        });
    }
    if body.chars().any(|c| c == '\0') {
        return Err(KeptError::InvalidField {
            field: "body",
            reason: "must not contain NUL",
        });
    }
    if contains_script_tag(body) {
        return Err(KeptError::InvalidField {
            field: "body",
            reason: "must not contain script tags",
        });
    }
    provenance.validate()
}

fn validate_identifier(value: &str, field: &'static str) -> Result<(), KeptError> {
    if value.trim().is_empty() {
        return Err(KeptError::InvalidField {
            field,
            reason: "must not be empty",
        });
    }
    if value.len() > MAX_KEPT_ID_LEN && field == "id" {
        return Err(KeptError::InvalidField {
            field,
            reason: "is too long",
        });
    }
    if value.chars().count() > 256 {
        return Err(KeptError::InvalidField {
            field,
            reason: "is too long",
        });
    }
    if value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(KeptError::InvalidField {
            field,
            reason: "must not contain whitespace or control characters",
        });
    }
    if contains_script_tag(value) {
        return Err(KeptError::InvalidField {
            field,
            reason: "must not contain script tags",
        });
    }
    Ok(())
}

fn validate_external_url(url: &str) -> Result<(), KeptError> {
    if url.is_empty() || url.len() > MAX_EXTERNAL_URL_LEN {
        return Err(KeptError::InvalidField {
            field: "citation.url",
            reason: "must be a bounded URL",
        });
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(KeptError::InvalidField {
            field: "citation.url",
            reason: "must not contain whitespace or control characters",
        });
    }
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return Err(KeptError::InvalidField {
            field: "citation.url",
            reason: "must use http or https",
        });
    };
    if rest.is_empty() || rest.starts_with('/') {
        return Err(KeptError::InvalidField {
            field: "citation.url",
            reason: "must include a host",
        });
    }
    if contains_script_tag(url) || lower.contains("javascript:") {
        return Err(KeptError::InvalidField {
            field: "citation.url",
            reason: "must not contain script content",
        });
    }
    Ok(())
}

fn validate_iso_date(date: &str) -> Result<(), KeptError> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(KeptError::InvalidCitationDate);
    }
    if bytes
        .iter()
        .enumerate()
        .any(|(index, byte)| index != 4 && index != 7 && !byte.is_ascii_digit())
    {
        return Err(KeptError::InvalidCitationDate);
    }
    let month = (bytes[5] - b'0') * 10 + (bytes[6] - b'0');
    let day = (bytes[8] - b'0') * 10 + (bytes[9] - b'0');
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(KeptError::InvalidCitationDate);
    }
    Ok(())
}

pub(crate) fn contains_script_tag(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("<script") || lower.contains("</script")
}

/// A bounded session-end Keep Card. It holds at most three candidates and
/// never persists or keeps anything until the reader supplies an explicit
/// decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepCard {
    candidates: Vec<KeptCandidate>,
}

impl KeepCard {
    pub fn new(candidates: Vec<KeptCandidate>) -> Result<Self, KeptError> {
        if candidates.len() > MAX_KEEP_CARD_CANDIDATES {
            return Err(KeptError::TooManyCandidates {
                count: candidates.len(),
                max: MAX_KEEP_CARD_CANDIDATES,
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for candidate in &candidates {
            candidate.validate()?;
            if !seen.insert(candidate.id.as_str()) {
                return Err(KeptError::DuplicateCandidateId(candidate.id.clone()));
            }
        }
        Ok(Self { candidates })
    }

    pub fn candidates(&self) -> &[KeptCandidate] {
        &self.candidates
    }

    pub fn len(&self) -> usize {
        self.candidates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }

    /// Applies the reader's explicit Keep or Discard choice. There is no
    /// implicit "keep all" path.
    pub fn review(&self, decision: &KeepDecision) -> Result<KeepResult, KeptError> {
        match decision {
            KeepDecision::DiscardSession => Ok(KeepResult {
                kept: Vec::new(),
                discarded_ids: self
                    .candidates
                    .iter()
                    .map(|candidate| candidate.id.clone())
                    .collect(),
            }),
            KeepDecision::KeepSelected(ids) => {
                let mut selected = std::collections::BTreeSet::new();
                for id in ids {
                    if !selected.insert(id.as_str()) {
                        return Err(KeptError::DuplicateSelectedId(id.clone()));
                    }
                    if !self.candidates.iter().any(|candidate| candidate.id == *id) {
                        return Err(KeptError::UnknownSelectedId(id.clone()));
                    }
                }
                let mut kept = Vec::new();
                let mut discarded_ids = Vec::new();
                for candidate in &self.candidates {
                    if selected.contains(candidate.id.as_str()) {
                        kept.push(candidate.clone().into_item());
                    } else {
                        discarded_ids.push(candidate.id.clone());
                    }
                }
                Ok(KeepResult {
                    kept,
                    discarded_ids,
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeepDecision {
    KeepSelected(Vec<String>),
    DiscardSession,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepResult {
    pub kept: Vec<KeptItem>,
    pub discarded_ids: Vec<String>,
}
