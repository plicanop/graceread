//! Deterministic local anchor repair and safe pruning for real-model output.
//!
//! Models frequently miscount zero-based word ranges on long PDF pages while
//! quoting an exact sentence. This module aligns an evidence record against
//! the actual stored words of the authorised page only. It never invents a
//! quotation: every accepted span is sliced from the immutable source page
//! and then re-checked by the strict verifier. Claims, edges, visuals and
//! beats that cannot be grounded are pruned individually; the pipeline fails
//! only when no grounded structure remains.

use crate::composition::verification::{anchor, support};
use crate::composition::{Beat, Blueprint, Claim, Edge, Evidence, Node, Pass, SourcePage, Visual};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RepairOutcome {
    pub pruned_nodes: usize,
    pub pruned_edges: usize,
    pub pruned_claims: usize,
    pub pruned_visuals: usize,
    pub pruned_beats: usize,
}

fn bounded_id(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max
}

fn normalized_tokens(words: &[String]) -> Vec<(usize, String)> {
    let mut tokens = Vec::new();
    for (word_index, word) in words.iter().enumerate() {
        for token in support::tokenize(word) {
            tokens.push((word_index, token));
        }
    }
    tokens
}

fn find_token_span(words: &[String], text: &str) -> Option<(usize, usize)> {
    let needle = support::tokenize(text);
    if needle.is_empty() {
        return None;
    }
    let haystack = normalized_tokens(words);
    if needle.len() > haystack.len() {
        return None;
    }
    for start in 0..=haystack.len() - needle.len() {
        let matches = haystack[start..start + needle.len()]
            .iter()
            .zip(&needle)
            .all(|((_, token), expected)| token == expected);
        if matches {
            let start_word = haystack[start].0;
            let end_word = haystack[start + needle.len() - 1].0 + 1;
            return Some((start_word, end_word));
        }
    }
    None
}

fn find_claim_span(words: &[String], claim_text: &str) -> Option<(usize, usize)> {
    find_token_span(words, claim_text).or_else(|| support::claim_support_window(claim_text, words))
}

fn repair_evidence(evidence: &mut Evidence, source: &[SourcePage], hint: Option<&str>) -> bool {
    if evidence.page == 0 {
        return false;
    }
    let Some(page) = source.iter().find(|page| page.page == evidence.page) else {
        return false;
    };
    let words = &page.words;
    if words.is_empty() {
        return false;
    }
    if anchor::validate_evidence(source, evidence).is_ok() {
        return true;
    }

    if !evidence.quote.trim().is_empty()
        && let Some((start, end)) = find_token_span(words, &evidence.quote)
    {
        let quote = words[start..end].join(" ");
        if quote.len() <= super::MAX_QUOTE_BYTES {
            evidence.range = [start as u32, end as u32];
            evidence.quote = quote;
            if anchor::validate_evidence(source, evidence).is_ok() {
                return true;
            }
        }
    }

    let len = words.len();
    let [raw_start, raw_end] = evidence.range;
    let candidate_ranges = [
        (raw_start as usize, raw_end as usize),
        (
            raw_start.saturating_sub(1) as usize,
            raw_end.saturating_sub(1) as usize,
        ),
        (raw_start.saturating_sub(1) as usize, raw_end as usize),
    ];
    for (start, end) in candidate_ranges {
        if start >= len {
            continue;
        }
        let end = end.min(len);
        if start >= end {
            continue;
        }
        let candidate = words[start..end].join(" ");
        if candidate.len() > super::MAX_QUOTE_BYTES {
            continue;
        }
        if candidate == evidence.quote
            || hint.is_some_and(|hint| {
                support::claim_supported(hint, std::slice::from_ref(&candidate))
            })
        {
            evidence.range = [start as u32, end as u32];
            evidence.quote = candidate;
            if anchor::validate_evidence(source, evidence).is_ok() {
                return true;
            }
        }
    }

    if let Some(hint) = hint
        && let Some((start, end)) = find_claim_span(words, hint)
    {
        let candidate = words[start..end].join(" ");
        if candidate.len() <= super::MAX_QUOTE_BYTES
            && support::claim_supported(hint, std::slice::from_ref(&candidate))
        {
            evidence.range = [start as u32, end as u32];
            evidence.quote = candidate;
            if anchor::validate_evidence(source, evidence).is_ok() {
                return true;
            }
        }
    }

    let clamped_start = (raw_start as usize).min(len);
    let clamped_end = (raw_end as usize).min(len);
    if clamped_start < clamped_end {
        let candidate = words[clamped_start..clamped_end].join(" ");
        if candidate.len() <= super::MAX_QUOTE_BYTES
            && (hint.is_none()
                || hint.is_some_and(|hint| {
                    support::claim_supported(hint, std::slice::from_ref(&candidate))
                }))
        {
            evidence.range = [clamped_start as u32, clamped_end as u32];
            evidence.quote = candidate;
            return anchor::validate_evidence(source, evidence).is_ok();
        }
    }
    false
}

