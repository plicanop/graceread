//! Trusted deterministic SVG rendering from blueprint primitives.
//!
//! Only a small allowlist of inline SVG primitives (`svg`, `g`, `rect`, `path`,
//! `circle`, `text`, `tspan`, `defs`, `marker`) is emitted. All labels and
//! attributes are escaped, external resources are excluded, and cycles,
//! directions, labels and epistemic uncertainty are preserved explicitly.
//! Accuracy and legibility are reported separately through
//! [`Renderer::render_checked`].
//!
//! The renderer has two explicit output modes:
//!
//! - [`RenderMode::Stage`] (the stored edition SVG) includes edge labels and
//!   fine annotations, tagged with `gr-stage-only` / `gr-edge-label` so a
//!   plate container can hide them with CSS.
//! - [`RenderMode::Plate`] (`Renderer::render_plate_svg`) suppresses
//!   micro-edge-labels and fine annotations for Desk and Library plates while
//!   preserving the architectural topology artwork.
//!
//! Plate containers should apply [`PLATE_HIDE_CSS`] to stage SVG markup when
//! it is embedded directly in a plate context.

pub mod accuracy;
pub mod legibility;

#[cfg(test)]
mod tests;

use super::{Blueprint, RenderError, Status, TopologyRenderer};
use accuracy::{AccuracyReport, check_accuracy};
use legibility::{LegibilityReport, Rect, Scene};
use std::collections::{HashMap, VecDeque};

pub const MAX_RENDER_NODES: usize = 64;
pub const MAX_RENDER_EDGES: usize = 256;
pub const MAX_LABEL_CHARS: usize = 160;
pub const MAX_WRAP_LINES: usize = 8;

/// CSS rule for plate containers that embed the stage SVG directly. The
/// topology module cannot add a `<style>` element because the reader's static
/// SVG validator rejects style elements; the container owns this rule.
pub const PLATE_HIDE_CSS: &str =
    ".gr-plate .gr-stage-only, .gr-plate .gr-edge-label { display: none; }";

const INK_PRIMARY: &str = "var(--ink-primary, #161513)";
const INK_MUTED: &str = "var(--ink-muted, #57534C)";
const PAPER_SHEET: &str = "var(--paper-sheet, #FAF8F3)";
const PAPER_RECESS: &str = "var(--paper-recess, #ECE7DC)";
const RULE_HAIRLINE: &str = "var(--rule-hairline, #D5CFC2)";
const INK_ACCENT: &str = "var(--ink-accent, #B83B24)";

const SANS: &str = "Futura, Avenir Next, Inter, sans-serif";
const MONO: &str = "Adwaita Mono, Noto Sans Mono, ui-monospace, monospace";

const NODE_FONT_PX: f32 = 14.0;
const EDGE_FONT_PX: f32 = 12.0;
const GLYPH_GAP: f32 = 6.0;
const SMALL_FONT_PX: f32 = 10.0;
const LINE_HEIGHT: f32 = 20.0;
const EDGE_LABEL_HEIGHT: f32 = 20.0;
const TAG_ROW: f32 = 20.0;
const MIN_NODE_WIDTH: f32 = 116.0;
const MIN_NODE_HEIGHT: f32 = 68.0;
const NODE_H_PADDING: f32 = 44.0;
const WRAP_MAX_WIDTH: f32 = 168.0;
const SIBLING_GAP: f32 = 44.0;
const MIN_RANK_GUTTER: f32 = 96.0;
const MARGIN: f32 = 28.0;

#[derive(Clone, Debug, PartialEq)]
pub struct RenderedTopology {
    pub svg: String,
    pub accuracy: AccuracyReport,
    pub legibility: LegibilityReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    Stage,
    Plate,
}

