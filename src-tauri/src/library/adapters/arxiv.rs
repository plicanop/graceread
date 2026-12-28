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

use super::{Parsed, Provenance};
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

/// Historical and current arXiv archive names eligible for legacy ids.
const ARCHIVES: &[&str] = &[
    "acc-phys", "adap-org", "alg-geom", "ao-sci", "astro-ph", "atom-ph", "bayes-an", "chao-dyn",
    "chem-ph", "cmp-lg", "comp-gas", "cond-mat", "cs", "dg-ga", "econ", "eess", "funct-an",
    "gr-qc", "hep-ex", "hep-lat", "hep-ph", "hep-th", "math", "math-ph", "mtrl-th", "nlin",
    "nucl-ex", "nucl-th", "patt-sol", "physics", "plasm-ph", "q-alg", "q-bio", "q-fin", "quant-ph",
    "solv-int", "stat", "supr-con",
];

const LATEX_OBSERVATION: &str = "An arXiv LaTeX source may exist for this paper. It is preserved for later authorised enrichment and was not extracted or fetched at import.";

/// Parse an arXiv identifier or arXiv URL into a canonical identity.
///
/// Accepts new-style ids (`2605.27365`, `2605.27365v2`), legacy ids
/// (`math/0706123`, `math.GT/0706123`), and `/abs/…` or `/pdf/…` URL forms.
/// Returns None for anything else; a rejection is preferable to a wrong guess.
pub fn parse_id(input: &str) -> Option<Identity> {
    let trimmed = input.trim_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return None;
    }
    let (rest, is_url) = if let Some(rest) = trimmed.strip_prefix("https://arxiv.org/") {
        (rest, true)
    } else if let Some(rest) = trimmed.strip_prefix("https://www.arxiv.org/") {
        (rest, true)
    } else {
        (trimmed, false)
    };
    let candidate = if is_url {
        let (kind, rest) = rest.split_once('/')?;
        if kind != "abs" && kind != "pdf" {
            return None;
        }
        rest.strip_suffix(".pdf").unwrap_or(rest)
    } else {
        rest
    };
    if candidate.is_empty() || !candidate.is_ascii() {
        return None;
    }
    let (id, version) = split_version(candidate)?;
    if !(is_new_style(id) || is_legacy(id)) {
        return None;
    }
    Some(Identity {
        id: id.to_string(),
        version: version.map(str::to_string),
        canonical: format!("https://arxiv.org/abs/{id}"),
    })
}

fn split_version(input: &str) -> Option<(&str, Option<&str>)> {
    let bytes = input.as_bytes();
    let mut start = bytes.len();
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    if start < bytes.len() && start > 0 && bytes[start - 1] == b'v' {
        let version = &input[start - 1..];
        if !valid_version(version) {
            return None;
        }
        let id = &input[..start - 1];
        if id.is_empty() {
            return None;
        }
        Some((id, Some(version)))
    } else {
        Some((input, None))
    }
}

fn valid_version(version: &str) -> bool {
    let Some(digits) = version.strip_prefix('v') else {
        return false;
    };
    !digits.is_empty()
        && digits.len() <= 4
        && digits.bytes().all(|b| b.is_ascii_digit())
        && digits != "0"
        && !(digits.len() > 1 && digits.starts_with('0'))
}

fn valid_month(month: &str) -> bool {
    month
        .parse::<u8>()
        .is_ok_and(|month| (1..=12).contains(&month))
}

fn is_new_style(id: &str) -> bool {
    let Some((date, number)) = id.split_once('.') else {
        return false;
    };
    if date.len() != 4
        || !(number.len() == 4 || number.len() == 5)
        || !date.bytes().all(|b| b.is_ascii_digit())
        || !number.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    valid_month(&date[2..4])
}

fn is_legacy(id: &str) -> bool {
    let Some((archive, number)) = id.split_once('/') else {
        return false;
    };
    if number.len() != 7 || !number.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if !valid_month(&number[2..4]) {
        return false;
    }
    let name = match archive.split_once('.') {
        Some((name, class)) => {
            let mut chars = class.chars();
            let Some(first) = chars.next() else {
                return false;
            };
            if !first.is_ascii_alphabetic() || !chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return false;
            }
            name
        }
        None => archive,
    };
    ARCHIVES.contains(&name)
}

