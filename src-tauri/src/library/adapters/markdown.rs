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

use super::super::{Error, Result, ir::Page};
use super::{Chapter, MAX_BYTES, MAX_PAGES, Parsed, Provenance, is_sparse, linear_words, triage};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::{fs::File, io::Read, path::Path};

const INVALID: Error =
    Error("Could not read this Markdown file. Check that it is complete and readable.");
const TOO_LARGE: Error = Error(
    "This Markdown file exceeds the local reader's processing limits. Try a smaller document.",
);
const TABLE_OBSERVATION: &str = "Tables were linearised into reading order.";
const MATH_OBSERVATION: &str =
    "Mathematical notation is preserved as literal text and is not yet structured.";

struct RawPage {
    text: String,
    heading: Option<String>,
}

struct Draft {
    pages: Vec<RawPage>,
    current: String,
    current_heading: Option<String>,
    capturing: Option<String>,
    title: Option<String>,
    table: bool,
    math: bool,
    depth: usize,
    h1_seen: bool,
    sections: u32,
}

impl Draft {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            current: String::new(),
            current_heading: None,
            capturing: None,
            title: None,
            table: false,
            math: false,
            depth: 0,
            h1_seen: false,
            sections: 0,
        }
    }

    fn has_text(&self) -> bool {
        self.current.split_whitespace().next().is_some()
    }

    fn flush(&mut self) {
        self.pages.push(RawPage {
            text: std::mem::take(&mut self.current),
            heading: self.current_heading.take(),
        });
    }

    fn start_section(&mut self) -> Result<()> {
        if self.h1_seen {
            self.flush();
        } else {
            if self.has_text() {
                self.flush();
            } else {
                self.current.clear();
            }
            self.h1_seen = true;
        }
        if self.sections >= MAX_PAGES {
            return Err(TOO_LARGE);
        }
        self.sections += 1;
        self.current_heading = None;
        self.capturing = Some(String::new());
        Ok(())
    }

    fn finish_heading(&mut self) {
        if let Some(raw) = self.capturing.take() {
            let heading = normalize(&raw);
            if self.title.is_none() && !heading.is_empty() {
                self.title = Some(heading.clone());
            }
            self.current_heading = Some(heading);
        }
    }

    fn push(&mut self, piece: &str) {
        self.current.push_str(piece);
        if let Some(heading) = self.capturing.as_mut() {
            heading.push_str(piece);
        }
    }

    fn separate(&mut self) {
        if !self.current.is_empty() && !ends_in_space(&self.current) {
            self.current.push(' ');
        }
        if let Some(heading) = self.capturing.as_mut()
            && !heading.is_empty()
            && !ends_in_space(heading)
        {
            heading.push(' ');
        }
    }

    fn finish(mut self) -> Parsed {
        if self.h1_seen {
            self.flush();
        } else {
            let text = std::mem::take(&mut self.current);
            self.pages.push(RawPage {
                text,
                heading: None,
            });
        }
        let mut pages = Vec::with_capacity(self.pages.len());
        let mut chapters = Vec::new();
        for (index, raw) in self.pages.into_iter().enumerate() {
            let words = linear_words(&raw.text);
            let sparse = is_sparse(&words);
            if let Some(title) = raw.heading
                && !title.is_empty()
                && !sparse
            {
                chapters.push(Chapter {
                    title,
                    first_page: index as u32 + 1,
                    page_count: 1,
                });
            }
            pages.push(Page {
                words,
                sparse,
                transcription: None,
            });
        }
        let mut eligibility = triage(chapters, &pages);
        if self.table {
            eligibility.observations.push(TABLE_OBSERVATION.to_string());
        }
        if self.math {
            eligibility.observations.push(MATH_OBSERVATION.to_string());
        }
        Parsed {
            title: self.title,
            pages,
            eligibility,
            provenance: Provenance::default(),
        }
    }
}

fn ends_in_space(text: &str) -> bool {
    text.chars().next_back().is_some_and(char::is_whitespace)
}

fn normalize(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(256).collect()
}

fn is_block_tag(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Paragraph
            | Tag::Heading { .. }
            | Tag::BlockQuote(_)
            | Tag::CodeBlock(_)
            | Tag::HtmlBlock
            | Tag::List(_)
            | Tag::Item
            | Tag::FootnoteDefinition(_)
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::Table(_)
            | Tag::TableHead
            | Tag::TableRow
            | Tag::TableCell
    )
}

fn is_block_end(tag: &TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Paragraph
            | TagEnd::Heading(_)
            | TagEnd::BlockQuote(_)
            | TagEnd::CodeBlock
            | TagEnd::HtmlBlock
            | TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::FootnoteDefinition
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell
    )
}

fn parse_text(input: &str) -> Result<Parsed> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_MATH;
    let mut draft = Draft::new();
    for event in Parser::new_ext(input, options) {
        match event {
            Event::Start(tag) => {
                let top_heading = draft.depth == 0
                    && matches!(
                        &tag,
                        Tag::Heading {
                            level: HeadingLevel::H1,
                            ..
                        }
                    );
                if top_heading {
                    draft.start_section()?;
                }
                if is_block_tag(&tag) {
                    draft.separate();
                }
                if matches!(&tag, Tag::Table(_)) {
                    draft.table = true;
                }
                draft.depth += 1;
            }
            Event::End(tag) => {
                draft.depth = draft.depth.saturating_sub(1);
                if matches!(&tag, TagEnd::Heading(HeadingLevel::H1)) {
                    draft.finish_heading();
                }
                if is_block_end(&tag) {
                    draft.separate();
                }
            }
            Event::Text(text) => draft.push(&text),
            Event::Code(code) => draft.push(&code),
            Event::InlineMath(math) => {
                draft.math = true;
                let piece = format!("${math}$");
                draft.push(&piece);
            }
            Event::DisplayMath(math) => {
                draft.math = true;
                draft.separate();
                let piece = format!("$${math}$$");
                draft.push(&piece);
                draft.separate();
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            Event::FootnoteReference(label) => {
                draft.push("[^");
                draft.push(&label);
                draft.push("]");
            }
            Event::SoftBreak | Event::HardBreak => draft.push(" "),
            Event::Rule | Event::TaskListMarker(_) => {}
        }
    }
    Ok(draft.finish())
}

