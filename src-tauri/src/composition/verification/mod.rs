//! Strict, deterministic offline verification for versioned composition
//! blueprints.
//!
//! The verifier is deliberately conservative: a matching quotation is
//! necessary but not sufficient. Every claim must also be semantically
//! supported by its cited source spans, epistemic status must not overstate
//! hedged evidence, and the nested graph must be structurally complete and
//! free of executable or externally loaded content.

pub mod anchor;
pub mod fallback;
pub mod support;

#[cfg(test)]
mod tests;

use super::{Blueprint, BlueprintVerifier, Claim, SourcePage, Status, VerificationError};
use fallback::FallbackPlan;
use std::collections::HashSet;

/// Bounded size limits. Exceeding a limit is reported as `Budget`, never by
/// allocating unbounded geometry or silently truncating the candidate.
pub const MAX_NODES: usize = 256;
pub const MAX_EDGES: usize = 1024;
pub const MAX_CLAIMS: usize = 512;
pub const MAX_VISUALS: usize = 128;
pub const MAX_BEATS: usize = 512;
pub const MAX_EVIDENCE_PER_RECORD: usize = 32;
pub const MAX_ID_CHARS: usize = 128;
pub const MAX_TITLE_CHARS: usize = 512;
pub const MAX_TEXT_CHARS: usize = 4096;
pub const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct Verifier;

impl Verifier {
    /// Strictly decode bounded JSON and reject unknown fields, invalid
    /// versions and malformed nested data.
    pub fn decode(&self, json: &str) -> Result<Blueprint, VerificationError> {
        decode_blueprint(json)
    }

    pub fn verify_json(
        &self,
        json: &str,
        source: &[SourcePage],
    ) -> Result<Blueprint, VerificationError> {
        verify_json(json, source)
    }

    /// Structured assessment useful to fixtures and evaluation reporting.
    pub fn assess(&self, candidate: &Blueprint, source: &[SourcePage]) -> VerificationReport {
        assess(candidate, source)
    }

    /// Verify, or return a graceful fallback plan that prefers source figures
    /// and then simpler verified views or text.
    pub fn verify_with_fallback(
        &self,
        candidate: &Blueprint,
        source: &[SourcePage],
    ) -> Result<(), FallbackPlan> {
        match verify_blueprint(candidate, source) {
            Ok(()) => Ok(()),
            Err(error) => Err(fallback::plan(candidate, source, error)),
        }
    }
}

