#[path = "../src/critique/mod.rs"]
mod critique;

use critique::{
    BlueprintReferenceProjection, CRITIQUE_VERSION, CleanReconstruction, CritiqueEngine,
    CritiqueError, CritiqueOverlay, CritiqueSummary, EdgeClassification, EdgeFinding,
    EpistemicStatus, MAX_ALIASES_PER_ITEM, MAX_ANCHOR_QUOTE_CHARS, MAX_ANCHORS_PER_ITEM,
    MAX_ID_CHARS, MAX_LABEL_CHARS, MAX_NOTE_CHARS, MAX_PROJECTION_EDGES, MAX_PROJECTION_NODES,
    MAX_SKETCH_EDGES, MAX_SKETCH_JSON_BYTES, MAX_SKETCH_NODES, MAX_TITLE_CHARS, MisconceptionKind,
    NodeClassification, NodeFinding, PROJECTION_VERSION, ProjectionEdge, ProjectionError,
    ProjectionNode, ReconstructionCorrection, ReconstructionEdge, ReconstructionNode,
    ResolvedMisconception, SKETCH_VERSION, SketchEdge, SketchError, SketchNode, SourceAnchorRef,
    UserConfidence, UserSketchModel, compare_sketch, decode_sketch_json, normalize_label,
};

fn anchor(page: u32, start: u32, end: u32, quote: &str) -> SourceAnchorRef {
    SourceAnchorRef {
        page,
        range: [start, end],
        quote: Some(quote.to_string()),
    }
}

fn sketch_node(id: &str, label: &str) -> SketchNode {
    SketchNode {
        id: id.to_string(),
        label: label.to_string(),
        aliases: Vec::new(),
        confidence: None,
        note: None,
    }
}

fn sketch_edge(id: &str, from: &str, to: &str, label: &str) -> SketchEdge {
    SketchEdge {
        id: id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        label: label.to_string(),
        aliases: Vec::new(),
        confidence: None,
        note: None,
    }
}

fn sketch(nodes: Vec<SketchNode>, edges: Vec<SketchEdge>) -> UserSketchModel {
    UserSketchModel {
        schema_version: SKETCH_VERSION,
        title: Some("Reader sketch".to_string()),
        nodes,
        edges,
    }
}

fn projection_node(id: &str, label: &str, status: EpistemicStatus) -> ProjectionNode {
    ProjectionNode {
        id: id.to_string(),
        label: label.to_string(),
        aliases: Vec::new(),
        status,
        source_anchors: vec![anchor(1, 0, 2, "source span")],
    }
}

fn projection_edge(
    id: &str,
    from: &str,
    to: &str,
    label: &str,
    status: EpistemicStatus,
) -> ProjectionEdge {
    ProjectionEdge {
        id: id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        label: label.to_string(),
        aliases: Vec::new(),
        status,
        source_anchors: vec![anchor(2, 3, 5, "link evidence")],
    }
}

fn blueprint(
    nodes: Vec<ProjectionNode>,
    edges: Vec<ProjectionEdge>,
) -> BlueprintReferenceProjection {
    BlueprintReferenceProjection {
        schema_version: PROJECTION_VERSION,
        edition_id: "edition-1".to_string(),
        beat_id: "beat-1".to_string(),
        nodes,
        edges,
    }
}

fn simple_pair(
    node_status: EpistemicStatus,
    edge_status: EpistemicStatus,
) -> BlueprintReferenceProjection {
    blueprint(
        vec![
            projection_node("bp-a", "Alpha", node_status),
            projection_node("bp-b", "Beta", node_status),
        ],
        vec![projection_edge(
            "bp-e1",
            "bp-a",
            "bp-b",
            "activates",
            edge_status,
        )],
    )
}

