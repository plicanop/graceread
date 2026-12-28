//! Deterministic semantic-support and epistemic-status checks.
//!
//! A matching quotation alone is insufficient: the claim must also be
//! supported by its cited spans. Without a live model, this module uses
//! conservative lexical entailment (stemmed content tokens, negation parity
//! and contradiction pairs), so unsupported or contradictory statements fail
//! closed and the reader receives a verified fallback instead.

use crate::composition::{Claim, Origin, Status, VerificationError};

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "of", "to", "in", "on", "at", "by", "for", "with", "from",
    "into", "than", "then", "that", "this", "these", "those", "it", "its", "is", "are", "was",
    "were", "be", "been", "being", "as", "so", "such", "can", "may", "might", "could", "will",
    "would", "should", "does", "do", "did", "has", "have", "had", "there", "their", "they", "we",
    "our", "which", "who", "whom", "what", "when", "where", "why", "how", "also", "both", "each",
    "any", "all", "some", "via", "per", "s", "t", "d", "m", "re", "ve", "ll",
];

const NEGATIONS: &[&str] = &[
    "not", "no", "never", "none", "neither", "nor", "without", "cannot",
];

const CONTRADICTIONS: &[(&str, &str)] = &[
    ("expand", "contract"),
    ("increase", "decrease"),
    ("rise", "fall"),
    ("higher", "lower"),
    ("more", "less"),
    ("always", "never"),
    ("possible", "impossible"),
    ("allow", "prevent"),
    ("cause", "prevent"),
    ("enable", "disable"),
    ("positive", "negative"),
    ("support", "refute"),
    ("raises", "lowers"),
    ("enhances", "removes"),
];

const HEDGES: &[&str] = &[
    "may",
    "might",
    "could",
    "possibly",
    "likely",
    "probably",
    "suggest",
    "suggests",
    "suggested",
    "hypothesis",
    "hypotheses",
    "hypothesize",
    "appears",
    "appear",
    "seems",
    "seem",
    "uncertain",
    "uncertainty",
    "estimate",
    "estimated",
    "approximately",
    "roughly",
    "potential",
    "potentially",
    "propose",
    "proposes",
    "proposed",
    "predict",
    "predicts",
    "predicted",
    "speculate",
    "speculates",
];

pub fn tokenize(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_lowercase())
        .collect()
}

fn stem(word: &str) -> String {
    let mut stemmed = word.to_string();
    if stemmed.len() > 4 && stemmed.ends_with("ies") {
        stemmed.truncate(stemmed.len() - 3);
        stemmed.push('y');
    } else if stemmed.len() > 4 && stemmed.ends_with("ing") {
        stemmed.truncate(stemmed.len() - 3);
    } else if (stemmed.len() > 3 && stemmed.ends_with("ed"))
        || (stemmed.len() > 4
            && (stemmed.ends_with("ches")
                || stemmed.ends_with("shes")
                || stemmed.ends_with("sses")
                || stemmed.ends_with("xes")
                || stemmed.ends_with("zes")))
    {
        stemmed.truncate(stemmed.len() - 2);
    } else if stemmed.len() > 3 && stemmed.ends_with('s') && !stemmed.ends_with("ss") {
        stemmed.truncate(stemmed.len() - 1);
    }
    if stemmed.len() > 4 && stemmed.ends_with('e') {
        stemmed.truncate(stemmed.len() - 1);
    }
    stemmed
}

fn is_stopword(word: &str) -> bool {
    STOPWORDS.contains(&word)
}

fn is_negation(word: &str) -> bool {
    NEGATIONS.contains(&word)
}

fn contains_hedge(text: &str) -> bool {
    tokenize(text)
        .iter()
        .any(|token| HEDGES.contains(&token.as_str()))
}

/// Deterministic claim support against the union of cited source spans.
pub fn claim_supported(claim_text: &str, evidence_quotes: &[String]) -> bool {
    if claim_text.trim().is_empty() || evidence_quotes.is_empty() {
        return false;
    }
    let claim_tokens = tokenize(claim_text);
    let evidence_tokens: Vec<String> = evidence_quotes
        .iter()
        .flat_map(|quote| tokenize(quote))
        .collect();
    if evidence_tokens.is_empty() {
        return false;
    }

    let claim_negations = claim_tokens
        .iter()
        .filter(|token| is_negation(token))
        .count();
    let evidence_negations = evidence_tokens
        .iter()
        .filter(|token| is_negation(token))
        .count();
    if claim_negations % 2 != evidence_negations % 2 {
        return false;
    }

    let evidence_stems: Vec<String> = evidence_tokens.iter().map(|token| stem(token)).collect();
    let evidence_set: std::collections::HashSet<&str> =
        evidence_stems.iter().map(String::as_str).collect();

    let claim_content: Vec<String> = claim_tokens
        .iter()
        .filter(|token| !is_stopword(token))
        .map(|token| stem(token))
        .collect();
    if claim_content.is_empty() {
        return false;
    }
    if claim_content
        .iter()
        .any(|token| !evidence_set.contains(token.as_str()))
    {
        return false;
    }

    for (left, right) in CONTRADICTIONS {
        let left = stem(left);
        let right = stem(right);
        let claim_has_left = claim_content.iter().any(|token| token == &left);
        let claim_has_right = claim_content.iter().any(|token| token == &right);
        let evidence_has_left = evidence_set.contains(left.as_str());
        let evidence_has_right = evidence_set.contains(right.as_str());
        if (claim_has_left && evidence_has_right && !evidence_has_left)
            || (claim_has_right && evidence_has_left && !evidence_has_right)
        {
            return false;
        }
    }
    true
}

/// Reject unjustified certainty when demonstrated claims are hedged in the
/// source or asserted as commentary, while preserving every valid status.
pub fn validate_status(claim: &Claim, evidence_quotes: &[String]) -> Result<(), VerificationError> {
    if claim.status == Status::Demonstrated {
        if claim.origin == Origin::Commentary {
            return Err(VerificationError::Status);
        }
        if contains_hedge(&claim.text) || evidence_quotes.iter().any(|quote| contains_hedge(quote))
        {
            return Err(VerificationError::Status);
        }
    }
    Ok(())
}
