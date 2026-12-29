//! Version 1 publication contract. Only the outer envelope carries the version.
pub mod pipeline;
#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;
pub mod topology;
pub mod verification;

use crate::jobs::{BoxFuture, Job, JobError, Scope};
use serde::{Deserialize, Serialize};

pub const BLUEPRINT_VERSION: u32 = 1;
pub const PROGRESS_EVENT: &str = "composition_progress";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pass {
    Structure,
    Dependencies,
    Evidence,
    Visuals,
    Narrative,
    Verification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Demonstrated,
    Asserted,
    Inference,
    Interpretation,
    Hypothesis,
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Source,
    Commentary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualKind {
    SourceFigure,
    Topology,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VerificationError {
    Schema,
    Version,
    Dangling,
    Duplicate,
    Anchor,
    Quote,
    Unsupported,
    Status,
    Executable,
    Budget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RenderError {
    InvalidGraph,
    Overflow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub page: u32,
    pub range: [u32; 2],
    pub quote: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub claim_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Claim {
    pub id: String,
    pub text: String,
    pub origin: Origin,
    pub status: Status,
    pub evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Visual {
    pub id: String,
    pub kind: VisualKind,
    pub caption: String,
    pub node_ids: Vec<String>,
    pub evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Beat {
    pub id: String,
    pub prose: String,
    pub claim_ids: Vec<String>,
    pub visual_id: Option<String>,
    pub node_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Blueprint {
    pub schema_version: u32,
    pub title: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub claims: Vec<Claim>,
    pub visuals: Vec<Visual>,
    pub beats: Vec<Beat>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditionSummary {
    pub id: String,
    pub version: u32,
    pub scope: Scope,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edition {
    pub summary: EditionSummary,
    pub blueprint: Blueprint,
    pub topology_svg: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompositionProgress {
    pub job_id: String,
    pub version: u32,
    pub pass: Pass,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Checkpoint {
    pub progress: CompositionProgress,
    pub draft: Blueprint,
}

pub trait EditionStore: Send + Sync {
    fn checkpoint(&self, job_id: &str) -> Result<Option<Checkpoint>, JobError>;
    /// A successful pass advances Sending to Fetching and increments the job version.
    /// Store the structured draft only. Never persist raw transport responses.
    fn save_checkpoint(
        &self,
        expected_version: u64,
        checkpoint: &Checkpoint,
    ) -> Result<Job, JobError>;
    /// Commit edition, primary pointer and job completion together under version CAS.
    fn publish(
        &self,
        job_id: &str,
        expected_version: u64,
        edition: &Edition,
    ) -> Result<Job, JobError>;
    fn list_editions(&self, document_id: &str) -> Result<Vec<EditionSummary>, JobError>;
    fn get_edition(&self, edition_id: &str) -> Result<Option<Edition>, JobError>;
}

#[derive(Clone, PartialEq, Eq)]
pub struct SourcePage {
    pub page: u32,
    pub words: Vec<String>,
}

#[derive(Clone)]
pub struct PassRequest {
    pub pass: Pass,
    pub prefix: String,
    pub prompt: String,
}

pub trait CompositionTransport: Send + Sync {
    fn complete<'a>(
        &'a self,
        key: &'a str,
        request: PassRequest,
    ) -> BoxFuture<'a, Result<String, JobError>>;
}

pub trait BlueprintVerifier: Send + Sync {
    fn verify(&self, candidate: &Blueprint, source: &[SourcePage])
    -> Result<(), VerificationError>;
}

pub trait TopologyRenderer: Send + Sync {
    fn render(&self, blueprint: &Blueprint) -> Result<String, RenderError>;
}

/// Normalize a model text reply before strict JSON parsing.
///
/// Strips leading `<think>...</think>` reasoning blocks, surrounding markdown
/// code fences and minor prose around the outermost JSON object. It never
/// repairs or validates the JSON itself; callers still decode and verify it
/// strictly, including every evidence anchor and quotation.
pub(crate) fn normalize_json_output(text: &str) -> &str {
    let mut current = text.trim();
    for _ in 0..3 {
        let after_think = strip_leading_think(current);
        let after_fence = strip_markdown_fence(after_think);
        if after_fence == current {
            break;
        }
        current = after_fence;
    }
    extract_json_object(current.trim())
}

fn strip_leading_think(mut text: &str) -> &str {
    const OPEN: &str = "<think>";
    const CLOSE: &str = "</think>";
    loop {
        let trimmed = text.trim_start();
        if trimmed.len() >= OPEN.len()
            && trimmed.as_bytes()[..OPEN.len()].eq_ignore_ascii_case(OPEN.as_bytes())
        {
            let rest = &trimmed[OPEN.len()..];
            let Some(end) = find_ascii_case_insensitive(rest, CLOSE) else {
                // An unclosed think block is truncated or malformed output.
                return &trimmed[trimmed.len()..];
            };
            text = &rest[end + CLOSE.len()..];
            continue;
        }
        return trimmed;
    }
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

fn strip_markdown_fence(text: &str) -> &str {
    let trimmed = text.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return trimmed;
    };
    let rest = if let Some(newline) = rest.find('\n') {
        &rest[newline + 1..]
    } else {
        let rest = rest.trim_start();
        let rest =
            rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
        rest.trim_start()
    };
    let rest = rest.trim();
    let rest = rest.strip_suffix("```").unwrap_or(rest);
    rest.trim()
}

fn extract_json_object(text: &str) -> &str {
    let Some(start) = text.find('{') else {
        return text;
    };
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, byte) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &text[start..=index];
                }
            }
            _ => {}
        }
    }
    &text[start..]
}