impl RenderMode {
    fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Plate => "plate",
        }
    }

    fn is_plate(self) -> bool {
        matches!(self, Self::Plate)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Renderer;

impl Renderer {
    pub fn render_checked(&self, blueprint: &Blueprint) -> Result<RenderedTopology, RenderError> {
        let layout = Layout::build(blueprint)?;
        let svg = layout.render_svg(blueprint, RenderMode::Stage);
        let accuracy = check_accuracy(blueprint, &svg);
        let legibility = layout.legibility(RenderMode::Stage);
        Ok(RenderedTopology {
            svg,
            accuracy,
            legibility,
        })
    }

    /// Render the plate variant: no edge labels or fine index annotations,
    /// only the architectural nodes, ports, conduits and status glyphs.
    pub fn render_plate_svg(&self, blueprint: &Blueprint) -> Result<String, RenderError> {
        let layout = Layout::build(blueprint)?;
        Ok(layout.render_svg(blueprint, RenderMode::Plate))
    }
}

impl TopologyRenderer for Renderer {
    fn render(&self, blueprint: &Blueprint) -> Result<String, RenderError> {
        self.render_checked(blueprint).map(|rendered| rendered.svg)
    }
}

/// Convenience wrapper for the plate render mode.
pub fn render_plate_svg(blueprint: &Blueprint) -> Result<String, RenderError> {
    Renderer.render_plate_svg(blueprint)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeRole {
    Primary,
    Secondary,
}

impl NodeRole {
    fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }

    fn is_primary(self) -> bool {
        matches!(self, Self::Primary)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteKind {
    Forward,
    LongArc,
    BackArc,
    SelfLoop,
}

struct Port {
    x: f32,
    y: f32,
    role: &'static str,
    edge_index: usize,
}

struct NodeLayout {
    id: String,
    label: String,
    status: Status,
    role: NodeRole,
    lines: Vec<String>,
    center: (f32, f32),
    width: f32,
    height: f32,
    index_tag: String,
    ports: Vec<Port>,
}

impl NodeLayout {
    fn left(&self) -> f32 {
        self.center.0 - self.width / 2.0
    }

    fn right(&self) -> f32 {
        self.center.0 + self.width / 2.0
    }

    fn top(&self) -> f32 {
        self.center.1 - self.height / 2.0
    }

    fn rect(&self) -> Rect {
        Rect {
            x: self.left(),
            y: self.top(),
            width: self.width,
            height: self.height,
        }
    }

    fn label_rect(&self) -> Rect {
        let lines_height = self.lines.len() as f32 * LINE_HEIGHT;
        let content_top = self.top() + TAG_ROW;
        let content_height = self.height - TAG_ROW;
        let block_y = content_top + (content_height - lines_height) / 2.0;
        let width = self
            .lines
            .iter()
            .map(|line| text_width(line, NODE_FONT_PX))
            .fold(0.0, f32::max)
            .max(1.0);
        Rect {
            x: self.center.0 - width / 2.0,
            y: block_y,
            width,
            height: lines_height,
        }
    }

    fn annotation_rects(&self) -> Vec<Rect> {
        let tag_width = text_width(&self.index_tag, SMALL_FONT_PX).max(1.0);
        let glyph = epistemic_style(self.status).glyph;
        let glyph_width = text_width(glyph, EDGE_FONT_PX).max(1.0);
        vec![
            Rect {
                x: self.left() + 10.0,
                y: self.top() + 2.0,
                width: tag_width,
                height: 14.0,
            },
            Rect {
                x: self.right() - 10.0 - glyph_width,
                y: self.top() + 2.0,
                width: glyph_width,
                height: 14.0,
            },
        ]
    }
}

struct EdgeLayout {
    from: usize,
    to: usize,
    label: String,
    claim_id: String,
    status: Status,
    cyclic: bool,
    parallel: usize,
    route: RouteKind,
    start: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    end: (f32, f32),
    label_at: (f32, f32),
    label_width: f32,
    label_text_width: f32,
    label_glyph_width: f32,
}

struct Layout {
    width: f32,
    height: f32,
    nodes: Vec<NodeLayout>,
    edges: Vec<EdgeLayout>,
    rank_gutter: f32,
    has_multiple_layers: bool,
    has_siblings: bool,
}

struct EdgePlan {
    from: usize,
    to: usize,
    label: String,
    claim_id: String,
    status: Status,
    cyclic: bool,
    parallel: usize,
    route: RouteKind,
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
            let lines = wrap_label(&node.label)?;
            let max_line_width = lines
                .iter()
                .map(|line| text_width(line, NODE_FONT_PX))
                .fold(0.0, f32::max);
            let width = (max_line_width + NODE_H_PADDING).max(MIN_NODE_WIDTH);
            let height = (TAG_ROW + lines.len() as f32 * LINE_HEIGHT + 12.0).max(MIN_NODE_HEIGHT);
            let role = if blueprint
                .edges
                .iter()
                .any(|edge| edge.from == node.id && edge.to != node.id)
            {
                NodeRole::Primary
            } else {
                NodeRole::Secondary
            };
            nodes.push(NodeLayout {
                id: node.id.clone(),
                label: node.label.clone(),
                status: node_statuses[index],
                role,
                lines,
                center: (0.0, 0.0),
                width,
                height,
                index_tag: format!("{:02}", index + 1),
                ports: Vec::new(),
            });
        }

        let mut directed_counts: HashMap<(&str, &str), usize> = HashMap::new();
        let cyclic_edges = super::verification::cycle_edges(blueprint);
        let mut plans = Vec::with_capacity(blueprint.edges.len());
        let mut endpoints = Vec::with_capacity(blueprint.edges.len());
        for (index, edge) in blueprint.edges.iter().enumerate() {
            let from = node_index[edge.from.as_str()];
            let to = node_index[edge.to.as_str()];
            let status = blueprint.claims[claim_index[edge.claim_id.as_str()]].status;
            let key = (edge.from.as_str(), edge.to.as_str());
            let parallel = *directed_counts.get(&key).unwrap_or(&0);
            *directed_counts.entry(key).or_insert(0) += 1;
            plans.push(EdgePlan {
                from,
                to,
                label: edge.label.clone(),
                claim_id: edge.claim_id.clone(),
                status,
                cyclic: cyclic_edges.contains(&index),
                parallel,
                route: RouteKind::Forward,
            });
            endpoints.push((from, to));
        }

        let layout_back = find_back_edges(nodes.len(), &endpoints);
        let layers_of = assign_layers(nodes.len(), &endpoints, &layout_back);
        let max_layer = layers_of.iter().copied().max().unwrap_or(0);
        let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
        for (index, layer) in layers_of.iter().enumerate() {
            layers[*layer].push(index);
        }
        order_layers(&mut layers, &endpoints, &layout_back);
        let has_multiple_layers = layers.iter().filter(|layer| !layer.is_empty()).count() > 1;
        let has_siblings = layers.iter().any(|layer| layer.len() > 1);

        let max_edge_label_width = plans
            .iter()
            .map(|plan| edge_label_box_width(&plan.label, plan.status))
            .fold(0.0, f32::max);
        let rank_gutter = (max_edge_label_width.min(180.0) + 32.0).max(MIN_RANK_GUTTER);

        let layer_widths: Vec<f32> = layers
            .iter()
            .map(|layer| {
                layer
                    .iter()
                    .map(|&index| nodes[index].width)
                    .fold(0.0, f32::max)
            })
            .collect();
        let layer_heights: Vec<f32> = layers
            .iter()
            .map(|layer| {
                let sum: f32 = layer.iter().map(|&index| nodes[index].height).sum();
                sum + SIBLING_GAP * layer.len().saturating_sub(1) as f32
            })
            .collect();
        let content_height = layer_heights.iter().copied().fold(0.0, f32::max);
        let mut cursor_x = 40.0;
        for (layer_index, layer) in layers.iter().enumerate() {
            let width = layer_widths[layer_index];
            let height = layer_heights[layer_index];
            let mut cursor_y = 100.0 + (content_height - height) / 2.0;
            for &node_index in layer {
                let node_height = nodes[node_index].height;
                nodes[node_index].center = (cursor_x + width / 2.0, cursor_y + node_height / 2.0);
                cursor_y += node_height + SIBLING_GAP;
            }
            cursor_x += width + rank_gutter;
        }

        for (index, plan) in plans.iter_mut().enumerate() {
            let (from, to) = endpoints[index];
            plan.route = if from == to {
                RouteKind::SelfLoop
            } else if layout_back[index] {
                RouteKind::BackArc
            } else if layers_of[to] > layers_of[from] + 1 {
                RouteKind::LongArc
            } else {
                RouteKind::Forward
            };
        }

        let node_rects: Vec<Rect> = nodes.iter().map(NodeLayout::rect).collect();
        let min_node_top = nodes
            .iter()
            .map(|node| node.top())
            .fold(f32::INFINITY, f32::min);

        let mut out_groups: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut in_groups: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut top_start_groups: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        let mut top_end_groups: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
        for (index, plan) in plans.iter().enumerate() {
            match plan.route {
                RouteKind::Forward | RouteKind::LongArc => {
                    out_groups[plan.from].push(index);
                    in_groups[plan.to].push(index);
                }
                RouteKind::BackArc => {
                    top_start_groups[plan.from].push(index);
                    top_end_groups[plan.to].push(index);
                }
                RouteKind::SelfLoop => {}
            }
        }
        for group in &mut out_groups {
            group.sort_by(|&a, &b| {
                let ay = nodes[plans[a].to].center.1;
                let by = nodes[plans[b].to].center.1;
                ay.total_cmp(&by).then(a.cmp(&b))
            });
        }
        for group in &mut in_groups {
            group.sort_by(|&a, &b| {
                let ay = nodes[plans[a].from].center.1;
                let by = nodes[plans[b].from].center.1;
                ay.total_cmp(&by).then(a.cmp(&b))
            });
        }
        for group in &mut top_start_groups {
            group.sort_by(|&a, &b| {
                let ax = nodes[plans[a].to].center.0;
                let bx = nodes[plans[b].to].center.0;
                ax.total_cmp(&bx).then(a.cmp(&b))
            });
        }
        for group in &mut top_end_groups {
            group.sort_by(|&a, &b| {
                let ax = nodes[plans[a].from].center.0;
                let bx = nodes[plans[b].from].center.0;
                ax.total_cmp(&bx).then(a.cmp(&b))
            });
        }

        let mut out_offsets = vec![0.0; plans.len()];
        let mut in_offsets = vec![0.0; plans.len()];
        let mut top_start_offsets = vec![0.0; plans.len()];
        let mut top_end_offsets = vec![0.0; plans.len()];
        assign_port_offsets(&out_groups, &nodes, true, &mut out_offsets);
        assign_port_offsets(&in_groups, &nodes, true, &mut in_offsets);
        assign_port_offsets(&top_start_groups, &nodes, false, &mut top_start_offsets);
        assign_port_offsets(&top_end_groups, &nodes, false, &mut top_end_offsets);

        let mut ports: Vec<Vec<Port>> = (0..nodes.len()).map(|_| Vec::new()).collect();
        let mut placed_labels: Vec<Rect> = Vec::with_capacity(plans.len());
        let mut self_loop_counts = vec![0usize; nodes.len()];
        let mut arc_rank = 0usize;
        let mut edges = Vec::with_capacity(plans.len());

        for (index, plan) in plans.iter().enumerate() {
            let from_node = &nodes[plan.from];
            let to_node = &nodes[plan.to];
            let (start, c1, c2, end, ideal_anchor) = match plan.route {
                RouteKind::SelfLoop => {
                    let rank = self_loop_counts[plan.from];
                    self_loop_counts[plan.from] += 1;
                    let top = from_node.top();
                    let arc_y = top - 26.0 - rank as f32 * 18.0;
                    let start = (from_node.center.0 + 12.0, top);
                    let end = (from_node.center.0 - 12.0, top);
                    let c1 = (from_node.center.0 + 26.0, arc_y);
                    let c2 = (from_node.center.0 - 26.0, arc_y);
                    let mid = cubic_point(start, c1, c2, end, 0.5);
                    (start, c1, c2, end, (mid.0, mid.1 - 14.0))
                }
                RouteKind::BackArc => {
                    let arc_y = min_node_top - 34.0 - arc_rank as f32 * 24.0;
                    arc_rank += 1;
                    let start = (
                        from_node.center.0 + top_start_offsets[index],
                        from_node.top(),
                    );
                    let end = (to_node.center.0 + top_end_offsets[index], to_node.top());
                    let c1 = (start.0, arc_y);
                    let c2 = (end.0, arc_y);
                    let mid = cubic_point(start, c1, c2, end, 0.5);
                    (start, c1, c2, end, (mid.0, mid.1 - 14.0))
                }
                RouteKind::LongArc => {
                    let arc_y = min_node_top - 34.0 - arc_rank as f32 * 24.0;
                    arc_rank += 1;
                    let start = (from_node.right(), from_node.center.1 + out_offsets[index]);
                    let end = (to_node.left(), to_node.center.1 + in_offsets[index]);
                    let c1 = (start.0 + 36.0, arc_y);
                    let c2 = (end.0 - 36.0, arc_y);
                    let mid = cubic_point(start, c1, c2, end, 0.5);
                    (start, c1, c2, end, (mid.0, mid.1 - 14.0))
                }
                RouteKind::Forward => {
                    let start = (from_node.right(), from_node.center.1 + out_offsets[index]);
                    let end = (to_node.left(), to_node.center.1 + in_offsets[index]);
                    let bend = (end.0 - start.0) * 0.45;
                    let c1 = (start.0 + bend, start.1);
                    let c2 = (end.0 - bend, end.1);
                    let mid = cubic_point(start, c1, c2, end, 0.5);
                    let tangent = normalized(cubic_tangent(start, c1, c2, end, 0.5));
                    let mut normal = (tangent.1, -tangent.0);
                    if normal.1 > 0.0 {
                        normal = (-normal.0, -normal.1);
                    }
                    let ideal = (mid.0 + normal.0 * 18.0, mid.1 + normal.1 * 18.0);
                    (start, c1, c2, end, ideal)
                }
            };

            let tangent = normalized(cubic_tangent(start, c1, c2, end, 0.5));
            let mut normal = (tangent.1, -tangent.0);
            if normal.1 > 0.0 {
                normal = (-normal.0, -normal.1);
            }
            let glyph = epistemic_style(plan.status).glyph;
            let glyph_width = text_width(glyph, EDGE_FONT_PX);
            let text_width_value = text_width(&plan.label, EDGE_FONT_PX);
            let box_width = text_width_value + glyph_width + 8.0 + GLYPH_GAP;
            let label_at = place_edge_label(
                ideal_anchor,
                (box_width, EDGE_LABEL_HEIGHT),
                normal,
                tangent,
                &node_rects,
                &placed_labels,
            );
            placed_labels.push(Rect {
                x: label_at.0 - box_width / 2.0,
                y: label_at.1 - EDGE_LABEL_HEIGHT / 2.0,
                width: box_width,
                height: EDGE_LABEL_HEIGHT,
            });

            ports[plan.from].push(Port {
                x: start.0,
                y: start.1,
                role: "out",
                edge_index: index,
            });
            ports[plan.to].push(Port {
                x: end.0,
                y: end.1,
                role: "in",
                edge_index: index,
            });

            edges.push(EdgeLayout {
                from: plan.from,
                to: plan.to,
                label: plan.label.clone(),
                claim_id: plan.claim_id.clone(),
                status: plan.status,
                cyclic: plan.cyclic,
                parallel: plan.parallel,
                route: plan.route,
                start,
                c1,
                c2,
                end,
                label_at,
                label_width: box_width,
                label_text_width: text_width_value,
                label_glyph_width: glyph_width,
            });
        }

        for (node, node_ports) in nodes.iter_mut().zip(ports) {
            node.ports = node_ports;
        }

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut include = |x: f32, y: f32| {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        };
        for node in &nodes {
            include(node.left() - 3.0, node.top() - 3.0);
            include(node.right() + 3.0, node.top() - 3.0);
            include(node.left() - 3.0, node.center.1);
            include(node.right() + 3.0, node.center.1);
            include(node.left() - 3.0, node.center.1 + node.height / 2.0 + 3.0);
            include(node.right() + 3.0, node.center.1 + node.height / 2.0 + 3.0);
        }
        for edge in &edges {
            for (x, y) in [edge.start, edge.c1, edge.c2, edge.end] {
                include(x, y);
            }
            include(
                edge.label_at.0 - edge.label_width / 2.0,
                edge.label_at.1 - EDGE_LABEL_HEIGHT / 2.0,
            );
            include(
                edge.label_at.0 + edge.label_width / 2.0,
                edge.label_at.1 + EDGE_LABEL_HEIGHT / 2.0,
            );
        }
        let dx = MARGIN - min_x;
        let dy = MARGIN - min_y;
        let width = (max_x - min_x) + MARGIN * 2.0;
        let height = (max_y - min_y) + MARGIN * 2.0;

        let mut layout = Self {
            width,
            height,
            nodes,
            edges,
            rank_gutter,
            has_multiple_layers,
            has_siblings,
        };
        layout.translate(dx, dy);
        Ok(layout)
    }

    fn translate(&mut self, dx: f32, dy: f32) {
        for node in &mut self.nodes {
            node.center.0 += dx;
            node.center.1 += dy;
            for port in &mut node.ports {
                port.x += dx;
                port.y += dy;
            }
        }
        for edge in &mut self.edges {
            for point in [
                &mut edge.start,
                &mut edge.c1,
                &mut edge.c2,
                &mut edge.end,
                &mut edge.label_at,
            ] {
                point.0 += dx;
                point.1 += dy;
            }
        }
    }

    fn render_svg(&self, blueprint: &Blueprint, mode: RenderMode) -> String {
        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {:.2} {:.2}\" preserveAspectRatio=\"xMidYMid meet\" role=\"img\" aria-label=\"{}\" class=\"gr-topology gr-mode-{}\" data-render-mode=\"{}\">",
            self.width,
            self.height,
            escape(&blueprint.title),
            mode.name(),
            mode.name()
        ));
        svg.push_str(&format!(
            "<defs><marker id=\"arrow\" viewBox=\"0 0 8 8\" refX=\"7.5\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" markerUnits=\"strokeWidth\" orient=\"auto\"><path d=\"M0,0 L8,4 L0,8 L2.2,4 Z\" fill=\"{INK_PRIMARY}\"/></marker></defs>"
        ));
        for node in &self.nodes {
            let role = node.role.name();
            let status = status_name(node.status);
            let style = epistemic_style(node.status);
            let (fill, stroke) = match node.role {
                NodeRole::Primary => (PAPER_SHEET, INK_PRIMARY),
                NodeRole::Secondary => (PAPER_RECESS, RULE_HAIRLINE),
            };
            svg.push_str(&format!(
                "<g class=\"gr-node gr-node-{role} {}\" data-kind=\"node\" data-node-id=\"{}\" data-label=\"{}\" data-status=\"{}\" data-role=\"{role}\">",
                style.class,
                escape(&node.id),
                escape(&node.label),
                status
            ));
            svg.push_str(&format!(
                "<rect class=\"gr-node-box\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1\"/>",
                node.left(),
                node.top(),
                node.width,
                node.height
            ));
            if node.role.is_primary() {
                svg.push_str(&format!(
                    "<rect class=\"gr-node-accent\" x=\"{:.2}\" y=\"{:.2}\" width=\"2\" height=\"{:.2}\" fill=\"{INK_ACCENT}\"/>",
                    node.left(),
                    node.top(),
                    node.height
                ));
            }
            let label_rect = node.label_rect();
            let first_y = label_rect.y + LINE_HEIGHT / 2.0 + NODE_FONT_PX * 0.35;
            svg.push_str(&format!(
                "<text class=\"gr-node-label\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{SANS}\" font-size=\"{NODE_FONT_PX}\" fill=\"{INK_PRIMARY}\">",
                node.center.0, first_y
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
            svg.push_str("</text>");
            if !mode.is_plate() {
                svg.push_str(&format!(
                    "<text class=\"gr-node-index gr-annotation gr-stage-only\" x=\"{:.2}\" y=\"{:.2}\" font-family=\"{MONO}\" font-size=\"{SMALL_FONT_PX}\" fill=\"{INK_MUTED}\">{}</text>",
                    node.left() + 10.0,
                    node.top() + 12.0,
                    escape(&node.index_tag)
                ));
            }
            svg.push_str(&format!(
                "<text class=\"gr-node-glyph gr-epistemic-glyph\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"{SANS}\" font-size=\"{EDGE_FONT_PX}\" fill=\"{}\">{}</text>",
                node.right() - 10.0,
                node.top() + 12.0,
                style.color,
                style.glyph
            ));
            for port in &node.ports {
                svg.push_str(&format!(
                    "<circle class=\"gr-port\" data-node-id=\"{}\" data-port-role=\"{}\" data-port-edge-index=\"{}\" cx=\"{:.2}\" cy=\"{:.2}\" r=\"2.5\" fill=\"{PAPER_SHEET}\" stroke=\"{INK_PRIMARY}\" stroke-width=\"1\"/>",
                    escape(&node.id),
                    port.role,
                    port.edge_index,
                    port.x,
                    port.y
                ));
            }
            svg.push_str("</g>");
        }
        for (index, edge) in self.edges.iter().enumerate() {
            let from = &self.nodes[edge.from];
            let to = &self.nodes[edge.to];
            let style = epistemic_style(edge.status);
            let status = status_name(edge.status);
            svg.push_str(&format!(
                "<g class=\"gr-edge {} gr-edge-{}\" data-kind=\"edge\" data-edge-index=\"{index}\" data-edge-from=\"{}\" data-edge-to=\"{}\" data-edge-label=\"{}\" data-claim-id=\"{}\" data-status=\"{status}\" data-cycle=\"{}\" data-parallel-index=\"{}\" data-edge-back=\"{}\">",
                style.class,
                match edge.route {
                    RouteKind::Forward => "forward",
                    RouteKind::LongArc => "long",
                    RouteKind::BackArc => "back",
                    RouteKind::SelfLoop => "loop",
                },
                escape(&from.id),
                escape(&to.id),
                escape(&edge.label),
                escape(&edge.claim_id),
                edge.cyclic,
                edge.parallel,
                matches!(edge.route, RouteKind::BackArc | RouteKind::SelfLoop | RouteKind::LongArc)
            ));
            svg.push_str(&format!(
                "<path class=\"gr-edge-path {}\" d=\"M{:.2},{:.2} C{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"{} marker-end=\"url(#arrow)\"/>",
                style.class,
                edge.start.0,
                edge.start.1,
                edge.c1.0,
                edge.c1.1,
                edge.c2.0,
                edge.c2.1,
                edge.end.0,
                edge.end.1,
                style.stroke,
                style.width,
                style.dash
            ));
            if !mode.is_plate() {
                let left = edge.label_at.0 - edge.label_width / 2.0;
                let top = edge.label_at.1 - EDGE_LABEL_HEIGHT / 2.0;
                svg.push_str(&format!(
                    "<rect class=\"gr-edge-label-bg gr-stage-only\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{PAPER_SHEET}\"/>",
                    left, top, edge.label_width, EDGE_LABEL_HEIGHT
                ));
                let text_center_x =
                    left + 4.0 + edge.label_glyph_width + GLYPH_GAP + edge.label_text_width / 2.0;
                svg.push_str(&format!(
                    "<text class=\"gr-edge-label gr-stage-only\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-family=\"{SANS}\" font-size=\"{EDGE_FONT_PX}\" fill=\"{INK_PRIMARY}\">{}</text>",
                    text_center_x,
                    edge.label_at.1,
                    escape(&edge.label)
                ));
                svg.push_str(&format!(
                    "<text class=\"gr-edge-glyph gr-epistemic-glyph gr-stage-only\" x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" dominant-baseline=\"middle\" font-family=\"{SANS}\" font-size=\"{EDGE_FONT_PX}\" fill=\"{}\">{}</text>",
                    left + 4.0,
                    edge.label_at.1,
                    style.color,
                    style.glyph
                ));
            }
            svg.push_str("</g>");
        }
        svg.push_str("</svg>");
        svg
    }

    fn legibility(&self, mode: RenderMode) -> LegibilityReport {
        let node_rects: Vec<Rect> = self.nodes.iter().map(NodeLayout::rect).collect();
        let label_rects: Vec<Rect> = self.nodes.iter().map(NodeLayout::label_rect).collect();
        let edge_label_rects: Vec<Rect> = if mode.is_plate() {
            Vec::new()
        } else {
            self.edges
                .iter()
                .map(|edge| Rect {
                    x: edge.label_at.0 - edge.label_width / 2.0,
                    y: edge.label_at.1 - EDGE_LABEL_HEIGHT / 2.0,
                    width: edge.label_width,
                    height: EDGE_LABEL_HEIGHT,
                })
                .collect()
        };
        let annotation_rects: Vec<Rect> = self
            .nodes
            .iter()
            .flat_map(|node| {
                let mut rects = node.annotation_rects();
                if mode.is_plate() {
                    rects.remove(0);
                }
                rects
            })
            .collect();
        legibility::assess(&Scene {
            node_rects,
            label_rects,
            edge_label_rects,
            annotation_rects,
            viewport: (self.width, self.height),
            min_font_px: if mode.is_plate() {
                EDGE_FONT_PX as u32
            } else {
                SMALL_FONT_PX as u32
            },
            min_rank_gutter: if self.has_multiple_layers {
                self.rank_gutter
            } else {
                999.0
            },
            min_sibling_gap: if self.has_siblings {
                SIBLING_GAP
            } else {
                999.0
            },
        })
    }
}

fn assign_port_offsets(
    groups: &[Vec<usize>],
    nodes: &[NodeLayout],
    vertical: bool,
    offsets: &mut [f32],
) {
    for (node_index, group) in groups.iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        if group.len() == 1 {
            offsets[group[0]] = 0.0;
            continue;
        }
        let node = &nodes[node_index];
        let span = if vertical {
            node.height - 26.0
        } else {
            node.width - 26.0
        }
        .max(0.0);
        let spacing = (span / (group.len() - 1) as f32).min(if vertical { 18.0 } else { 16.0 });
        let start = -spacing * (group.len() - 1) as f32 / 2.0;
        for (position, &edge_index) in group.iter().enumerate() {
            offsets[edge_index] = start + spacing * position as f32;
        }
    }
}

