#[allow(dead_code, unused_imports)]
#[path = "../src/kept/mod.rs"]
mod kept;

use std::collections::BTreeMap;

use kept::{
    ConflictReason, ConflictResolution, DiffClassification, EpistemicStatus,
    ExcalidrawSceneSnapshot, ExternalCitation, KeepCard, KeepDecision, KeptCandidate, KeptError,
    KeptItem, KeptKind, KnownGroundLedger, MAX_KEEP_CARD_CANDIDATES, MAX_KEPT_BODY_CHARS,
    MAX_SAFE_JSON_INTEGER, MAX_SCENE_BYTES, Provenance, WordRange, diff_known_ground,
    project_kept_item_to_excalidraw,
};
use serde_json::{Value, json};

fn provenance(document_id: &str) -> Provenance {
    Provenance {
        document_id: document_id.to_string(),
        edition_id: Some("ed-1".to_string()),
        beat_id: Some("beat-3".to_string()),
        source_page: Some(4),
        word_range: Some(WordRange { start: 10, end: 24 }),
        citation: None,
    }
}

fn candidate(id: &str, status: EpistemicStatus) -> KeptCandidate {
    KeptCandidate {
        id: id.to_string(),
        kind: KeptKind::Explanation,
        title: format!("Title {id}"),
        body: format!("Body for {id}"),
        provenance: provenance("doc-1"),
        epistemic_status: status,
    }
}

fn item(id: &str, status: EpistemicStatus) -> KeptItem {
    candidate(id, status).into_item()
}

