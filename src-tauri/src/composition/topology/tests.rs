use super::accuracy::{check_accuracy, has_external_resources};
use super::legibility::{Rect, Scene, assess};
use super::*;
use crate::composition::test_support::sample;
use crate::composition::{
    BLUEPRINT_VERSION, Blueprint, Claim, Edge, Evidence, Node, Origin, Status,
};

const FIXTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tests/evaluation/t07/fixtures.json"
));

fn fixture_blueprint(work_id: &str, candidate: &str) -> Blueprint {
    let value: serde_json::Value = serde_json::from_str(FIXTURES).unwrap();
    let work = value["works"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == work_id)
        .expect("fixture work");
    serde_json::from_value(work[candidate]["blueprint"].clone()).unwrap()
}

fn evidence(quote: &str) -> Evidence {
    Evidence {
        page: 1,
        range: [0, quote.len() as u32],
        quote: quote.into(),
    }
}

fn blueprint_from(
    title: &str,
    nodes: &[(&str, &str)],
    edges: &[(&str, &str, &str, &str, Status)],
) -> Blueprint {
    let mut claims = Vec::new();
    for (index, (_, _, _, claim_id, status)) in edges.iter().enumerate() {
        if claims.iter().any(|claim: &Claim| claim.id == *claim_id) {
            continue;
        }
        claims.push(Claim {
            id: (*claim_id).into(),
            text: format!("Claim {index}"),
            origin: Origin::Source,
            status: *status,
            evidence: vec![evidence("claim")],
        });
    }
    Blueprint {
        schema_version: BLUEPRINT_VERSION,
        title: title.into(),
        nodes: nodes
            .iter()
            .map(|(id, label)| Node {
                id: (*id).into(),
                label: (*label).into(),
                evidence: evidence(label),
            })
            .collect(),
        edges: edges
            .iter()
            .map(|(from, to, label, claim_id, _)| Edge {
                from: (*from).into(),
                to: (*to).into(),
                label: (*label).into(),
                claim_id: (*claim_id).into(),
            })
            .collect(),
        claims,
        visuals: Vec::new(),
        beats: Vec::new(),
    }
}

fn chain_blueprint() -> Blueprint {
    blueprint_from(
        "Rainfall chain",
        &[
            ("rain", "Rain"),
            ("streams", "Streams"),
            ("reservoirs", "Reservoirs"),
        ],
        &[
            ("rain", "streams", "feeds", "c1", Status::Asserted),
            ("streams", "reservoirs", "supply", "c2", Status::Inference),
        ],
    )
}

fn dag_blueprint() -> Blueprint {
    blueprint_from(
        "Catchment",
        &[
            ("rain", "Rain"),
            ("streams", "Streams"),
            ("reservoirs", "Reservoirs"),
            ("soil", "Measurable atmospheric precipitation"),
        ],
        &[
            ("rain", "streams", "feeds", "c1", Status::Demonstrated),
            ("streams", "reservoirs", "supply", "c2", Status::Inference),
            (
                "streams",
                "reservoirs",
                "recharges",
                "c3",
                Status::Hypothesis,
            ),
            ("rain", "reservoirs", "feeds the", "c4", Status::Asserted),
            ("rain", "soil", "collects in", "c5", Status::Interpretation),
        ],
    )
}

fn cycle_blueprint() -> Blueprint {
    blueprint_from(
        "Three-node cycle",
        &[
            ("a", "Source node"),
            ("b", "Middle node"),
            ("c", "Sink node"),
        ],
        &[
            ("a", "b", "moves to", "c1", Status::Demonstrated),
            ("b", "c", "moves to", "c2", Status::Asserted),
            ("c", "a", "returns to", "c3", Status::Hypothesis),
        ],
    )
}