fn find_back_edges(node_count: usize, edges: &[(usize, usize)]) -> Vec<bool> {
    let mut adjacency: Vec<Vec<(usize, usize)>> = vec![Vec::new(); node_count];
    for (index, &(from, to)) in edges.iter().enumerate() {
        if from != to {
            adjacency[from].push((to, index));
        }
    }
    let mut color = vec![0u8; node_count];
    let mut back = vec![false; edges.len()];
    fn visit(node: usize, adjacency: &[Vec<(usize, usize)>], color: &mut [u8], back: &mut [bool]) {
        color[node] = 1;
        for &(next, edge_index) in &adjacency[node] {
            match color[next] {
                0 => visit(next, adjacency, color, back),
                1 => back[edge_index] = true,
                _ => {}
            }
        }
        color[node] = 2;
    }
    for node in 0..node_count {
        if color[node] == 0 {
            visit(node, &adjacency, &mut color, &mut back);
        }
    }
    back
}

fn assign_layers(node_count: usize, edges: &[(usize, usize)], back: &[bool]) -> Vec<usize> {
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    let mut indegree = vec![0usize; node_count];
    for (index, &(from, to)) in edges.iter().enumerate() {
        if from == to || back[index] {
            continue;
        }
        adjacency[from].push(to);
        indegree[to] += 1;
    }
    let mut queue: VecDeque<usize> = (0..node_count)
        .filter(|&node| indegree[node] == 0)
        .collect();
    let mut layers = vec![0usize; node_count];
    while let Some(node) = queue.pop_front() {
        for &next in &adjacency[node] {
            layers[next] = layers[next].max(layers[node] + 1);
            indegree[next] -= 1;
            if indegree[next] == 0 {
                queue.push_back(next);
            }
        }
    }
    layers
}