fn repair_nodes(
    draft: &mut Blueprint,
    source: &[SourcePage],
    outcome: &mut RepairOutcome,
) -> HashSet<String> {
    let mut ids = HashSet::new();
    let mut nodes: Vec<Node> = Vec::new();
    for mut node in draft.nodes.drain(..) {
        let valid = bounded_id(&node.id, super::MAX_ID_BYTES)
            && !node.label.trim().is_empty()
            && node.label.len() <= super::MAX_LABEL_BYTES
            && repair_evidence(&mut node.evidence, source, None)
            && node.evidence.quote.len() <= super::MAX_QUOTE_BYTES;
        if valid && ids.insert(node.id.clone()) {
            nodes.push(node);
        } else {
            outcome.pruned_nodes += 1;
        }
    }
    draft.nodes = nodes;
    ids
}

fn repair_claims(
    draft: &mut Blueprint,
    source: &[SourcePage],
    outcome: &mut RepairOutcome,
) -> HashSet<String> {
    let mut ids = HashSet::new();
    let mut claims: Vec<Claim> = Vec::new();
    for mut claim in draft.claims.drain(..) {
        let mut valid = bounded_id(&claim.id, super::MAX_ID_BYTES)
            && !claim.text.trim().is_empty()
            && claim.text.len() <= super::MAX_TEXT_BYTES;
        if valid {
            let mut repaired = Vec::new();
            for mut evidence in claim.evidence.drain(..) {
                if repair_evidence(&mut evidence, source, Some(&claim.text))
                    && evidence.quote.len() <= super::MAX_QUOTE_BYTES
                {
                    repaired.push(evidence);
                }
            }
            claim.evidence = repaired;
            if claim.evidence.is_empty() {
                valid = false;
            } else {
                let quotes: Option<Vec<String>> = claim
                    .evidence
                    .iter()
                    .map(|evidence| anchor::derive_quote(source, evidence.page, evidence.range))
                    .collect::<Result<Vec<_>, _>>()
                    .ok();
                match quotes {
                    Some(quotes) => {
                        if !support::claim_supported(&claim.text, &quotes)
                            || support::validate_status(&claim, &quotes).is_err()
                        {
                            valid = false;
                        }
                    }
                    None => valid = false,
                }
            }
        }
        if valid && ids.insert(claim.id.clone()) {
            claims.push(claim);
        } else {
            outcome.pruned_claims += 1;
        }
    }
    draft.claims = claims;
    ids
}

fn repair_visuals(
    draft: &mut Blueprint,
    source: &[SourcePage],
    node_ids: &HashSet<String>,
    outcome: &mut RepairOutcome,
) -> HashSet<String> {
    let mut ids = HashSet::new();
    let mut visuals: Vec<Visual> = Vec::new();
    for mut visual in draft.visuals.drain(..) {
        let mut valid = bounded_id(&visual.id, super::MAX_ID_BYTES)
            && !visual.caption.trim().is_empty()
            && visual.caption.len() <= super::MAX_LABEL_BYTES;
        visual.node_ids.retain(|id| node_ids.contains(id));
        if valid {
            let had_evidence = !visual.evidence.is_empty();
            let mut repaired = Vec::new();
            for mut evidence in visual.evidence.drain(..) {
                if repair_evidence(&mut evidence, source, None)
                    && evidence.quote.len() <= super::MAX_QUOTE_BYTES
                {
                    repaired.push(evidence);
                }
            }
            visual.evidence = repaired;
            if had_evidence && visual.evidence.is_empty() {
                valid = false;
            }
        }
        if valid && ids.insert(visual.id.clone()) {
            visuals.push(visual);
        } else {
            outcome.pruned_visuals += 1;
        }
    }
    draft.visuals = visuals;
    ids
}