fn assert_clean_layout(blueprint: &Blueprint, rendered: &RenderedTopology) {
    assert!(rendered.accuracy.ok(), "{:?}", rendered.accuracy);
    assert!(
        rendered.legibility.acceptable(),
        "{:?}",
        rendered.legibility
    );
    let report = &rendered.legibility;
    assert_eq!(report.node_overlaps, 0, "{report:?}");
    assert_eq!(report.clipped_labels, 0, "{report:?}");
    assert_eq!(report.edge_labels_outside_viewport, 0, "{report:?}");
    assert_eq!(report.edge_labels_overlapping_nodes, 0, "{report:?}");
    assert_eq!(report.label_label_overlaps, 0, "{report:?}");
    assert_eq!(report.annotation_overlaps, 0, "{report:?}");
    assert_eq!(report.clipped_elements, 0, "{report:?}");
    assert!(report.min_font_px >= 10, "{report:?}");
    assert!(report.min_rank_gutter >= 56.0, "{report:?}");
    assert!(report.min_sibling_gap >= 40.0, "{report:?}");

    let document = roxmltree::Document::parse(&rendered.svg).unwrap();
    let root = document.root_element();
    assert_eq!(root.tag_name().name(), "svg");
    assert!(root.attribute("viewBox").is_some());
    assert_eq!(root.attribute("preserveAspectRatio"), Some("xMidYMid meet"));
    assert!(root.attribute("width").is_none());
    assert!(root.attribute("height").is_none());
    assert!(!has_external_resources(&rendered.svg));
    assert!(rendered.svg.contains("data-node-id=\""));
    assert!(rendered.svg.contains("class=\"gr-node "));
    assert!(rendered.svg.contains("class=\"gr-edge "));
    assert!(rendered.svg.contains("data-edge-index=\"0\""));
    assert!(
        rendered
            .svg
            .contains("class=\"gr-edge-label gr-stage-only\"")
    );
    assert!(
        rendered
            .svg
            .contains("class=\"gr-edge-label-bg gr-stage-only\"")
    );
    assert!(rendered.svg.contains("class=\"gr-port\""));
    assert!(rendered.svg.contains("r=\"2.5\""));
    assert!(rendered.svg.contains("gr-epistemic-"));
    assert!(rendered.svg.contains("var(--ink-primary, #161513)"));
    assert!(rendered.svg.contains("var(--ink-muted, #57534C)"));
    assert!(rendered.svg.contains("var(--paper-sheet, #FAF8F3)"));
    assert!(rendered.svg.contains("var(--ink-accent, #B83B24)"));
    for legacy in ["#2b2a26", "#fbf8f1", "#222222", "#444444"] {
        assert!(!rendered.svg.contains(legacy), "legacy colour {legacy}");
    }
    assert_eq!(rendered.accuracy, check_accuracy(blueprint, &rendered.svg));
}

#[test]
fn renders_cycles_direction_labels_and_uncertainty_deterministically() {
    let blueprint = fixture_blueprint("circadian", "multipass");
    let rendered = Renderer.render_checked(&blueprint).unwrap();
    assert_clean_layout(&blueprint, &rendered);
    assert!(rendered.svg.contains("data-cycle=\"true\""));
    assert!(rendered.svg.contains("data-edge-from=\"modification\""));
    assert!(rendered.svg.contains("data-edge-to=\"translation\""));
    assert!(rendered.svg.contains("data-edge-from=\"translation\""));
    assert!(rendered.svg.contains("data-edge-to=\"modification\""));
    assert!(rendered.svg.contains("data-status=\"inference\""));
    assert!(rendered.svg.contains("stroke-dasharray=\"6 2 1 2\""));
    assert!(rendered.svg.contains("marker-end=\"url(#arrow)\""));
    assert!(rendered.svg.contains("data-edge-label=\"drives\""));
    assert!(rendered.svg.contains("data-edge-label=\"feeds back\""));
    assert!(rendered.svg.contains("data-edge-back=\"true\""));
    assert_eq!(Renderer.render(&blueprint).unwrap(), rendered.svg);
    assert_eq!(Renderer.render(&blueprint).unwrap(), rendered.svg);
}

#[test]
fn dag_and_cyclic_layouts_have_zero_label_or_node_overlaps() {
    for blueprint in [
        chain_blueprint(),
        dag_blueprint(),
        cycle_blueprint(),
        blueprint_from(
            "Self loop",
            &[("a", "Node A")],
            &[("a", "a", "revisits", "c1", Status::Hypothesis)],
        ),
        fixture_blueprint("circadian", "multipass"),
    ] {
        let rendered = Renderer.render_checked(&blueprint).unwrap();
        assert_clean_layout(&blueprint, &rendered);
        let plate = render_plate_svg(&blueprint).unwrap();
        assert!(check_accuracy(&blueprint, &plate).ok());
        assert!(!has_external_resources(&plate));
    }
}

