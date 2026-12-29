//! Bounded user sketch model and canonical label normalization.
//!
//! The sketch is untrusted input extracted from a photo and speech. It is
//! strictly bounded, validated before comparison and never treated as source
//! evidence.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

pub const SKETCH_VERSION: u32 = 1;
pub const MAX_SKETCH_JSON_BYTES: usize = 512 * 1024;
pub const MAX_SKETCH_NODES: usize = 128;
pub const MAX_SKETCH_EDGES: usize = 512;
pub const MAX_ID_CHARS: usize = 128;
pub const MAX_LABEL_CHARS: usize = 256;
pub const MAX_NOTE_CHARS: usize = 1024;
pub const MAX_TITLE_CHARS: usize = 512;
pub const MAX_ALIASES_PER_ITEM: usize = 16;

/// Epistemic status of a verified blueprint item. Mirrors the composition
/// status vocabulary without depending on the composition crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EpistemicStatus {
    Demonstrated,
    Asserted,
    Inference,
    Interpretation,
    Hypothesis,
    Uncertain,
}

impl EpistemicStatus {
    /// True when the source itself does not establish the item as a
    /// demonstrated fact. A sketch that asserts certainty for such an item is
    /// an epistemic mismatch.
    pub const fn is_hedged(self) -> bool {
        matches!(
            self,
            Self::Inference | Self::Interpretation | Self::Hypothesis | Self::Uncertain
        )
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Demonstrated => "demonstrated",
            Self::Asserted => "asserted",
            Self::Inference => "inference",
            Self::Interpretation => "interpretation",
            Self::Hypothesis => "hypothesis",
            Self::Uncertain => "uncertain",
        }
    }
}

/// Optional confidence expressed by the reader in the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UserConfidence {
    Certain,
    Tentative,
    Uncertain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SketchNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub confidence: Option<UserConfidence>,
    pub note: Option<String>,
}

