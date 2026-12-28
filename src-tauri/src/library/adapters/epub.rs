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

use super::super::ir::{Page, Word};
use super::super::{Error, Result};
use super::{Chapter, MAX_BYTES, MAX_PAGES, Parsed, Provenance, is_sparse, linear_words, triage};
use roxmltree::Node;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::{CompressionMethod, ZipArchive};

const INVALID: Error =
    Error("Could not read this EPUB. Check that it is complete and not damaged.");
const NOT_EPUB: Error =
    Error("This file is not a valid EPUB package. Choose an EPUB with a standard container.");
const TOO_LARGE: Error =
    Error("This EPUB exceeds the local reader's processing limits. Try a smaller document.");
const MISSING: Error = Error("Local EPUB missing. Reimport the original file to restore it.");
const SPINE: Error =
    Error("This EPUB has no usable reading order (spine). Choose a complete EPUB package.");

const MIMETYPE: &[u8] = b"application/epub+zip";
const MAX_ENTRIES: usize = 4_096;
const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
const CONTAINER_LIMIT: u64 = 1024 * 1024;
const OPF_LIMIT: u64 = 16 * 1024 * 1024;
const CHAPTER_LIMIT: u64 = 16 * 1024 * 1024;
const CONTAINER_NODES: u32 = 4_096;
const OPF_NODES: u32 = 32_768;
const CHAPTER_NODES: u32 = 100_000;
const MAX_OBSERVATIONS: usize = 64;
const HEADING_CHARS: usize = 120;
const PREFIX_CHARS: usize = 80;

const SCRIPT_NOTE: &str = "A script element was discarded; embedded code is never executed.";
const VIDEO_NOTE: &str = "An embedded video element was discarded; source media is not played.";
const AUDIO_NOTE: &str = "An embedded audio element was discarded; source media is not played.";
const MATH_NOTE: &str = "A chapter contains MathML; the source keeps it, but the word index does not structure the math.";
const TABLE_NOTE: &str =
    "A table was linearised in document order; cell structure is not preserved in the word index.";
const MORE_NOTES: &str = "Further embedded or unsupported elements were discarded.";

const BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "caption",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];

/// The internal result before the shared triage pass, kept whole so tests can
/// check the adapter's own chapter candidates.
#[derive(Debug)]
struct Draft {
    title: Option<String>,
    pages: Vec<Page>,
    chapters: Vec<Chapter>,
    observations: Vec<String>,
    provenance: Provenance,
}

struct Notes(Vec<String>);

impl Notes {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn add(&mut self, message: &'static str) {
        if self.0.len() < MAX_OBSERVATIONS {
            self.0.push(message.to_string());
        } else if self.0.len() == MAX_OBSERVATIONS {
            self.0.push(MORE_NOTES.to_string());
        }
    }
}

/// Parse a technical EPUB into the baseline IR. Rejects damaged or
/// non-conforming containers without touching an existing library.
pub async fn parse(source: &Path) -> Result<Parsed> {
    if !source.is_file() {
        return Err(MISSING);
    }
    let path = source.to_path_buf();
    let draft = tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|_| MISSING)?;
        if bytes.len() > MAX_BYTES {
            return Err(TOO_LARGE);
        }
        parse_bytes(&bytes)
    })
    .await
    .map_err(|_| INVALID)??;
    let Draft {
        title,
        pages,
        chapters,
        observations,
        provenance,
    } = draft;
    let mut eligibility = triage(chapters, &pages);
    eligibility.observations.extend(observations);
    Ok(Parsed {
        title,
        pages,
        eligibility,
        provenance,
    })
}