fn read(source: &Path) -> Result<String> {
    if !source.is_file() {
        return Err(INVALID);
    }
    let file = File::open(source).map_err(|_| INVALID)?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() > MAX_BYTES {
        return Err(TOO_LARGE);
    }
    String::from_utf8(bytes).map_err(|_| INVALID)
}

fn parse_file(source: &Path) -> Result<Parsed> {
    let input = read(source)?;
    parse_text(&input)
}

/// Parse a Markdown document into the baseline IR.
pub async fn parse(source: &Path) -> super::Result<Parsed> {
    let path = source.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || parse_file(&path))
        .await
        .map_err(|_| INVALID)?
}

#[cfg(test)]
mod tests {
    use super::super::Triage;
    use super::*;
    use sha2::{Digest, Sha256};

    fn fixture_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/t04/markdown")
    }

    fn digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    #[test]
    fn pinned_fixture_digest_and_structured_parse_hold() {
        let dir = fixture_dir();
        let metadata: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("metadata.json")).unwrap())
                .unwrap();
        let file = metadata["file"].as_str().unwrap();
        let expected = metadata["sha256"].as_str().unwrap();
        let path = dir.join(file);
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(digest(&bytes), expected);

        let parsed = tauri::async_runtime::block_on(parse(&path)).unwrap();
        assert_eq!(
            parsed.title.as_deref(),
            Some("Gradient Accumulation in Practice")
        );
        assert_eq!(parsed.pages.len(), 4);
        for page in &parsed.pages {
            assert!(!page.sparse);
            assert!(page.words.iter().all(|w| w.rect == super::super::UNLOCATED));
        }

        // A preamble before the first top-level heading is its own page.
        assert!(parsed.pages[0].text().starts_with("This field note"));
        // Each top-level heading starts a page, while a nested heading stays put.
        let second = parsed.pages[1].text();
        assert!(second.starts_with("Gradient Accumulation in Practice"));
        assert!(second.contains("Why It Fits in Memory"));
        assert!(parsed.pages[2].text().starts_with("Memory Budget"));
        assert!(parsed.pages[3].text().starts_with("Implementation Notes"));

        // Tables linearise in document order and code fences become words.
        let budget = parsed.pages[2].text();
        assert!(budget.contains("Micro-batches Tokens per step Peak memory 1 1024 14.2 GiB"));
        let notes = parsed.pages[3].text();
        assert!(notes.contains("loss.backward();"));
        assert!(notes.contains("batch.chunks(micro_batch_size)"));

        // Math survives as literal words and is recorded as an unstructured limit.
        assert!(parsed.pages[2].words.iter().any(|w| w.text == "$P$"));
        assert!(
            parsed.pages[2]
                .words
                .iter()
                .any(|w| w.text == "$$\\theta_{t+1}")
        );
        assert_eq!(parsed.eligibility.triage, Triage::Full);
        assert!(parsed.eligibility.chapters.is_empty());
        assert_eq!(
            parsed.eligibility.observations,
            vec![TABLE_OBSERVATION.to_string(), MATH_OBSERVATION.to_string()]
        );
    }

    #[test]
    fn empty_document_is_one_sparse_deferred_page() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.md");
        std::fs::write(&path, "").unwrap();
        let parsed = tauri::async_runtime::block_on(parse(&path)).unwrap();
        assert_eq!(parsed.title, None);
        assert_eq!(parsed.pages.len(), 1);
        assert!(parsed.pages[0].words.is_empty());
        assert!(parsed.pages[0].sparse);
        assert_eq!(parsed.eligibility.triage, Triage::Deferred);
        assert_eq!(parsed.eligibility.observations.len(), 1);
    }

    #[test]
    fn long_document_offers_top_level_sections_as_chapters() {
        let mut input = String::new();
        for title in ["Alpha", "Beta", "Gamma"] {
            input.push_str("# ");
            input.push_str(title);
            input.push('\n');
            input.push_str(&"token ".repeat(12_000));
            input.push('\n');
        }
        let parsed = parse_text(&input).unwrap();
        assert_eq!(parsed.eligibility.triage, Triage::Chapters);
        let titles: Vec<_> = parsed
            .eligibility
            .chapters
            .iter()
            .map(|chapter| {
                (
                    chapter.title.as_str(),
                    chapter.first_page,
                    chapter.page_count,
                )
            })
            .collect();
        assert_eq!(
            titles,
            vec![("Alpha", 1, 1), ("Beta", 2, 1), ("Gamma", 3, 1)]
        );
    }

    #[test]
    fn pathological_nesting_stays_bounded() {
        let mut input = "> ".repeat(500);
        input.push_str("deep note\n\n");
        input.push_str(&"*".repeat(2_000));
        input.push_str(" close");
        let parsed = parse_text(&input).unwrap();
        assert_eq!(parsed.pages.len(), 1);
        assert!(!parsed.pages[0].words.is_empty());
    }
}