fn repair_edges(
    draft: &mut Blueprint,
    node_ids: &HashSet<String>,
    claim_ids: &HashSet<String>,
    claims_settled: bool,
    outcome: &mut RepairOutcome,
) {
    let mut seen = HashSet::new();
    let mut edges: Vec<Edge> = Vec::new();
    for edge in draft.edges.drain(..) {
        let valid = bounded_id(&edge.from, super::MAX_ID_BYTES)
            && bounded_id(&edge.to, super::MAX_ID_BYTES)
            && !edge.label.trim().is_empty()
            && edge.label.len() <= super::MAX_LABEL_BYTES
            && bounded_id(&edge.claim_id, super::MAX_ID_BYTES)
            && node_ids.contains(&edge.from)
            && node_ids.contains(&edge.to)
            && (!claims_settled || claim_ids.contains(&edge.claim_id))
            && seen.insert((
                edge.from.clone(),
                edge.to.clone(),
                edge.label.clone(),
                edge.claim_id.clone(),
            ));
        if valid {
            edges.push(edge);
        } else {
            outcome.pruned_edges += 1;
        }
    }
    draft.edges = edges;
}

fn repair_beats(
    draft: &mut Blueprint,
    node_ids: &HashSet<String>,
    claim_ids: &HashSet<String>,
    visual_ids: &HashSet<String>,
    outcome: &mut RepairOutcome,
) {
    let mut ids = HashSet::new();
    let mut beats: Vec<Beat> = Vec::new();
    for mut beat in draft.beats.drain(..) {
        let mut valid = bounded_id(&beat.id, super::MAX_ID_BYTES)
            && !beat.prose.trim().is_empty()
            && beat.prose.len() <= super::MAX_TEXT_BYTES;
        let had_references =
            !beat.claim_ids.is_empty() || !beat.node_ids.is_empty() || beat.visual_id.is_some();
        beat.claim_ids.retain(|id| claim_ids.contains(id));
        beat.node_ids.retain(|id| node_ids.contains(id));
        if beat
            .visual_id
            .as_ref()
            .is_some_and(|id| !visual_ids.contains(id))
        {
            beat.visual_id = None;
        }
        if had_references
            && beat.claim_ids.is_empty()
            && beat.node_ids.is_empty()
            && beat.visual_id.is_none()
        {
            valid = false;
        }
        if valid && ids.insert(beat.id.clone()) {
            beats.push(beat);
        } else {
            outcome.pruned_beats += 1;
        }
    }
    draft.beats = beats;
}