fn parse_bytes(bytes: &[u8]) -> Result<Draft> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| INVALID)?;
    if archive.offset() != 0 {
        return Err(NOT_EPUB);
    }
    if archive.is_empty() {
        return Err(INVALID);
    }
    if archive.len() > MAX_ENTRIES {
        return Err(TOO_LARGE);
    }
    if archive.has_duplicate_names() {
        return Err(INVALID);
    }
    if let Some(total) = archive.decompressed_size()
        && total > MAX_BYTES as u128
    {
        return Err(TOO_LARGE);
    }
    let mut remaining = MAX_BYTES as u64;

    let mimetype = {
        let file = archive.by_index(0).map_err(|_| INVALID)?;
        if file.is_dir()
            || file.compression() != CompressionMethod::Stored
            || file.name().map(|name| name != "mimetype").unwrap_or(true)
        {
            return Err(NOT_EPUB);
        }
        let declared = file.size();
        if declared != MIMETYPE.len() as u64 {
            return Err(NOT_EPUB);
        }
        read_file(file, declared, MIMETYPE.len() as u64, &mut remaining)?
    };
    if mimetype != MIMETYPE {
        return Err(NOT_EPUB);
    }

    let container_xml = read_entry(
        &mut archive,
        "META-INF/container.xml",
        CONTAINER_LIMIT,
        &mut remaining,
    )?;
    let container_text = std::str::from_utf8(&container_xml).map_err(|_| INVALID)?;
    let container = parse_xml(container_text, CONTAINER_NODES)?;
    let opf_path = container
        .descendants()
        .filter(|node| is_local(*node, "rootfile"))
        .find_map(|node| node.attribute("full-path"))
        .and_then(normalize_zip_path)
        .ok_or(INVALID)?;

    let opf_xml = read_entry(&mut archive, &opf_path, OPF_LIMIT, &mut remaining)?;
    let opf_text = std::str::from_utf8(&opf_xml).map_err(|_| INVALID)?;
    let opf = parse_xml(opf_text, OPF_NODES)?;
    parse_package(&mut archive, &opf, &opf_path, &mut remaining)
}

fn parse_package(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    opf: &roxmltree::Document<'_>,
    opf_path: &str,
    remaining: &mut u64,
) -> Result<Draft> {
    let metadata = opf
        .descendants()
        .find(|node| is_local(*node, "metadata"))
        .unwrap_or_else(|| opf.root());
    let title = metadata
        .descendants()
        .find(|node| is_local(*node, "title"))
        .and_then(|node| collapse_text(&text_content(node), 256));
    let revision = metadata
        .descendants()
        .find(|node| is_local(*node, "identifier"))
        .and_then(|node| collapse_text(&text_content(node), 256));

    let manifest = opf
        .descendants()
        .find(|node| is_local(*node, "manifest"))
        .ok_or(INVALID)?;
    let mut items: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut item_count = 0usize;
    for item in manifest.children().filter(|node| is_local(*node, "item")) {
        item_count += 1;
        if item_count > MAX_ENTRIES {
            return Err(TOO_LARGE);
        }
        let id = item
            .attribute("id")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(INVALID)?;
        let href = item
            .attribute("href")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(INVALID)?;
        let media = item
            .attribute("media-type")
            .map(|value| value.trim().to_ascii_lowercase());
        if items
            .insert(id.to_string(), (href.to_string(), media))
            .is_some()
        {
            return Err(INVALID);
        }
    }

    let spine = opf
        .descendants()
        .find(|node| is_local(*node, "spine"))
        .ok_or(SPINE)?;
    let mut refs = Vec::new();
    for itemref in spine.children().filter(|node| is_local(*node, "itemref")) {
        let idref = itemref
            .attribute("idref")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(INVALID)?;
        refs.push(idref.to_string());
        if refs.len() > MAX_PAGES as usize {
            return Err(TOO_LARGE);
        }
    }
    if refs.is_empty() {
        return Err(SPINE);
    }

    let mut notes = Notes::new();
    let mut pages = Vec::new();
    let mut chapters = Vec::new();
    for (index, idref) in refs.iter().enumerate() {
        let (href, media) = items.get(idref).ok_or(INVALID)?;
        if let Some(media) = media.as_deref()
            && !matches!(
                media,
                "application/xhtml+xml" | "text/html" | "application/xml" | "text/xml"
            )
        {
            return Err(INVALID);
        }
        let chapter_path = resolve_href(opf_path, href).ok_or(INVALID)?;
        let chapter_xml = read_entry(archive, &chapter_path, CHAPTER_LIMIT, remaining)?;
        let chapter_text = std::str::from_utf8(&chapter_xml).map_err(|_| INVALID)?;
        let chapter = parse_xml(chapter_text, CHAPTER_NODES)?;
        let extracted = extract(&chapter.root_element(), &mut notes);
        if extracted.math {
            notes.add(MATH_NOTE);
        }
        if extracted.table {
            notes.add(TABLE_NOTE);
        }
        let words = linear_words(&extracted.text);
        let page = Page {
            sparse: is_sparse(&words),
            words,
            transcription: None,
        };
        if !page.words.is_empty() {
            let title = extracted.heading.or_else(|| prose_prefix(&page.words));
            if let Some(title) = title {
                chapters.push(Chapter {
                    title,
                    first_page: u32::try_from(index).map_err(|_| TOO_LARGE)? + 1,
                    page_count: 1,
                });
            }
        }
        pages.push(page);
    }

    Ok(Draft {
        title,
        pages,
        chapters,
        observations: notes.0,
        provenance: Provenance {
            origin: None,
            revision,
        },
    })
}

