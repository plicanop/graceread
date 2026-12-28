//! Markdown adapter (F01, D-004).
//!
//! Owned by the `feat/t04-markdown-web-adapter` build. Contract in
//! [docs/t04-adapters.md](../../../docs/t04-adapters.md).
//!
//! - CommonMark via `pulldown-cmark` (pure Rust, MIT). Top-level headings
//!   split the document into baseline pages; a preamble before the first
//!   heading is its own page.
//! - Code fences and inline code become ordinary words; tables linearise;
//!   `$…$`/`$$…$$` math survives as literal text with an observation.
//! - Zero network, zero AI, bounded parsing.

use super::Parsed;
use std::path::Path;

/// Parse a Markdown document into the baseline IR.
pub async fn parse(source: &Path) -> super::Result<Parsed> {
    let _ = source;
    Err(super::unsupported(
        "The Markdown adapter is being built. Use another format for now.",
    ))
}
