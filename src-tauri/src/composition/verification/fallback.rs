//! Graceful fallback planning when verification fails.
//!
//! Prefer a clear source figure whose evidence anchors resolve in the
//! immutable IR, then a simpler verified view built only from individually
//! verified nodes, edges and claims, then a verified text span, and finally an
//! explicit unresolved gap.

use super::anchor;
use super::support;
use crate::composition::{Blueprint, Edge, Evidence, SourcePage, VerificationError, VisualKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FallbackPlan {
    pub error: VerificationError,
    pub representation: FallbackRepresentation,
    pub unresolved: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FallbackRepresentation {
    SourceFigure {
        visual_id: String,
        caption: String,
        evidence: Evidence,
    },
    SimplerView {
        node_ids: Vec<String>,
        edges: Vec<Edge>,
    },
    Text {
        evidence: Evidence,
    },
    UnresolvedGap {
        reason: String,
    },
}

pub(super) fn plan(
    candidate: &Blueprint,
    source: &[SourcePage],
    error: VerificationError,
) -> FallbackPlan {
    let unresolved = collect_unresolved(candidate, source);

    for visual in &candidate.visuals {
        if visual.kind != VisualKind::SourceFigure || visual.evidence.is_empty() {
            continue;
        }
        let caption_safe = !super::contains_executable(&visual.caption);
        let evidence_ok = visual
            .evidence
            .iter()
            .all(|evidence| anchor::validate_evidence(source, evidence).is_ok());
        if caption_safe && evidence_ok {
            return FallbackPlan {
                error,
                representation: FallbackRepresentation::SourceFigure {
                    visual_id: visual.id.clone(),
                    caption: visual.caption.clone(),
                    evidence: visual.evidence[0].clone(),
                },
                unresolved,
            };
        }
    }

    let verified_nodes: Vec<String> = candidate
        .nodes
        .iter()
        .filter(|node| anchor::validate_evidence(source, &node.evidence).is_ok())
        .map(|node| node.id.clone())
        .collect();
    let verified_node_set: std::collections::HashSet<&str> =
        verified_nodes.iter().map(String::as_str).collect();

    let mut verified_claims: std::collections::HashSet<String> = std::collections::HashSet::new();
    for claim in &candidate.claims {
        if claim.evidence.is_empty() {
            continue;
        }
        let quotes: Option<Vec<String>> = claim
            .evidence
            .iter()
            .map(|evidence| anchor::derive_quote(source, evidence.page, evidence.range))
            .collect::<Result<Vec<_>, _>>()
            .ok();
        let Some(quotes) = quotes else { continue };
        let evidence_ok = claim
            .evidence
            .iter()
            .all(|evidence| anchor::validate_evidence(source, evidence).is_ok());
        if evidence_ok
            && support::claim_supported(&claim.text, &quotes)
            && support::validate_status(claim, &quotes).is_ok()
        {
            verified_claims.insert(claim.id.clone());
        }
    }

    let verified_edges: Vec<Edge> = candidate
        .edges
        .iter()
        .filter(|edge| {
            verified_node_set.contains(edge.from.as_str())
                && verified_node_set.contains(edge.to.as_str())
                && verified_claims.contains(&edge.claim_id)
        })
        .cloned()
        .collect();

    if !verified_nodes.is_empty() {
        return FallbackPlan {
            error,
            representation: FallbackRepresentation::SimplerView {
                node_ids: verified_nodes,
                edges: verified_edges,
            },
            unresolved,
        };
    }

    for visual in &candidate.visuals {
        if let Some(evidence) = visual
            .evidence
            .iter()
            .find(|evidence| anchor::validate_evidence(source, evidence).is_ok())
        {
            return FallbackPlan {
                error,
                representation: FallbackRepresentation::Text {
                    evidence: evidence.clone(),
                },
                unresolved,
            };
        }
    }
    for claim in &candidate.claims {
        if let Some(evidence) = claim
            .evidence
            .iter()
            .find(|evidence| anchor::validate_evidence(source, evidence).is_ok())
        {
            return FallbackPlan {
                error,
                representation: FallbackRepresentation::Text {
                    evidence: evidence.clone(),
                },
                unresolved,
            };
        }
    }
    for node in &candidate.nodes {
        if anchor::validate_evidence(source, &node.evidence).is_ok() {
            return FallbackPlan {
                error,
                representation: FallbackRepresentation::Text {
                    evidence: node.evidence.clone(),
                },
                unresolved,
            };
        }
    }

    FallbackPlan {
        error,
        representation: FallbackRepresentation::UnresolvedGap {
            reason: "no verified source material is available for a fallback".into(),
        },
        unresolved,
    }
}

fn collect_unresolved(candidate: &Blueprint, source: &[SourcePage]) -> Vec<String> {
    let mut unresolved = Vec::new();
    for claim in &candidate.claims {
        let evidence_ok = !claim.evidence.is_empty()
            && claim
                .evidence
                .iter()
                .all(|evidence| anchor::validate_evidence(source, evidence).is_ok());
        let quotes: Option<Vec<String>> = claim
            .evidence
            .iter()
            .map(|evidence| anchor::derive_quote(source, evidence.page, evidence.range))
            .collect::<Result<Vec<_>, _>>()
            .ok();
        let supported = quotes.as_ref().is_some_and(|quotes| {
            support::claim_supported(&claim.text, quotes)
                && support::validate_status(claim, quotes).is_ok()
        });
        if !evidence_ok || !supported {
            unresolved.push(format!("claim:{}", claim.id));
        }
    }
    for visual in &candidate.visuals {
        if visual.evidence.is_empty()
            || visual
                .evidence
                .iter()
                .any(|evidence| anchor::validate_evidence(source, evidence).is_err())
        {
            unresolved.push(format!("visual:{}", visual.id));
        }
    }
    unresolved
}