struct Extracted {
    text: String,
    heading: Option<String>,
    math: bool,
    table: bool,
}

enum Step<'a, 'input> {
    Node(Node<'a, 'input>),
    Space,
}

fn extract(root: &Node<'_, '_>, notes: &mut Notes) -> Extracted {
    let mut text = String::new();
    let mut heading = None;
    let mut math = false;
    let mut table = false;
    let mut stack = vec![Step::Node(*root)];
    while let Some(step) = stack.pop() {
        match step {
            Step::Space => text.push(' '),
            Step::Node(node) => {
                if node.is_text() {
                    if let Some(value) = node.text() {
                        text.push_str(value);
                    }
                    continue;
                }
                if !node.is_element() {
                    continue;
                }
                let tag = node.tag_name().name();
                if tag.eq_ignore_ascii_case("script") {
                    notes.add(SCRIPT_NOTE);
                    continue;
                }
                if tag.eq_ignore_ascii_case("video") {
                    notes.add(VIDEO_NOTE);
                    continue;
                }
                if tag.eq_ignore_ascii_case("audio") {
                    notes.add(AUDIO_NOTE);
                    continue;
                }
                if tag.eq_ignore_ascii_case("style") || tag.eq_ignore_ascii_case("head") {
                    continue;
                }
                if tag.eq_ignore_ascii_case("math") {
                    math = true;
                }
                if tag.eq_ignore_ascii_case("table") {
                    table = true;
                }
                if heading.is_none() && is_heading(tag) {
                    heading = collapse_text(&plain_text(node), HEADING_CHARS);
                }
                let block = is_block(tag);
                let children: Vec<_> = node.children().collect();
                if block {
                    stack.push(Step::Space);
                }
                for child in children.into_iter().rev() {
                    stack.push(Step::Node(child));
                }
                if block {
                    stack.push(Step::Space);
                }
            }
        }
    }
    Extracted {
        text,
        heading,
        math,
        table,
    }
}

fn plain_text(root: Node<'_, '_>) -> String {
    let mut text = String::new();
    let mut stack = vec![Step::Node(root)];
    while let Some(step) = stack.pop() {
        match step {
            Step::Space => text.push(' '),
            Step::Node(node) => {
                if node.is_text() {
                    if let Some(value) = node.text() {
                        text.push_str(value);
                    }
                    continue;
                }
                if !node.is_element() {
                    continue;
                }
                let tag = node.tag_name().name();
                if tag.eq_ignore_ascii_case("head")
                    || tag.eq_ignore_ascii_case("script")
                    || tag.eq_ignore_ascii_case("style")
                    || tag.eq_ignore_ascii_case("video")
                    || tag.eq_ignore_ascii_case("audio")
                {
                    continue;
                }
                let block = is_block(tag);
                let children: Vec<_> = node.children().collect();
                if block {
                    stack.push(Step::Space);
                }
                for child in children.into_iter().rev() {
                    stack.push(Step::Node(child));
                }
                if block {
                    stack.push(Step::Space);
                }
            }
        }
    }
    text
}

fn text_content(node: Node<'_, '_>) -> String {
    let mut text = String::new();
    for descendant in node.descendants() {
        if descendant.is_text()
            && let Some(value) = descendant.text()
        {
            text.push_str(value);
        }
    }
    text
}

fn is_local(node: Node<'_, '_>, name: &str) -> bool {
    node.is_element() && node.tag_name().name().eq_ignore_ascii_case(name)
}

fn is_heading(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    bytes.len() == 2 && (bytes[0] == b'h' || bytes[0] == b'H') && (b'1'..=b'6').contains(&bytes[1])
}

fn is_block(tag: &str) -> bool {
    BLOCK_TAGS
        .iter()
        .any(|block| tag.eq_ignore_ascii_case(block))
}

