use super::*;
use test_support::sample;
use verification::Verifier;

fn verify(candidate: &Blueprint) -> Result<(), VerificationError> {
    Verifier.verify(
        candidate,
        &[SourcePage {
            page: 1,
            words: "Heat expands metal"
                .split_whitespace()
                .map(String::from)
                .collect(),
        }],
    )
}

#[test]
fn accepts_supported_blueprint_and_rejects_unknown_fields() {
    let mut wire = serde_json::to_value(sample()).unwrap();
    assert_eq!(wire["schemaVersion"], 1);
    assert_eq!(wire["beats"][0]["claimIds"][0], "c");
    wire["beats"][0]["script"] = true.into();
    assert!(serde_json::from_value::<Blueprint>(wire).is_err());
    assert_eq!(verify(&sample()), Ok(()));
}
#[test]
fn rejects_fabricated_quote() {
    let mut b = sample();
    b.claims[0].evidence[0].quote = "Heat contracts metal".into();
    assert_eq!(verify(&b), Err(VerificationError::Quote));
}
#[test]
fn rejects_contradiction_even_with_exact_quote() {
    let mut b = sample();
    b.claims[0].text = "Heat contracts metal".into();
    assert_eq!(verify(&b), Err(VerificationError::Unsupported));
}
#[test]
fn rejects_dangling_edge() {
    let mut b = sample();
    b.edges[0].to = "absent".into();
    assert_eq!(verify(&b), Err(VerificationError::Dangling));
}
#[test]
fn rejects_executable_prose() {
    let mut b = sample();
    b.beats[0].prose = "<script>alert(1)</script>".into();
    assert_eq!(verify(&b), Err(VerificationError::Executable));
}

#[test]
fn normalizes_deepseek_think_blocks_and_markdown_fences() {
    let plain = r#"{"title":"Thermal expansion","nodes":[]}"#;
    assert_eq!(normalize_json_output(plain), plain);
    assert_eq!(
        normalize_json_output("<think>plan first</think>\n```json\n{\"verified\":true}\n```"),
        r#"{"verified":true}"#
    );
    assert_eq!(
        normalize_json_output("```JSON\n<THINK>plan</THINK>\n{\"verified\":true}\n```\n"),
        r#"{"verified":true}"#
    );
    assert_eq!(
        normalize_json_output(
            "Here is the requested object:\n```json\n{\"verified\":true}\n```\nDone."
        ),
        r#"{"verified":true}"#
    );
    assert_eq!(
        normalize_json_output("Thinking...\n{\"text\":\"a } brace in a string\"}\nThanks"),
        r#"{"text":"a } brace in a string"}"#
    );
    assert_eq!(normalize_json_output("<think>unclosed {"), "");
    assert_eq!(
        normalize_json_output("{\"text\":\"<think>inside</think>\"}"),
        "{\"text\":\"<think>inside</think>\"}"
    );
}
