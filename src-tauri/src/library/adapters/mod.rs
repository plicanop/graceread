//! One import seam for every V1 source format (F01, D-004).
//!
//! Adapters turn immutable source bytes into the canonical baseline IR
//! ([`Parsed`]) with zero network access and zero AI involvement. Enrichment
//! and composition happen later, only under an explicit authorisation (F02).
//! The contract lives in [docs/t04-adapters.md](../../../docs/t04-adapters.md).

pub mod arxiv;
pub mod epub;
pub mod markdown;
pub mod web;

use super::{
    Result,
    ir::{Page, Word},
};
use serde::{Deserialize, Serialize};

/// Shared limits for every non-PDF adapter. PDF keeps its own constant.
pub const MAX_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_PAGES: u32 = 5_000;

/// A supported source format. The extension of the immutable stored copy
/// follows, so a stored source is always recoverable byte-for-byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Pdf,
    Epub,
    Markdown,
    Html,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Epub => "epub",
            Format::Markdown => "md",
            Format::Html => "html",
        }
    }

    /// The stored source-format name, distinct from the file extension.
    pub fn as_str(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Epub => "epub",
            Format::Markdown => "markdown",
            Format::Html => "html",
        }
    }
}

/// Declared origin of an import. Recorded beside the immutable source,
/// separate from epistemic status (F05), and never invented by a model.
#[derive(Debug, Default, Serialize)]
pub struct Provenance {
    /// Canonical origin, e.g. an arXiv abs URL. None for a plain local file.
    pub origin: Option<String>,
    /// Declared revision, e.g. an arXiv `v2` or an EPUB identifier.
    pub revision: Option<String>,
}

/// A cleanly separable unit offered for single-chapter composition (F03).
#[derive(Debug, Deserialize, Serialize)]
pub struct Chapter {
    pub title: String,
    /// One-based first page of the chapter in the baseline IR.
    pub first_page: u32,
    pub page_count: u32,
}

/// Deterministic eligibility triage. Computed locally from the parsed IR
/// alone; no model participates and none of this gates direct reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Triage {
    /// An independent work within the composition budget.
    Full,
    /// A longer work whose cleanly separable chapters may be composed.
    Chapters,
    /// Long or degraded work: direct reading, with the reason recorded.
    Deferred,
}

/// An untriaged work stays direct-reading. Nothing defaults to composition.
impl Default for Triage {
    fn default() -> Self {
        Triage::Deferred
    }
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Eligibility {
    pub triage: Triage,
    pub chapters: Vec<Chapter>,
    /// Honest limits observed at import. Surfaced, never hidden or faked.
    pub observations: Vec<String>,
}

/// The baseline IR shared by every format. The same `Page` model the PDF
/// path stores today, so search, anchors, quotes and notes work unchanged.
pub struct Parsed {
    pub title: Option<String>,
    pub pages: Vec<Page>,
    pub eligibility: Eligibility,
    pub provenance: Provenance,
}

/// Words of linear text carry no layout rectangle. A zero rectangle is
/// explicit "position unknown", never an invented location (F05).
pub const UNLOCATED: [f32; 4] = [0.0, 0.0, 0.0, 0.0];

/// Split linear text into words in reading order. The word index is the
/// anchor space, exactly as for PDF.
pub fn linear_words(text: &str) -> Vec<Word> {
    text.split_whitespace()
        .map(|token| Word {
            text: token.to_string(),
            rect: UNLOCATED,
        })
        .collect()
}

/// The shared sparse heuristic from the PDF adapter: fewer than twelve
/// alphanumeric characters is a page without usable text.
pub fn is_sparse(words: &[Word]) -> bool {
    words
        .iter()
        .flat_map(|w| w.text.chars())
        .filter(|c| c.is_alphanumeric())
        .take(12)
        .count()
        < 12
}

/// Local sniffing only. Bytes win over names; Markdown is identified by
/// extension because it is plain text. Returns None when no format fits.
pub fn detect(name: &str, bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"%PDF-") {
        return Some(Format::Pdf);
    }
    if is_epub(bytes) {
        return Some(Format::Epub);
    }
    // The OCF mimetype record is exactly "application/epub+zip", stored
    // uncompressed as the first zip entry, so it sits at a fixed offset.
    let head = &bytes[..bytes.len().min(1024)];
    // A bounded prefix may end inside a UTF-8 character. Only inspect the
    // opening signature here. The adapter validates the full input.
    let prefix = String::from_utf8_lossy(head);
    let lower = prefix
        .trim_start_matches('\u{feff}')
        .trim_start()
        .to_ascii_lowercase();
    if lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || lower.starts_with("<?xml")
    {
        return Some(Format::Html);
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".md") || lower.ends_with(".markdown") {
        return Some(Format::Markdown);
    }
    None
}

/// An EPUB 3 OCF container must open with an uncompressed `mimetype` record.
fn is_epub(bytes: &[u8]) -> bool {
    // 30-byte local file header + "mimetype" (8) + the 20-byte payload.
    bytes.len() >= 58
        && &bytes[..4] == b"PK\x03\x04"
        && &bytes[30..38] == b"mimetype"
        && &bytes[38..58] == b"application/epub+zip"
}

