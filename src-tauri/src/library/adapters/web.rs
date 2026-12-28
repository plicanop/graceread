//! Clean static web essay adapter (F01, D-004).
//!
//! Owned by the `feat/t04-markdown-web-adapter` build. Contract in
//! [docs/t04-adapters.md](../../../docs/t04-adapters.md).
//!
//! - HTML via `scraper`/html5ever (maintained, standards-correct, MIT).
//!   Reading order is document order.
//! - `script`, `style`, `noscript` and `iframe` markup is stripped and
//!   recorded as eligibility observations. Nothing is ever executed.
//! - Structured math is preserved: `<script type="math/tex">` content and
//!   literal MathJax v2 text inside `class="math"` elements both reach the
//!   word index as plain words. Nothing is executed.
//! - The T04 import unit is a pinned, offline static HTML snapshot. No
//!   network fetch, no JS, no live assets: remote images are recorded as
//!   missing-asset observations and the browser overlay stays in T11.
//! - A web essay is one reading unit, so the whole snapshot is one page.

use super::super::{Error, Result, ir::Page};
use super::{MAX_BYTES, Parsed, Provenance, is_sparse, linear_words, triage};
use scraper::{Html, Node};
use std::{fs::File, io::Read, path::Path};

const INVALID: Error =
    Error("Could not read this HTML page. Check that the snapshot is complete and readable.");
const TOO_LARGE: Error =
    Error("This HTML page exceeds the local reader's processing limits. Try a smaller snapshot.");
const TABLE_OBSERVATION: &str = "Tables were linearised into reading order.";
const JS_OBSERVATION: &str = "Embedded scripts, styles, frames or interactive controls were omitted; this offline snapshot is static.";
const REMOTE_IMAGE_OBSERVATION: &str = "Remote images cannot be loaded from this offline snapshot.";
const MATH_OBSERVATION: &str =
    "MathJax-style mathematics was preserved as literal source text and is not yet structured.";

fn normalize(text: &str) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        None
    } else {
        Some(collapsed.chars().take(256).collect())
    }
}

fn ends_in_space(text: &str) -> bool {
    text.chars().next_back().is_some_and(char::is_whitespace)
}

fn separate(out: &mut String) {
    if !out.is_empty() && !ends_in_space(out) {
        out.push(' ');
    }
}

fn push_text(out: &mut String, text: &str) {
    out.push_str(text);
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "br"
            | "caption"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "li"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "svg"
            | "table"
            | "tbody"
            | "td"
            | "text"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "tspan"
            | "ul"
    )
}

fn is_math_type(attr: Option<&str>) -> bool {
    attr.map(str::trim)
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("math/tex"))
}

// An offline snapshot is one file: any image reference that is not an
// embedded data URI is unavailable, whether relative or remote.
fn is_remote(src: &str) -> bool {
    let trimmed = src.trim();
    !trimmed.is_empty() && !trimmed.to_ascii_lowercase().starts_with("data:")
}

