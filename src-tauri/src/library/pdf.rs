use super::{
    Error, Result,
    ir::{Page, Word},
};
use roxmltree::Node;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

const INVALID: Error =
    Error("Could not read this PDF. Check that it is complete, unlocked and not damaged.");
const TOO_LARGE: Error =
    Error("This PDF exceeds the local reader's processing limits. Try a smaller document.");
const RENDER: Error =
    Error("Could not render this PDF page. Check your local source or try another page.");
pub const MAX_BYTES: usize = 128 * 1024 * 1024;
pub const THUMBNAIL_MAX_WIDTH: u32 = 420;

async fn run(tool: &str, args: &[&str], source: &Path, max: u64) -> Result<Vec<u8>> {
    // No shell, no user-supplied paths, no inherited stdin, no private parser logs.
    let mut command = Command::new(format!("/usr/bin/{tool}"));
    // Host Poppler must resolve its own libraries even inside a bundled AppImage.
    command.env_remove("LD_LIBRARY_PATH");
    command.args(args).arg(source);
    if tool == "pdftotext" {
        command.arg("-");
    }
    let mut child = command
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Error("Install the Poppler tools (poppler on Arch Linux) to open PDFs."))?;
    timeout(Duration::from_secs(45), async {
        let mut buffer = Vec::new();
        child
            .stdout
            .take()
            .ok_or(INVALID)?
            .take(max + 1)
            .read_to_end(&mut buffer)
            .await
            .map_err(|_| INVALID)?;
        if buffer.len() as u64 > max {
            return Err(TOO_LARGE);
        }
        if !child.wait().await.map_err(|_| INVALID)?.success() {
            return Err(if tool == "pdftoppm" { RENDER } else { INVALID });
        }
        Ok(buffer)
    })
    .await
    .map_err(|_| Error("Reading this PDF timed out. Try a smaller or repaired copy."))?
}

pub async fn render(source: &Path, page: u32) -> Result<Vec<u8>> {
    if !source.is_file() {
        return Err(Error(
            "Local PDF missing. Reimport the original file to restore it.",
        ));
    }
    let n = page.to_string();
    let image = run(
        "pdftoppm",
        &[
            "-cropbox",
            "-f",
            &n,
            "-l",
            &n,
            "-singlefile",
            "-scale-to",
            "2000",
            "-png",
        ],
        source,
        16 * 1024 * 1024,
    )
    .await?;
    if !image.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(RENDER);
    }
    Ok(image)
}

/// Render page 1 as a small PNG bounded to `THUMBNAIL_MAX_WIDTH` pixels wide.
/// The width limit is enforced both in Poppler's arguments and by the caller
/// checking the decoded PNG header.
pub async fn render_thumbnail(source: &Path) -> Result<Vec<u8>> {
    if !source.is_file() {
        return Err(Error(
            "Local PDF missing. Reimport the original file to restore it.",
        ));
    }
    let width = THUMBNAIL_MAX_WIDTH.to_string();
    let image = run(
        "pdftoppm",
        &[
            "-cropbox",
            "-f",
            "1",
            "-l",
            "1",
            "-singlefile",
            "-scale-to-x",
            &width,
            "-scale-to-y",
            "-1",
            "-png",
        ],
        source,
        4 * 1024 * 1024,
    )
    .await?;
    if png_dimensions(&image).is_none() {
        return Err(RENDER);
    }
    Ok(image)
}