fn order_layers(layers: &mut [Vec<usize>], edges: &[(usize, usize)], back: &[bool]) {
    let mut predecessors: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut successors: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, &(from, to)) in edges.iter().enumerate() {
        if from == to || back[index] {
            continue;
        }
        successors.entry(from).or_default().push(to);
        predecessors.entry(to).or_default().push(from);
    }
    let mut positions: HashMap<usize, f32> = HashMap::new();
    for layer in layers.iter() {
        for (position, &node) in layer.iter().enumerate() {
            positions.insert(node, position as f32);
        }
    }
    for _ in 0..4 {
        for layer in layers.iter_mut().skip(1) {
            let mut scored: Vec<(f32, usize, usize)> = layer
                .iter()
                .enumerate()
                .map(|(current, &node)| {
                    let neighbors = predecessors.get(&node);
                    let score = match neighbors {
                        Some(list) if !list.is_empty() => {
                            let sum: f32 = list
                                .iter()
                                .map(|neighbor| {
                                    positions.get(neighbor).copied().unwrap_or(current as f32)
                                })
                                .sum();
                            sum / list.len() as f32
                        }
                        _ => current as f32,
                    };
                    (score, node, current)
                })
                .collect();
            scored.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
            *layer = scored.into_iter().map(|(_, node, _)| node).collect();
            for (position, &node) in layer.iter().enumerate() {
                positions.insert(node, position as f32);
            }
        }
        for layer in layers.iter_mut().rev().skip(1) {
            let mut scored: Vec<(f32, usize, usize)> = layer
                .iter()
                .enumerate()
                .map(|(current, &node)| {
                    let neighbors = successors.get(&node);
                    let score = match neighbors {
                        Some(list) if !list.is_empty() => {
                            let sum: f32 = list
                                .iter()
                                .map(|neighbor| {
                                    positions.get(neighbor).copied().unwrap_or(current as f32)
                                })
                                .sum();
                            sum / list.len() as f32
                        }
                        _ => current as f32,
                    };
                    (score, node, current)
                })
                .collect();
            scored.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
            *layer = scored.into_iter().map(|(_, node, _)| node).collect();
            for (position, &node) in layer.iter().enumerate() {
                positions.insert(node, position as f32);
            }
        }
    }
}