#[test]
fn editorial_framing_and_typography_meet_stage_and_plate_minimums() {
    let blueprint = chain_blueprint();
    let stage = Renderer.render_checked(&blueprint).unwrap();
    let plate = render_plate_svg(&blueprint).unwrap();
    for (svg, mode) in [(&stage.svg, "stage"), (&plate, "plate")] {
        let document = roxmltree::Document::parse(svg).unwrap();
        let root = document.root_element();
        let view_box: Vec<f32> = root
            .attribute("viewBox")
            .unwrap()
            .split_whitespace()
            .map(|value| value.parse().unwrap())
            .collect();
        assert_eq!(view_box[0], 0.0, "{mode}");
        assert_eq!(view_box[1], 0.0, "{mode}");
        let (width, height) = (view_box[2], view_box[3]);

        let node_label = document
            .descendants()
            .find(|node| {
                node.attribute("class").is_some_and(|class| {
                    class.split_whitespace().any(|name| name == "gr-node-label")
                })
            })
            .expect("node label");
        let node_font: f32 = node_label.attribute("font-size").unwrap().parse().unwrap();
        assert!(node_font >= 13.5, "{mode}: node label {node_font}");

        let boxes: Vec<(f32, f32, f32, f32)> = document
            .descendants()
            .filter(|node| node.attribute("class") == Some("gr-node-box"))
            .map(|node| {
                (
                    node.attribute("x").unwrap().parse().unwrap(),
                    node.attribute("y").unwrap().parse().unwrap(),
                    node.attribute("width").unwrap().parse().unwrap(),
                    node.attribute("height").unwrap().parse().unwrap(),
                )
            })
            .collect();
        assert_eq!(boxes.len(), blueprint.nodes.len(), "{mode}");
        for (_, _, box_width, box_height) in &boxes {
            let ratio = box_width / box_height;
            assert!(ratio <= 2.1, "{mode}: node ratio {ratio}");
        }
        let min_x = boxes
            .iter()
            .map(|(x, _, _, _)| *x)
            .fold(f32::INFINITY, f32::min);
        let min_y = boxes
            .iter()
            .map(|(_, y, _, _)| *y)
            .fold(f32::INFINITY, f32::min);
        let max_x = boxes
            .iter()
            .map(|(x, _, width, _)| x + width)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_y = boxes
            .iter()
            .map(|(_, y, _, height)| y + height)
            .fold(f32::NEG_INFINITY, f32::max);
        for margin in [min_x, min_y, width - max_x, height - max_y] {
            assert!(
                (24.0..=32.0).contains(&margin),
                "{mode}: outer margin {margin} (viewport {width}x{height})"
            );
        }
    }

    let stage_document = roxmltree::Document::parse(&stage.svg).unwrap();
    let edge_label = stage_document
        .descendants()
        .find(|node| {
            node.attribute("class")
                .is_some_and(|class| class.split_whitespace().any(|name| name == "gr-edge-label"))
        })
        .expect("stage edge label");
    let edge_font: f32 = edge_label.attribute("font-size").unwrap().parse().unwrap();
    assert!(edge_font >= 11.5, "stage edge label {edge_font}");
    assert!(!plate.contains("gr-edge-label"));
    assert!(plate.contains("class=\"gr-node-label\""));
}

#[test]
fn plate_mode_suppresses_micro_labels_and_keeps_architecture() {
    for blueprint in [chain_blueprint(), cycle_blueprint()] {
        let stage = Renderer.render_checked(&blueprint).unwrap();
        let plate = Renderer.render_plate_svg(&blueprint).unwrap();
        assert!(check_accuracy(&blueprint, &plate).ok());
        assert!(!has_external_resources(&plate));

        let stage_doc = roxmltree::Document::parse(&stage.svg).unwrap();
        let plate_doc = roxmltree::Document::parse(&plate).unwrap();
        assert_eq!(
            stage_doc.root_element().attribute("viewBox"),
            plate_doc.root_element().attribute("viewBox")
        );
        assert!(plate.contains("gr-mode-plate"));
        assert!(!plate.contains("gr-edge-label"));
        assert!(!plate.contains("gr-edge-label-bg"));
        assert!(!plate.contains("gr-node-index"));
        assert!(!plate.contains("gr-stage-only"));
        assert!(plate.contains("gr-node-label"));
        assert!(plate.contains("class=\"gr-port\""));
        assert!(plate.contains("class=\"gr-edge "));
        assert!(plate.contains("class=\"gr-node "));
        for node in plate_doc.descendants().filter(|node| node.is_element()) {
            if node.tag_name().name() == "text" {
                let size: f32 = node
                    .attribute("font-size")
                    .unwrap_or_default()
                    .parse()
                    .unwrap();
                assert!(size >= 10.0);
            }
        }
        assert!(stage.svg.contains("gr-stage-only"));
        assert!(stage.svg.contains("class=\"gr-edge-label gr-stage-only\""));
        assert!(PLATE_HIDE_CSS.contains(".gr-edge-label"));
        assert!(PLATE_HIDE_CSS.contains("display: none"));

        let layout = Layout::build(&blueprint).unwrap();
        let plate_report = layout.legibility(RenderMode::Plate);
        assert!(plate_report.acceptable(), "{plate_report:?}");
    }
}

