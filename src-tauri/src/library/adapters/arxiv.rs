//! arXiv identifier handling and PDF import provenance (F01, D-004).
//!
//! Owned by the `feat/t04-arxiv-adapter` build. Contract in
//! [docs/t04-adapters.md](../../../docs/t04-adapters.md).
//!
//! - Pure, deterministic identifier parsing. No network, no AI, no coercion.
//! - An arXiv PDF imports through the existing Poppler PDF path; this module
//!   contributes provenance (`origin` = canonical abs URL, `revision` =
//!   version) and eligibility observations.
//! - LaTeX source bundles are out of T04 scope: record an observation when
//!   one may exist; preserve the immutable PDF. Never extract `.tar.gz`.

use super::Parsed;
use std::path::Path;

/// A parsed, normalised arXiv identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The bare identifier, e.g. `2605.27365` or `math/0706123`.
    pub id: String,
    /// The declared version suffix, e.g. `v2`. None when the input named none.
    pub version: Option<String>,
    /// Canonical `https://arxiv.org/abs/<id>` URL.
    pub canonical: String,
}

/// Parse an arXiv identifier or arXiv URL into a canonical identity.
///
/// Accepts new-style ids (`2605.27365`, `2605.27365v2`), legacy ids
/// (`math/0706123`, `math.GT/0706123`), and `/abs/…` or `/pdf/…` URL forms.
/// Returns None for anything else; a rejection is preferable to a wrong guess.
pub fn parse_id(input: &str) -> Option<Identity> {
    let _ = input;
    None
}

/// Import the immutable arXiv PDF at `source` with arXiv provenance.
pub async fn parse(source: &Path, identity: &Identity) -> super::Result<Parsed> {
    let _ = (source, identity);
    Err(super::unsupported(
        "The arXiv adapter is being built. Import the PDF directly for now.",
    ))
}