fn document_title(document: &Html) -> Option<String> {
    let from_title = document
        .tree
        .root()
        .descendants()
        .filter_map(|node| match node.value() {
            Node::Element(element) if element.name() == "title" => Some(
                node.descendants()
                    .filter_map(|descendant| match descendant.value() {
                        Node::Text(text) => Some(text.to_string()),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .find_map(|raw| normalize(&raw));
    from_title.or_else(|| {
        document
            .tree
            .root()
            .descendants()
            .find_map(|node| match node.value() {
                Node::Element(element) if element.name() == "h1" => Some(
                    node.descendants()
                        .filter_map(|descendant| match descendant.value() {
                            Node::Text(text) => Some(text.to_string()),
                            _ => None,
                        })
                        .collect::<String>(),
                ),
                _ => None,
            })
            .and_then(|raw| normalize(&raw))
    })
}

fn parse_text(input: &str) -> Parsed {
    let document = Html::parse_document(input);
    let title = document_title(&document);
    let body =
        document.tree.root().descendants().find(
            |node| matches!(node.value(), Node::Element(element) if element.name() == "body"),
        );
    let start = body.unwrap_or_else(|| document.tree.root());
    let mut linear = String::new();
    let mut js = false;
    let mut table = false;
    let mut remote = false;
    let mut math = false;
    let mut stack: Vec<_> = start.children().rev().map(Some).collect();
    while let Some(entry) = stack.pop() {
        let Some(node) = entry else {
            separate(&mut linear);
            continue;
        };
        match node.value() {
            Node::Text(text) => push_text(&mut linear, text),
            Node::Element(element) => {
                let name = element.name();
                if name == "script" {
                    if is_math_type(element.attr("type")) {
                        math = true;
                        separate(&mut linear);
                        let content: String = node
                            .descendants()
                            .filter_map(|descendant| match descendant.value() {
                                Node::Text(text) => Some(text.to_string()),
                                _ => None,
                            })
                            .collect();
                        if !content.trim().is_empty() {
                            push_text(&mut linear, &content);
                        }
                        separate(&mut linear);
                    } else {
                        js = true;
                        separate(&mut linear);
                    }
                    continue;
                }
                if name == "style" {
                    js = true;
                    separate(&mut linear);
                    continue;
                }
                if name == "noscript" || name == "iframe" {
                    js = true;
                    separate(&mut linear);
                    continue;
                }
                if name == "table" {
                    table = true;
                }
                if element.attrs().any(|(key, value)| {
                    key.eq_ignore_ascii_case("class")
                        && value
                            .split_ascii_whitespace()
                            .any(|token| token.eq_ignore_ascii_case("math"))
                }) {
                    math = true;
                }
                if matches!(name, "button" | "input" | "select" | "textarea" | "canvas") {
                    js = true;
                }
                if element.attrs().any(|(key, _)| key.starts_with("on")) {
                    js = true;
                }
                if matches!(name, "img" | "image" | "source")
                    && let Some(src) = element.attr("src")
                    && is_remote(src)
                {
                    remote = true;
                }
                if is_block(name) {
                    separate(&mut linear);
                    stack.push(None);
                }
                let children: Vec<_> = node.children().collect();
                stack.extend(children.into_iter().rev().map(Some));
            }
            _ => {}
        }
    }
    let words = linear_words(&linear);
    let sparse = is_sparse(&words);
    let pages = vec![Page {
        words,
        sparse,
        transcription: None,
    }];
    let mut eligibility = triage(Vec::new(), &pages);
    if js {
        eligibility.observations.push(JS_OBSERVATION.to_string());
    }
    if table {
        eligibility.observations.push(TABLE_OBSERVATION.to_string());
    }
    if remote {
        eligibility
            .observations
            .push(REMOTE_IMAGE_OBSERVATION.to_string());
    }
    if math {
        eligibility.observations.push(MATH_OBSERVATION.to_string());
    }
    Parsed {
        title,
        pages,
        eligibility,
        provenance: Provenance::default(),
    }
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
    Ok(parse_text(&input))
}

/// Parse a static HTML snapshot into the baseline IR.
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
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/t04/web")
    }

    fn digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    #[test]
    fn pinned_fixture_digest_parse_order_math_and_observations_hold() {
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
            Some("Sparse Attention in Practice")
        );
        assert_eq!(parsed.pages.len(), 1);
        let page = &parsed.pages[0];
        assert!(!page.sparse);
        assert!(page.words.iter().all(|w| w.rect == super::super::UNLOCATED));
        let text = page.text();
        assert!(!text.contains(".figure"));
        assert!(text.contains("$\\frac{\\partial Z}{\\partial X}$"));

        let mut cursor = 0;
        for phrase in [
            "Motivation",
            "Block diagonal pattern",
            "Scoring",
            "q_i",
            "k_j",
            "softmax",
            "Sequence length",
            "1048576",
            "524288",
            "Run sparsity demo",
            "After the table",
        ] {
            let offset = text[cursor..]
                .find(phrase)
                .unwrap_or_else(|| panic!("missing ordered phrase: {phrase}"));
            cursor += offset + phrase.len();
        }
        assert!(
            page.words
                .iter()
                .any(|w| w.text.contains("\\frac{\\partial"))
        );
        assert!(page.words.iter().any(|w| w.text == "q_i"));
        assert!(page.words.iter().any(|w| w.text == "k_j"));
        assert!(
            page.words
                .iter()
                .any(|w| w.text.contains("\\operatorname{softmax}"))
        );
        assert_eq!(
            parsed.eligibility.observations,
            vec![
                JS_OBSERVATION.to_string(),
                TABLE_OBSERVATION.to_string(),
                REMOTE_IMAGE_OBSERVATION.to_string(),
                MATH_OBSERVATION.to_string(),
            ]
        );
        assert_eq!(parsed.eligibility.triage, Triage::Full);
    }

    #[test]
    fn head_title_falls_back_to_first_h1_and_skipped_markup_is_not_words() {
        let html = "<!doctype html><html><head><style>body{color:red}</style>\
            <script>runTrackers()</script></head><body><h1>Fallback &amp; Title</h1>\
            <p>Visible words <noscript>enable scripts</noscript>stay here.</p>\
            <iframe src=\"https://example.com/embed\"></iframe></body></html>";
        let parsed = parse_text(html);
        assert_eq!(parsed.title.as_deref(), Some("Fallback & Title"));
        let text = parsed.pages[0].text();
        assert!(
            text.starts_with("Fallback & Title Visible words"),
            "{text:?}"
        );
        assert!(!text.contains("color"));
        assert!(!text.contains("runTrackers"));
        assert!(!text.contains("enable"));
        assert!(!text.contains("embed"));
        assert!(
            parsed
                .eligibility
                .observations
                .iter()
                .any(|note| note == JS_OBSERVATION)
        );
    }

    #[test]
    fn pinned_olah_snapshot_headings_resolve_in_order_when_cached() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/evaluation/cache/olah.html");
        if !path.is_file() {
            return;
        }
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            digest(&bytes),
            "6e448941b36c156a9f096497f8f5c668c615498b71d7d429d2ee082c6f4f57e7"
        );
        let parsed = tauri::async_runtime::block_on(parse(&path)).unwrap();
        assert_eq!(parsed.pages.len(), 1);
        let text = parsed.pages[0].text().to_lowercase();
        let mut cursor = 0;
        for phrase in ["computational graphs", "factoring paths", "conclusion"] {
            let offset = text[cursor..]
                .find(phrase)
                .unwrap_or_else(|| panic!("missing ordered heading: {phrase}"));
            cursor += offset + phrase.len();
        }
        assert!(parsed.pages[0].text().contains("\\frac{"));
        assert!(
            parsed
                .eligibility
                .observations
                .iter()
                .any(|note| note == MATH_OBSERVATION)
        );
    }
}