fn collapse_text(raw: &str, max_chars: usize) -> Option<String> {
    let mut out = String::new();
    let mut count = 0usize;
    for word in raw.split_whitespace() {
        if !out.is_empty() {
            if count >= max_chars {
                break;
            }
            out.push(' ');
            count += 1;
        }
        for ch in word.chars() {
            if count >= max_chars {
                break;
            }
            out.push(ch);
            count += 1;
        }
        if count >= max_chars {
            break;
        }
    }
    let trimmed = out.trim_end();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn prose_prefix(words: &[Word]) -> Option<String> {
    let mut out = String::new();
    for word in words.iter().take(8) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&word.text);
        if out.chars().count() >= PREFIX_CHARS {
            break;
        }
    }
    collapse_text(&out, PREFIX_CHARS)
}

fn parse_xml(text: &str, nodes: u32) -> Result<roxmltree::Document<'_>> {
    roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: nodes,
            ..Default::default()
        },
    )
    .map_err(|_| INVALID)
}

fn read_entry(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    limit: u64,
    remaining: &mut u64,
) -> Result<Vec<u8>> {
    if !valid_entry_name(name) {
        return Err(INVALID);
    }
    let file = archive.by_name(name).map_err(|_| INVALID)?;
    if file.is_dir() {
        return Err(INVALID);
    }
    let declared = file.size();
    read_file(file, declared, limit, remaining)
}

fn read_file<R: Read>(
    mut file: R,
    declared: u64,
    limit: u64,
    remaining: &mut u64,
) -> Result<Vec<u8>> {
    let cap = limit.min(MAX_ENTRY_BYTES).min(*remaining);
    if declared > cap {
        return Err(TOO_LARGE);
    }
    let mut data = Vec::new();
    file.by_ref()
        .take(cap.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|_| INVALID)?;
    if data.len() as u64 > cap {
        return Err(TOO_LARGE);
    }
    if data.len() as u64 != declared {
        return Err(INVALID);
    }
    *remaining -= data.len() as u64;
    Ok(data)
}

fn valid_entry_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name
            .split('/')
            .any(|segment| segment == "." || segment == "..")
}