/// Import the immutable arXiv PDF at `source` with arXiv provenance.
pub async fn parse(source: &Path, identity: &Identity) -> super::Result<Parsed> {
    let crate::library::pdf::Import { title, pages } = crate::library::pdf::parse(source).await?;
    let mut eligibility = super::triage(Vec::new(), &pages);
    eligibility.observations.push(LATEX_OBSERVATION.into());
    Ok(Parsed {
        title,
        pages,
        eligibility,
        provenance: Provenance {
            origin: Some(identity.canonical.clone()),
            revision: identity.version.clone(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::adapters::Triage;
    use std::{fmt::Write, fs};

    fn assert_id(input: &str, id: &str, version: Option<&str>) {
        let parsed = parse_id(input).expect(input);
        assert_eq!(parsed.id, id, "{input}");
        assert_eq!(parsed.version.as_deref(), version, "{input}");
        assert_eq!(
            parsed.canonical,
            format!("https://arxiv.org/abs/{id}"),
            "{input}"
        );
    }

    #[test]
    fn parses_new_style_ids_with_optional_versions() {
        assert_id("2605.27365", "2605.27365", None);
        assert_id("2605.27365v2", "2605.27365", Some("v2"));
        assert_id("1004.2821", "1004.2821", None);
        assert_id("1004.2821v1", "1004.2821", Some("v1"));
    }

    #[test]
    fn parses_legacy_ids_with_and_without_subject_class() {
        assert_id("math/0706123", "math/0706123", None);
        assert_id("math.GT/0706123", "math.GT/0706123", None);
        assert_id(
            "cond-mat.stat-mech/0706123v3",
            "cond-mat.stat-mech/0706123",
            Some("v3"),
        );
        assert_id("hep-th/9901001", "hep-th/9901001", None);
    }

    #[test]
    fn parses_all_url_forms_and_trailing_pdf() {
        assert_id("https://arxiv.org/abs/2605.27365", "2605.27365", None);
        assert_id("https://arxiv.org/pdf/2605.27365", "2605.27365", None);
        assert_id(
            "https://arxiv.org/pdf/2605.27365v2",
            "2605.27365",
            Some("v2"),
        );
        assert_id(
            "https://arxiv.org/pdf/2605.27365v2.pdf",
            "2605.27365",
            Some("v2"),
        );
        assert_id("https://www.arxiv.org/abs/2605.27365", "2605.27365", None);
        assert_id(
            "https://www.arxiv.org/pdf/2605.27365.pdf",
            "2605.27365",
            None,
        );
        assert_id("https://arxiv.org/abs/math/0706123", "math/0706123", None);
        assert_id(
            "https://arxiv.org/pdf/math.GT/0706123v1.pdf",
            "math.GT/0706123",
            Some("v1"),
        );
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_id("  2605.27365v2\n", "2605.27365", Some("v2"));
        assert_id(
            "\t https://arxiv.org/pdf/1004.2821.pdf \r\n",
            "1004.2821",
            None,
        );
    }

    #[test]
    fn rejects_malformed_ids_without_coercion() {
        for input in [
            "",
            "   ",
            "2613.27365",
            "2600.27365",
            "0704.282",
            "0704.282101",
            "2605.2736a",
            "2605-27365",
            "2605.27365v",
            "2605.27365v0",
            "2605.27365v02",
            "2605.27365v10000",
            "2605.27365extra",
            "2605.27365/",
            "2605.27365?x=1",
            "math/0713123",
            "math/0700123",
            "math/070612",
            "math/07061230",
            "math/07061a3",
            "unknown/0706123",
            "Math/0706123",
            "math.GT.extra/0706123",
            "math./0706123",
            "math.-GT/0706123",
            "http://arxiv.org/abs/2605.27365",
            "https://arxiv.org/pdf/2605.27365.PDF",
            "https://arxiv.org/e-print/2605.27365",
            "https://arxiv.org/abs/2605.27365/",
            "https://arxiv.org/abs/2605.27365#x",
            "ｈttps://arxiv.org/abs/2605.27365",
            "٢٦٠٥.٢٧٣٦٥",
            "math/٠٧٠٦١٢٣",
        ] {
            assert!(parse_id(input).is_none(), "{input:?} should be rejected");
        }
    }

    // A real, self-contained two-page PDF matching the library test fixture.
    fn pdf() -> Vec<u8> {
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        let stream = |s: &str| format!("<< /Length {} >>\nstream\n{}\nendstream", s.len(), s);
        for object in [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] /MediaBox [0 0 400 500] >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F 5 0 R >> >> /Contents 6 0 R >>"
                .to_string(),
            "<< /Type /Page /Parent 2 0 R /Resources << >> /Contents 7 0 R >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            stream("BT /F 15 Tf 25 450 Td (How a signal travels & returns.) Tj ET"),
            stream(
                "q 200 0 0 200 60 60 cm BI /W 2 /H 2 /BPC 8 /CS /DeviceGray /F /ASCIIHexDecode ID 00ffff00> EI Q",
            ),
            "<< /Title (Signals & Noise) >>".to_string(),
        ] {
            offsets.push(pdf.len());
            writeln!(pdf, "{} 0 obj\n{object}\nendobj", offsets.len()).unwrap();
        }
        let start = pdf.len();
        pdf.push_str("xref\n0 9\n0000000000 65535 f \n");
        for n in offsets {
            writeln!(pdf, "{n:010} 00000 n ").unwrap();
        }
        writeln!(
            pdf,
            "trailer\n<< /Size 9 /Root 1 0 R /Info 8 0 R >>\nstartxref\n{start}\n%%EOF"
        )
        .unwrap();
        pdf.into_bytes()
    }

    #[test]
    fn parses_real_pdf_with_provenance_and_latex_observation() {
        tauri::async_runtime::block_on(async {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("paper.pdf");
            fs::write(&path, pdf()).unwrap();
            let identity = parse_id("https://arxiv.org/pdf/2605.27365v2.pdf").unwrap();
            let parsed = parse(&path, &identity).await.unwrap();
            assert_eq!(parsed.title.as_deref(), Some("Signals & Noise"));
            assert_eq!(parsed.pages.len(), 2);
            assert_eq!(parsed.pages[0].text(), "How a signal travels & returns.");
            assert!(parsed.pages[1].sparse);
            assert_eq!(
                parsed.provenance.origin.as_deref(),
                Some("https://arxiv.org/abs/2605.27365")
            );
            assert_eq!(parsed.provenance.revision.as_deref(), Some("v2"));
            assert_eq!(parsed.eligibility.triage, Triage::Full);
            assert!(parsed.eligibility.chapters.is_empty());
            assert_eq!(
                parsed.eligibility.observations,
                vec![LATEX_OBSERVATION.to_string()]
            );
        });
    }
}
