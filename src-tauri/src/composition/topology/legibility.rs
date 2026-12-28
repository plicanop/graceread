//! Separate legibility check for rendered topology. Factual accuracy and
//! visual legibility are reported independently so a correct diagram that is
//! hard to read can fall back instead of passing silently.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub(super) fn clamped_inside(self, outer: &Rect) -> Rect {
        let width = self.width.min(outer.width);
        let height = self.height.min(outer.height);
        let x = self
            .x
            .clamp(outer.x, (outer.x + outer.width - width).max(outer.x));
        let y = self
            .y
            .clamp(outer.y, (outer.y + outer.height - height).max(outer.y));
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn right(self) -> f32 {
        self.x + self.width
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }

    fn intersects(self, other: Rect) -> bool {
        self.x < other.right() - 0.001
            && other.x < self.right() - 0.001
            && self.y < other.bottom() - 0.001
            && other.y < self.bottom() - 0.001
    }

    fn inside(self, outer: Rect) -> bool {
        self.x >= outer.x - 0.01
            && self.y >= outer.y - 0.01
            && self.right() <= outer.right() + 0.01
            && self.bottom() <= outer.bottom() + 0.01
    }
}

pub(super) struct Scene {
    pub node_rects: Vec<Rect>,
    pub label_rects: Vec<Rect>,
    pub edge_label_rects: Vec<Rect>,
    pub viewport: (f32, f32),
    pub min_font_px: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LegibilityReport {
    pub viewport: (f32, f32),
    pub min_font_px: u32,
    pub node_overlaps: usize,
    pub clipped_labels: usize,
    pub edge_labels_outside_viewport: usize,
    pub edge_labels_overlapping_nodes: usize,
    pub min_node_gap: f32,
}

impl LegibilityReport {
    pub fn acceptable(&self) -> bool {
        self.node_overlaps == 0
            && self.clipped_labels == 0
            && self.edge_labels_outside_viewport == 0
            && self.edge_labels_overlapping_nodes == 0
            && self.min_font_px >= 10
            && self.min_node_gap >= 4.0
            && self.viewport.0 > 0.0
            && self.viewport.1 > 0.0
    }
}

pub(super) fn assess(scene: &Scene) -> LegibilityReport {
    let mut node_overlaps = 0;
    let mut min_node_gap = f32::INFINITY;
    for (index, first) in scene.node_rects.iter().enumerate() {
        for second in scene.node_rects.iter().skip(index + 1) {
            if first.intersects(*second) {
                node_overlaps += 1;
            }
            let gap_x = (first.x - second.right()).max(second.x - first.right());
            let gap_y = (first.y - second.bottom()).max(second.y - first.bottom());
            let gap = gap_x.max(gap_y).max(0.0);
            min_node_gap = min_node_gap.min(gap);
        }
    }
    if !min_node_gap.is_finite() {
        min_node_gap = scene.viewport.0.min(scene.viewport.1);
    }

    let clipped_labels = scene
        .label_rects
        .iter()
        .zip(scene.node_rects.iter())
        .filter(|(label, node)| !label.inside(**node))
        .count();
    let viewport_rect = Rect {
        x: 0.0,
        y: 0.0,
        width: scene.viewport.0,
        height: scene.viewport.1,
    };
    let edge_labels_outside_viewport = scene
        .edge_label_rects
        .iter()
        .filter(|rect| !rect.inside(viewport_rect))
        .count();
    let mut edge_labels_overlapping_nodes = 0;
    for label in &scene.edge_label_rects {
        if scene.node_rects.iter().any(|node| label.intersects(*node)) {
            edge_labels_overlapping_nodes += 1;
        }
    }

    LegibilityReport {
        viewport: scene.viewport,
        min_font_px: scene.min_font_px,
        node_overlaps,
        clipped_labels,
        edge_labels_outside_viewport,
        edge_labels_overlapping_nodes,
        min_node_gap,
    }
}
