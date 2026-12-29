//! Read-only projection of the active edition beat's verified blueprint.
//!
//! The critique engine consumes this snapshot instead of SQLite or the
//! composition store. Every item carries its source anchors so any criticism
//! can be pinned to evidence before it is asserted.

use super::model::{
    EpistemicStatus, MAX_ALIASES_PER_ITEM, MAX_ID_CHARS, MAX_LABEL_CHARS, normalize_label,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

pub const PROJECTION_VERSION: u32 = 1;
pub const MAX_PROJECTION_NODES: usize = 256;
pub const MAX_PROJECTION_EDGES: usize = 1024;
pub const MAX_ANCHORS_PER_ITEM: usize = 32;
pub const MAX_ANCHOR_QUOTE_CHARS: usize = 4096;

/// One-based page and zero-based, half-open word range in the immutable IR.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceAnchorRef {
    pub page: u32,
    pub range: [u32; 2],
    #[serde(default)]
    pub quote: Option<String>,
}

impl SourceAnchorRef {
    pub fn validate(&self) -> Result<(), ProjectionError> {
        if self.page == 0 {
            return Err(ProjectionError::InvalidAnchor);
        }
        let [start, end] = self.range;
        if start >= end {
            return Err(ProjectionError::InvalidAnchor);
        }
        if let Some(quote) = &self.quote {
            if quote.chars().count() > MAX_ANCHOR_QUOTE_CHARS {
                return Err(ProjectionError::Budget);
            }
            if quote.trim().is_empty() {
                return Err(ProjectionError::InvalidAnchor);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub status: EpistemicStatus,
    pub source_anchors: Vec<SourceAnchorRef>,
}

impl ProjectionNode {
    fn validate(&self) -> Result<(), ProjectionError> {
        check_chars(&self.id, MAX_ID_CHARS)?;
        check_chars(&self.label, MAX_LABEL_CHARS)?;
        check_aliases(&self.aliases)?;
        if self.id.trim().is_empty() || normalize_label(&self.label).is_empty() {
            return Err(ProjectionError::InvalidField);
        }
        check_anchors(&self.source_anchors)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectionEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub status: EpistemicStatus,
    pub source_anchors: Vec<SourceAnchorRef>,
}

impl ProjectionEdge {
    fn validate(&self) -> Result<(), ProjectionError> {
        check_chars(&self.id, MAX_ID_CHARS)?;
        check_chars(&self.from, MAX_ID_CHARS)?;
        check_chars(&self.to, MAX_ID_CHARS)?;
        check_chars(&self.label, MAX_LABEL_CHARS)?;
        check_aliases(&self.aliases)?;
        if self.id.trim().is_empty()
            || self.from.trim().is_empty()
            || self.to.trim().is_empty()
            || normalize_label(&self.label).is_empty()
        {
            return Err(ProjectionError::InvalidField);
        }
        check_anchors(&self.source_anchors)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BlueprintReferenceProjection {
    pub schema_version: u32,
    pub edition_id: String,
    pub beat_id: String,
    pub nodes: Vec<ProjectionNode>,
    pub edges: Vec<ProjectionEdge>,
}

impl BlueprintReferenceProjection {
    /// Validate version, bounds, identifiers, references and anchors. Cycles
    /// are valid and preserved.
    pub fn validate(&self) -> Result<(), ProjectionError> {
        if self.schema_version != PROJECTION_VERSION {
            return Err(ProjectionError::Version);
        }
        if self.nodes.len() > MAX_PROJECTION_NODES || self.edges.len() > MAX_PROJECTION_EDGES {
            return Err(ProjectionError::Budget);
        }
        check_chars(&self.edition_id, MAX_ID_CHARS)?;
        check_chars(&self.beat_id, MAX_ID_CHARS)?;
        if self.edition_id.trim().is_empty() || self.beat_id.trim().is_empty() {
            return Err(ProjectionError::InvalidField);
        }

        let mut ids = HashSet::new();
        let mut node_ids = HashSet::new();
        for node in &self.nodes {
            node.validate()?;
            if !ids.insert(node.id.as_str()) {
                return Err(ProjectionError::DuplicateId);
            }
            node_ids.insert(node.id.as_str());
        }
        for edge in &self.edges {
            edge.validate()?;
            if !ids.insert(edge.id.as_str()) {
                return Err(ProjectionError::DuplicateId);
            }
        }
        for edge in &self.edges {
            if !node_ids.contains(edge.from.as_str()) || !node_ids.contains(edge.to.as_str()) {
                return Err(ProjectionError::DanglingEdge);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionError {
    Version,
    Budget,
    InvalidField,
    DuplicateId,
    DanglingEdge,
    InvalidAnchor,
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Version => "blueprint projection version is unsupported",
            Self::Budget => "blueprint projection exceeds a size bound",
            Self::InvalidField => "blueprint projection contains an invalid field",
            Self::DuplicateId => "blueprint projection contains a duplicate identifier",
            Self::DanglingEdge => "blueprint projection edge references an unknown node",
            Self::InvalidAnchor => "blueprint projection contains an invalid source anchor",
        })
    }
}

impl std::error::Error for ProjectionError {}

fn check_chars(value: &str, max: usize) -> Result<(), ProjectionError> {
    if value.chars().count() > max {
        return Err(ProjectionError::Budget);
    }
    Ok(())
}

fn check_aliases(aliases: &[String]) -> Result<(), ProjectionError> {
    if aliases.len() > MAX_ALIASES_PER_ITEM {
        return Err(ProjectionError::Budget);
    }
    for alias in aliases {
        check_chars(alias, MAX_LABEL_CHARS)?;
        if normalize_label(alias).is_empty() {
            return Err(ProjectionError::InvalidField);
        }
    }
    Ok(())
}

fn check_anchors(anchors: &[SourceAnchorRef]) -> Result<(), ProjectionError> {
    if anchors.is_empty() {
        return Err(ProjectionError::InvalidAnchor);
    }
    if anchors.len() > MAX_ANCHORS_PER_ITEM {
        return Err(ProjectionError::Budget);
    }
    for anchor in anchors {
        anchor.validate()?;
    }
    Ok(())
}