#[test]
fn exact_match_is_aligned_and_deterministic() {
    let reference = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    let user = sketch(
        vec![sketch_node("u-a", "alpha"), sketch_node("u-b", "Beta")],
        vec![sketch_edge("u-e1", "u-a", "u-b", "ACTIVATES")],
    );

    let overlay: CritiqueOverlay = compare_sketch(&user, &reference).expect("valid comparison");
    let engine_overlay = CritiqueEngine
        .compare(&user, &reference)
        .expect("valid comparison");
    assert_eq!(overlay, engine_overlay);
    assert_eq!(compare_sketch(&user, &reference).unwrap(), overlay);

    assert_eq!(overlay.schema_version, CRITIQUE_VERSION);
    assert_eq!(overlay.edition_id, "edition-1");
    assert_eq!(overlay.beat_id, "beat-1");
    assert_eq!(overlay.node_findings.len(), 2);
    let node_finding: &NodeFinding = &overlay.node_findings[0];
    assert_eq!(node_finding.classification, NodeClassification::Aligned);
    assert!(
        overlay
            .node_findings
            .iter()
            .all(|finding| finding.classification == NodeClassification::Aligned)
    );
    assert_eq!(overlay.edge_findings.len(), 1);
    let edge: &EdgeFinding = &overlay.edge_findings[0];
    assert_eq!(edge.classification, EdgeClassification::Aligned);
    assert_eq!(edge.blueprint_edge_id.as_deref(), Some("bp-e1"));
    assert_eq!(edge.user_edge_id.as_deref(), Some("u-e1"));
    assert_eq!(edge.source_anchors, reference.edges[0].source_anchors);
    let summary: &CritiqueSummary = &overlay.summary;
    assert_eq!(summary.aligned_nodes, 2);
    assert_eq!(summary.aligned_edges, 1);
    assert_eq!(summary.missing_core_concepts, 0);
    assert_eq!(summary.missing_links, 0);
    assert_eq!(summary.reversed_dependencies, 0);
    assert_eq!(summary.unsupported_node_additions, 0);
    assert_eq!(summary.unsupported_edge_additions, 0);
    assert_eq!(summary.epistemic_node_mismatches, 0);
    assert_eq!(summary.epistemic_edge_mismatches, 0);

    let reconstruction: &CleanReconstruction = &overlay.clean_reconstruction;
    assert_eq!(reconstruction.nodes.len(), 2);
    assert_eq!(reconstruction.edges.len(), 1);
    let first_node: &ReconstructionNode = &reconstruction.nodes[0];
    let first_edge: &ReconstructionEdge = &reconstruction.edges[0];
    assert_eq!(first_node.id, "bp-a");
    assert_eq!(first_edge.from, "bp-a");
    assert_eq!(first_edge.to, "bp-b");
    assert_eq!(first_edge.source_anchors, reference.edges[0].source_anchors);
    assert!(
        reconstruction
            .nodes
            .iter()
            .all(|node| node.corrections.is_empty())
    );
    assert!(
        reconstruction
            .edges
            .iter()
            .all(|edge| edge.corrections.is_empty())
    );
    assert!(reconstruction.resolved_misconceptions.is_empty());
}

#[test]
fn reversed_arrow_is_detected_and_corrected_in_reconstruction() {
    let reference = blueprint(
        vec![
            projection_node("bp-a", "Alpha", EpistemicStatus::Demonstrated),
            projection_node("bp-b", "Beta", EpistemicStatus::Demonstrated),
        ],
        vec![projection_edge(
            "bp-e1",
            "bp-a",
            "bp-b",
            "activates",
            EpistemicStatus::Inference,
        )],
    );
    let mut user_edge = sketch_edge("u-e1", "u-b", "u-a", "activates");
    user_edge.confidence = Some(UserConfidence::Certain);
    let user = sketch(
        vec![sketch_node("u-a", "Alpha"), sketch_node("u-b", "Beta")],
        vec![user_edge],
    );

    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    let edge = &overlay.edge_findings[0];
    assert_eq!(edge.classification, EdgeClassification::ReversedDependency);
    assert_eq!(edge.blueprint_edge_id.as_deref(), Some("bp-e1"));
    assert_eq!(edge.user_edge_id.as_deref(), Some("u-e1"));
    assert_eq!(edge.blueprint_from.as_deref(), Some("bp-a"));
    assert_eq!(edge.blueprint_to.as_deref(), Some("bp-b"));
    assert_eq!(edge.user_from.as_deref(), Some("u-b"));
    assert_eq!(edge.user_to.as_deref(), Some("u-a"));
    assert!(edge.epistemic_mismatch);
    assert_eq!(overlay.summary.reversed_dependencies, 1);
    assert_eq!(overlay.summary.missing_links, 0);
    assert_eq!(overlay.summary.epistemic_edge_mismatches, 0);

    let reconstruction = &overlay.clean_reconstruction;
    assert_eq!(reconstruction.edges.len(), 1);
    assert_eq!(reconstruction.edges[0].from, "bp-a");
    assert_eq!(reconstruction.edges[0].to, "bp-b");
    let first_correction: &ReconstructionCorrection = &reconstruction.edges[0].corrections[0];
    assert_eq!(first_correction.kind, MisconceptionKind::ReversedDependency);
    let first_resolved: &ResolvedMisconception = &reconstruction.resolved_misconceptions[0];
    assert_eq!(first_resolved.kind, MisconceptionKind::ReversedDependency);
    let kinds: Vec<MisconceptionKind> = reconstruction.edges[0]
        .corrections
        .iter()
        .map(|correction| correction.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            MisconceptionKind::ReversedDependency,
            MisconceptionKind::EpistemicMismatch
        ]
    );
    let resolved_kinds: Vec<MisconceptionKind> = reconstruction
        .resolved_misconceptions
        .iter()
        .map(|item| item.kind)
        .collect();
    assert_eq!(
        resolved_kinds,
        vec![
            MisconceptionKind::ReversedDependency,
            MisconceptionKind::EpistemicMismatch
        ]
    );
    assert!(
        reconstruction
            .resolved_misconceptions
            .iter()
            .all(|item| item.included_in_reconstruction)
    );
}

