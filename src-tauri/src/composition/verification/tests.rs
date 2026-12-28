use super::fallback::{FallbackPlan, FallbackRepresentation};
use super::*;
use crate::composition::test_support::sample;
use crate::composition::{Evidence, Origin, SourcePage, Status, VerificationError, VisualKind};
use serde::Deserialize;

const FIXTURES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tests/evaluation/t07/fixtures.json"
));

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FixtureFile {
    schema_version: u32,
    works: Vec<WorkFixture>,
    held_out: Vec<WorkFixture>,
    adversarial: AdversarialFixture,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkFixture {
    id: String,
    category: String,
    source: Vec<PageFixture>,
    expected_cycle_edges: usize,
    baseline: CandidateFixture,
    multipass: CandidateFixture,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageFixture {
    page: u32,
    words: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CandidateFixture {
    expected_error: Option<VerificationError>,
    blueprint: Blueprint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdversarialFixture {
    source: Vec<PageFixture>,
    base: Blueprint,
    cases: Vec<AdversarialCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdversarialCase {
    id: String,
    kind: String,
    expected_error: VerificationError,
    raw: Option<String>,
    candidate: Option<Blueprint>,
}

fn pages(fixture: &[PageFixture]) -> Vec<SourcePage> {
    fixture
        .iter()
        .map(|page| SourcePage {
            page: page.page,
            words: page.words.clone(),
        })
        .collect()
}

fn fixture_file() -> FixtureFile {
    serde_json::from_str(FIXTURES).expect("fixtures must decode")
}

fn one_page(words: &str) -> Vec<SourcePage> {
    vec![SourcePage {
        page: 1,
        words: words.split_whitespace().map(String::from).collect(),
    }]
}

#[test]
fn fixtures_cover_named_works_held_out_and_adversarial_inputs() {
    let fixture = fixture_file();
    assert_eq!(fixture.schema_version, 1);
    let ids: Vec<&str> = fixture.works.iter().map(|work| work.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "bitcoin",
            "locateanything",
            "ligo",
            "circadian",
            "navier-stokes",
            "olah"
        ]
    );
    assert!(
        fixture
            .works
            .iter()
            .all(|work| work.category == "benchmark")
    );
    assert!(!fixture.held_out.is_empty());
    assert!(
        fixture
            .held_out
            .iter()
            .all(|work| work.category == "held-out" && !ids.contains(&work.id.as_str()))
    );
    assert!(fixture.adversarial.cases.len() >= 12);
}

#[test]
fn baseline_and_multipass_fixtures_match_expected_comparison() {
    let fixture = fixture_file();
    for work in fixture.works.iter().chain(fixture.held_out.iter()) {
        let source = pages(&work.source);
        let expected = work
            .baseline
            .expected_error
            .expect("baseline fixture must fail verification");
        let before = work.multipass.blueprint.clone();
        assert_eq!(
            verify_blueprint(&work.baseline.blueprint, &source),
            Err(expected),
            "baseline {}",
            work.id
        );
        assert_eq!(
            verify_blueprint(&work.multipass.blueprint, &source),
            Ok(()),
            "multipass {}",
            work.id
        );
        // Verification is read-only and never rewrites epistemic status.
        assert_eq!(work.multipass.blueprint, before);
        let baseline = assess(&work.baseline.blueprint, &source);
        let multipass = assess(&work.multipass.blueprint, &source);
        assert_eq!(baseline.result, Err(expected));
        assert_eq!(multipass.result, Ok(()));
        assert_eq!(
            multipass.metrics.cyclic_edges, work.expected_cycle_edges,
            "cycles {}",
            work.id
        );
        assert_eq!(
            multipass.metrics.supported_claims, multipass.metrics.claims,
            "supported claims {}",
            work.id
        );
        assert!(
            multipass.metrics.supported_claims > baseline.metrics.supported_claims,
            "multipass should improve supported claims for {}",
            work.id
        );
        if expected == VerificationError::Unsupported {
            assert!(
                baseline.metrics.supported_claims < baseline.metrics.claims,
                "baseline should contain unsupported claims for {}",
                work.id
            );
        }
    }
}

#[test]
fn adversarial_fixtures_fail_with_exact_error_codes() {
    let fixture = fixture_file();
    let source = pages(&fixture.adversarial.source);
    assert_eq!(verify_blueprint(&fixture.adversarial.base, &source), Ok(()));
    let base_json = serde_json::to_string(&fixture.adversarial.base).unwrap();
    assert_eq!(
        verify_json(&base_json, &source),
        Ok(fixture.adversarial.base.clone())
    );
    for case in &fixture.adversarial.cases {
        match case.kind.as_str() {
            "raw" => {
                let raw = case.raw.as_deref().expect("raw case needs JSON");
                assert_eq!(
                    decode_blueprint(raw),
                    Err(case.expected_error),
                    "{}",
                    case.id
                );
            }
            "blueprint" => {
                let candidate = case
                    .candidate
                    .as_ref()
                    .expect("blueprint case needs candidate");
                assert_eq!(
                    verify_blueprint(candidate, &source),
                    Err(case.expected_error),
                    "{}",
                    case.id
                );
            }
            other => panic!("unknown adversarial kind {other}"),
        }
    }
}

#[test]
fn strict_decode_rejects_unknown_fields_and_bad_versions() {
    let fixture = fixture_file();
    let source = pages(&fixture.adversarial.source);
    let mut wire = serde_json::to_value(&fixture.adversarial.base).unwrap();
    assert_eq!(wire["schemaVersion"], 1);
    wire["beats"][0]["script"] = true.into();
    assert_eq!(
        decode_blueprint(&serde_json::to_string(&wire).unwrap()),
        Err(VerificationError::Schema)
    );
    let mut version = serde_json::to_value(&fixture.adversarial.base).unwrap();
    version["schemaVersion"] = 2.into();
    assert_eq!(
        decode_blueprint(&serde_json::to_string(&version).unwrap()),
        Err(VerificationError::Version)
    );
    assert_eq!(decode_blueprint("not json"), Err(VerificationError::Schema));
    assert_eq!(decode_blueprint("[]"), Err(VerificationError::Schema));
    assert_eq!(decode_blueprint("{}"), Err(VerificationError::Schema));
    assert_eq!(
        decode_blueprint(&" ".repeat(MAX_JSON_BYTES + 1)),
        Err(VerificationError::Budget)
    );
    // A typed blueprint with a newer version is rejected by the verifier too.
    let mut typed = fixture.adversarial.base.clone();
    typed.schema_version = 2;
    assert_eq!(
        verify_blueprint(&typed, &source),
        Err(VerificationError::Version)
    );
}

#[test]
fn anchor_and_quote_derivation_follow_immutable_ir() {
    let source = one_page("Heat expands metal");
    assert_eq!(
        anchor::derive_quote(&source, 1, [0, 3]).unwrap(),
        "Heat expands metal"
    );
    assert_eq!(anchor::derive_quote(&source, 1, [1, 2]).unwrap(), "expands");
    for (page, range) in [
        (0, [0, 1]),
        (2, [0, 1]),
        (1, [2, 2]),
        (1, [0, 4]),
        (1, [3, 1]),
    ] {
        assert_eq!(
            anchor::derive_quote(&source, page, range),
            Err(VerificationError::Anchor)
        );
    }
    let valid = Evidence {
        page: 1,
        range: [1, 2],
        quote: "expands".into(),
    };
    assert_eq!(anchor::validate_evidence(&source, &valid), Ok(()));
    let mut fabricated = valid.clone();
    fabricated.quote = "contracts".into();
    assert_eq!(
        anchor::validate_evidence(&source, &fabricated),
        Err(VerificationError::Quote)
    );
}

#[test]
fn duplicate_dangling_and_budget_checks_fail_closed() {
    let source = one_page("Heat expands metal");
    let mut duplicate = sample();
    duplicate.visuals[0].id = "c".into();
    assert_eq!(
        verify_blueprint(&duplicate, &source),
        Err(VerificationError::Duplicate)
    );

    let mut dangling_visual = sample();
    dangling_visual.visuals[0].node_ids.push("Water".into());
    assert_eq!(
        verify_blueprint(&dangling_visual, &source),
        Err(VerificationError::Dangling)
    );

    let mut dangling_visual_ref = sample();
    dangling_visual_ref.beats[0].visual_id = Some("missing".into());
    assert_eq!(
        verify_blueprint(&dangling_visual_ref, &source),
        Err(VerificationError::Dangling)
    );

    let mut oversized = sample();
    let template = oversized.nodes[0].clone();
    for index in 0..=MAX_NODES {
        let mut node = template.clone();
        node.id = format!("n{index}");
        oversized.nodes.push(node);
    }
    assert_eq!(
        verify_blueprint(&oversized, &source),
        Err(VerificationError::Budget)
    );

    let mut long_title = sample();
    long_title.title = "x".repeat(MAX_TITLE_CHARS + 1);
    assert_eq!(
        verify_blueprint(&long_title, &source),
        Err(VerificationError::Budget)
    );
}

#[test]
fn executable_content_is_rejected_across_fields() {
    let source = one_page("Heat expands metal");
    let mutations: [fn(&mut Blueprint); 5] = [
        |b| b.title = "<b>Thermal</b>".into(),
        |b| b.nodes[0].label = "<img src=x onerror=alert(1)>".into(),
        |b| b.claims[0].text = "Heat expands metal <script>".into(),
        |b| b.visuals[0].caption = "![x](https://example.invalid/x.png)".into(),
        |b| b.beats[0].prose = "Heat expands metal javascript:alert(1)".into(),
    ];
    for mutate in mutations {
        let mut candidate = sample();
        mutate(&mut candidate);
        assert_eq!(
            verify_blueprint(&candidate, &source),
            Err(VerificationError::Executable)
        );
    }
}

#[test]
fn all_epistemic_statuses_are_preserved_and_overclaiming_is_rejected() {
    let source = one_page("Heat expands metal");
    for status in [
        Status::Demonstrated,
        Status::Asserted,
        Status::Inference,
        Status::Interpretation,
        Status::Hypothesis,
        Status::Uncertain,
    ] {
        let mut candidate = sample();
        candidate.claims[0].status = status;
        candidate.claims[0].origin = Origin::Source;
        let before = candidate.clone();
        assert_eq!(verify_blueprint(&candidate, &source), Ok(()));
        assert_eq!(candidate, before);
    }

    let mut commentary_demonstrated = sample();
    commentary_demonstrated.claims[0].status = Status::Demonstrated;
    commentary_demonstrated.claims[0].origin = Origin::Commentary;
    assert_eq!(
        verify_blueprint(&commentary_demonstrated, &source),
        Err(VerificationError::Status)
    );

    let mut hedged_demonstrated = sample();
    hedged_demonstrated.claims[0].status = Status::Demonstrated;
    hedged_demonstrated.claims[0].text = "Heat may expand metal".into();
    assert_eq!(
        verify_blueprint(&hedged_demonstrated, &source),
        Err(VerificationError::Status)
    );
}

#[test]
fn mismatch_between_claim_and_evidence_is_not_excused_by_quote() {
    let source = one_page("Heat expands metal");
    let mut negation = sample();
    negation.claims[0].text = "Heat does not expand metal".into();
    assert_eq!(
        verify_blueprint(&negation, &source),
        Err(VerificationError::Unsupported)
    );
    let mut missing_evidence = sample();
    missing_evidence.claims[0].evidence.clear();
    assert_eq!(
        verify_blueprint(&missing_evidence, &source),
        Err(VerificationError::Unsupported)
    );
}

#[test]
fn fallback_prefers_source_figure_then_simple_view_then_text_then_gap() {
    let source = one_page("Heat expands metal");

    let mut figure = sample();
    figure.visuals[0].kind = VisualKind::SourceFigure;
    figure.claims[0].text = "Heat contracts metal".into();
    let plan = Verifier
        .verify_with_fallback(&figure, &source)
        .expect_err("invalid claim must fail");
    assert_eq!(plan.error, VerificationError::Unsupported);
    match plan.representation {
        FallbackRepresentation::SourceFigure {
            visual_id,
            caption,
            evidence,
        } => {
            assert_eq!(visual_id, "v");
            assert_eq!(caption, "Heat expands metal");
            assert_eq!(evidence.quote, "Heat expands metal");
        }
        other => panic!("expected source figure fallback, got {other:?}"),
    }

    let mut simple = sample();
    simple.claims[0].text = "Heat contracts metal".into();
    let plan = Verifier
        .verify_with_fallback(&simple, &source)
        .expect_err("invalid claim must fail");
    assert_eq!(plan.error, VerificationError::Unsupported);
    assert!(plan.unresolved.contains(&"claim:c".to_string()));
    match plan.representation {
        FallbackRepresentation::SimplerView { node_ids, edges } => {
            assert_eq!(node_ids, ["Heat", "Metal"]);
            assert!(edges.is_empty());
        }
        other => panic!("expected simpler view fallback, got {other:?}"),
    }

    let mut text_only = sample();
    for node in &mut text_only.nodes {
        node.evidence.range = [0, 99];
    }
    let plan = Verifier
        .verify_with_fallback(&text_only, &source)
        .expect_err("invalid node evidence must fail");
    assert_eq!(plan.error, VerificationError::Anchor);
    match plan.representation {
        FallbackRepresentation::Text { evidence } => {
            assert_eq!(evidence.quote, "Heat expands metal");
        }
        other => panic!("expected text fallback, got {other:?}"),
    }

    let mut gap = sample();
    for evidence in gap
        .nodes
        .iter_mut()
        .map(|node| &mut node.evidence)
        .chain(
            gap.claims
                .iter_mut()
                .flat_map(|claim| claim.evidence.iter_mut()),
        )
        .chain(
            gap.visuals
                .iter_mut()
                .flat_map(|visual| visual.evidence.iter_mut()),
        )
    {
        evidence.page = 99;
    }
    let plan: FallbackPlan = Verifier
        .verify_with_fallback(&gap, &source)
        .expect_err("invalid evidence must fail");
    assert_eq!(plan.error, VerificationError::Anchor);
    assert!(matches!(
        plan.representation,
        FallbackRepresentation::UnresolvedGap { .. }
    ));
}