impl BlueprintVerifier for Verifier {
    fn verify(
        &self,
        candidate: &Blueprint,
        source: &[SourcePage],
    ) -> Result<(), VerificationError> {
        verify_blueprint(candidate, source)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationMetrics {
    pub claims: usize,
    pub supported_claims: usize,
    pub evidence_spans: usize,
    pub nodes: usize,
    pub edges: usize,
    pub cyclic_edges: usize,
    pub uncertain_claims: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationReport {
    pub result: Result<(), VerificationError>,
    pub metrics: VerificationMetrics,
}

/// Strictly decode the wire blueprint. `schemaVersion` versions the entire
/// nested graph; unknown or missing fields are a schema failure.
pub fn decode_blueprint(json: &str) -> Result<Blueprint, VerificationError> {
    if json.len() > MAX_JSON_BYTES {
        return Err(VerificationError::Budget);
    }
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|_| VerificationError::Schema)?;
    let object = value.as_object().ok_or(VerificationError::Schema)?;
    match object.get("schemaVersion") {
        Some(serde_json::Value::Number(number)) => {
            if number.as_u64() != Some(u64::from(super::BLUEPRINT_VERSION)) {
                return Err(VerificationError::Version);
            }
        }
        Some(_) => return Err(VerificationError::Schema),
        None => return Err(VerificationError::Schema),
    }
    let blueprint: Blueprint =
        serde_json::from_value(value).map_err(|_| VerificationError::Schema)?;
    check_budget(&blueprint)?;
    Ok(blueprint)
}

pub fn verify_json(json: &str, source: &[SourcePage]) -> Result<Blueprint, VerificationError> {
    let blueprint = decode_blueprint(json)?;
    verify_blueprint(&blueprint, source)?;
    Ok(blueprint)
}

/// Validate a typed blueprint. Error precedence is intentional and stable:
/// version, budget, executable content, identifiers/duplicates, dangling
/// references, anchors/quotes, then semantic support and status.
pub fn verify_blueprint(
    candidate: &Blueprint,
    source: &[SourcePage],
) -> Result<(), VerificationError> {
    if candidate.schema_version != super::BLUEPRINT_VERSION {
        return Err(VerificationError::Version);
    }
    check_budget(candidate)?;
    scan_executable(candidate)?;
    check_structure(candidate)?;
    check_duplicates(candidate)?;
    check_references(candidate)?;
    check_evidence(candidate, source)?;
    check_semantics(candidate, source)?;
    Ok(())
}

pub fn assess(candidate: &Blueprint, source: &[SourcePage]) -> VerificationReport {
    let result = verify_blueprint(candidate, source);
    let evidence_spans = candidate.nodes.len()
        + candidate
            .claims
            .iter()
            .map(|claim| claim.evidence.len())
            .sum::<usize>()
        + candidate
            .visuals
            .iter()
            .map(|visual| visual.evidence.len())
            .sum::<usize>();
    let supported_claims = candidate
        .claims
        .iter()
        .filter(|claim| {
            !claim.evidence.is_empty()
                && claim_evidence_quotes(source, claim)
                    .is_some_and(|quotes| support::claim_supported(&claim.text, &quotes))
        })
        .count();
    let cyclic_edges = cycle_edges(candidate);
    let uncertain_claims = candidate
        .claims
        .iter()
        .filter(|claim| matches!(claim.status, Status::Hypothesis | Status::Uncertain))
        .count();
    VerificationReport {
        result,
        metrics: VerificationMetrics {
            claims: candidate.claims.len(),
            supported_claims,
            evidence_spans,
            nodes: candidate.nodes.len(),
            edges: candidate.edges.len(),
            cyclic_edges: cyclic_edges.len(),
            uncertain_claims,
        },
    }
}

/// Compute which edge indices belong to at least one directed cycle. Used by
/// assessment and the topology renderer so cycles are preserved explicitly.
pub fn cycle_edges(candidate: &Blueprint) -> HashSet<usize> {
    let nodes: Vec<&str> = candidate
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    let mut cyclic = HashSet::new();
    for (index, edge) in candidate.edges.iter().enumerate() {
        if edge.from == edge.to {
            cyclic.insert(index);
            continue;
        }
        let mut stack = vec![edge.to.as_str()];
        let mut seen: HashSet<&str> = HashSet::new();
        let mut reaches = false;
        while let Some(current) = stack.pop() {
            if !seen.insert(current) {
                continue;
            }
            if current == edge.from {
                reaches = true;
                break;
            }
            for next in &candidate.edges {
                if next.from == current && nodes.contains(&next.to.as_str()) {
                    stack.push(next.to.as_str());
                }
            }
        }
        if reaches {
            cyclic.insert(index);
        }
    }
    cyclic
}

fn check_budget(candidate: &Blueprint) -> Result<(), VerificationError> {
    if candidate.nodes.len() > MAX_NODES
        || candidate.edges.len() > MAX_EDGES
        || candidate.claims.len() > MAX_CLAIMS
        || candidate.visuals.len() > MAX_VISUALS
        || candidate.beats.len() > MAX_BEATS
    {
        return Err(VerificationError::Budget);
    }
    if candidate.nodes.is_empty() || candidate.claims.is_empty() || candidate.beats.is_empty() {
        return Err(VerificationError::Schema);
    }
    check_chars(&candidate.title, MAX_TITLE_CHARS)?;
    for node in &candidate.nodes {
        check_chars(&node.id, MAX_ID_CHARS)?;
        check_chars(&node.label, MAX_TEXT_CHARS)?;
        check_chars(&node.evidence.quote, MAX_TEXT_CHARS)?;
    }
    for edge in &candidate.edges {
        check_chars(&edge.from, MAX_ID_CHARS)?;
        check_chars(&edge.to, MAX_ID_CHARS)?;
        check_chars(&edge.label, MAX_TEXT_CHARS)?;
        check_chars(&edge.claim_id, MAX_ID_CHARS)?;
    }
    for claim in &candidate.claims {
        check_chars(&claim.id, MAX_ID_CHARS)?;
        check_chars(&claim.text, MAX_TEXT_CHARS)?;
        if claim.evidence.len() > MAX_EVIDENCE_PER_RECORD {
            return Err(VerificationError::Budget);
        }
        for evidence in &claim.evidence {
            check_chars(&evidence.quote, MAX_TEXT_CHARS)?;
        }
    }
    for visual in &candidate.visuals {
        check_chars(&visual.id, MAX_ID_CHARS)?;
        check_chars(&visual.caption, MAX_TEXT_CHARS)?;
        if visual.evidence.len() > MAX_EVIDENCE_PER_RECORD {
            return Err(VerificationError::Budget);
        }
        for evidence in &visual.evidence {
            check_chars(&evidence.quote, MAX_TEXT_CHARS)?;
        }
    }
    for beat in &candidate.beats {
        check_chars(&beat.id, MAX_ID_CHARS)?;
        check_chars(&beat.prose, MAX_TEXT_CHARS)?;
        if let Some(visual) = &beat.visual_id {
            check_chars(visual, MAX_ID_CHARS)?;
        }
    }
    Ok(())
}

fn check_chars(value: &str, max: usize) -> Result<(), VerificationError> {
    if value.chars().count() > max {
        return Err(VerificationError::Budget);
    }
    Ok(())
}

fn scan_executable(candidate: &Blueprint) -> Result<(), VerificationError> {
    let mut strings: Vec<&str> = vec![&candidate.title];
    for node in &candidate.nodes {
        strings.extend([node.id.as_str(), node.label.as_str()]);
    }
    for edge in &candidate.edges {
        strings.extend([
            edge.from.as_str(),
            edge.to.as_str(),
            edge.label.as_str(),
            edge.claim_id.as_str(),
        ]);
    }
    for claim in &candidate.claims {
        strings.extend([claim.id.as_str(), claim.text.as_str()]);
    }
    for visual in &candidate.visuals {
        strings.extend([visual.id.as_str(), visual.caption.as_str()]);
    }
    for beat in &candidate.beats {
        strings.extend([beat.id.as_str(), beat.prose.as_str()]);
    }
    if strings.iter().any(|value| contains_executable(value)) {
        return Err(VerificationError::Executable);
    }
    Ok(())
}

pub(super) fn contains_executable(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.contains("javascript:")
        || lower.contains("vbscript:")
        || lower.contains("data:")
        || lower.contains("file:")
        || lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("url(")
        || lower.contains("expression(")
        || lower.contains("@import")
        || lower.contains("<!")
    {
        return true;
    }
    let bytes = lower.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'<' {
            let mut cursor = index + 1;
            if bytes.get(cursor) == Some(&b'/') {
                cursor += 1;
            }
            if bytes
                .get(cursor)
                .is_some_and(|next| next.is_ascii_alphabetic())
            {
                return true;
            }
        }
    }
    // Event handler attributes such as onerror= or onclick=.
    for attr in [
        "onerror=",
        "onclick=",
        "onload=",
        "onmouseover=",
        "onfocus=",
    ] {
        if lower.contains(attr) {
            return true;
        }
    }
    false
}

fn check_structure(candidate: &Blueprint) -> Result<(), VerificationError> {
    if candidate.title.trim().is_empty() {
        return Err(VerificationError::Schema);
    }
    for node in &candidate.nodes {
        if node.id.trim().is_empty() || node.label.trim().is_empty() {
            return Err(VerificationError::Schema);
        }
    }
    for edge in &candidate.edges {
        if edge.from.trim().is_empty()
            || edge.to.trim().is_empty()
            || edge.label.trim().is_empty()
            || edge.claim_id.trim().is_empty()
        {
            return Err(VerificationError::Schema);
        }
    }
    for claim in &candidate.claims {
        if claim.id.trim().is_empty() || claim.text.trim().is_empty() {
            return Err(VerificationError::Schema);
        }
    }
    for visual in &candidate.visuals {
        if visual.id.trim().is_empty() {
            return Err(VerificationError::Schema);
        }
    }
    for beat in &candidate.beats {
        if beat.id.trim().is_empty() || beat.prose.trim().is_empty() {
            return Err(VerificationError::Schema);
        }
    }
    Ok(())
}

fn check_duplicates(candidate: &Blueprint) -> Result<(), VerificationError> {
    let mut ids: HashSet<&str> = HashSet::new();
    for id in candidate
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .chain(candidate.claims.iter().map(|claim| claim.id.as_str()))
        .chain(candidate.visuals.iter().map(|visual| visual.id.as_str()))
        .chain(candidate.beats.iter().map(|beat| beat.id.as_str()))
    {
        if !ids.insert(id) {
            return Err(VerificationError::Duplicate);
        }
    }
    let mut edges: HashSet<(&str, &str, &str, &str)> = HashSet::new();
    for edge in &candidate.edges {
        if !edges.insert((
            edge.from.as_str(),
            edge.to.as_str(),
            edge.label.as_str(),
            edge.claim_id.as_str(),
        )) {
            return Err(VerificationError::Duplicate);
        }
    }
    Ok(())
}

fn check_references(candidate: &Blueprint) -> Result<(), VerificationError> {
    let node_ids: HashSet<&str> = candidate
        .nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    let claim_ids: HashSet<&str> = candidate
        .claims
        .iter()
        .map(|claim| claim.id.as_str())
        .collect();
    let visual_ids: HashSet<&str> = candidate
        .visuals
        .iter()
        .map(|visual| visual.id.as_str())
        .collect();
    for edge in &candidate.edges {
        if !node_ids.contains(edge.from.as_str())
            || !node_ids.contains(edge.to.as_str())
            || !claim_ids.contains(edge.claim_id.as_str())
        {
            return Err(VerificationError::Dangling);
        }
    }
    for visual in &candidate.visuals {
        if visual
            .node_ids
            .iter()
            .any(|id| !node_ids.contains(id.as_str()))
        {
            return Err(VerificationError::Dangling);
        }
    }
    for beat in &candidate.beats {
        if beat
            .claim_ids
            .iter()
            .any(|id| !claim_ids.contains(id.as_str()))
            || beat
                .visual_id
                .as_deref()
                .is_some_and(|id| !visual_ids.contains(id))
            || beat
                .node_ids
                .iter()
                .any(|id| !node_ids.contains(id.as_str()))
        {
            return Err(VerificationError::Dangling);
        }
    }
    Ok(())
}

fn check_evidence(candidate: &Blueprint, source: &[SourcePage]) -> Result<(), VerificationError> {
    for node in &candidate.nodes {
        anchor::validate_evidence(source, &node.evidence)?;
    }
    for claim in &candidate.claims {
        for evidence in &claim.evidence {
            anchor::validate_evidence(source, evidence)?;
        }
    }
    for visual in &candidate.visuals {
        for evidence in &visual.evidence {
            anchor::validate_evidence(source, evidence)?;
        }
    }
    Ok(())
}

fn claim_evidence_quotes(source: &[SourcePage], claim: &Claim) -> Option<Vec<String>> {
    claim
        .evidence
        .iter()
        .map(|evidence| anchor::derive_quote(source, evidence.page, evidence.range))
        .collect::<Result<Vec<_>, _>>()
        .ok()
}

fn check_semantics(candidate: &Blueprint, source: &[SourcePage]) -> Result<(), VerificationError> {
    for claim in &candidate.claims {
        if claim.evidence.is_empty() {
            return Err(VerificationError::Unsupported);
        }
        let quotes = claim_evidence_quotes(source, claim).ok_or(VerificationError::Anchor)?;
        if !support::claim_supported(&claim.text, &quotes) {
            return Err(VerificationError::Unsupported);
        }
        support::validate_status(claim, &quotes)?;
    }
    Ok(())
}