#[test]
fn missing_core_concept_and_missing_link_are_linked_to_source_anchors() {
    let reference = blueprint(
        vec![
            projection_node("bp-a", "Alpha", EpistemicStatus::Demonstrated),
            projection_node("bp-b", "Beta", EpistemicStatus::Demonstrated),
            projection_node("bp-c", "Gamma", EpistemicStatus::Inference),
        ],
        vec![
            projection_edge(
                "bp-e1",
                "bp-a",
                "bp-b",
                "activates",
                EpistemicStatus::Demonstrated,
            ),
            projection_edge(
                "bp-e2",
                "bp-b",
                "bp-c",
                "produces",
                EpistemicStatus::Inference,
            ),
        ],
    );
    let user = sketch(
        vec![sketch_node("u-a", "Alpha"), sketch_node("u-b", "Beta")],
        vec![sketch_edge("u-e1", "u-a", "u-b", "activates")],
    );

    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    let missing_node = overlay
        .node_findings
        .iter()
        .find(|finding| finding.blueprint_node_id.as_deref() == Some("bp-c"))
        .expect("missing node finding");
    assert_eq!(
        missing_node.classification,
        NodeClassification::MissingCoreConcept
    );
    assert_eq!(missing_node.user_node_id, None);
    assert_eq!(
        missing_node.source_anchors,
        reference.nodes[2].source_anchors
    );
    assert_eq!(missing_node.source_status, Some(EpistemicStatus::Inference));

    let missing_edge = overlay
        .edge_findings
        .iter()
        .find(|finding| finding.blueprint_edge_id.as_deref() == Some("bp-e2"))
        .expect("missing edge finding");
    assert_eq!(missing_edge.classification, EdgeClassification::MissingLink);
    assert_eq!(missing_edge.user_edge_id, None);
    assert_eq!(
        missing_edge.source_anchors,
        reference.edges[1].source_anchors
    );
    assert_eq!(missing_edge.blueprint_from.as_deref(), Some("bp-b"));
    assert_eq!(missing_edge.blueprint_to.as_deref(), Some("bp-c"));

    assert_eq!(overlay.summary.missing_core_concepts, 1);
    assert_eq!(overlay.summary.missing_links, 1);
    let reconstruction = &overlay.clean_reconstruction;
    assert_eq!(reconstruction.nodes.len(), 3);
    assert_eq!(reconstruction.edges.len(), 2);
    assert_eq!(reconstruction.nodes[2].corrections.len(), 1);
    assert_eq!(
        reconstruction.nodes[2].corrections[0].kind,
        MisconceptionKind::MissingCoreConcept
    );
    assert_eq!(reconstruction.edges[1].corrections.len(), 1);
    assert_eq!(
        reconstruction.edges[1].corrections[0].kind,
        MisconceptionKind::MissingLink
    );
    assert_eq!(reconstruction.resolved_misconceptions.len(), 2);
    assert!(
        reconstruction
            .resolved_misconceptions
            .iter()
            .all(|item| { item.included_in_reconstruction && !item.source_anchors.is_empty() })
    );
}