#[test]
fn nodes_are_proportionally_sized_with_visual_hierarchy() {
    let blueprint = dag_blueprint();
    let layout = Layout::build(&blueprint).unwrap();
    let short = layout.nodes.iter().find(|node| node.id == "rain").unwrap();
    let long = layout.nodes.iter().find(|node| node.id == "soil").unwrap();
    assert!(long.width > short.width + 20.0);
    assert!(long.height > short.height);
    assert_eq!(short.role, NodeRole::Primary);
    assert_eq!(long.role, NodeRole::Secondary);
    assert!(short.lines.len() < long.lines.len());

    let rendered = Renderer.render_checked(&blueprint).unwrap();
    assert!(rendered.svg.contains("gr-node-primary"));
    assert!(rendered.svg.contains("gr-node-secondary"));
    assert!(rendered.svg.contains("class=\"gr-node-accent\""));
    assert!(
        rendered
            .svg
            .contains("fill=\"var(--paper-recess, #ECE7DC)\"")
    );
    assert!(
        rendered
            .svg
            .contains("stroke=\"var(--rule-hairline, #D5CFC2)\"")
    );
}

#[test]
fn escapes_labels_and_excludes_external_resources() {
    let mut blueprint = sample();
    let hostile = "<script>alert(\"x\")</script> & 'y'";
    blueprint.nodes[0].label = hostile.into();
    blueprint.nodes[0].id = "node\"'<>&".into();
    blueprint.edges[0].to = blueprint.nodes[1].id.clone();
    blueprint.edges[0].from = blueprint.nodes[0].id.clone();
    blueprint.visuals[0].node_ids =
        vec![blueprint.nodes[0].id.clone(), blueprint.nodes[1].id.clone()];
    blueprint.beats[0].node_ids = vec![blueprint.nodes[0].id.clone()];
    blueprint.beats[0].visual_id = Some(blueprint.visuals[0].id.clone());

    let rendered = Renderer.render_checked(&blueprint).unwrap();
    assert!(!rendered.svg.contains("<script>"));
    assert!(rendered.svg.contains("&lt;script&gt;"));
    assert!(rendered.svg.contains("&amp;"));
    assert!(rendered.svg.contains("&quot;"));
    assert!(rendered.svg.contains("&apos;"));
    assert!(
        rendered
            .svg
            .contains("data-node-id=\"node&quot;&apos;&lt;&gt;&amp;\"")
    );
    assert!(!has_external_resources(&rendered.svg));
    assert!(rendered.accuracy.ok(), "{:?}", rendered.accuracy);
    assert!(rendered.accuracy.no_external_resources);
    assert!(
        rendered.legibility.acceptable(),
        "{:?}",
        rendered.legibility
    );

    assert!(has_external_resources(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>"
    ));
    assert!(has_external_resources(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><image href=\"https://example.invalid/x.png\"/></svg>"
    ));
    assert!(has_external_resources(
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0,0\" style=\"fill:url(https://example.invalid/x)\"/></svg>"
    ));
}

#[test]
fn rejects_invalid_graphs_and_overflow() {
    let mut dangling = sample();
    dangling.edges[0].to = "Absent".into();
    assert_eq!(Renderer.render(&dangling), Err(RenderError::InvalidGraph));

    let mut duplicate = sample();
    duplicate.nodes[1].id = duplicate.nodes[0].id.clone();
    assert_eq!(Renderer.render(&duplicate), Err(RenderError::InvalidGraph));

    let mut empty = sample();
    empty.nodes.clear();
    assert_eq!(Renderer.render(&empty), Err(RenderError::InvalidGraph));

    let mut too_many = sample();
    let template = too_many.nodes[0].clone();
    for index in 0..=MAX_RENDER_NODES {
        let mut node = template.clone();
        node.id = format!("n{index}");
        too_many.nodes.push(node);
    }
    assert_eq!(Renderer.render(&too_many), Err(RenderError::Overflow));

    let mut long_label = sample();
    long_label.nodes[0].label = "x".repeat(MAX_LABEL_CHARS + 1);
    assert_eq!(Renderer.render(&long_label), Err(RenderError::Overflow));
}