impl SketchNode {
    fn validate(&self) -> Result<(), SketchError> {
        check_chars(&self.id, MAX_ID_CHARS)?;
        check_chars(&self.label, MAX_LABEL_CHARS)?;
        check_aliases(&self.aliases)?;
        check_note(&self.note)?;
        if self.id.trim().is_empty() || normalize_label(&self.label).is_empty() {
            return Err(SketchError::InvalidField);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SketchEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub confidence: Option<UserConfidence>,
    pub note: Option<String>,
}

impl SketchEdge {
    fn validate(&self) -> Result<(), SketchError> {
        check_chars(&self.id, MAX_ID_CHARS)?;
        check_chars(&self.from, MAX_ID_CHARS)?;
        check_chars(&self.to, MAX_ID_CHARS)?;
        check_chars(&self.label, MAX_LABEL_CHARS)?;
        check_aliases(&self.aliases)?;
        check_note(&self.note)?;
        if self.id.trim().is_empty()
            || self.from.trim().is_empty()
            || self.to.trim().is_empty()
            || normalize_label(&self.label).is_empty()
        {
            return Err(SketchError::InvalidField);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSketchModel {
    pub schema_version: u32,
    #[serde(default)]
    pub title: Option<String>,
    pub nodes: Vec<SketchNode>,
    pub edges: Vec<SketchEdge>,
}

impl UserSketchModel {
    /// Validate version, bounds, identifiers, labels and references. Error
    /// precedence is stable: version, budget, fields, duplicate IDs, dangling
    /// edges.
    pub fn validate(&self) -> Result<(), SketchError> {
        if self.schema_version != SKETCH_VERSION {
            return Err(SketchError::Version);
        }
        if self.nodes.len() > MAX_SKETCH_NODES || self.edges.len() > MAX_SKETCH_EDGES {
            return Err(SketchError::Budget);
        }
        if let Some(title) = &self.title {
            check_chars(title, MAX_TITLE_CHARS)?;
            if title.trim().is_empty() {
                return Err(SketchError::InvalidField);
            }
        }

        let mut ids = HashSet::new();
        let mut node_ids = HashSet::new();
        for node in &self.nodes {
            node.validate()?;
            if !ids.insert(node.id.as_str()) {
                return Err(SketchError::DuplicateId);
            }
            node_ids.insert(node.id.as_str());
        }
        for edge in &self.edges {
            edge.validate()?;
            if !ids.insert(edge.id.as_str()) {
                return Err(SketchError::DuplicateId);
            }
        }
        for edge in &self.edges {
            if !node_ids.contains(edge.from.as_str()) || !node_ids.contains(edge.to.as_str()) {
                return Err(SketchError::DanglingEdge);
            }
        }
        Ok(())
    }

    pub fn decode_json(json: &str) -> Result<Self, SketchError> {
        decode_sketch_json(json)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchError {
    Schema,
    Version,
    Budget,
    InvalidField,
    DuplicateId,
    DanglingEdge,
}

impl fmt::Display for SketchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Schema => "sketch schema is invalid",
            Self::Version => "sketch schema version is unsupported",
            Self::Budget => "sketch exceeds a size bound",
            Self::InvalidField => "sketch contains an empty or invalid field",
            Self::DuplicateId => "sketch contains a duplicate identifier",
            Self::DanglingEdge => "sketch edge references an unknown node",
        })
    }
}

impl std::error::Error for SketchError {}

/// Strictly decode bounded JSON and reject unknown fields, wrong versions,
/// invalid graphs and oversized payloads.
pub fn decode_sketch_json(json: &str) -> Result<UserSketchModel, SketchError> {
    if json.len() > MAX_SKETCH_JSON_BYTES {
        return Err(SketchError::Budget);
    }
    let model: UserSketchModel = serde_json::from_str(json).map_err(|_| SketchError::Schema)?;
    model.validate()?;
    Ok(model)
}

/// Canonical comparison form for node and edge labels.
///
/// Labels are lowercased, Unicode alphanumerics are kept, and every other
/// character (whitespace, hyphens, arrows, punctuation) becomes a separator
/// that is collapsed and trimmed. This makes "Translation-Initiation",
/// "translation initiation" and "TRANSLATION_INITIATION" equivalent without
/// inventing semantic synonyms.
pub fn normalize_label(raw: &str) -> String {
    let mut normalized = String::with_capacity(raw.len());
    let mut separator = false;
    for character in raw.chars().flat_map(char::to_lowercase) {
        if character.is_alphanumeric() {
            if separator && !normalized.is_empty() {
                normalized.push(' ');
            }
            separator = false;
            normalized.push(character);
        } else {
            separator = true;
        }
    }
    normalized
}

/// Canonical keys for a label and its explicit aliases, preserving order and
/// removing duplicates and empty keys.
pub(crate) fn canonical_keys(primary: &str, aliases: &[String]) -> Vec<String> {
    let mut keys = Vec::new();
    for raw in std::iter::once(primary).chain(aliases.iter().map(String::as_str)) {
        let key = normalize_label(raw);
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

fn check_chars(value: &str, max: usize) -> Result<(), SketchError> {
    if value.chars().count() > max {
        return Err(SketchError::Budget);
    }
    Ok(())
}

fn check_aliases(aliases: &[String]) -> Result<(), SketchError> {
    if aliases.len() > MAX_ALIASES_PER_ITEM {
        return Err(SketchError::Budget);
    }
    for alias in aliases {
        check_chars(alias, MAX_LABEL_CHARS)?;
        if normalize_label(alias).is_empty() {
            return Err(SketchError::InvalidField);
        }
    }
    Ok(())
}

fn check_note(note: &Option<String>) -> Result<(), SketchError> {
    if let Some(note) = note {
        check_chars(note, MAX_NOTE_CHARS)?;
        if note.trim().is_empty() {
            return Err(SketchError::InvalidField);
        }
    }
    Ok(())
}