pub(crate) fn repair_draft(
    draft: &mut Blueprint,
    source: &[SourcePage],
    pass: Pass,
) -> RepairOutcome {
    let mut outcome = RepairOutcome::default();
    let node_ids = repair_nodes(draft, source, &mut outcome);
    let claim_ids = repair_claims(draft, source, &mut outcome);
    let visual_ids = repair_visuals(draft, source, &node_ids, &mut outcome);
    let claims_settled = matches!(
        pass,
        Pass::Evidence | Pass::Visuals | Pass::Narrative | Pass::Verification
    );
    repair_edges(draft, &node_ids, &claim_ids, claims_settled, &mut outcome);
    if matches!(pass, Pass::Narrative | Pass::Verification) || !draft.beats.is_empty() {
        repair_beats(draft, &node_ids, &claim_ids, &visual_ids, &mut outcome);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::BlueprintVerifier;
    use crate::composition::test_support::sample;
    use crate::composition::verification::Verifier;
    use crate::composition::{Origin, Status, VerificationError, VisualKind};

    fn page(words: &str) -> Vec<SourcePage> {
        vec![SourcePage {
            page: 1,
            words: words.split_whitespace().map(String::from).collect(),
        }]
    }

    #[test]
    fn aligns_slightly_off_word_range_against_actual_page_words() {
        let source = page("Heat expands metal when warmed in air");
        let mut evidence = Evidence {
            page: 1,
            range: [1, 9],
            quote: "Heat expands metal".into(),
        };
        assert!(repair_evidence(&mut evidence, &source, None));
        assert_eq!(evidence.range, [0, 3]);
        assert_eq!(evidence.quote, "Heat expands metal");
        assert_eq!(anchor::validate_evidence(&source, &evidence), Ok(()));

        let mut one_based = Evidence {
            page: 1,
            range: [4, 5],
            quote: "when".into(),
        };
        assert!(repair_evidence(&mut one_based, &source, None));
        assert_eq!(one_based.quote, "when");
        assert_eq!(anchor::validate_evidence(&source, &one_based), Ok(()));
    }

    #[test]
    fn aligns_claim_text_on_authorized_page_when_quote_is_missing() {
        let source = page("Heat expands metal when warmed in air");
        let mut evidence = Evidence {
            page: 1,
            range: [0, 0],
            quote: String::new(),
        };
        assert!(repair_evidence(
            &mut evidence,
            &source,
            Some("Heat expands metal")
        ));
        assert_eq!(evidence.quote, "Heat expands metal");
        assert_eq!(evidence.range, [0, 3]);
    }

    #[test]
    fn prunes_one_bad_claim_and_edge_while_keeping_valid_grounded_beats() {
        let source = page("Heat expands metal");
        let mut blueprint = sample();
        let mut bad_claim = blueprint.claims[0].clone();
        bad_claim.id = "bad".into();
        bad_claim.text = "Metal contracts on cooling".into();
        bad_claim.evidence[0].quote = "Metal contracts on cooling".into();
        bad_claim.evidence[0].range = [90, 95];
        blueprint.claims.push(bad_claim);
        let mut bad_edge = blueprint.edges[0].clone();
        bad_edge.label = "contracts".into();
        bad_edge.claim_id = "bad".into();
        blueprint.edges.push(bad_edge);
        let mut bad_beat = blueprint.beats[0].clone();
        bad_beat.id = "bad-beat".into();
        bad_beat.claim_ids = vec!["bad".into()];
        bad_beat.visual_id = None;
        bad_beat.node_ids.clear();
        blueprint.beats.push(bad_beat);

        let outcome = repair_draft(&mut blueprint, &source, Pass::Verification);
        assert_eq!(outcome.pruned_claims, 1);
        assert_eq!(outcome.pruned_edges, 1);
        assert_eq!(outcome.pruned_beats, 1);
        assert_eq!(blueprint.claims.len(), 1);
        assert_eq!(blueprint.claims[0].id, "c");
        assert_eq!(blueprint.edges.len(), 1);
        assert_eq!(blueprint.edges[0].claim_id, "c");
        assert_eq!(blueprint.beats.len(), 1);
        assert_eq!(blueprint.beats[0].id, "b");
        assert_eq!(Verifier.verify(&blueprint, &source), Ok(()));
    }

    #[test]
    fn keeps_enum_grounding_after_pruning_bad_claim_only() {
        let source = page("Heat expands metal");
        let mut blueprint = sample();
        let mut bad = blueprint.claims[0].clone();
        bad.id = "missing-page".into();
        bad.evidence[0].page = 99;
        blueprint.claims.push(bad);
        let outcome = repair_draft(&mut blueprint, &source, Pass::Verification);
        assert_eq!(outcome.pruned_claims, 1);
        assert_eq!(blueprint.claims.len(), 1);
        assert_eq!(blueprint.claims[0].origin, Origin::Source);
        assert_eq!(blueprint.claims[0].status, Status::Asserted);
        assert_eq!(blueprint.visuals[0].kind, VisualKind::Topology);
    }

    #[test]
    fn verifier_still_rejects_unrepaired_fabricated_quote() {
        let source = page("Heat expands metal");
        let mut blueprint = sample();
        blueprint.claims[0].evidence[0].quote = "Heat contracts metal".into();
        assert_eq!(
            Verifier.verify(&blueprint, &source),
            Err(VerificationError::Quote)
        );
    }
}