fn rect(value: &Value) -> (f64, f64, f64, f64) {
    (
        value["x"].as_f64().expect("x"),
        value["y"].as_f64().expect("y"),
        value["width"].as_f64().expect("width"),
        value["height"].as_f64().expect("height"),
    )
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

#[test]
fn keep_card_enforces_three_candidate_limit_and_unique_ids() {
    let three = vec![
        candidate("cand-1", EpistemicStatus::Asserted),
        candidate("cand-2", EpistemicStatus::Inferred),
        candidate("cand-3", EpistemicStatus::Hypothetical),
    ];
    let card = KeepCard::new(three.clone()).expect("three candidates are allowed");
    assert_eq!(card.len(), MAX_KEEP_CARD_CANDIDATES);
    assert!(!card.is_empty());

    let mut four = three;
    four.push(candidate("cand-4", EpistemicStatus::Asserted));
    assert_eq!(
        KeepCard::new(four).unwrap_err(),
        KeptError::TooManyCandidates { count: 4, max: 3 }
    );

    let duplicate = vec![
        candidate("same", EpistemicStatus::Asserted),
        candidate("same", EpistemicStatus::Inferred),
    ];
    assert_eq!(
        KeepCard::new(duplicate).unwrap_err(),
        KeptError::DuplicateCandidateId("same".to_string())
    );
}

#[test]
fn keep_card_requires_explicit_keep_or_discard_choice() {
    let card = KeepCard::new(vec![
        candidate("cand-1", EpistemicStatus::Hypothetical),
        candidate("cand-2", EpistemicStatus::Asserted),
        candidate("cand-3", EpistemicStatus::Reconstructed),
    ])
    .expect("valid card");

    let discarded = card
        .review(&KeepDecision::DiscardSession)
        .expect("discard succeeds");
    assert!(discarded.kept.is_empty());
    assert_eq!(discarded.discarded_ids, vec!["cand-1", "cand-2", "cand-3"]);

    let kept = card
        .review(&KeepDecision::KeepSelected(vec![
            "cand-3".to_string(),
            "cand-1".to_string(),
        ]))
        .expect("explicit selection succeeds");
    assert_eq!(
        kept.kept
            .iter()
            .map(|kept| kept.id.as_str())
            .collect::<Vec<_>>(),
        vec!["cand-1", "cand-3"]
    );
    assert_eq!(kept.discarded_ids, vec!["cand-2"]);
    assert_eq!(kept.kept[0].epistemic_status, EpistemicStatus::Hypothetical);
    assert_eq!(
        kept.kept[1].epistemic_status,
        EpistemicStatus::Reconstructed
    );

    let kept_none = card
        .review(&KeepDecision::KeepSelected(Vec::new()))
        .expect("keeping none is explicit and allowed");
    assert!(kept_none.kept.is_empty());

    assert_eq!(
        card.review(&KeepDecision::KeepSelected(vec!["missing".to_string()]))
            .unwrap_err(),
        KeptError::UnknownSelectedId("missing".to_string())
    );
    assert_eq!(
        card.review(&KeepDecision::KeepSelected(vec![
            "cand-1".to_string(),
            "cand-1".to_string(),
        ]))
        .unwrap_err(),
        KeptError::DuplicateSelectedId("cand-1".to_string())
    );
}

#[test]
fn candidate_validation_bounds_fields_and_never_changes_status() {
    let mut empty_title = candidate("cand-1", EpistemicStatus::Inferred);
    empty_title.title = "   ".to_string();
    assert!(matches!(
        empty_title.validate(),
        Err(KeptError::InvalidField { field: "title", .. })
    ));

    let mut huge_body = candidate("cand-1", EpistemicStatus::Inferred);
    huge_body.body = "x".repeat(MAX_KEPT_BODY_CHARS + 1);
    assert!(matches!(
        huge_body.validate(),
        Err(KeptError::InvalidField { field: "body", .. })
    ));

    let mut bad_range = candidate("cand-1", EpistemicStatus::Inferred);
    bad_range.provenance.word_range = Some(WordRange { start: 0, end: 2 });
    assert_eq!(
        bad_range.validate().unwrap_err(),
        KeptError::InvalidWordRange
    );

    let mut range_without_page = candidate("cand-1", EpistemicStatus::Inferred);
    range_without_page.provenance.source_page = None;
    assert!(matches!(
        range_without_page.validate(),
        Err(KeptError::InvalidField {
            field: "word_range",
            ..
        })
    ));

    let mut bad_url = candidate("cand-1", EpistemicStatus::Inferred);
    bad_url.provenance.citation = Some(ExternalCitation {
        url: "ftp://example.org/paper".to_string(),
        date: "2026-12-29".to_string(),
    });
    assert!(matches!(
        bad_url.validate(),
        Err(KeptError::InvalidField {
            field: "citation.url",
            ..
        })
    ));

    let mut bad_date = candidate("cand-1", EpistemicStatus::Inferred);
    bad_date.provenance.citation = Some(ExternalCitation {
        url: "https://example.org/paper".to_string(),
        date: "2026-13-40".to_string(),
    });
    assert_eq!(
        bad_date.validate().unwrap_err(),
        KeptError::InvalidCitationDate
    );

    let mut valid_citation = candidate("cand-1", EpistemicStatus::Hypothetical);
    valid_citation.provenance.citation = Some(ExternalCitation {
        url: "https://example.org/paper".to_string(),
        date: "2026-12-29".to_string(),
    });
    valid_citation.validate().expect("valid citation");
    assert_eq!(
        valid_citation.epistemic_status,
        EpistemicStatus::Hypothetical
    );

    let mut script_body = candidate("cand-1", EpistemicStatus::Inferred);
    script_body.body = "<script>alert(1)</script>".to_string();
    assert!(matches!(
        script_body.validate(),
        Err(KeptError::InvalidField { field: "body", .. })
    ));
}

#[test]
fn known_ground_diff_classifies_add_refine_and_contradict_deterministically() {
    let existing = item("kept-1", EpistemicStatus::Asserted);
    let mut refined = existing.clone();
    refined.body = "Refined explanation".to_string();
    let added = item("kept-2", EpistemicStatus::Inferred);
    let mut promoted = existing.clone();
    promoted.epistemic_status = EpistemicStatus::Demonstrated;

    let ledger = KnownGroundLedger::new(vec![existing.clone()]).expect("valid ledger");
    let proposed = vec![added.clone(), refined.clone()];
    let diff = diff_known_ground(&ledger, &proposed).expect("diff succeeds");
    assert_eq!(diff.entries.len(), 2);
    assert!(matches!(
        diff.entries[0].classification,
        DiffClassification::Added
    ));
    assert!(matches!(
        &diff.entries[1].classification,
        DiffClassification::Refined { previous } if previous == &existing
    ));
    assert_eq!(diff, diff_known_ground(&ledger, &proposed).unwrap());

    let promoted_diff = diff_known_ground(&ledger, std::slice::from_ref(&promoted))
        .expect("promotion diff succeeds");
    match &promoted_diff.entries[0].classification {
        DiffClassification::ContradictsExisting {
            existing: matched,
            reasons,
        } => {
            assert_eq!(matched, &existing);
            assert!(reasons.contains(&ConflictReason::EpistemicPromotion {
                from: EpistemicStatus::Asserted,
                to: EpistemicStatus::Demonstrated,
            }));
        }
        other => panic!("unexpected classification: {other:?}"),
    }
    assert_eq!(
        promoted_diff,
        diff_known_ground(&ledger, &[promoted]).unwrap()
    );
    assert_eq!(ledger.items, vec![existing]);
    assert!(ledger.revisions.is_empty());
}

#[test]
fn known_ground_identity_mismatch_and_natural_key_refinement() {
    let existing = KeptItem {
        id: "kept-1".to_string(),
        kind: KeptKind::Explanation,
        title: "Shared Title".to_string(),
        body: "Original body".to_string(),
        provenance: provenance("doc-1"),
        epistemic_status: EpistemicStatus::Asserted,
    };
    let ledger = KnownGroundLedger::new(vec![existing.clone()]).expect("valid ledger");

    let mut changed_kind = existing.clone();
    changed_kind.kind = KeptKind::Critique;
    let diff = ledger.diff(&[changed_kind]).expect("diff");
    match &diff.entries[0].classification {
        DiffClassification::ContradictsExisting { reasons, .. } => {
            assert!(reasons.contains(&ConflictReason::KindChanged));
        }
        other => panic!("unexpected classification: {other:?}"),
    }

    let natural_refinement = KeptItem {
        id: "kept-new".to_string(),
        kind: KeptKind::Explanation,
        title: "  shared   title ".to_string(),
        body: "Updated body".to_string(),
        provenance: provenance("doc-1"),
        epistemic_status: EpistemicStatus::Inferred,
    };
    let diff = ledger
        .diff(std::slice::from_ref(&natural_refinement))
        .expect("diff");
    assert!(matches!(
        &diff.entries[0].classification,
        DiffClassification::Refined { previous } if previous == &existing
    ));

    let mut ledger = ledger;
    let report = ledger.apply(&diff, &BTreeMap::new()).expect("apply");
    assert_eq!(report.refined, 1);
    assert_eq!(ledger.items, vec![natural_refinement.clone()]);
    assert_eq!(ledger.revisions.len(), 1);
    assert_eq!(ledger.revisions[0].previous, existing);
    assert_eq!(ledger.revisions[0].current, natural_refinement);
}

#[test]
fn applying_refinement_preserves_prior_revision_and_conflicts_need_resolution() {
    let existing = item("kept-1", EpistemicStatus::Asserted);
    let mut refined = existing.clone();
    refined.body = "New explanation".to_string();

    let mut ledger = KnownGroundLedger::new(vec![existing.clone()]).expect("valid ledger");
    let diff = ledger.diff(&[refined.clone()]).expect("diff");
    let report = ledger.apply(&diff, &BTreeMap::new()).expect("apply");
    assert_eq!(report.refined, 1);
    assert_eq!(ledger.items, vec![refined.clone()]);
    assert_eq!(ledger.revisions.len(), 1);
    assert_eq!(ledger.revisions[0].previous, existing);
    assert_eq!(ledger.revisions[0].current, refined);

    let mut promoted = existing.clone();
    promoted.body = "Now demonstrated".to_string();
    promoted.epistemic_status = EpistemicStatus::Demonstrated;
    let mut ledger = KnownGroundLedger::new(vec![existing.clone()]).expect("valid ledger");
    let conflict_diff = ledger.diff(&[promoted.clone()]).expect("diff");
    assert!(matches!(
        conflict_diff.entries[0].classification,
        DiffClassification::ContradictsExisting { .. }
    ));

    assert_eq!(
        ledger.apply(&conflict_diff, &BTreeMap::new()).unwrap_err(),
        KeptError::UnresolvedConflict("kept-1".to_string())
    );
    assert_eq!(ledger.items, vec![existing.clone()]);
    assert!(ledger.revisions.is_empty());

    let mut keep_existing = BTreeMap::new();
    keep_existing.insert("kept-1".to_string(), ConflictResolution::KeepExisting);
    let report = ledger.apply(&conflict_diff, &keep_existing).expect("apply");
    assert_eq!(report.kept_existing, 1);
    assert_eq!(ledger.items, vec![existing.clone()]);
    assert!(ledger.revisions.is_empty());

    let mut replace = BTreeMap::new();
    replace.insert(
        "kept-1".to_string(),
        ConflictResolution::ReplaceWithProposed,
    );
    let report = ledger.apply(&conflict_diff, &replace).expect("apply");
    assert_eq!(report.replaced, 1);
    assert_eq!(ledger.items, vec![promoted.clone()]);
    assert_eq!(ledger.revisions.len(), 1);
    assert_eq!(ledger.revisions[0].previous, existing);
    assert_eq!(ledger.revisions[0].current, promoted);

    let mut keep_both = BTreeMap::new();
    keep_both.insert("kept-1".to_string(), ConflictResolution::KeepBoth);
    assert_eq!(
        ledger.apply(&conflict_diff, &keep_both).unwrap_err(),
        KeptError::CannotKeepBothDuplicateId("kept-1".to_string())
    );
    assert_eq!(ledger.items, vec![promoted]);
}

#[test]
fn scene_snapshot_validates_json_shape_version_revision_size_and_security() {
    let app_state = json!({"viewBackgroundColor": "#f7f3e8"});
    let snapshot =
        ExcalidrawSceneSnapshot::new(&json!([]), &app_state).expect("empty scene is valid");
    assert_eq!(snapshot.version, 2);
    assert_eq!(snapshot.revision, 0);
    snapshot.validate().expect("valid snapshot");

    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, "not json".to_string(), app_state.to_string()),
        Err(KeptError::InvalidSceneJson {
            field: "elements_json",
            ..
        })
    ));
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, "{}".to_string(), app_state.to_string()),
        Err(KeptError::InvalidSceneShape(_))
    ));
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, "[]".to_string(), "[]".to_string()),
        Err(KeptError::InvalidSceneShape(_))
    ));
    let malformed = json!([{"id": "a"}]).to_string();
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, malformed, app_state.to_string()),
        Err(KeptError::InvalidSceneShape(_))
    ));

    let script = json!([{
        "id": "text-1",
        "type": "text",
        "x": 0.0,
        "y": 0.0,
        "width": 10.0,
        "height": 10.0,
        "text": "<script>alert(1)</script>"
    }])
    .to_string();
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, script, app_state.to_string()),
        Err(KeptError::UnsafeSceneContent("script tag"))
    ));

    let external_image = json!([{
        "id": "img-1",
        "type": "image",
        "x": 0.0,
        "y": 0.0,
        "width": 10.0,
        "height": 10.0,
        "link": "https://example.org/tracker.png"
    }])
    .to_string();
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, external_image, app_state.to_string()),
        Err(KeptError::UnsafeSceneContent(_))
    ));

    let active_scheme = json!({"viewBackgroundColor": "javascript:alert(1)"}).to_string();
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, "[]".to_string(), active_scheme),
        Err(KeptError::UnsafeSceneContent("active URL scheme"))
    ));

    assert_eq!(
        ExcalidrawSceneSnapshot::from_parts(0, 0, "[]".to_string(), "{}".to_string()).unwrap_err(),
        KeptError::InvalidSceneVersion(0)
    );
    assert_eq!(
        ExcalidrawSceneSnapshot::from_parts(3, 0, "[]".to_string(), "{}".to_string()).unwrap_err(),
        KeptError::InvalidSceneVersion(3)
    );
    assert_eq!(
        ExcalidrawSceneSnapshot::from_parts(
            2,
            MAX_SAFE_JSON_INTEGER + 1,
            "[]".to_string(),
            "{}".to_string()
        )
        .unwrap_err(),
        KeptError::InvalidRevision(MAX_SAFE_JSON_INTEGER + 1)
    );

    let huge = "a".repeat(MAX_SCENE_BYTES);
    let huge_elements = json!([{
        "id": "text-1",
        "type": "text",
        "x": 0.0,
        "y": 0.0,
        "width": 10.0,
        "height": 10.0,
        "text": huge
    }])
    .to_string();
    assert!(matches!(
        ExcalidrawSceneSnapshot::from_parts(2, 0, huge_elements, app_state.to_string()),
        Err(KeptError::SceneTooLarge { .. })
    ));
}

