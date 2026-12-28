//! Clean static web essay adapter (F01, D-004).
//!
//! Owned by the `feat/t04-markdown-web-adapter` build. Contract in
//! [docs/t04-adapters.md](../../../docs/t04-adapters.md).
//!
//! - HTML via `scraper`/html5ever (maintained, standards-correct, MIT).
//!   Reading order is document order.
//! - `script`, `style`, `noscript` and `iframe` markup is stripped and
//!   recorded as eligibility observations. Nothing is ever executed.
//! - Structured math is preserved: `<script type="math/tex">` content
//!   (MathJax forms used by the pinned Olah essay) becomes inline words.
//! - The T04 import unit is a pinned, offline static HTML snapshot. No
//!   network fetch, no JS, no live assets: remote images are recorded as
//!   missing-asset observations and the browser overlay stays in T11.

use super::Parsed;
use std::path::Path;

/// Parse a static HTML snapshot into the baseline IR.
pub async fn parse(source: &Path) -> super::Result<Parsed> {
    let _ = source;
    Err(super::unsupported(
        "The web essay adapter is being built. Use another format for now.",
    ))
}
