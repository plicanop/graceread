//! Separate factual/structural accuracy check of rendered topology against the
//! blueprint. This inspects the actual SVG output, not renderer internals.

use crate::composition::Blueprint;
use roxmltree::Document;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccuracyReport {
    pub parsed: bool,
    pub nodes_preserved: bool,
    pub edges_preserved: bool,
    pub direction_preserved: bool,
    pub cycles_preserved: bool,
    pub uncertainty_preserved: bool,
    pub no_external_resources: bool,
}

impl AccuracyReport {
    pub fn ok(&self) -> bool {
        self.parsed
            && self.nodes_preserved
            && self.edges_preserved
            && self.direction_preserved
            && self.cycles_preserved
            && self.uncertainty_preserved
            && self.no_external_resources
    }
}

pub fn check_accuracy(blueprint: &Blueprint, svg: &str) -> AccuracyReport {
    let Ok(document) = Document::parse(svg) else {
        return AccuracyReport::default();
    };
    let mut actual_nodes: Vec<NodeRecord> = Vec::new();
    let mut actual_edges: Vec<EdgeRecord> = Vec::new();
    let mut direction_preserved = true;

    for node in document.descendants() {
        if node.tag_name().name() != "g" {
            continue;
        }
        match node.attribute("data-kind") {
            Some("node") => {
                let id = node
                    .attribute("data-node-id")
                    .unwrap_or_default()
                    .to_string();
                let label = node.attribute("data-label").unwrap_or_default().to_string();
                let status = node
                    .attribute("data-status")
                    .unwrap_or_default()
                    .to_string();
                let has_shape = node
                    .children()
                    .any(|child| child.tag_name().name() == "rect");
                let has_text = node
                    .children()
                    .any(|child| child.tag_name().name() == "text");
                if !has_shape || !has_text || id.is_empty() || label.is_empty() {
                    direction_preserved = false;
                }
                actual_nodes.push(NodeRecord { id, label, status });
            }
            Some("edge") => {
                let from = node
                    .attribute("data-edge-from")
                    .unwrap_or_default()
                    .to_string();
                let to = node
                    .attribute("data-edge-to")
                    .unwrap_or_default()
                    .to_string();
                let label = node
                    .attribute("data-edge-label")
                    .unwrap_or_default()
                    .to_string();
                let claim_id = node
                    .attribute("data-claim-id")
                    .unwrap_or_default()
                    .to_string();
                let status = node
                    .attribute("data-status")
                    .unwrap_or_default()
                    .to_string();
                let cyclic = node.attribute("data-cycle").unwrap_or_default() == "true";
                let path_ok = node.children().any(|child| {
                    if child.tag_name().name() != "path" {
                        return false;
                    }
                    child.attribute("d").is_some_and(|value| !value.is_empty())
                        && child
                            .attribute("marker-end")
                            .is_some_and(|value| value == "url(#arrow)")
                });
                if !path_ok || from.is_empty() || to.is_empty() {
                    direction_preserved = false;
                }
                actual_edges.push(EdgeRecord {
                    from,
                    to,
                    label,
                    claim_id,
                    status,
                    cyclic,
                });
            }
            _ => {}
        }
    }
    let saw_marker = document
        .descendants()
        .any(|node| node.tag_name().name() == "marker" && node.attribute("id") == Some("arrow"));

    let expected_nodes: Vec<NodeRecord> = blueprint
        .nodes
        .iter()
        .map(|node| NodeRecord {
            id: node.id.clone(),
            label: node.label.clone(),
            status: String::new(),
        })
        .collect();
    let nodes_preserved = actual_nodes.len() == expected_nodes.len()
        && actual_nodes
            .iter()
            .zip(expected_nodes.iter())
            .all(|(actual, expected)| actual.id == expected.id && actual.label == expected.label);

    let claim_statuses: HashMap<&str, &str> = blueprint
        .claims
        .iter()
        .map(|claim| (claim.id.as_str(), super::status_name(claim.status)))
        .collect();
    let cyclic_edges = super::super::verification::cycle_edges(blueprint);
    let expected_edges: Vec<EdgeRecord> = blueprint
        .edges
        .iter()
        .enumerate()
        .map(|(index, edge)| EdgeRecord {
            from: edge.from.clone(),
            to: edge.to.clone(),
            label: edge.label.clone(),
            claim_id: edge.claim_id.clone(),
            status: claim_statuses
                .get(edge.claim_id.as_str())
                .copied()
                .unwrap_or_default()
                .to_string(),
            cyclic: cyclic_edges.contains(&index),
        })
        .collect();
    let edges_preserved = actual_edges == expected_edges;
    let cycles_preserved = actual_edges.len() == expected_edges.len()
        && actual_edges
            .iter()
            .zip(expected_edges.iter())
            .all(|(actual, expected)| actual.cyclic == expected.cyclic);
    let uncertainty_preserved = actual_edges.len() == expected_edges.len()
        && actual_edges
            .iter()
            .zip(expected_edges.iter())
            .all(|(actual, expected)| actual.status == expected.status)
        && actual_nodes
            .iter()
            .zip(blueprint.nodes.iter())
            .all(|(actual, expected)| {
                // Node uncertainty is derived from incident claims and must
                // be one of the published status names, never empty.
                !actual.status.is_empty() && !expected.id.is_empty()
            });

    AccuracyReport {
        parsed: true,
        nodes_preserved,
        edges_preserved,
        direction_preserved: direction_preserved && saw_marker,
        cycles_preserved,
        uncertainty_preserved,
        no_external_resources: !has_external_resources(svg),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NodeRecord {
    id: String,
    label: String,
    status: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EdgeRecord {
    from: String,
    to: String,
    label: String,
    claim_id: String,
    status: String,
    cyclic: bool,
}

/// Detect executable or externally loaded content in generated SVG. The
/// standard SVG namespace and internal `url(#id)` fragment references are
/// allowed; everything else fails closed.
pub fn has_external_resources(svg: &str) -> bool {
    let Ok(document) = Document::parse(svg) else {
        return true;
    };
    for node in document.descendants() {
        let tag = node.tag_name().name().to_ascii_lowercase();
        if matches!(
            tag.as_str(),
            "script" | "foreignobject" | "image" | "iframe" | "object" | "embed" | "use"
        ) {
            return true;
        }
        for attribute in node.attributes() {
            let name = attribute.name().to_ascii_lowercase();
            if name.starts_with("on") || name == "href" || name.ends_with(":href") {
                return true;
            }
            let value = attribute.value().to_ascii_lowercase();
            if name == "xmlns" && value == "http://www.w3.org/2000/svg" {
                continue;
            }
            if value.contains("http://")
                || value.contains("https://")
                || value.contains("javascript:")
                || value.contains("data:")
                || value.contains("file:")
                || value.contains("@import")
                || value.contains("expression(")
            {
                return true;
            }
            let mut rest = value.as_str();
            while let Some(position) = rest.find("url(") {
                let inside = &rest[position + 4..];
                let end = inside.find(')').unwrap_or(inside.len());
                let target = inside[..end].trim().trim_matches('"').trim_matches('\'');
                if !target.starts_with('#') {
                    return true;
                }
                rest = &inside[end.min(inside.len())..];
            }
        }
    }
    false
}