#[test]
fn accuracy_and_legibility_are_checked_separately() {
    let blueprint = sample();
    let rendered = Renderer.render_checked(&blueprint).unwrap();
    assert!(rendered.accuracy.ok());
    assert!(rendered.legibility.acceptable());
    assert_eq!(rendered.accuracy, check_accuracy(&blueprint, &rendered.svg));

    let tampered = rendered
        .svg
        .replace("data-edge-to=\"Metal\"", "data-edge-to=\"Water\"");
    let accuracy = check_accuracy(&blueprint, &tampered);
    assert!(!accuracy.ok());
    assert!(!accuracy.edges_preserved);
    assert!(accuracy.direction_preserved);
    assert!(accuracy.no_external_resources);

    let scene = Scene {
        node_rects: vec![
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 40.0,
            },
            Rect {
                x: 50.0,
                y: 10.0,
                width: 100.0,
                height: 40.0,
            },
        ],
        label_rects: vec![
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 40.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 40.0,
            },
        ],
        edge_label_rects: vec![Rect {
            x: 20.0,
            y: 20.0,
            width: 30.0,
            height: 12.0,
        }],
        annotation_rects: vec![Rect {
            x: 1.0,
            y: 1.0,
            width: 10.0,
            height: 10.0,
        }],
        viewport: (400.0, 200.0),
        min_font_px: 9,
        min_rank_gutter: 100.0,
        min_sibling_gap: 48.0,
    };
    let legibility = assess(&scene);
    assert!(!legibility.acceptable());
    assert!(legibility.node_overlaps > 0);
    assert!(legibility.clipped_labels > 0);
    assert!(legibility.edge_labels_overlapping_nodes > 0);
    assert!(legibility.label_label_overlaps > 0);
    assert!(legibility.annotation_overlaps > 0);
}

#[test]
fn preserves_each_epistemic_status_in_svg_attributes_and_strokes() {
    let cases = [
        (
            Status::Demonstrated,
            "demonstrated",
            None,
            "1.5",
            "var(--ink-primary, #161513)",
            "■",
        ),
        (
            Status::Asserted,
            "asserted",
            None,
            "1",
            "var(--ink-muted, #57534C)",
            "□",
        ),
        (
            Status::Interpretation,
            "interpretation",
            Some("6 3"),
            "1",
            "var(--ink-muted, #57534C)",
            "╱",
        ),
        (
            Status::Inference,
            "inference",
            Some("6 2 1 2"),
            "1",
            "var(--ink-muted, #57534C)",
            "○",
        ),
        (
            Status::Hypothesis,
            "hypothesis",
            Some("1 3"),
            "1.25",
            "var(--ink-accent, #B83B24)",
            "◇",
        ),
        (
            Status::Uncertain,
            "uncertain",
            Some("2 5"),
            "1",
            "var(--ink-muted, #57534C)",
            "?",
        ),
    ];
    for (status, name, dash, width, color, glyph) in cases {
        let mut blueprint = sample();
        blueprint.claims[0].status = status;
        let rendered = Renderer.render_checked(&blueprint).unwrap();
        assert!(rendered.accuracy.ok(), "{name}");
        assert!(rendered.legibility.acceptable(), "{name}");
        assert!(rendered.svg.contains(&format!("data-status=\"{name}\"")));
        assert!(rendered.svg.contains(&format!("gr-epistemic-{name}")));
        assert!(rendered.svg.contains(&format!("stroke-width=\"{width}\"")));
        assert!(rendered.svg.contains(&format!("stroke=\"{color}\"")));
        assert!(rendered.svg.contains(glyph));
        if let Some(dash) = dash {
            assert!(
                rendered
                    .svg
                    .contains(&format!("stroke-dasharray=\"{dash}\"")),
                "{name}"
            );
        } else {
            assert!(!rendered.svg.contains("stroke-dasharray"), "{name}");
        }
    }
}
