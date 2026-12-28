use crate::composition::{Evidence, SourcePage, VerificationError};

/// Derive the exact quote for a one-based page and zero-based, half-open word
/// range in the immutable baseline IR. Invalid pages or ranges fail closed.
pub fn derive_quote(
    source: &[SourcePage],
    page: u32,
    range: [u32; 2],
) -> Result<String, VerificationError> {
    if page == 0 {
        return Err(VerificationError::Anchor);
    }
    let source_page = source
        .iter()
        .find(|candidate| candidate.page == page)
        .ok_or(VerificationError::Anchor)?;
    let [start, end] = range;
    if start >= end {
        return Err(VerificationError::Anchor);
    }
    let start = start as usize;
    let end = end as usize;
    if end > source_page.words.len() {
        return Err(VerificationError::Anchor);
    }
    Ok(source_page.words[start..end].join(" "))
}

/// Verify that an evidence anchor resolves in the immutable IR and that the
/// supplied quote matches exactly the derived source span.
pub fn validate_evidence(
    source: &[SourcePage],
    evidence: &Evidence,
) -> Result<(), VerificationError> {
    let derived = derive_quote(source, evidence.page, evidence.range)?;
    if derived != evidence.quote {
        return Err(VerificationError::Quote);
    }
    Ok(())
}