#[test]
fn scene_commit_enforces_optimistic_revision_and_rejects_invalid_updates() {
    let snapshot = ExcalidrawSceneSnapshot::new(&json!([]), &json!({})).expect("initial snapshot");
    let next_elements = json!([{
        "id": "rect-1",
        "type": "rectangle",
        "x": 0.0,
        "y": 0.0,
        "width": 10.0,
        "height": 10.0
    }]);
    let next_state = json!({"viewBackgroundColor": "#f7f3e8"});

    let committed = snapshot
        .commit_values(0, &next_elements, &next_state)
        .expect("revision 0 commits");
    assert_eq!(committed.revision, 1);
    committed.validate().expect("committed snapshot validates");

    assert_eq!(
        committed
            .commit_values(0, &next_elements, &next_state)
            .unwrap_err(),
        KeptError::RevisionConflict {
            expected: 0,
            actual: 1
        }
    );

    let invalid = json!([{"id": "broken"}]);
    assert!(matches!(
        committed.commit_values(1, &invalid, &next_state),
        Err(KeptError::InvalidSceneShape(_))
    ));
    assert_eq!(committed.revision, 1);

    let maxed = ExcalidrawSceneSnapshot::from_parts(
        2,
        MAX_SAFE_JSON_INTEGER,
        "[]".to_string(),
        "{}".to_string(),
    )
    .expect("max safe revision validates");
    assert_eq!(
        maxed
            .commit_values(MAX_SAFE_JSON_INTEGER, &next_elements, &next_state)
            .unwrap_err(),
        KeptError::RevisionOverflow
    );
}