#[test]
fn unsupported_additions_are_marked_and_never_fabricated_as_source() {
    let reference = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    let mut extra_node = sketch_node("u-x", "Imaginary Gate");
    extra_node.confidence = Some(UserConfidence::Certain);
    extra_node.note = Some("reader shorthand".to_string());
    let user = sketch(
        vec![
            sketch_node("u-a", "Alpha"),
            sketch_node("u-b", "Beta"),
            extra_node,
        ],
        vec![
            sketch_edge("u-e1", "u-a", "u-b", "activates"),
            sketch_edge("u-e2", "u-b", "u-x", "mysteriously drives"),
            sketch_edge("u-e3", "u-a", "u-b", "inhibits"),
        ],
    );

    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    let extra_node_finding = overlay
        .node_findings
        .iter()
        .find(|finding| finding.user_node_id.as_deref() == Some("u-x"))
        .expect("extra node finding");
    assert_eq!(
        extra_node_finding.classification,
        NodeClassification::UnsupportedAddition
    );
    assert_eq!(extra_node_finding.blueprint_node_id, None);
    assert_eq!(extra_node_finding.source_status, None);
    assert!(extra_node_finding.source_anchors.is_empty());
    assert_eq!(
        extra_node_finding.user_confidence,
        Some(UserConfidence::Certain)
    );
    assert_eq!(
        extra_node_finding.user_note.as_deref(),
        Some("reader shorthand")
    );

    let unsupported_edges: Vec<_> = overlay
        .edge_findings
        .iter()
        .filter(|finding| finding.classification == EdgeClassification::UnsupportedAddition)
        .collect();
    assert_eq!(unsupported_edges.len(), 2);
    assert!(
        unsupported_edges
            .iter()
            .any(|finding| finding.user_edge_id.as_deref() == Some("u-e2"))
    );
    assert!(
        unsupported_edges
            .iter()
            .any(|finding| finding.user_edge_id.as_deref() == Some("u-e3"))
    );
    assert!(unsupported_edges.iter().all(|finding| {
        finding.blueprint_edge_id.is_none()
            && finding.source_status.is_none()
            && finding.source_anchors.is_empty()
    }));
    assert_eq!(overlay.summary.unsupported_node_additions, 1);
    assert_eq!(overlay.summary.unsupported_edge_additions, 2);

    let reconstruction = &overlay.clean_reconstruction;
    assert_eq!(reconstruction.nodes.len(), 2);
    assert_eq!(reconstruction.edges.len(), 1);
    assert!(
        reconstruction
            .nodes
            .iter()
            .all(|node| node.id != "u-x" && node.label != "Imaginary Gate")
    );
    assert!(
        reconstruction
            .edges
            .iter()
            .all(|edge| edge.label != "mysteriously drives" && edge.label != "inhibits")
    );
    let unsupported: Vec<_> = reconstruction
        .resolved_misconceptions
        .iter()
        .filter(|item| item.kind == MisconceptionKind::UnsupportedAddition)
        .collect();
    assert_eq!(unsupported.len(), 3);
    assert!(
        unsupported
            .iter()
            .all(|item| { !item.included_in_reconstruction && item.source_anchors.is_empty() })
    );
}

