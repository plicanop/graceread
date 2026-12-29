//! Deterministic document-title selection for imported sources.
//!
//! PDF Info dictionaries and producer metadata frequently carry unusable
//! titles: raw source file names (`.eps`, `.dvi`, `.ps`, `.tex`, `.pdf`),
//! placeholders such as `untitled` or `document`, or single-token junk.
//! Selection is local and deterministic, and never alters the immutable
//! source bytes or the `document_id` digest.

const FALLBACK_TITLE: &str = "Untitled document";
const MAX_TITLE_CHARS: usize = 256;

const JUNK_TITLES: &[&str] = &[
    "untitled",
    "untitled document",
    "document",
    "unknown",
    "none",
    "null",
    "paper",
    "manuscript",
    "draft",
];

const JUNK_SINGLE_TOKENS: &[&str] = &[
    "untitled",
    "document",
    "paper",
    "manuscript",
    "draft",
    "unknown",
    "none",
    "null",
    "latex",
    "tex",
    "dvips",
    "xdvi",
    "pdftex",
    "microsoft",
    "word",
    "file",
    "scan",
    "image",
];

const RAW_EXTENSIONS: &[&str] = &[".eps", ".dvi", ".ps", ".tex", ".pdf"];

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_title(input: String) -> String {
    if input.chars().count() <= MAX_TITLE_CHARS {
        return input;
    }
    input
        .chars()
        .take(MAX_TITLE_CHARS)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn is_junk_title(title: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if JUNK_TITLES.contains(&lower.as_str()) {
        return true;
    }
    if RAW_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(extension))
    {
        return true;
    }
    if !trimmed.chars().any(char::is_whitespace) {
        if JUNK_SINGLE_TOKENS.contains(&lower.as_str()) {
            return true;
        }
        // A bare filename-like token with a short alphanumeric extension is
        // producer metadata, not a readable title.
        if let Some((stem, extension)) = lower.rsplit_once('.')
            && !stem.is_empty()
            && !extension.is_empty()
            && extension.len() <= 5
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return true;
        }
    }
    false
}

/// Turn a filename into a readable title without changing case, so acronyms
/// such as `ML`, `V` or `NLP` survive. Only the final extension is stripped.
pub fn humanize_filename(filename: &str) -> String {
    let base = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .trim();
    let stem = match base.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.contains(' ') => stem,
        _ => base,
    };
    let cleaned = collapse_whitespace(&stem.replace(['_', '-'], " "));
    if cleaned.is_empty() || is_junk_title(&cleaned) {
        FALLBACK_TITLE.to_owned()
    } else {
        truncate_title(cleaned)
    }
}

/// Select a readable title from a candidate metadata string, falling back to
/// a humanized filename. `filename` may be absent for already-stored rows;
/// in that case a filename-like stored candidate is humanized in place.
pub fn sanitize(candidate: Option<&str>, filename: Option<&str>) -> String {
    if let Some(candidate) = candidate {
        let cleaned = collapse_whitespace(candidate);
        if !cleaned.is_empty() && !is_junk_title(&cleaned) {
            return truncate_title(cleaned);
        }
    }
    if let Some(filename) = filename {
        let humanized = humanize_filename(filename);
        if humanized != FALLBACK_TITLE {
            return humanized;
        }
    }
    if let Some(candidate) = candidate {
        let humanized = humanize_filename(candidate);
        if humanized != FALLBACK_TITLE {
            return humanized;
        }
    }
    FALLBACK_TITLE.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_junk_metadata_and_humanizes_the_filename() {
        assert_eq!(
            sanitize(Some("Period_vs_V_mu.eps"), Some("Period_vs_V_mu.eps")),
            "Period vs V mu"
        );
        assert_eq!(
            sanitize(Some("untitled"), Some("Period_vs_V_mu.pdf")),
            "Period vs V mu"
        );
        assert_eq!(sanitize(Some("Document"), Some("my-paper.pdf")), "my paper");
        assert_eq!(sanitize(Some(""), Some("ML_Basics.pdf")), "ML Basics");
        assert_eq!(sanitize(Some("paper.tex"), Some("note.tex")), "note");
        assert_eq!(sanitize(Some("foo.dvi"), Some("foo.dvi")), "foo");
        assert_eq!(sanitize(Some("foo.ps"), Some("foo.ps")), "foo");
        assert_eq!(sanitize(Some("foo.pdf"), Some("foo.pdf")), "foo");
        assert_eq!(
            sanitize(Some("LaTeX"), Some("graph_theory.tex")),
            "graph theory"
        );
        assert_eq!(
            sanitize(Some("untitled"), Some("untitled.pdf")),
            "Untitled document"
        );
    }

    #[test]
    fn keeps_valid_titles_and_preserves_acronyms() {
        assert_eq!(
            sanitize(Some("Signals & Noise"), Some("signals.pdf")),
            "Signals & Noise"
        );
        assert_eq!(
            sanitize(Some("  Attention   Is All You Need "), Some("paper.pdf")),
            "Attention Is All You Need"
        );
        assert_eq!(sanitize(Some("BERT"), Some("bert.pdf")), "BERT");
        assert_eq!(sanitize(None, Some("TCP-IP_Notes.md")), "TCP IP Notes");
        assert_eq!(sanitize(Some("untitled"), None), "Untitled document");
        assert_eq!(sanitize(Some("Period_vs_V_mu.eps"), None), "Period vs V mu");
        assert_eq!(
            sanitize(Some("Deep Learning"), Some("dl.pdf")),
            "Deep Learning"
        );
    }
}
