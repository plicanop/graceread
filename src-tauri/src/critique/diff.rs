//! Deterministic critique overlay and clean reconstruction.
//!
//! The diff engine is pure: it validates the sketch and the verified blueprint
//! projection, matches nodes and directed edges by normalized labels and
//! explicit aliases, classifies every item, and builds a clean reconstruction
//! from the verified baseline without mutating either input.

use super::blueprint::{
    BlueprintReferenceProjection, ProjectionEdge, ProjectionError, ProjectionNode, SourceAnchorRef,
};
use super::model::{
    EpistemicStatus, SketchEdge, SketchError, SketchNode, UserConfidence, UserSketchModel,
    canonical_keys, normalize_label,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

pub const CRITIQUE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeClassification {
    Aligned,
    MissingCoreConcept,
    UnsupportedAddition,
    EpistemicMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeClassification {
    Aligned,
    ReversedDependency,
    MissingLink,
    UnsupportedAddition,
    EpistemicMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MisconceptionKind {
    ReversedDependency,
    MissingCoreConcept,
    MissingLink,
    UnsupportedAddition,
    EpistemicMismatch,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NodeFinding {
    pub classification: NodeClassification,
    pub blueprint_node_id: Option<String>,
    pub user_node_id: Option<String>,
    pub label: String,
    pub source_anchors: Vec<SourceAnchorRef>,
    pub epistemic_mismatch: bool,
    pub user_confidence: Option<UserConfidence>,
    pub source_status: Option<EpistemicStatus>,
    pub user_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EdgeFinding {
    pub classification: EdgeClassification,
    pub blueprint_edge_id: Option<String>,
    pub user_edge_id: Option<String>,
    pub blueprint_from: Option<String>,
    pub blueprint_to: Option<String>,
    pub user_from: Option<String>,
    pub user_to: Option<String>,
    pub label: String,
    pub source_anchors: Vec<SourceAnchorRef>,
    pub epistemic_mismatch: bool,
    pub user_confidence: Option<UserConfidence>,
    pub source_status: Option<EpistemicStatus>,
    pub user_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CritiqueSummary {
    pub aligned_nodes: usize,
    pub missing_core_concepts: usize,
    pub unsupported_node_additions: usize,
    pub epistemic_node_mismatches: usize,
    pub aligned_edges: usize,
    pub reversed_dependencies: usize,
    pub missing_links: usize,
    pub unsupported_edge_additions: usize,
    pub epistemic_edge_mismatches: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconstructionCorrection {
    pub kind: MisconceptionKind,
    pub user_item_id: Option<String>,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconstructionNode {
    pub id: String,
    pub label: String,
    pub status: EpistemicStatus,
    pub source_anchors: Vec<SourceAnchorRef>,
    pub corrections: Vec<ReconstructionCorrection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconstructionEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    pub status: EpistemicStatus,
    pub source_anchors: Vec<SourceAnchorRef>,
    pub corrections: Vec<ReconstructionCorrection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedMisconception {
    pub kind: MisconceptionKind,
    pub user_item_id: Option<String>,
    pub blueprint_item_id: Option<String>,
    pub summary: String,
    pub source_anchors: Vec<SourceAnchorRef>,
    pub included_in_reconstruction: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanReconstruction {
    pub schema_version: u32,
    pub edition_id: String,
    pub beat_id: String,
    pub nodes: Vec<ReconstructionNode>,
    pub edges: Vec<ReconstructionEdge>,
    pub resolved_misconceptions: Vec<ResolvedMisconception>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CritiqueOverlay {
    pub schema_version: u32,
    pub edition_id: String,
    pub beat_id: String,
    pub node_findings: Vec<NodeFinding>,
    pub edge_findings: Vec<EdgeFinding>,
    pub summary: CritiqueSummary,
    pub clean_reconstruction: CleanReconstruction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CritiqueError {
    Sketch(SketchError),
    Blueprint(ProjectionError),
}

impl fmt::Display for CritiqueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sketch(error) => write!(formatter, "invalid sketch: {error}"),
            Self::Blueprint(error) => write!(formatter, "invalid blueprint projection: {error}"),
        }
    }
}

impl std::error::Error for CritiqueError {}

impl From<SketchError> for CritiqueError {
    fn from(error: SketchError) -> Self {
        Self::Sketch(error)
    }
}

impl From<ProjectionError> for CritiqueError {
    fn from(error: ProjectionError) -> Self {
        Self::Blueprint(error)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CritiqueEngine;

impl CritiqueEngine {
    pub fn compare(
        &self,
        sketch: &UserSketchModel,
        blueprint: &BlueprintReferenceProjection,
    ) -> Result<CritiqueOverlay, CritiqueError> {
        compare_sketch(sketch, blueprint)
    }
}

pub fn compare_sketch(
    sketch: &UserSketchModel,
    blueprint: &BlueprintReferenceProjection,
) -> Result<CritiqueOverlay, CritiqueError> {
    sketch.validate()?;
    blueprint.validate()?;

    let node_matches = match_nodes(sketch, blueprint);
    let node_findings = build_node_findings(sketch, blueprint, &node_matches);
    let edge_findings = build_edge_findings(sketch, blueprint, &node_matches);
    let summary = summarize(&node_findings, &edge_findings);
    let clean_reconstruction =
        build_clean_reconstruction(blueprint, &node_findings, &edge_findings);

    Ok(CritiqueOverlay {
        schema_version: CRITIQUE_VERSION,
        edition_id: blueprint.edition_id.clone(),
        beat_id: blueprint.beat_id.clone(),
        node_findings,
        edge_findings,
        summary,
        clean_reconstruction,
    })
}

struct NodeMatches {
    user_to_blueprint: Vec<Option<usize>>,
    blueprint_to_user: Vec<Option<usize>>,
}

fn match_nodes(sketch: &UserSketchModel, blueprint: &BlueprintReferenceProjection) -> NodeMatches {
    let blueprint_keys: Vec<Vec<String>> =
        blueprint.nodes.iter().map(projection_node_keys).collect();
    let mut lookup: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, keys) in blueprint_keys.iter().enumerate() {
        for key in keys {
            lookup.entry(key.as_str()).or_default().push(index);
        }
    }

    let mut user_to_blueprint = vec![None; sketch.nodes.len()];
    let mut blueprint_to_user = vec![None; blueprint.nodes.len()];
    for (user_index, node) in sketch.nodes.iter().enumerate() {
        let keys = sketch_node_keys(node);
        let mut candidates: Vec<usize> = Vec::new();
        for key in &keys {
            if let Some(indices) = lookup.get(key.as_str()) {
                for &blueprint_index in indices {
                    if blueprint_to_user[blueprint_index].is_none()
                        && !candidates.contains(&blueprint_index)
                    {
                        candidates.push(blueprint_index);
                    }
                }
            }
        }
        let chosen = match candidates.len() {
            0 => None,
            1 => Some(candidates[0]),
            _ => {
                let primary = normalize_label(&node.label);
                let mut exact: Vec<usize> = candidates
                    .iter()
                    .copied()
                    .filter(|&index| normalize_label(&blueprint.nodes[index].label) == primary)
                    .collect();
                exact.sort_unstable();
                if exact.len() == 1 {
                    Some(exact[0])
                } else {
                    None
                }
            }
        };
        if let Some(blueprint_index) = chosen {
            user_to_blueprint[user_index] = Some(blueprint_index);
            blueprint_to_user[blueprint_index] = Some(user_index);
        }
    }
    NodeMatches {
        user_to_blueprint,
        blueprint_to_user,
    }
}

fn build_node_findings(
    sketch: &UserSketchModel,
    blueprint: &BlueprintReferenceProjection,
    matches: &NodeMatches,
) -> Vec<NodeFinding> {
    let mut findings = Vec::with_capacity(blueprint.nodes.len() + sketch.nodes.len());
    for (blueprint_index, blueprint_node) in blueprint.nodes.iter().enumerate() {
        if let Some(user_index) = matches.blueprint_to_user[blueprint_index] {
            let user_node = &sketch.nodes[user_index];
            let overclaim = is_overclaim(user_node.confidence, blueprint_node.status);
            findings.push(NodeFinding {
                classification: if overclaim {
                    NodeClassification::EpistemicMismatch
                } else {
                    NodeClassification::Aligned
                },
                blueprint_node_id: Some(blueprint_node.id.clone()),
                user_node_id: Some(user_node.id.clone()),
                label: blueprint_node.label.clone(),
                source_anchors: blueprint_node.source_anchors.clone(),
                epistemic_mismatch: overclaim,
                user_confidence: user_node.confidence,
                source_status: Some(blueprint_node.status),
                user_note: user_node.note.clone(),
            });
        } else {
            findings.push(NodeFinding {
                classification: NodeClassification::MissingCoreConcept,
                blueprint_node_id: Some(blueprint_node.id.clone()),
                user_node_id: None,
                label: blueprint_node.label.clone(),
                source_anchors: blueprint_node.source_anchors.clone(),
                epistemic_mismatch: false,
                user_confidence: None,
                source_status: Some(blueprint_node.status),
                user_note: None,
            });
        }
    }
    for (user_index, user_node) in sketch.nodes.iter().enumerate() {
        if matches.user_to_blueprint[user_index].is_none() {
            findings.push(NodeFinding {
                classification: NodeClassification::UnsupportedAddition,
                blueprint_node_id: None,
                user_node_id: Some(user_node.id.clone()),
                label: user_node.label.clone(),
                source_anchors: Vec::new(),
                epistemic_mismatch: false,
                user_confidence: user_node.confidence,
                source_status: None,
                user_note: user_node.note.clone(),
            });
        }
    }
    findings
}

fn build_edge_findings(
    sketch: &UserSketchModel,
    blueprint: &BlueprintReferenceProjection,
    node_matches: &NodeMatches,
) -> Vec<EdgeFinding> {
    let user_node_index: HashMap<&str, usize> = sketch
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let blueprint_node_index: HashMap<&str, usize> = blueprint
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();

    let user_edge_endpoints: Vec<Option<(usize, usize)>> = sketch
        .edges
        .iter()
        .map(|edge| {
            let from = *user_node_index.get(edge.from.as_str())?;
            let to = *user_node_index.get(edge.to.as_str())?;
            let from_blueprint = node_matches.user_to_blueprint[from]?;
            let to_blueprint = node_matches.user_to_blueprint[to]?;
            Some((from_blueprint, to_blueprint))
        })
        .collect();
    let blueprint_edge_endpoints: Vec<Option<(usize, usize)>> = blueprint
        .edges
        .iter()
        .map(|edge| {
            let from = *blueprint_node_index.get(edge.from.as_str())?;
            let to = *blueprint_node_index.get(edge.to.as_str())?;
            Some((from, to))
        })
        .collect();

    let user_edge_keys: Vec<Vec<String>> = sketch.edges.iter().map(sketch_edge_keys).collect();
    let blueprint_edge_keys: Vec<Vec<String>> =
        blueprint.edges.iter().map(projection_edge_keys).collect();

    let mut blueprint_edge_to_user = vec![None; blueprint.edges.len()];
    let mut blueprint_edge_kind = vec![None; blueprint.edges.len()];
    let mut user_edge_matched = vec![false; sketch.edges.len()];

    for (blueprint_index, endpoints) in blueprint_edge_endpoints.iter().enumerate() {
        let Some((blueprint_from, blueprint_to)) = *endpoints else {
            continue;
        };
        let aligned = (0..sketch.edges.len()).find(|&user_index| {
            !user_edge_matched[user_index]
                && user_edge_endpoints[user_index] == Some((blueprint_from, blueprint_to))
                && keys_intersect(
                    &user_edge_keys[user_index],
                    &blueprint_edge_keys[blueprint_index],
                )
        });
        let (matched_user, kind) = if let Some(user_index) = aligned {
            (Some(user_index), EdgeMatchKind::Aligned)
        } else {
            let reversed = (0..sketch.edges.len()).find(|&user_index| {
                !user_edge_matched[user_index]
                    && user_edge_endpoints[user_index] == Some((blueprint_to, blueprint_from))
                    && keys_intersect(
                        &user_edge_keys[user_index],
                        &blueprint_edge_keys[blueprint_index],
                    )
            });
            (reversed, EdgeMatchKind::Reversed)
        };
        if let Some(user_index) = matched_user {
            user_edge_matched[user_index] = true;
            blueprint_edge_to_user[blueprint_index] = Some(user_index);
            blueprint_edge_kind[blueprint_index] = Some(kind);
        }
    }

    let mut findings = Vec::with_capacity(blueprint.edges.len() + sketch.edges.len());
    for (blueprint_index, blueprint_edge) in blueprint.edges.iter().enumerate() {
        if let Some(user_index) = blueprint_edge_to_user[blueprint_index] {
            let user_edge = &sketch.edges[user_index];
            let overclaim = is_overclaim(user_edge.confidence, blueprint_edge.status);
            let reversed = blueprint_edge_kind[blueprint_index] == Some(EdgeMatchKind::Reversed);
            let classification = if reversed {
                EdgeClassification::ReversedDependency
            } else if overclaim {
                EdgeClassification::EpistemicMismatch
            } else {
                EdgeClassification::Aligned
            };
            findings.push(EdgeFinding {
                classification,
                blueprint_edge_id: Some(blueprint_edge.id.clone()),
                user_edge_id: Some(user_edge.id.clone()),
                blueprint_from: Some(blueprint_edge.from.clone()),
                blueprint_to: Some(blueprint_edge.to.clone()),
                user_from: Some(user_edge.from.clone()),
                user_to: Some(user_edge.to.clone()),
                label: blueprint_edge.label.clone(),
                source_anchors: blueprint_edge.source_anchors.clone(),
                epistemic_mismatch: overclaim,
                user_confidence: user_edge.confidence,
                source_status: Some(blueprint_edge.status),
                user_note: user_edge.note.clone(),
            });
        } else {
            findings.push(EdgeFinding {
                classification: EdgeClassification::MissingLink,
                blueprint_edge_id: Some(blueprint_edge.id.clone()),
                user_edge_id: None,
                blueprint_from: Some(blueprint_edge.from.clone()),
                blueprint_to: Some(blueprint_edge.to.clone()),
                user_from: None,
                user_to: None,
                label: blueprint_edge.label.clone(),
                source_anchors: blueprint_edge.source_anchors.clone(),
                epistemic_mismatch: false,
                user_confidence: None,
                source_status: Some(blueprint_edge.status),
                user_note: None,
            });
        }
    }
    for (user_index, user_edge) in sketch.edges.iter().enumerate() {
        if !user_edge_matched[user_index] {
            findings.push(EdgeFinding {
                classification: EdgeClassification::UnsupportedAddition,
                blueprint_edge_id: None,
                user_edge_id: Some(user_edge.id.clone()),
                blueprint_from: None,
                blueprint_to: None,
                user_from: Some(user_edge.from.clone()),
                user_to: Some(user_edge.to.clone()),
                label: user_edge.label.clone(),
                source_anchors: Vec::new(),
                epistemic_mismatch: false,
                user_confidence: user_edge.confidence,
                source_status: None,
                user_note: user_edge.note.clone(),
            });
        }
    }
    findings
}

fn summarize(node_findings: &[NodeFinding], edge_findings: &[EdgeFinding]) -> CritiqueSummary {
    let count_nodes = |classification: NodeClassification| {
        node_findings
            .iter()
            .filter(|finding| finding.classification == classification)
            .count()
    };
    let count_edges = |classification: EdgeClassification| {
        edge_findings
            .iter()
            .filter(|finding| finding.classification == classification)
            .count()
    };
    CritiqueSummary {
        aligned_nodes: count_nodes(NodeClassification::Aligned),
        missing_core_concepts: count_nodes(NodeClassification::MissingCoreConcept),
        unsupported_node_additions: count_nodes(NodeClassification::UnsupportedAddition),
        epistemic_node_mismatches: count_nodes(NodeClassification::EpistemicMismatch),
        aligned_edges: count_edges(EdgeClassification::Aligned),
        reversed_dependencies: count_edges(EdgeClassification::ReversedDependency),
        missing_links: count_edges(EdgeClassification::MissingLink),
        unsupported_edge_additions: count_edges(EdgeClassification::UnsupportedAddition),
        epistemic_edge_mismatches: count_edges(EdgeClassification::EpistemicMismatch),
    }
}

fn build_clean_reconstruction(
    blueprint: &BlueprintReferenceProjection,
    node_findings: &[NodeFinding],
    edge_findings: &[EdgeFinding],
) -> CleanReconstruction {
    let blueprint_node_index: HashMap<&str, usize> = blueprint
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let blueprint_edge_index: HashMap<&str, usize> = blueprint
        .edges
        .iter()
        .enumerate()
        .map(|(index, edge)| (edge.id.as_str(), index))
        .collect();

    let mut node_corrections: Vec<Vec<ReconstructionCorrection>> =
        vec![Vec::new(); blueprint.nodes.len()];
    let mut edge_corrections: Vec<Vec<ReconstructionCorrection>> =
        vec![Vec::new(); blueprint.edges.len()];
    let mut resolved_misconceptions = Vec::new();

    for finding in node_findings {
        let Some(kind) = node_misconception_kind(finding.classification) else {
            continue;
        };
        let summary = describe_node_finding(finding);
        if let Some(blueprint_node_id) = &finding.blueprint_node_id
            && let Some(index) = blueprint_node_index.get(blueprint_node_id.as_str())
        {
            node_corrections[*index].push(ReconstructionCorrection {
                kind,
                user_item_id: finding.user_node_id.clone(),
                summary: summary.clone(),
            });
        }
        resolved_misconceptions.push(ResolvedMisconception {
            kind,
            user_item_id: finding.user_node_id.clone(),
            blueprint_item_id: finding.blueprint_node_id.clone(),
            summary,
            source_anchors: finding.source_anchors.clone(),
            included_in_reconstruction: finding.classification
                != NodeClassification::UnsupportedAddition,
        });
    }

    for finding in edge_findings {
        if let Some(kind) = edge_misconception_kind(finding.classification) {
            let summary = describe_edge_finding(finding);
            if let Some(blueprint_edge_id) = &finding.blueprint_edge_id
                && let Some(index) = blueprint_edge_index.get(blueprint_edge_id.as_str())
            {
                edge_corrections[*index].push(ReconstructionCorrection {
                    kind,
                    user_item_id: finding.user_edge_id.clone(),
                    summary: summary.clone(),
                });
            }
            resolved_misconceptions.push(ResolvedMisconception {
                kind,
                user_item_id: finding.user_edge_id.clone(),
                blueprint_item_id: finding.blueprint_edge_id.clone(),
                summary: summary.clone(),
                source_anchors: finding.source_anchors.clone(),
                included_in_reconstruction: finding.classification
                    != EdgeClassification::UnsupportedAddition,
            });
        }
        if finding.epistemic_mismatch
            && finding.classification != EdgeClassification::EpistemicMismatch
        {
            let summary = describe_edge_epistemic_mismatch(finding);
            if let Some(blueprint_edge_id) = &finding.blueprint_edge_id
                && let Some(index) = blueprint_edge_index.get(blueprint_edge_id.as_str())
            {
                edge_corrections[*index].push(ReconstructionCorrection {
                    kind: MisconceptionKind::EpistemicMismatch,
                    user_item_id: finding.user_edge_id.clone(),
                    summary: summary.clone(),
                });
            }
            resolved_misconceptions.push(ResolvedMisconception {
                kind: MisconceptionKind::EpistemicMismatch,
                user_item_id: finding.user_edge_id.clone(),
                blueprint_item_id: finding.blueprint_edge_id.clone(),
                summary,
                source_anchors: finding.source_anchors.clone(),
                included_in_reconstruction: true,
            });
        }
    }

    let nodes = blueprint
        .nodes
        .iter()
        .zip(node_corrections)
        .map(|(node, corrections)| ReconstructionNode {
            id: node.id.clone(),
            label: node.label.clone(),
            status: node.status,
            source_anchors: node.source_anchors.clone(),
            corrections,
        })
        .collect();
    let edges = blueprint
        .edges
        .iter()
        .zip(edge_corrections)
        .map(|(edge, corrections)| ReconstructionEdge {
            id: edge.id.clone(),
            from: edge.from.clone(),
            to: edge.to.clone(),
            label: edge.label.clone(),
            status: edge.status,
            source_anchors: edge.source_anchors.clone(),
            corrections,
        })
        .collect();

    CleanReconstruction {
        schema_version: CRITIQUE_VERSION,
        edition_id: blueprint.edition_id.clone(),
        beat_id: blueprint.beat_id.clone(),
        nodes,
        edges,
        resolved_misconceptions,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeMatchKind {
    Aligned,
    Reversed,
}

fn is_overclaim(confidence: Option<UserConfidence>, status: EpistemicStatus) -> bool {
    matches!(confidence, Some(UserConfidence::Certain)) && status.is_hedged()
}

fn sketch_node_keys(node: &SketchNode) -> Vec<String> {
    canonical_keys(&node.label, &node.aliases)
}

fn projection_node_keys(node: &ProjectionNode) -> Vec<String> {
    canonical_keys(&node.label, &node.aliases)
}

fn sketch_edge_keys(edge: &SketchEdge) -> Vec<String> {
    canonical_keys(&edge.label, &edge.aliases)
}

fn projection_edge_keys(edge: &ProjectionEdge) -> Vec<String> {
    canonical_keys(&edge.label, &edge.aliases)
}

fn keys_intersect(left: &[String], right: &[String]) -> bool {
    left.iter()
        .any(|key| right.iter().any(|other| other == key))
}

fn node_misconception_kind(classification: NodeClassification) -> Option<MisconceptionKind> {
    match classification {
        NodeClassification::Aligned => None,
        NodeClassification::MissingCoreConcept => Some(MisconceptionKind::MissingCoreConcept),
        NodeClassification::UnsupportedAddition => Some(MisconceptionKind::UnsupportedAddition),
        NodeClassification::EpistemicMismatch => Some(MisconceptionKind::EpistemicMismatch),
    }
}

fn edge_misconception_kind(classification: EdgeClassification) -> Option<MisconceptionKind> {
    match classification {
        EdgeClassification::Aligned => None,
        EdgeClassification::ReversedDependency => Some(MisconceptionKind::ReversedDependency),
        EdgeClassification::MissingLink => Some(MisconceptionKind::MissingLink),
        EdgeClassification::UnsupportedAddition => Some(MisconceptionKind::UnsupportedAddition),
        EdgeClassification::EpistemicMismatch => Some(MisconceptionKind::EpistemicMismatch),
    }
}

fn describe_node_finding(finding: &NodeFinding) -> String {
    match finding.classification {
        NodeClassification::Aligned => {
            format!("verified concept '{}' matches the sketch", finding.label)
        }
        NodeClassification::MissingCoreConcept => {
            format!(
                "verified concept '{}' was omitted from the sketch",
                finding.label
            )
        }
        NodeClassification::UnsupportedAddition => format!(
            "sketch concept '{}' is not supported by the verified blueprint",
            finding.label
        ),
        NodeClassification::EpistemicMismatch => {
            let status = finding
                .source_status
                .map_or("uncertain", EpistemicStatus::as_str);
            format!(
                "sketch marked '{}' as certain but the source status is {status}",
                finding.label
            )
        }
    }
}

fn describe_edge_finding(finding: &EdgeFinding) -> String {
    match finding.classification {
        EdgeClassification::Aligned => {
            format!("verified link '{}' matches the sketch", finding.label)
        }
        EdgeClassification::ReversedDependency => format!(
            "sketch reversed verified link '{}' ({} -> {}); direction corrected",
            finding.label,
            finding.blueprint_from.as_deref().unwrap_or("?"),
            finding.blueprint_to.as_deref().unwrap_or("?")
        ),
        EdgeClassification::MissingLink => format!(
            "verified link '{}' ({} -> {}) was omitted from the sketch",
            finding.label,
            finding.blueprint_from.as_deref().unwrap_or("?"),
            finding.blueprint_to.as_deref().unwrap_or("?")
        ),
        EdgeClassification::UnsupportedAddition => format!(
            "sketch link '{}' ({} -> {}) is not supported by the verified blueprint",
            finding.label,
            finding.user_from.as_deref().unwrap_or("?"),
            finding.user_to.as_deref().unwrap_or("?")
        ),
        EdgeClassification::EpistemicMismatch => describe_edge_epistemic_mismatch(finding),
    }
}

fn describe_edge_epistemic_mismatch(finding: &EdgeFinding) -> String {
    let status = finding
        .source_status
        .map_or("uncertain", EpistemicStatus::as_str);
    format!(
        "sketch marked link '{}' as certain but the source status is {status}",
        finding.label
    )
}