#[test]
fn epistemic_overclaim_is_detected_but_respects_uncertainty() {
    let reference = blueprint(
        vec![
            projection_node("bp-a", "Alpha", EpistemicStatus::Hypothesis),
            projection_node("bp-b", "Beta", EpistemicStatus::Inference),
            projection_node("bp-c", "Gamma", EpistemicStatus::Demonstrated),
        ],
        vec![projection_edge(
            "bp-e1",
            "bp-a",
            "bp-b",
            "suggests",
            EpistemicStatus::Hypothesis,
        )],
    );
    let mut user_a = sketch_node("u-a", "Alpha");
    user_a.confidence = Some(UserConfidence::Certain);
    let mut user_b = sketch_node("u-b", "Beta");
    user_b.confidence = Some(UserConfidence::Tentative);
    let mut user_c = sketch_node("u-c", "Gamma");
    user_c.confidence = Some(UserConfidence::Certain);
    let mut user_edge = sketch_edge("u-e1", "u-a", "u-b", "suggests");
    user_edge.confidence = Some(UserConfidence::Certain);
    let user = sketch(vec![user_a, user_b, user_c], vec![user_edge]);

    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    let findings = &overlay.node_findings;
    assert_eq!(
        findings[0].classification,
        NodeClassification::EpistemicMismatch
    );
    assert!(findings[0].epistemic_mismatch);
    assert_eq!(findings[0].source_status, Some(EpistemicStatus::Hypothesis));
    assert_eq!(findings[1].classification, NodeClassification::Aligned);
    assert!(!findings[1].epistemic_mismatch);
    assert_eq!(findings[2].classification, NodeClassification::Aligned);
    assert!(!findings[2].epistemic_mismatch);
    assert_eq!(
        overlay.edge_findings[0].classification,
        EdgeClassification::EpistemicMismatch
    );
    assert!(overlay.edge_findings[0].epistemic_mismatch);
    assert_eq!(
        overlay.edge_findings[0].source_status,
        Some(EpistemicStatus::Hypothesis)
    );
    assert_eq!(overlay.summary.epistemic_node_mismatches, 1);
    assert_eq!(overlay.summary.epistemic_edge_mismatches, 1);

    let reconstruction = &overlay.clean_reconstruction;
    assert_eq!(reconstruction.nodes[0].status, EpistemicStatus::Hypothesis);
    assert_eq!(reconstruction.nodes[1].status, EpistemicStatus::Inference);
    assert_eq!(reconstruction.edges[0].status, EpistemicStatus::Hypothesis);
    assert_eq!(
        reconstruction.nodes[0].corrections[0].kind,
        MisconceptionKind::EpistemicMismatch
    );
    assert_eq!(
        reconstruction.edges[0].corrections[0].kind,
        MisconceptionKind::EpistemicMismatch
    );
    assert!(EpistemicStatus::Hypothesis.is_hedged());
    assert!(!EpistemicStatus::Demonstrated.is_hedged());
    assert_eq!(EpistemicStatus::Uncertain.as_str(), "uncertain");
    let _ = UserConfidence::Uncertain;
}

#[test]
fn cyclic_dependencies_are_preserved_in_clean_reconstruction() {
    let reference = blueprint(
        vec![
            projection_node("bp-a", "Alpha", EpistemicStatus::Demonstrated),
            projection_node("bp-b", "Beta", EpistemicStatus::Demonstrated),
            projection_node("bp-c", "Gamma", EpistemicStatus::Demonstrated),
        ],
        vec![
            projection_edge(
                "bp-e1",
                "bp-a",
                "bp-b",
                "drives",
                EpistemicStatus::Demonstrated,
            ),
            projection_edge(
                "bp-e2",
                "bp-b",
                "bp-c",
                "drives",
                EpistemicStatus::Demonstrated,
            ),
            projection_edge(
                "bp-e3",
                "bp-c",
                "bp-a",
                "feeds back",
                EpistemicStatus::Demonstrated,
            ),
            projection_edge(
                "bp-e4",
                "bp-a",
                "bp-a",
                "self",
                EpistemicStatus::Demonstrated,
            ),
        ],
    );
    let user = sketch(
        vec![
            sketch_node("u-a", "Alpha"),
            sketch_node("u-b", "Beta"),
            sketch_node("u-c", "Gamma"),
        ],
        vec![
            sketch_edge("u-e1", "u-a", "u-b", "drives"),
            sketch_edge("u-e2", "u-b", "u-c", "drives"),
            sketch_edge("u-e3", "u-c", "u-a", "feeds back"),
            sketch_edge("u-e4", "u-a", "u-a", "self"),
        ],
    );

    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    assert_eq!(overlay.summary.aligned_edges, 4);
    assert_eq!(overlay.summary.reversed_dependencies, 0);
    let reconstruction = &overlay.clean_reconstruction;
    let cycles: Vec<(&str, &str)> = reconstruction
        .edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect();
    assert_eq!(
        cycles,
        vec![
            ("bp-a", "bp-b"),
            ("bp-b", "bp-c"),
            ("bp-c", "bp-a"),
            ("bp-a", "bp-a")
        ]
    );

    let missing_one = sketch(
        vec![
            sketch_node("u-a", "Alpha"),
            sketch_node("u-b", "Beta"),
            sketch_node("u-c", "Gamma"),
        ],
        vec![
            sketch_edge("u-e1", "u-a", "u-b", "drives"),
            sketch_edge("u-e3", "u-c", "u-a", "feeds back"),
            sketch_edge("u-e4", "u-a", "u-a", "self"),
        ],
    );
    let partial = compare_sketch(&missing_one, &reference).expect("valid comparison");
    assert_eq!(partial.summary.missing_links, 1);
    assert_eq!(partial.clean_reconstruction.edges.len(), 4);
    assert_eq!(
        partial.clean_reconstruction.edges[1].corrections[0].kind,
        MisconceptionKind::MissingLink
    );
    assert_eq!(
        partial.clean_reconstruction.edges[2].to, "bp-a",
        "cycle edge must remain"
    );
}