#[test]
fn projection_creates_bound_elements_with_provenance_and_avoids_overlap() {
    let kept = KeptItem {
        id: "kept-7".to_string(),
        kind: KeptKind::Critique,
        title: "Shared critique".to_string(),
        body: "The sketch omits an edge between two components.".to_string(),
        provenance: Provenance {
            document_id: "doc-42".to_string(),
            edition_id: Some("ed-9".to_string()),
            beat_id: Some("beat-12".to_string()),
            source_page: Some(7),
            word_range: Some(WordRange { start: 5, end: 18 }),
            citation: None,
        },
        epistemic_status: EpistemicStatus::Reconstructed,
    };
    let existing = vec![
        json!({
            "id": "existing-1",
            "type": "rectangle",
            "x": 0.0,
            "y": 0.0,
            "width": 360.0,
            "height": 200.0
        }),
        json!({
            "id": "existing-2",
            "type": "rectangle",
            "x": 400.0,
            "y": 0.0,
            "width": 300.0,
            "height": 120.0
        }),
    ];

    let projected = project_kept_item_to_excalidraw(&kept, &existing).expect("projection");
    assert_eq!(projected.len(), 2);
    let container = &projected[0];
    let text = &projected[1];
    assert_eq!(container["type"], "rectangle");
    assert_eq!(text["type"], "text");
    assert_eq!(text["containerId"], container["id"]);

    let bound = container["boundElements"]
        .as_array()
        .expect("boundElements");
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0]["type"], "text");
    assert_eq!(bound[0]["id"], text["id"]);

    for element in &projected {
        let custom = &element["customData"];
        assert_eq!(custom["gracereadKeptId"], "kept-7");
        assert_eq!(custom["documentId"], "doc-42");
        assert_eq!(custom["editionId"], "ed-9");
        assert_eq!(custom["beatId"], "beat-12");
        assert_eq!(custom["epistemicStatus"], "reconstructed");
    }

    let projected_rect = rect(container);
    for element in &existing {
        assert!(
            !overlaps(projected_rect, rect(element)),
            "projected card overlaps an existing element"
        );
    }

    let repeated = project_kept_item_to_excalidraw(&kept, &existing).expect("repeat");
    assert_eq!(projected, repeated);

    let mut scene_elements = existing;
    scene_elements.extend(projected);
    let mut second = kept.clone();
    second.id = "kept-8".to_string();
    second.title = "Another kept item".to_string();
    let second_projected =
        project_kept_item_to_excalidraw(&second, &scene_elements).expect("second projection");
    let second_rect = rect(&second_projected[0]);
    for element in &scene_elements {
        assert!(
            !overlaps(second_rect, rect(element)),
            "second projected card overlaps the scene"
        );
    }

    scene_elements.extend(second_projected);
    let snapshot = ExcalidrawSceneSnapshot::new(
        &Value::Array(scene_elements),
        &json!({"viewBackgroundColor": "#f7f3e8"}),
    )
    .expect("projected scene is valid");
    snapshot.validate().expect("projected snapshot validates");

    let standalone = KeptItem {
        id: "kept-9".to_string(),
        kind: KeptKind::Discovery,
        title: "Standalone discovery".to_string(),
        body: "A local note without an edition beat.".to_string(),
        provenance: Provenance {
            document_id: "doc-standalone".to_string(),
            edition_id: None,
            beat_id: None,
            source_page: None,
            word_range: None,
            citation: None,
        },
        epistemic_status: EpistemicStatus::Hypothetical,
    };
    let standalone_projected =
        project_kept_item_to_excalidraw(&standalone, &[]).expect("standalone projection");
    assert!(standalone_projected[0]["customData"]["editionId"].is_null());
    assert!(standalone_projected[0]["customData"]["beatId"].is_null());
    assert_eq!(
        standalone_projected[0]["customData"]["epistemicStatus"],
        "hypothetical"
    );
}

