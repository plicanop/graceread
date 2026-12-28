//! Trusted deterministic SVG rendering from blueprint primitives.
//!
//! Only a small allowlist of inline SVG primitives (`svg`, `g`, `rect`, `path`,
//! `text`, `tspan`, `defs`, `marker`) is emitted. All labels and attributes are
//! escaped, external resources are excluded, and cycles, directions, labels
//! and epistemic uncertainty are preserved explicitly. Accuracy and legibility
//! are reported separately through [`Renderer::render_checked`].

pub mod accuracy;
pub mod legibility;

#[cfg(test)]
mod tests;

use super::{Blueprint, RenderError, Status, TopologyRenderer};
use accuracy::{AccuracyReport, check_accuracy};
use legibility::{LegibilityReport, Rect, Scene};
use std::collections::HashMap;

pub const MAX_RENDER_NODES: usize = 64;
pub const MAX_RENDER_EDGES: usize = 256;
pub const MAX_LABEL_CHARS: usize = 160;
pub const MAX_WRAP_LINES: usize = 8;

const NODE_WIDTH: f32 = 164.0;
const NODE_MIN_HEIGHT: f32 = 56.0;
const LINE_HEIGHT: f32 = 16.0;
const FONT_PX: u32 = 12;
const MARGIN: f32 = 48.0;
const WRAP_CHARS: usize = 18;
const NODE_PADDING: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub struct RenderedTopology {
    pub svg: String,
    pub accuracy: AccuracyReport,
    pub legibility: LegibilityReport,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Renderer;

impl Renderer {
    pub fn render_checked(&self, blueprint: &Blueprint) -> Result<RenderedTopology, RenderError> {
        let layout = Layout::build(blueprint)?;
        let svg = layout.render_svg(blueprint);
        let accuracy = check_accuracy(blueprint, &svg);
        let legibility = layout.legibility();
        Ok(RenderedTopology {
            svg,
            accuracy,
            legibility,
        })
    }
}

impl TopologyRenderer for Renderer {
    fn render(&self, blueprint: &Blueprint) -> Result<String, RenderError> {
        self.render_checked(blueprint).map(|rendered| rendered.svg)
    }
}

struct NodeLayout {
    id: String,
    label: String,
    status: Status,
    lines: Vec<String>,
    center: (f32, f32),
    width: f32,
    height: f32,
}

struct EdgeLayout {
    from: usize,
    to: usize,
    label: String,
    claim_id: String,
    status: Status,
    cyclic: bool,
    parallel: usize,
    start: (f32, f32),
    control: (f32, f32),
    end: (f32, f32),
    label_at: (f32, f32),
    self_loop: bool,
    loop_offset: f32,
}

struct Layout {
    width: f32,
    height: f32,
    nodes: Vec<NodeLayout>,
    edges: Vec<EdgeLayout>,
}

impl Layout {
    fn build(blueprint: &Blueprint) -> Result<Self, RenderError> {
        if blueprint.nodes.is_empty()
            || blueprint.nodes.len() > MAX_RENDER_NODES
            || blueprint.edges.len() > MAX_RENDER_EDGES
        {
            return Err(if blueprint.nodes.is_empty() {
                RenderError::InvalidGraph
            } else {
                RenderError::Overflow
            });
        }

        let mut node_index: HashMap<&str, usize> = HashMap::new();
        for (index, node) in blueprint.nodes.iter().enumerate() {
            if node.id.trim().is_empty() || node.label.trim().is_empty() {
                return Err(RenderError::InvalidGraph);
            }
            if node_index.insert(node.id.as_str(), index).is_some() {
                return Err(RenderError::InvalidGraph);
            }
        }
        let mut claim_index: HashMap<&str, usize> = HashMap::new();
        for (index, claim) in blueprint.claims.iter().enumerate() {
            if claim_index.insert(claim.id.as_str(), index).is_some() {
                return Err(RenderError::InvalidGraph);
            }
        }
        for edge in &blueprint.edges {
            if !node_index.contains_key(edge.from.as_str())
                || !node_index.contains_key(edge.to.as_str())
                || !claim_index.contains_key(edge.claim_id.as_str())
            {
                return Err(RenderError::InvalidGraph);
            }
        }

        let mut wrapped = Vec::with_capacity(blueprint.nodes.len());
        for node in &blueprint.nodes {
            let lines = wrap_label(&node.label)?;
            wrapped.push(lines);
        }
        let max_lines = wrapped.iter().map(Vec::len).max().unwrap_or(1);
        let max_height = (max_lines as f32 * LINE_HEIGHT + NODE_PADDING * 2.0).max(NODE_MIN_HEIGHT);
        let cell_width = (NODE_WIDTH + 76.0).max(240.0);
        let cell_height = (max_height + 72.0).max(150.0);
        let cols = ((blueprint.nodes.len() as f32).sqrt().ceil() as usize).clamp(1, 4);
        let rows = blueprint.nodes.len().div_ceil(cols);
        let width = cols as f32 * cell_width + MARGIN * 2.0;
        let height = rows as f32 * cell_height + MARGIN * 2.0;

        let mut node_statuses: Vec<Status> = vec![Status::Uncertain; blueprint.nodes.len()];
        let mut has_status: Vec<bool> = vec![false; blueprint.nodes.len()];
        for edge in &blueprint.edges {
            let status = blueprint.claims[claim_index[edge.claim_id.as_str()]].status;
            for id in [&edge.from, &edge.to] {
                let index = node_index[id.as_str()];
                if !has_status[index] {
                    node_statuses[index] = status;
                    has_status[index] = true;
                } else if status_rank(status) > status_rank(node_statuses[index]) {
                    node_statuses[index] = status;
                }
            }
        }

        let mut nodes = Vec::with_capacity(blueprint.nodes.len());
        for (index, node) in blueprint.nodes.iter().enumerate() {
            let row = index / cols;
            let col = index % cols;
            let center = (
                MARGIN + col as f32 * cell_width + cell_width / 2.0,
                MARGIN + row as f32 * cell_height + cell_height / 2.0,
            );
            let height = (wrapped[index].len() as f32 * LINE_HEIGHT + NODE_PADDING * 2.0)
                .max(NODE_MIN_HEIGHT);
            nodes.push(NodeLayout {
                id: node.id.clone(),
                label: node.label.clone(),
                status: node_statuses[index],
                lines: wrapped[index].clone(),
                center,
                width: NODE_WIDTH,
                height,
            });
        }

        let cyclic_edges = super::verification::cycle_edges(blueprint);
        let mut directed_counts: HashMap<(&str, &str), usize> = HashMap::new();
        let mut edges = Vec::with_capacity(blueprint.edges.len());
        for (index, edge) in blueprint.edges.iter().enumerate() {
            let from = node_index[edge.from.as_str()];
            let to = node_index[edge.to.as_str()];
            let status = blueprint.claims[claim_index[edge.claim_id.as_str()]].status;
            let key = (edge.from.as_str(), edge.to.as_str());
            let parallel = *directed_counts.get(&key).unwrap_or(&0);
            *directed_counts.entry(key).or_insert(0) += 1;
            let from_node = &nodes[from];
            let to_node = &nodes[to];
            let (start, control, end, label_at, self_loop, loop_offset) = if from == to {
                let half_w = from_node.width / 2.0;
                let half_h = from_node.height / 2.0;
                let loop_size = 24.0 + parallel as f32 * 18.0;
                let start = (
                    from_node.center.0 + half_w - 14.0,
                    from_node.center.1 - half_h,
                );
                let end = (
                    from_node.center.0 - half_w + 14.0,
                    from_node.center.1 - half_h,
                );
                let label_at = (
                    from_node.center.0,
                    from_node.center.1 - half_h - loop_size - 10.0,
                );
                (start, start, end, label_at, true, loop_size)
            } else {
                let dx = to_node.center.0 - from_node.center.0;
                let dy = to_node.center.1 - from_node.center.1;
                let distance = (dx * dx + dy * dy).sqrt().max(1.0);
                let normal = (-dy / distance, dx / distance);
                let offset = 18.0 + parallel as f32 * 14.0;
                let from_scale =
                    rect_exit_scale(from_node.width / 2.0, from_node.height / 2.0, dx, dy);
                let to_scale = rect_exit_scale(to_node.width / 2.0, to_node.height / 2.0, dx, dy);
                let start = (
                    from_node.center.0 + dx * from_scale,
                    from_node.center.1 + dy * from_scale,
                );
                let end = (
                    to_node.center.0 - dx * to_scale,
                    to_node.center.1 - dy * to_scale,
                );
                let mid = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
                let control = (mid.0 + normal.0 * offset, mid.1 + normal.1 * offset);
                let label_at = (
                    (start.0 + 2.0 * control.0 + end.0) / 4.0,
                    (start.1 + 2.0 * control.1 + end.1) / 4.0,
                );
                (start, control, end, label_at, false, 0.0)
            };
            edges.push(EdgeLayout {
                from,
                to,
                label: edge.label.clone(),
                claim_id: edge.claim_id.clone(),
                status,
                cyclic: cyclic_edges.contains(&index),
                parallel,
                start,
                control,
                end,
                label_at,
                self_loop,
                loop_offset,
            });
        }

        Ok(Self {
            width,
            height,
            nodes,
            edges,
        })
    }

    fn render_svg(&self, blueprint: &Blueprint) -> String {
        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {:.2} {:.2}\" width=\"{:.2}\" height=\"{:.2}\" role=\"img\" aria-label=\"{}\">",
            self.width,
            self.height,
            self.width,
            self.height,
            escape(&blueprint.title)
        ));
        svg.push_str("<defs><marker id=\"arrow\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0 L8,4 L0,8 Z\" fill=\"#2b2a26\"/></marker></defs>");
        for node in &self.nodes {
            let x = node.center.0 - node.width / 2.0;
            let y = node.center.1 - node.height / 2.0;
            let dash = uncertainty_dash(node.status);
            svg.push_str(&format!(
                "<g data-kind=\"node\" data-node-id=\"{}\" data-label=\"{}\" data-status=\"{}\">",
                escape(&node.id),
                escape(&node.label),
                status_name(node.status)
            ));
            svg.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"#fbf8f1\" stroke=\"#2b2a26\" stroke-width=\"1.5\"{}/>",
                x,
                y,
                node.width,
                node.height,
                dash
            ));
            let first_y = node.center.1 - ((node.lines.len() as f32 - 1.0) * LINE_HEIGHT) / 2.0
                + FONT_PX as f32 / 3.0;
            svg.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"#222222\">",
                node.center.0, first_y, FONT_PX
            ));
            for (line_index, line) in node.lines.iter().enumerate() {
                let dy = if line_index == 0 { 0.0 } else { LINE_HEIGHT };
                svg.push_str(&format!(
                    "<tspan x=\"{:.2}\" dy=\"{:.2}\">{}</tspan>",
                    node.center.0,
                    dy,
                    escape(line)
                ));
            }
            svg.push_str("</text></g>");
        }
        for edge in &self.edges {
            let from = &self.nodes[edge.from];
            let to = &self.nodes[edge.to];
            let dash = uncertainty_dash(edge.status);
            svg.push_str(&format!(
                "<g data-kind=\"edge\" data-edge-from=\"{}\" data-edge-to=\"{}\" data-edge-label=\"{}\" data-claim-id=\"{}\" data-status=\"{}\" data-cycle=\"{}\" data-parallel-index=\"{}\">",
                escape(&from.id),
                escape(&to.id),
                escape(&edge.label),
                escape(&edge.claim_id),
                status_name(edge.status),
                edge.cyclic,
                edge.parallel
            ));
            if edge.self_loop {
                let loop_offset = edge.loop_offset;
                let c1 = (edge.start.0 + loop_offset, edge.start.1 - loop_offset);
                let c2 = (edge.end.0 - loop_offset, edge.end.1 - loop_offset - 8.0);
                svg.push_str(&format!(
                    "<path d=\"M{:.2},{:.2} C{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"#2b2a26\" stroke-width=\"1.5\"{} marker-end=\"url(#arrow)\"/>",
                    edge.start.0,
                    edge.start.1,
                    c1.0,
                    c1.1,
                    c2.0,
                    c2.1,
                    edge.end.0,
                    edge.end.1,
                    dash
                ));
            } else {
                svg.push_str(&format!(
                    "<path d=\"M{:.2},{:.2} Q{:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"#2b2a26\" stroke-width=\"1.5\"{} marker-end=\"url(#arrow)\"/>",
                    edge.start.0,
                    edge.start.1,
                    edge.control.0,
                    edge.control.1,
                    edge.end.0,
                    edge.end.1,
                    dash
                ));
            }
            svg.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"sans-serif\" font-size=\"11\" fill=\"#444444\">{}</text>",
                edge.label_at.0,
                edge.label_at.1,
                escape(&edge.label)
            ));
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
        svg
    }

    fn legibility(&self) -> LegibilityReport {
        let node_rects: Vec<Rect> = self
            .nodes
            .iter()
            .map(|node| Rect {
                x: node.center.0 - node.width / 2.0,
                y: node.center.1 - node.height / 2.0,
                width: node.width,
                height: node.height,
            })
            .collect();
        let label_rects: Vec<Rect> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let width = node
                    .lines
                    .iter()
                    .map(|line| line.chars().count() as f32 * 6.5)
                    .fold(0.0, f32::max);
                let height = node.lines.len() as f32 * LINE_HEIGHT;
                Rect {
                    x: node.center.0 - width / 2.0,
                    y: node.center.1 - height / 2.0,
                    width: width.max(1.0),
                    height: height.max(1.0),
                }
                .clamped_inside(&node_rects[index])
            })
            .collect();
        let edge_label_rects: Vec<Rect> = self
            .edges
            .iter()
            .map(|edge| {
                let width = edge.label.chars().count() as f32 * 6.0;
                Rect {
                    x: edge.label_at.0 - width / 2.0,
                    y: edge.label_at.1 - LINE_HEIGHT / 2.0,
                    width: width.max(1.0),
                    height: LINE_HEIGHT,
                }
            })
            .collect();
        legibility::assess(&Scene {
            node_rects,
            label_rects,
            edge_label_rects,
            viewport: (self.width, self.height),
            min_font_px: FONT_PX.min(11),
        })
    }
}