#[test]
fn label_normalization_and_aliases_match_conservatively() {
    assert_eq!(
        normalize_label("  Translation-Initiation!! "),
        "translation initiation"
    );
    assert_eq!(normalize_label("T→P"), "t p");
    assert_eq!(normalize_label("β-catenin"), "β catenin");

    let mut first = projection_node(
        "bp-ti",
        "Translation Initiation",
        EpistemicStatus::Demonstrated,
    );
    first.aliases = vec!["TI".to_string(), "translation-start".to_string()];
    let second = projection_node("bp-ribosome", "Ribosome", EpistemicStatus::Demonstrated);
    let mut link = projection_edge(
        "bp-e1",
        "bp-ti",
        "bp-ribosome",
        "drives",
        EpistemicStatus::Demonstrated,
    );
    link.aliases = vec!["activates".to_string()];
    let reference = blueprint(vec![first, second], vec![link]);
    let user = sketch(
        vec![sketch_node("u-ti", "ti"), sketch_node("u-r", "RIBOSOME.")],
        vec![sketch_edge("u-e1", "u-ti", "u-r", "ACTIVATES")],
    );
    let overlay = compare_sketch(&user, &reference).expect("valid comparison");
    assert_eq!(overlay.summary.aligned_nodes, 2);
    assert_eq!(overlay.summary.aligned_edges, 1);

    let mut first_alias = projection_node(
        "bp-ti",
        "Translation Initiation",
        EpistemicStatus::Demonstrated,
    );
    first_alias.aliases = vec!["TI".to_string()];
    let mut second_alias = projection_node(
        "bp-translation",
        "Translation",
        EpistemicStatus::Demonstrated,
    );
    second_alias.aliases = vec!["TI".to_string()];
    let ambiguous = blueprint(vec![first_alias, second_alias], Vec::new());
    let ambiguous_sketch = sketch(vec![sketch_node("u-ti", "TI")], Vec::new());
    let result = compare_sketch(&ambiguous_sketch, &ambiguous).expect("valid comparison");
    assert_eq!(result.summary.missing_core_concepts, 2);
    assert_eq!(result.summary.unsupported_node_additions, 1);
    assert_eq!(
        result.node_findings[0].classification,
        NodeClassification::MissingCoreConcept
    );
    assert_eq!(
        result.node_findings[1].classification,
        NodeClassification::MissingCoreConcept
    );
    assert_eq!(
        result.node_findings[2].classification,
        NodeClassification::UnsupportedAddition
    );
}