/// The V1 composition word budget for a full work (F03). A heuristic pending
/// O-03 calibration; direct reading never depends on it.
pub const COMPOSE_WORD_BUDGET: usize = 30_000;

/// Deterministic eligibility triage (F03). Computed locally from the parsed
/// IR alone. `chapters` are the adapter's cleanly separable candidates;
/// an adapter must only offer chapters that have their own heading and
/// carry text. Never call this with invented data or model output.
pub fn triage(mut chapters: Vec<Chapter>, pages: &[Page]) -> Eligibility {
    let total: usize = pages.iter().map(|p| p.words.len()).sum();
    let text_pages = pages.iter().filter(|p| !p.sparse).count();
    let half = pages.len().div_ceil(2);
    let mut observations = Vec::new();
    if total == 0 {
        observations.push("No extractable text was found for composition.".into());
        return Eligibility {
            triage: Triage::Deferred,
            chapters: Vec::new(),
            observations,
        };
    }
    let workable = total <= COMPOSE_WORD_BUDGET && text_pages >= half;
    if !workable && total > COMPOSE_WORD_BUDGET {
        observations.push(format!(
            "The work has about {total} words, beyond the single-pass composition budget."
        ));
    }
    if !workable && text_pages < half {
        observations.push(
            "Fewer than half the sections carry readable text; composition would work from fragments.".into(),
        );
    }
    // A short independent work composes in full. A long work with cleanly
    // separable chapters offers those chapters. Anything else defers.
    chapters.retain(|c| c.page_count > 0 && c.first_page >= 1);
    let (triage, offered) = if workable {
        (Triage::Full, Vec::new())
    } else if chapters.is_empty() {
        (Triage::Deferred, Vec::new())
    } else {
        (Triage::Chapters, chapters)
    };
    Eligibility {
        triage,
        chapters: offered,
        observations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_discriminates_the_four_formats_without_guessing() {
        assert_eq!(detect("paper.md", b"%PDF-1.4 rest"), Some(Format::Pdf));
        assert_eq!(detect("a.zip", b"PK\x03\x04truncated"), None);
        let mut epub = Vec::new();
        epub.extend_from_slice(b"PK\x03\x04");
        epub.extend_from_slice(&[0u8; 26]);
        epub.extend_from_slice(b"mimetypeapplication/epub+zip");
        assert_eq!(detect("book.epub", &epub), Some(Format::Epub));
        assert_eq!(
            detect("page.html", b"  <!DOCTYPE html><html>"),
            Some(Format::Html)
        );
        assert_eq!(
            detect("essay.html", b"<?xml version=\"1.0\"?>\n<!DOCTYPE html>"),
            Some(Format::Html)
        );
        assert_eq!(detect("notes.MD", b"# Title"), Some(Format::Markdown));
        assert_eq!(detect("plain.txt", b"just text"), None);
    }

    #[test]
    fn linear_words_preserve_order_and_carry_no_invented_positions() {
        let words = linear_words("  Derivation of  ∂L/∂W  follows.  ");
        assert_eq!(words.len(), 4);
        assert_eq!(words[2].text, "∂L/∂W");
        assert!(words.iter().all(|w| w.rect == UNLOCATED));
        assert!(is_sparse(&words[3..]));
        assert!(!is_sparse(&words));
    }

    #[test]
    fn formats_map_to_stored_extensions() {
        assert_eq!(Format::Epub.extension(), "epub");
        assert_eq!(Format::Markdown.extension(), "md");
        assert_eq!(Format::Html.extension(), "html");
        assert_eq!(Format::Pdf.extension(), "pdf");
    }

    fn page(words: usize) -> Page {
        let text = "word ".repeat(words);
        Page {
            words: linear_words(&text),
            sparse: false,
            transcription: None,
        }
    }

    #[test]
    fn triage_is_deterministic_and_never_defaults_to_composition() {
        // A short, text-bearing work composes in full.
        let short = triage(Vec::new(), &[page(400), page(400)]);
        assert_eq!(short.triage, Triage::Full);
        assert!(short.chapters.is_empty());
        // A long work without separable chapters stays direct reading.
        let long_pages: Vec<Page> = (0..40).map(|_| page(2_000)).collect();
        let deferred = triage(Vec::new(), &long_pages);
        assert_eq!(deferred.triage, Triage::Deferred);
        assert!(deferred.observations.len() == 1);
        // The same work with cleanly separable chapters offers them.
        let chapters = vec![
            Chapter {
                title: "One".into(),
                first_page: 1,
                page_count: 20,
            },
            Chapter {
                title: "Two".into(),
                first_page: 21,
                page_count: 20,
            },
        ];
        let offered = triage(chapters, &long_pages);
        assert_eq!(offered.triage, Triage::Chapters);
        assert_eq!(offered.chapters.len(), 2);
        // A textless input defers with the reason recorded.
        let empty = triage(
            Vec::new(),
            &[Page {
                words: Vec::new(),
                sparse: true,
                transcription: None,
            }],
        );
        assert_eq!(empty.triage, Triage::Deferred);
        assert_eq!(empty.observations.len(), 1);
    }
}
