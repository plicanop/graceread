use super::accuracy::{check_accuracy, has_external_resources};
use super::legibility::{Rect, Scene, assess};
use super::*;
use crate::composition::test_support::sample;
use crate::composition::{Blueprint, Status};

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

#[test]
fn renders_cycles_direction_labels_and_uncertainty_deterministically() {
    let blueprint = fixture_blueprint("circadian", "multipass");
    let rendered = Renderer.render_checked(&blueprint).unwrap();
    assert!(rendered.accuracy.ok(), "{:?}", rendered.accuracy);
    assert!(
        rendered.legibility.acceptable(),
        "{:?}",
        rendered.legibility
    );
    assert!(rendered.svg.contains("data-cycle=\"true\""));
    assert!(rendered.svg.contains("data-edge-from=\"modification\""));
    assert!(rendered.svg.contains("data-edge-to=\"translation\""));
    assert!(rendered.svg.contains("data-edge-from=\"translation\""));
    assert!(rendered.svg.contains("data-edge-to=\"modification\""));
    assert!(rendered.svg.contains("data-status=\"inference\""));
    assert!(rendered.svg.contains("stroke-dasharray=\"6 3\""));
    assert!(rendered.svg.contains("marker-end=\"url(#arrow)\""));
    assert!(rendered.svg.contains("data-edge-label=\"drives\""));
    assert!(rendered.svg.contains("data-edge-label=\"feeds back\""));
    assert_eq!(Renderer.render(&blueprint).unwrap(), rendered.svg);
    assert_eq!(Renderer.render(&blueprint).unwrap(), rendered.svg);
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
        viewport: (400.0, 200.0),
        min_font_px: 9,
    };
    let legibility = assess(&scene);
    assert!(!legibility.acceptable());
    assert!(legibility.node_overlaps > 0);
    assert!(legibility.clipped_labels > 0);
    assert!(legibility.edge_labels_overlapping_nodes > 0);
}

#[test]
fn preserves_each_epistemic_status_in_svg_attributes_and_strokes() {
    let cases = [
        (Status::Demonstrated, "demonstrated", None),
        (Status::Asserted, "asserted", None),
        (Status::Inference, "inference", Some("6 3")),
        (Status::Interpretation, "interpretation", Some("2 4")),
        (Status::Hypothesis, "hypothesis", Some("8 4 2 4")),
        (Status::Uncertain, "uncertain", Some("2 5")),
    ];
    for (status, name, dash) in cases {
        let mut blueprint = sample();
        blueprint.claims[0].status = status;
        let rendered = Renderer.render_checked(&blueprint).unwrap();
        assert!(rendered.accuracy.ok(), "{}", name);
        assert!(rendered.svg.contains(&format!("data-status=\"{name}\"")));
        if let Some(dash) = dash {
            assert!(
                rendered
                    .svg
                    .contains(&format!("stroke-dasharray=\"{dash}\""))
            );
        } else {
            assert!(!rendered.svg.contains("stroke-dasharray=\"6 3\""));
        }
    }
}