/// Read PNG IHDR dimensions without decoding the image.
pub fn png_dimensions(image: &[u8]) -> Option<(u32, u32)> {
    if image.len() < 24 || !image.starts_with(b"\x89PNG\r\n\x1a\n") || &image[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(image[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(image[20..24].try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

pub struct Import {
    pub title: Option<String>,
    pub pages: Vec<Page>,
}

pub async fn parse(source: &Path) -> Result<Import> {
    let info = run("pdfinfo", &[], source, 1024 * 1024).await?;
    let count: u32 = String::from_utf8_lossy(&info)
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("Pages:")?.trim().parse().ok())
        .filter(|&count| count > 0)
        .ok_or(INVALID)?;
    if count > 5000 {
        return Err(TOO_LARGE);
    }
    render(source, 1).await?;
    let mut import = Import {
        title: None,
        pages: Vec::new(),
    };
    let mut remaining = 256 * 1024 * 1024;
    for start in (1..=count).step_by(32) {
        let end = (start + 31).min(count);
        let xml = run(
            "pdftotext",
            &[
                "-cropbox",
                "-bbox-layout",
                "-enc",
                "UTF-8",
                "-f",
                &start.to_string(),
                "-l",
                &end.to_string(),
            ],
            source,
            remaining.min(32 * 1024 * 1024),
        )
        .await?;
        remaining -= xml.len() as u64;
        import = tauri::async_runtime::spawn_blocking(move || {
            append(&mut import, &xml)?;
            Ok::<_, Error>(import)
        })
        .await
        .map_err(|_| INVALID)??;
        if import.pages.len() != end as usize {
            return Err(INVALID);
        }
    }
    Ok(import)
}

fn number(node: Node<'_, '_>, key: &str) -> Result<f32> {
    node.attribute(key)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .ok_or(INVALID)
}

fn append(import: &mut Import, xml: &[u8]) -> Result<()> {
    let data = std::str::from_utf8(xml).map_err(|_| INVALID)?;
    // Discard Poppler's HTML doctype. No entity resolver or webview HTML.
    let html = &data[data.find("<html").ok_or(INVALID)?..];
    let repaired;
    let tree = match roxmltree::Document::parse(html) {
        // Poppler can emit raw glyph codes forbidden by XML 1.0. Mark each
        // unknown glyph in the text index without dropping its word or box.
        Err(roxmltree::Error::NonXmlChar(..)) => {
            repaired = html.replace(
                |c| matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}'),
                "\u{fffd}",
            );
            roxmltree::Document::parse(&repaired)
        }
        result => result,
    }.map_err(|_| INVALID)?;
    if import.pages.is_empty() {
        import.title = tree
            .descendants()
            .find(|n| n.has_tag_name("title"))
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(256).collect());
    }
    for page in tree.descendants().filter(|n| n.has_tag_name("page")) {
        let (w, h) = (number(page, "width")?, number(page, "height")?);
        if w <= 0.0 || h <= 0.0 {
            return Err(INVALID);
        }
        let mut words = Vec::new();
        for word in page.descendants().filter(|n| n.has_tag_name("word")) {
            let (x, y) = (number(word, "xMin")? / w, number(word, "yMin")? / h);
            let (right, bottom) = (number(word, "xMax")? / w, number(word, "yMax")? / h);
            let rect = [x, y, right - x, bottom - y];
            if !rect.iter().all(|v| v.is_finite()) {
                return Err(INVALID);
            }
            for part in word.text().unwrap_or_default().split_whitespace() {
                words.push(Word {
                    text: part.to_string(),
                    rect,
                });
            }
        }
        let sparse = words
            .iter()
            .flat_map(|w| w.text.chars())
            .filter(|c| c.is_alphanumeric())
            .take(12)
            .count()
            < 12;
        import.pages.push(Page {
            words,
            sparse,
            transcription: None,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmapped_glyphs_keep_their_place_without_relaxing_xml_validation() {
        let mut import = Import {
            title: None,
            pages: vec![],
        };
        let xml = b"<html><page width='100' height='100'>\
            <word xMin='10' yMin='20' xMax='20' yMax='30'>A&amp;B</word>\
            <word xMin='20' yMin='20' xMax='30' yMax='30'>\x01</word>\
            <word xMin='30' yMin='20' xMax='40' yMax='30'>C\x10D</word>\
            </page></html>";
        append(&mut import, xml).unwrap();
        let page = &import.pages[0];
        assert_eq!(page.text(), "A&B \u{fffd} C\u{fffd}D");
        assert_eq!(page.words[1].rect[0], 0.2);
        assert!(append(&mut import, b"<html><page>\x01</html>").is_err());
        assert!(append(&mut import, b"<html>\xff</html>").is_err());
    }
}