#[test]
fn sketch_payload_and_bounds_are_rejected() {
    let valid = sketch(vec![sketch_node("u-a", "Alpha")], Vec::new());
    let json = serde_json::to_string(&valid).unwrap();
    assert_eq!(decode_sketch_json(&json).unwrap(), valid);
    assert_eq!(UserSketchModel::decode_json(&json).unwrap(), valid);

    let unknown = r#"{"schemaVersion":1,"nodes":[],"edges":[],"extra":true}"#;
    assert_eq!(decode_sketch_json(unknown), Err(SketchError::Schema));

    let nested_unknown = serde_json::json!({
        "schemaVersion": SKETCH_VERSION,
        "nodes": [{
            "id": "u-a",
            "label": "Alpha",
            "extra": "nope"
        }],
        "edges": []
    });
    assert_eq!(
        decode_sketch_json(&nested_unknown.to_string()),
        Err(SketchError::Schema)
    );

    let wrong_version = serde_json::json!({
        "schemaVersion": SKETCH_VERSION + 1,
        "nodes": [],
        "edges": []
    });
    assert_eq!(
        decode_sketch_json(&wrong_version.to_string()),
        Err(SketchError::Version)
    );

    let oversized = " ".repeat(MAX_SKETCH_JSON_BYTES + 1);
    assert_eq!(decode_sketch_json(&oversized), Err(SketchError::Budget));

    let mut too_many_nodes = valid.clone();
    for index in 0..=MAX_SKETCH_NODES {
        too_many_nodes
            .nodes
            .push(sketch_node(&format!("extra-{index}"), "Extra"));
    }
    assert_eq!(too_many_nodes.validate(), Err(SketchError::Budget));

    let mut too_many_edges = sketch(
        vec![sketch_node("u-a", "Alpha"), sketch_node("u-b", "Beta")],
        Vec::new(),
    );
    for index in 0..=MAX_SKETCH_EDGES {
        too_many_edges
            .edges
            .push(sketch_edge(&format!("e-{index}"), "u-a", "u-b", "links"));
    }
    assert_eq!(too_many_edges.validate(), Err(SketchError::Budget));

    let mut long_id = valid.clone();
    long_id.nodes[0].id = "x".repeat(MAX_ID_CHARS + 1);
    assert_eq!(long_id.validate(), Err(SketchError::Budget));

    let mut long_label = valid.clone();
    long_label.nodes[0].label = "x".repeat(MAX_LABEL_CHARS + 1);
    assert_eq!(long_label.validate(), Err(SketchError::Budget));

    let mut long_note = valid.clone();
    long_note.nodes[0].note = Some("x".repeat(MAX_NOTE_CHARS + 1));
    assert_eq!(long_note.validate(), Err(SketchError::Budget));

    let mut long_title = valid.clone();
    long_title.title = Some("x".repeat(MAX_TITLE_CHARS + 1));
    assert_eq!(long_title.validate(), Err(SketchError::Budget));

    let mut too_many_aliases = valid.clone();
    too_many_aliases.nodes[0].aliases = vec!["alias".to_string(); MAX_ALIASES_PER_ITEM + 1];
    assert_eq!(too_many_aliases.validate(), Err(SketchError::Budget));

    let mut empty_alias = valid.clone();
    empty_alias.nodes[0].aliases = vec!["---".to_string()];
    assert_eq!(empty_alias.validate(), Err(SketchError::InvalidField));

    let mut empty_label = valid.clone();
    empty_label.nodes[0].label = " --- ".to_string();
    assert_eq!(empty_label.validate(), Err(SketchError::InvalidField));

    let mut empty_note = valid.clone();
    empty_note.nodes[0].note = Some("   ".to_string());
    assert_eq!(empty_note.validate(), Err(SketchError::InvalidField));

    let mut duplicate_node = valid.clone();
    duplicate_node.nodes.push(sketch_node("u-a", "Duplicate"));
    assert_eq!(duplicate_node.validate(), Err(SketchError::DuplicateId));

    let mut duplicate_cross = valid.clone();
    duplicate_cross
        .edges
        .push(sketch_edge("u-a", "u-a", "u-a", "self"));
    assert_eq!(duplicate_cross.validate(), Err(SketchError::DuplicateId));

    let mut dangling = valid.clone();
    dangling
        .edges
        .push(sketch_edge("u-e1", "u-a", "missing", "links"));
    assert_eq!(dangling.validate(), Err(SketchError::DanglingEdge));

    let missing_fields = serde_json::json!({"schemaVersion": SKETCH_VERSION});
    assert_eq!(
        decode_sketch_json(&missing_fields.to_string()),
        Err(SketchError::Schema)
    );
}