fn place_edge_label(
    ideal: (f32, f32),
    size: (f32, f32),
    normal: (f32, f32),
    tangent: (f32, f32),
    nodes: &[Rect],
    placed: &[Rect],
) -> (f32, f32) {
    let mut candidates: Vec<(f32, (f32, f32))> = Vec::new();
    for normal_step in -6..=6 {
        for tangent_step in -6..=6 {
            let normal_offset = normal_step as f32 * 10.0;
            let tangent_offset = tangent_step as f32 * 14.0;
            let center = (
                ideal.0 + normal.0 * normal_offset + tangent.0 * tangent_offset,
                ideal.1 + normal.1 * normal_offset + tangent.1 * tangent_offset,
            );
            let distance = normal_offset * normal_offset + tangent_offset * tangent_offset;
            candidates.push((distance, center));
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = ideal;
    let mut best_penalty = f32::INFINITY;
    for (_, center) in candidates {
        let rect = Rect {
            x: center.0 - size.0 / 2.0,
            y: center.1 - size.1 / 2.0,
            width: size.0,
            height: size.1,
        };
        let padded = rect.expanded(4.0);
        let node_hit = nodes.iter().any(|node| padded.intersects(*node));
        let label_hit = placed
            .iter()
            .any(|label| rect.expanded(3.0).intersects(*label));
        if !node_hit && !label_hit {
            return center;
        }
        let penalty = nodes
            .iter()
            .map(|node| padded.overlap_area(*node))
            .sum::<f32>()
            + placed
                .iter()
                .map(|label| rect.expanded(3.0).overlap_area(*label))
                .sum::<f32>();
        if penalty < best_penalty {
            best_penalty = penalty;
            best = center;
        }
    }
    best
}

fn cubic_point(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

fn cubic_tangent(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1.0 - t;
    let x = 3.0 * u * u * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t * t * (p3.0 - p2.0);
    let y = 3.0 * u * u * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t * t * (p3.1 - p2.1);
    (x, y)
}

fn normalized(vector: (f32, f32)) -> (f32, f32) {
    let length = (vector.0 * vector.0 + vector.1 * vector.1).sqrt();
    if length <= f32::EPSILON {
        (1.0, 0.0)
    } else {
        (vector.0 / length, vector.1 / length)
    }
}

fn edge_label_box_width(label: &str, status: Status) -> f32 {
    text_width(label, EDGE_FONT_PX)
        + text_width(epistemic_style(status).glyph, EDGE_FONT_PX)
        + 8.0
        + GLYPH_GAP
}

fn text_width(text: &str, font_size: f32) -> f32 {
    text.chars().map(char_width_factor).sum::<f32>() * font_size
}

fn char_width_factor(character: char) -> f32 {
    match character {
        ' ' => 0.30,
        'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '\'' | '|' => 0.34,
        'm' | 'M' | 'w' | 'W' => 0.88,
        'A'..='Z' => 0.68,
        '0'..='9' => 0.58,
        // Fallback symbol fonts can occupy a full em in WebKit.
        '■' | '□' | '○' | '◇' | '╱' => 1.0,
        _ => 0.54,
    }
}

fn wrap_label(label: &str) -> Result<Vec<String>, RenderError> {
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(RenderError::Overflow);
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in label.split_whitespace() {
        let mut chunks: Vec<String> = Vec::new();
        let mut chunk = String::new();
        for character in word.chars() {
            if !chunk.is_empty()
                && text_width(&format!("{chunk}{character}"), NODE_FONT_PX) > WRAP_MAX_WIDTH
            {
                chunks.push(std::mem::take(&mut chunk));
            }
            chunk.push(character);
        }
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        for chunk in chunks {
            let candidate = if current.is_empty() {
                chunk.clone()
            } else {
                format!("{current} {chunk}")
            };
            if !current.is_empty() && text_width(&candidate, NODE_FONT_PX) > WRAP_MAX_WIDTH {
                lines.push(std::mem::take(&mut current));
                current = chunk;
            } else {
                current = candidate;
            }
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

struct EpistemicStyle {
    class: &'static str,
    stroke: &'static str,
    width: &'static str,
    dash: &'static str,
    glyph: &'static str,
    color: &'static str,
}

fn epistemic_style(status: Status) -> EpistemicStyle {
    match status {
        Status::Demonstrated => EpistemicStyle {
            class: "gr-epistemic-demonstrated",
            stroke: INK_PRIMARY,
            width: "1.5",
            dash: "",
            glyph: "■",
            color: INK_PRIMARY,
        },
        Status::Asserted => EpistemicStyle {
            class: "gr-epistemic-asserted",
            stroke: INK_MUTED,
            width: "1",
            dash: "",
            glyph: "□",
            color: INK_MUTED,
        },
        Status::Interpretation => EpistemicStyle {
            class: "gr-epistemic-interpretation",
            stroke: INK_MUTED,
            width: "1",
            dash: " stroke-dasharray=\"6 3\"",
            glyph: "╱",
            color: INK_MUTED,
        },
        Status::Inference => EpistemicStyle {
            class: "gr-epistemic-inference",
            stroke: INK_MUTED,
            width: "1",
            dash: " stroke-dasharray=\"6 2 1 2\"",
            glyph: "○",
            color: INK_MUTED,
        },
        Status::Hypothesis => EpistemicStyle {
            class: "gr-epistemic-hypothesis",
            stroke: INK_ACCENT,
            width: "1.25",
            dash: " stroke-dasharray=\"1 3\"",
            glyph: "◇",
            color: INK_ACCENT,
        },
        Status::Uncertain => EpistemicStyle {
            class: "gr-epistemic-uncertain",
            stroke: INK_MUTED,
            width: "1",
            dash: " stroke-dasharray=\"2 5\"",
            glyph: "?",
            color: INK_MUTED,
        },
    }
}