fn normalize_zip_path(path: &str) -> Option<String> {
    if path.is_empty()
        || path.len() > 1024
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains('\0')
    {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            value => parts.push(value),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn resolve_href(opf_path: &str, href: &str) -> Option<String> {
    let href = href.split(['#', '?']).next().unwrap_or("");
    if href.is_empty() || href.contains("://") || href.starts_with('/') || href.contains('\\') {
        return None;
    }
    let decoded = percent_decode(href)?;
    if decoded.is_empty() || decoded.starts_with('/') || decoded.contains('\\') {
        return None;
    }
    let base = opf_path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let joined = if base.is_empty() {
        decoded
    } else {
        format!("{base}/{decoded}")
    };
    normalize_zip_path(&joined)
}

fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = hex_value(*bytes.get(index + 1)?)?;
            let low = hex_value(*bytes.get(index + 2)?)?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            if bytes[index] == 0 {
                return None;
            }
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/fixtures/t04/epub")
            .join(name)
    }

    fn metadata() -> serde_json::Value {
        let text = std::fs::read_to_string(fixture("metadata.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    #[test]
    fn pinned_technical_epub_parses_with_observations_and_chapter_units() {
        let meta = metadata();
        let bytes = std::fs::read(fixture("technical-sample.epub")).unwrap();
        assert_eq!(
            digest(&bytes),
            meta["epub"]["sha256"].as_str().unwrap(),
            "pinned fixture digest must match metadata.json"
        );

        let draft = parse_bytes(&bytes).unwrap();
        assert_eq!(
            draft.title.as_deref(),
            Some(meta["epub"]["title"].as_str().unwrap())
        );
        assert_eq!(draft.provenance.origin, None);
        assert_eq!(
            draft.provenance.revision.as_deref(),
            Some(meta["epub"]["identifier"].as_str().unwrap())
        );

        // Spine order is reading order: manifest and zip directory order differ.
        assert_eq!(
            draft.pages.len(),
            meta["epub"]["spine_pages"].as_u64().unwrap() as usize
        );
        assert!(draft.pages.iter().all(|page| !page.sparse));
        assert!(
            draft
                .pages
                .iter()
                .flat_map(|page| page.words.iter())
                .all(|word| word.rect == super::super::UNLOCATED)
        );
        let first = draft.pages[0].text();
        let second = draft.pages[1].text();
        assert!(first.starts_with("Linear Models and Loss"), "{first}");
        assert!(second.starts_with("Convergence and Step Size"), "{second}");

        let expected_chapters: Vec<String> = meta["epub"]["chapters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert_eq!(draft.chapters.len(), expected_chapters.len());
        for (index, title) in expected_chapters.iter().enumerate() {
            assert_eq!(&draft.chapters[index].title, title);
            assert_eq!(draft.chapters[index].first_page, index as u32 + 1);
            assert_eq!(draft.chapters[index].page_count, 1);
        }

        // Table cells and code block text are linearised in document order.
        assert!(first.contains("Momentum"));
        assert!(first.contains("Divergence along the steep wall"));
        assert!(first.contains("for step in range(steps):"));
        // Script source, style rules and event-handler attributes are discarded.
        assert!(!first.contains("color: red"));
        assert!(!second.contains("DO_NOT_EXTRACT"));
        assert!(!second.contains("DO_NOT_EXTRACT_ATTR"));
        assert!(second.contains("momentum term accumulates"));

        assert_eq!(
            draft
                .observations
                .iter()
                .filter(|note| note.contains("script"))
                .count(),
            1
        );
        assert_eq!(
            draft
                .observations
                .iter()
                .filter(|note| note.contains("MathML"))
                .count(),
            1
        );
        assert_eq!(
            draft
                .observations
                .iter()
                .filter(|note| note.contains("table"))
                .count(),
            1
        );
        assert_eq!(draft.observations.len(), 3, "{:?}", draft.observations);
    }

    #[test]
    fn parse_surfaces_the_pinned_fixture_through_the_public_entry_point() {
        let meta = metadata();
        let path = fixture("technical-sample.epub");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(digest(&bytes), meta["epub"]["sha256"].as_str().unwrap());
        let parsed = tauri::async_runtime::block_on(parse(&path)).unwrap();
        assert_eq!(
            parsed.title.as_deref(),
            Some(meta["epub"]["title"].as_str().unwrap())
        );
        assert_eq!(parsed.pages.len(), 2);
        assert_eq!(parsed.provenance.origin, None);
        assert_eq!(parsed.eligibility.triage, super::super::Triage::Full);
        assert_eq!(parsed.eligibility.observations.len(), 3);
    }

    #[test]
    fn corrupted_container_fixture_is_rejected_with_pinned_digest() {
        let meta = metadata();
        let path = fixture("corrupted.epub");
        let corrupted = std::fs::read(&path).unwrap();
        assert_eq!(
            digest(&corrupted),
            meta["rejections"]["corrupted.epub"].as_str().unwrap()
        );
        let failed = tauri::async_runtime::block_on(parse(&path))
            .err()
            .expect("corrupted container must be rejected");
        assert_eq!(failed.0, INVALID.0);
        assert_eq!(parse_bytes(&corrupted).unwrap_err().0, INVALID.0);
    }

    #[test]
    fn missing_spine_fixture_is_rejected_with_pinned_digest() {
        let meta = metadata();
        let path = fixture("missing-spine.epub");
        let missing = std::fs::read(&path).unwrap();
        assert_eq!(
            digest(&missing),
            meta["rejections"]["missing-spine.epub"].as_str().unwrap()
        );
        let failed = tauri::async_runtime::block_on(parse(&path))
            .err()
            .expect("missing spine must be rejected");
        assert_eq!(failed.0, SPINE.0);
        assert_eq!(parse_bytes(&missing).unwrap_err().0, SPINE.0);

        let absent = tauri::async_runtime::block_on(parse(&fixture("absent.epub")))
            .err()
            .expect("missing file must fail");
        assert_eq!(absent.0, MISSING.0);
    }

    #[test]
    fn wrong_mimetype_and_traversal_paths_are_rejected() {
        use zip::ZipWriter;
        use zip::write::SimpleFileOptions;

        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(
                "mimetype",
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .unwrap();
        std::io::Write::write_all(&mut writer, b"application/epub+ziq").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        assert_eq!(parse_bytes(&bytes).unwrap_err().0, NOT_EPUB.0);

        assert_eq!(
            resolve_href("OEBPS/content.opf", "chapters/01-loss.xhtml").as_deref(),
            Some("OEBPS/chapters/01-loss.xhtml")
        );
        assert_eq!(
            resolve_href("OEBPS/content.opf", "chapters/a%20b.xhtml#top").as_deref(),
            Some("OEBPS/chapters/a b.xhtml")
        );
        assert_eq!(
            resolve_href("OEBPS/content.opf", "../../outside.xhtml"),
            None
        );
        assert_eq!(
            resolve_href("content.opf", "https://example.com/chapter.xhtml"),
            None
        );
        assert_eq!(normalize_zip_path("../outside.opf"), None);
    }
}