#[test]
fn foundation_never_mutates_immutable_source_editions() {
    let edition = json!({
        "document_id": "doc-1",
        "edition_id": "ed-1",
        "beats": [{
            "id": "beat-3",
            "prose": "Immutable source prose",
            "figure": "figure-2"
        }],
        "source_digest": "sha256:abc123"
    });
    let before = edition.to_string();

    let card =
        KeepCard::new(vec![candidate("cand-1", EpistemicStatus::Asserted)]).expect("valid card");
    let outcome = card
        .review(&KeepDecision::KeepSelected(vec!["cand-1".to_string()]))
        .expect("explicit keep");
    let mut ledger = KnownGroundLedger::new(Vec::new()).expect("empty ledger");
    let diff = ledger.diff(&outcome.kept).expect("diff");
    let report = ledger.apply(&diff, &BTreeMap::new()).expect("apply");
    assert_eq!(report.added, 1);
    let projected = project_kept_item_to_excalidraw(&outcome.kept[0], &[]).expect("projection");
    let snapshot =
        ExcalidrawSceneSnapshot::new(&Value::Array(projected), &json!({})).expect("snapshot");
    snapshot.validate().expect("snapshot validates");

    assert_eq!(edition.to_string(), before);
    assert_eq!(edition["beats"][0]["prose"], "Immutable source prose");
    assert_eq!(edition["source_digest"], "sha256:abc123");
}
