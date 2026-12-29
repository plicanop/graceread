//! Version 1 publication contract. Only the outer envelope carries the version.
pub mod pipeline;
#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;
pub mod topology;
pub mod verification;

use crate::jobs::{BoxFuture, Job, JobError, Scope};
use serde::{Deserialize, Deserializer, Serialize};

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

fn enum_key(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Demonstrated,
    Asserted,
    Inference,
    Interpretation,
    Hypothesis,
    Uncertain,
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match enum_key(&raw).as_str() {
            "demonstrated" => Ok(Self::Demonstrated),
            "asserted" => Ok(Self::Asserted),
            "inference" => Ok(Self::Inference),
            "interpretation" => Ok(Self::Interpretation),
            "hypothesis" => Ok(Self::Hypothesis),
            "uncertain" => Ok(Self::Uncertain),
            _ => Err(serde::de::Error::unknown_variant(
                &raw,
                &[
                    "demonstrated",
                    "asserted",
                    "inference",
                    "interpretation",
                    "hypothesis",
                    "uncertain",
                ],
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Source,
    Commentary,
}

impl<'de> Deserialize<'de> for Origin {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match enum_key(&raw).as_str() {
            "source" => Ok(Self::Source),
            "commentary" => Ok(Self::Commentary),
            _ => Err(serde::de::Error::unknown_variant(
                &raw,
                &["source", "commentary"],
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VisualKind {
    SourceFigure,
    Topology,
    Table,
}

impl<'de> Deserialize<'de> for VisualKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match enum_key(&raw).as_str() {
            "sourcefigure" => Ok(Self::SourceFigure),
            "topology" => Ok(Self::Topology),
            "table" => Ok(Self::Table),
            _ => Err(serde::de::Error::unknown_variant(
                &raw,
                &["sourceFigure", "topology", "table"],
            )),
        }
    }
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

fn flexible_u32_value(value: &serde_json::Value) -> Option<u32> {
    match value {
        serde_json::Value::Number(number) => number
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .or_else(|| {
                number
                    .as_f64()
                    .filter(|value| {
                        value.is_finite() && value.fract() == 0.0 && *value >= 0.0
                    })
                    .and_then(|value| u32::try_from(value as u64).ok())
            }),
        serde_json::Value::String(text) => text.trim().parse::<u32>().ok(),
        _ => None,
    }
}

fn deserialize_u32_flexible<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    flexible_u32_value(&value).ok_or_else(|| serde::de::Error::custom("expected an integer"))
}

fn deserialize_range_flexible<'de, D>(deserializer: D) -> Result<[u32; 2], D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Array(items) if items.len() == 2 => {
            let start = flexible_u32_value(&items[0])
                .ok_or_else(|| serde::de::Error::custom("invalid range start"))?;
            let end = flexible_u32_value(&items[1])
                .ok_or_else(|| serde::de::Error::custom("invalid range end"))?;
            Ok([start, end])
        }
        serde_json::Value::Object(map) => {
            let start = map
                .get("start")
                .or_else(|| map.get("from"))
                .and_then(flexible_u32_value)
                .ok_or_else(|| serde::de::Error::custom("invalid range start"))?;
            let end = map
                .get("end")
                .or_else(|| map.get("to"))
                .and_then(flexible_u32_value)
                .ok_or_else(|| serde::de::Error::custom("invalid range end"))?;
            Ok([start, end])
        }
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            let mut parts = trimmed
                .split(|character: char| matches!(character, '-' | ',' | ':'))
                .filter(|part| !part.trim().is_empty());
            let start = parts
                .next()
                .and_then(|part| part.trim().parse::<u32>().ok())
                .ok_or_else(|| serde::de::Error::custom("invalid range start"))?;
            let end = parts
                .next()
                .and_then(|part| part.trim().parse::<u32>().ok())
                .ok_or_else(|| serde::de::Error::custom("invalid range end"))?;
            Ok([start, end])
        }
        _ => Err(serde::de::Error::custom("expected a two-element range")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    #[serde(
        alias = "pageNumber",
        alias = "page_number",
        deserialize_with = "deserialize_u32_flexible"
    )]
    pub page: u32,
    #[serde(
        alias = "wordRange",
        alias = "word_range",
        deserialize_with = "deserialize_range_flexible"
    )]
    pub range: [u32; 2],
    #[serde(alias = "excerpt")]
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
    #[serde(default)]
    pub evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Visual {
    pub id: String,
    pub kind: VisualKind,
    pub caption: String,
    #[serde(default)]
    pub node_ids: Vec<String>,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Beat {
    pub id: String,
    pub prose: String,
    #[serde(default)]
    pub claim_ids: Vec<String>,
    pub visual_id: Option<String>,
    #[serde(default)]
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
pub(crate) fn normalize_json_output(text: &str) -> String {
    let mut current = text.trim().trim_start_matches('\u{feff}');
    for _ in 0..3 {
        let after_think = strip_leading_think(current);
        let after_fence = strip_markdown_fence(after_think);
        if after_fence == current {
            break;
        }
        current = after_fence;
    }
    strip_trailing_commas(extract_json_object(current.trim()))
}

fn strip_trailing_commas(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            output.push(byte);
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            output.push(byte);
            index += 1;
            continue;
        }
        if byte == b',' {
            let mut lookahead = index + 1;
            while lookahead < bytes.len() && bytes[lookahead].is_ascii_whitespace() {
                lookahead += 1;
            }
            if lookahead < bytes.len() && matches!(bytes[lookahead], b'}' | b']') {
                index += 1;
                continue;
            }
        }
        output.push(byte);
        index += 1;
    }
    String::from_utf8(output).unwrap_or_else(|_| text.to_owned())
}

pub(crate) fn sanitize_diag_token(value: &str) -> String {
    let mut output = String::new();
    for character in value.chars() {
        if output.len() >= 64 {
            break;
        }
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.') {
            output.push(character);
        } else {
            output.push('_');
        }
    }
    if output.is_empty() {
        "unknown".to_owned()
    } else {
        output
    }
}

pub(crate) fn compose_incomplete_line(
    stage: &str,
    reason: &str,
    finish_reason: Option<&str>,
    content_len: Option<usize>,
    reasoning_len: Option<usize>,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
) -> String {
    let finish_reason = finish_reason
        .map(sanitize_diag_token)
        .unwrap_or_else(|| "n/a".to_owned());
    let content_len = content_len.map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    let reasoning_len = reasoning_len.map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    let prompt_tokens = prompt_tokens.map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    let completion_tokens =
        completion_tokens.map_or_else(|| "n/a".to_owned(), |value| value.to_string());
    format!(
        "graceread_compose_incomplete stage={} reason={} finish_reason={} content_len={} reasoning_len={} prompt_tokens={} completion_tokens={}",
        sanitize_diag_token(stage),
        sanitize_diag_token(reason),
        finish_reason,
        content_len,
        reasoning_len,
        prompt_tokens,
        completion_tokens
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn log_compose_incomplete(
    stage: &str,
    reason: &str,
    finish_reason: Option<&str>,
    content_len: Option<usize>,
    reasoning_len: Option<usize>,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
) {
    eprintln!(
        "{}",
        compose_incomplete_line(
            stage,
            reason,
            finish_reason,
            content_len,
            reasoning_len,
            prompt_tokens,
            completion_tokens
        )
    );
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
