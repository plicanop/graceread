//! Technical EPUB adapter (F01, D-004).
//!
//! Owned by the `feat/t04-epub-adapter` build. Contract in
//! [docs/t04-adapters.md](../../../docs/t04-adapters.md).
//!
//! - OCF container via the pure-Rust `zip` crate; the `mimetype` record must
//!   be `application/epub+zip`, uncompressed and first.
//! - Reading order is the OPF spine, never directory order. Metadata title
//!   and identifier come from OPF. One spine document = one baseline page.
//! - XHTML chapters are valid XML and parsed with the existing `roxmltree`
//!   (bounded). `script`, `style` and event attributes are discarded; a
//!   scripted widget becomes an eligibility observation, never executed.
//! - MathML stays in the immutable source; the word index records the
//!   observation. Tables linearise in document order.
//! - Zero network, zero AI, bounded in bytes, entry counts and runtime.

use super::Parsed;
use std::path::Path;

/// Parse a technical EPUB into the baseline IR. Rejects damaged or
/// non-conforming containers without touching an existing library.
pub async fn parse(source: &Path) -> super::Result<Parsed> {
    let _ = source;
    Err(super::unsupported(
        "The EPUB adapter is being built. Use another format for now.",
    ))
}