fn rect_exit_scale(half_w: f32, half_h: f32, dx: f32, dy: f32) -> f32 {
    let horizontal = if dx.abs() > f32::EPSILON {
        half_w / dx.abs()
    } else {
        f32::INFINITY
    };
    let vertical = if dy.abs() > f32::EPSILON {
        half_h / dy.abs()
    } else {
        f32::INFINITY
    };
    horizontal.min(vertical).min(1.0)
}

fn wrap_label(label: &str) -> Result<Vec<String>, RenderError> {
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(RenderError::Overflow);
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in label.split_whitespace() {
        let mut chunks: Vec<String> = Vec::new();
        let mut chunk = String::new();
        for character in word.chars() {
            if chunk.chars().count() == WRAP_CHARS {
                chunks.push(std::mem::take(&mut chunk));
            }
            chunk.push(character);
        }
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        for chunk in chunks {
            let candidate_len = if current.is_empty() {
                chunk.chars().count()
            } else {
                current.chars().count() + 1 + chunk.chars().count()
            };
            if candidate_len > WRAP_CHARS && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&chunk);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        return Err(RenderError::InvalidGraph);
    }
    if lines.len() > MAX_WRAP_LINES {
        return Err(RenderError::Overflow);
    }
    Ok(lines)
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub(crate) fn status_name(status: Status) -> &'static str {
    match status {
        Status::Demonstrated => "demonstrated",
        Status::Asserted => "asserted",
        Status::Inference => "inference",
        Status::Interpretation => "interpretation",
        Status::Hypothesis => "hypothesis",
        Status::Uncertain => "uncertain",
    }
}

fn status_rank(status: Status) -> u8 {
    match status {
        Status::Demonstrated => 0,
        Status::Asserted => 1,
        Status::Inference => 2,
        Status::Interpretation => 3,
        Status::Hypothesis => 4,
        Status::Uncertain => 5,
    }
}

fn uncertainty_dash(status: Status) -> &'static str {
    match status {
        Status::Demonstrated => "",
        Status::Asserted => "",
        Status::Inference => " stroke-dasharray=\"6 3\"",
        Status::Interpretation => " stroke-dasharray=\"2 4\"",
        Status::Hypothesis => " stroke-dasharray=\"8 4 2 4\"",
        Status::Uncertain => " stroke-dasharray=\"2 5\"",
    }
}