#[test]
fn projection_validation_and_compare_errors_are_typed() {
    let mut wrong_version =
        simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    wrong_version.schema_version = PROJECTION_VERSION + 1;
    assert_eq!(wrong_version.validate(), Err(ProjectionError::Version));

    let mut duplicate = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    duplicate.nodes[1].id = duplicate.nodes[0].id.clone();
    assert_eq!(duplicate.validate(), Err(ProjectionError::DuplicateId));

    let mut dangling = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    dangling.edges[0].to = "missing".to_string();
    assert_eq!(dangling.validate(), Err(ProjectionError::DanglingEdge));

    let mut no_anchor = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    no_anchor.nodes[0].source_anchors.clear();
    assert_eq!(no_anchor.validate(), Err(ProjectionError::InvalidAnchor));

    let mut bad_page = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    bad_page.nodes[0].source_anchors[0].page = 0;
    assert_eq!(bad_page.validate(), Err(ProjectionError::InvalidAnchor));

    let mut bad_range = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    bad_range.nodes[0].source_anchors[0].range = [5, 5];
    assert_eq!(bad_range.validate(), Err(ProjectionError::InvalidAnchor));

    let mut long_quote = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    long_quote.nodes[0].source_anchors[0].quote = Some("x".repeat(MAX_ANCHOR_QUOTE_CHARS + 1));
    assert_eq!(long_quote.validate(), Err(ProjectionError::Budget));

    let mut too_many_anchors =
        simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    too_many_anchors.nodes[0].source_anchors =
        vec![anchor(1, 0, 1, "span"); MAX_ANCHORS_PER_ITEM + 1];
    assert_eq!(too_many_anchors.validate(), Err(ProjectionError::Budget));

    let mut too_many_nodes =
        simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    for index in 0..=MAX_PROJECTION_NODES {
        too_many_nodes.nodes.push(projection_node(
            &format!("extra-{index}"),
            "Extra",
            EpistemicStatus::Demonstrated,
        ));
    }
    assert_eq!(too_many_nodes.validate(), Err(ProjectionError::Budget));

    let mut too_many_edges =
        simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    for index in 0..=MAX_PROJECTION_EDGES {
        too_many_edges.edges.push(projection_edge(
            &format!("extra-e-{index}"),
            "bp-a",
            "bp-b",
            "links",
            EpistemicStatus::Demonstrated,
        ));
    }
    assert_eq!(too_many_edges.validate(), Err(ProjectionError::Budget));

    let mut empty_edition =
        simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    empty_edition.edition_id = "  ".to_string();
    assert_eq!(empty_edition.validate(), Err(ProjectionError::InvalidField));

    let mut invalid_sketch = sketch(vec![sketch_node("u-a", "Alpha")], Vec::new());
    invalid_sketch.schema_version = SKETCH_VERSION + 1;
    let reference = simple_pair(EpistemicStatus::Demonstrated, EpistemicStatus::Demonstrated);
    assert_eq!(
        compare_sketch(&invalid_sketch, &reference),
        Err(CritiqueError::Sketch(SketchError::Version))
    );

    let valid_sketch = sketch(
        vec![sketch_node("u-a", "Alpha"), sketch_node("u-b", "Beta")],
        Vec::new(),
    );
    let invalid_reference = wrong_version;
    assert_eq!(
        compare_sketch(&valid_sketch, &invalid_reference),
        Err(CritiqueError::Blueprint(ProjectionError::Version))
    );
}

#[test]
fn inputs_are_not_mutated_by_comparison() {
    let reference = simple_pair(EpistemicStatus::Inference, EpistemicStatus::Hypothesis);
    let user = sketch(
        vec![
            sketch_node("u-a", "Alpha"),
            sketch_node("u-b", "Beta"),
            sketch_node("u-extra", "Extra"),
        ],
        vec![sketch_edge("u-e1", "u-b", "u-a", "activates")],
    );
    let reference_before = reference.clone();
    let user_before = user.clone();

    let mut overlay = CritiqueEngine
        .compare(&user, &reference)
        .expect("valid comparison");
    assert_eq!(reference, reference_before);
    assert_eq!(user, user_before);

    overlay.clean_reconstruction.nodes[0].label = "Changed".to_string();
    overlay.clean_reconstruction.edges[0].from = "changed".to_string();
    overlay.clean_reconstruction.resolved_misconceptions.clear();
    assert_eq!(reference, reference_before);
    assert_eq!(user, user_before);
    assert_eq!(reference.nodes[0].label, "Alpha");
    assert_eq!(reference.edges[0].from, "bp-a");
}
