mod adapters;
pub(crate) mod editions;
mod ir;
pub(crate) mod job_store;
mod pdf;
mod store;
mod title;

#[cfg(test)]
mod tests;

use adapters::Format;
use base64::{Engine, engine::general_purpose::STANDARD};
use ir::{Anchor, Document, Matches, Note, Page};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use store::Store;
use tauri::{
    AppHandle, Manager,
    ipc::{InvokeBody, Request, Response},
};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Error(&'static str);
pub type Result<T> = std::result::Result<T, Error>;
const STORAGE: Error = Error(
    "Could not access the local library. Check free space and folder permissions, then retry.",
);
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        STORAGE
    }
}
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        STORAGE
    }
}

pub(crate) fn root(app: &AppHandle) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| STORAGE)?
        .join("v1"))
}

async fn local<T: Send + 'static>(
    path: PathBuf,
    work: impl FnOnce(&mut Store) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || work(&mut Store::open(&path)?))
        .await
        .map_err(|_| STORAGE)?
}

fn identity(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Import one supported source format. Detection is local; every adapter
/// parses with zero network access and zero AI involvement (D-005).
/// `origin` is a declared import origin (an arXiv URL or id). A recognised
/// arXiv origin records provenance; anything else imports without it.
async fn import(
    path: PathBuf,
    name: String,
    bytes: Vec<u8>,
    origin: Option<String>,
) -> Result<Document> {
    if bytes.is_empty() || bytes.len() > pdf::MAX_BYTES {
        return Err(Error("Choose a non-empty document up to 128 MB."));
    }
    let format = adapters::detect(&name, &bytes).ok_or(Error(
        "Choose a supported document: PDF, EPUB, Markdown or a static HTML essay.",
    ))?;
    let (id, temp) = local(path.clone(), move |db| {
        let id = identity(&bytes);
        let temp = db.stage(&bytes)?;
        Ok((id, temp))
    })
    .await?;
    let arxiv = origin.as_deref().and_then(adapters::arxiv::parse_id);
    let parsed = match format {
        Format::Pdf if arxiv.is_some() => {
            adapters::arxiv::parse(temp.path(), arxiv.as_ref().unwrap()).await?
        }
        Format::Pdf => {
            let imported = pdf::parse(temp.path()).await?;
            adapters::Parsed {
                title: imported.title,
                eligibility: adapters::triage(Vec::new(), &imported.pages),
                provenance: adapters::Provenance::default(),
                pages: imported.pages,
            }
        }
        Format::Epub => adapters::epub::parse(temp.path()).await?,
        Format::Markdown => adapters::markdown::parse(temp.path()).await?,
        Format::Html => adapters::web::parse(temp.path()).await?,
    };
    local(path, move |db| db.insert(&id, &name, temp, format, parsed)).await
}

#[tauri::command]
pub async fn import_pdf(app: AppHandle, request: Request<'_>) -> Result<Document> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Error("Choose a document file."));
    };
    let name = request
        .headers()
        .get("x-source-name")
        .filter(|v| v.len() <= 2048)
        .and_then(|v| STANDARD.decode(v.as_bytes()).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\']))
        .ok_or(Error("Choose a file with a valid, shorter name."))?;
    import(root(&app)?, name, bytes.to_vec(), None).await
}

#[tauri::command]
pub async fn list_documents(app: AppHandle) -> Result<Vec<Document>> {
    local(root(&app)?, |db| db.list()).await
}

#[tauri::command]
pub async fn read_page(app: AppHandle, id: String, page: u32) -> Result<Page> {
    local(root(&app)?, move |db| db.page(&id, page)).await
}

/// A read-only Page-1 PDF specimen for Desk and Library plates.
/// Serialized as `{ "dataUrl": "data:image/png;base64,…", "width": u32, "height": u32 }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateThumbnail {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}

const THUMBNAIL_CACHE_CAP: usize = 256;

fn thumbnail_cache() -> &'static Mutex<BTreeMap<(PathBuf, String), PlateThumbnail>> {
    static CACHE: OnceLock<Mutex<BTreeMap<(PathBuf, String), PlateThumbnail>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn cached_thumbnail(root: &Path, document_id: &str) -> Option<PlateThumbnail> {
    thumbnail_cache()
        .lock()
        .ok()?
        .get(&(root.to_path_buf(), document_id.to_owned()))
        .cloned()
}

fn cache_thumbnail(root: &Path, document_id: &str, thumbnail: &PlateThumbnail) {
    if let Ok(mut cache) = thumbnail_cache().lock() {
        let key = (root.to_path_buf(), document_id.to_owned());
        if cache.len() >= THUMBNAIL_CACHE_CAP
            && !cache.contains_key(&key)
            && let Some(evict) = cache.keys().next().cloned()
        {
            cache.remove(&evict);
        }
        cache.insert(key, thumbnail.clone());
    }
}

#[cfg(test)]
fn clear_thumbnail_cache() {
    if let Ok(mut cache) = thumbnail_cache().lock() {
        cache.clear();
    }
}

async fn plate_thumbnail_at(root: PathBuf, document_id: String) -> Option<PlateThumbnail> {
    if let Some(thumbnail) = cached_thumbnail(&root, &document_id) {
        return Some(thumbnail);
    }
    // A read-only display lookup must not create a library database.
    if !root.join("library.sqlite3").is_file() {
        return None;
    }
    let source = {
        let id = document_id.clone();
        local(root.clone(), move |db| {
            if db.format(&id)? != Format::Pdf {
                return Err(Error("Plate thumbnails require a PDF."));
            }
            db.source(&id, 1)
        })
        .await
        .ok()?
    };
    let image = pdf::render_thumbnail(&source).await.ok()?;
    let (width, height) = pdf::png_dimensions(&image)?;
    if width > pdf::THUMBNAIL_MAX_WIDTH {
        return None;
    }
    let thumbnail = PlateThumbnail {
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(&image)),
        width,
        height,
    };
    cache_thumbnail(&root, &document_id, &thumbnail);
    Some(thumbnail)
}

/// Local-only Page-1 specimen renderer. Non-PDF documents, missing sources and
/// damaged PDFs return `Ok(None)` so the Library grid keeps its typographic
/// fallback instead of surfacing an error.
#[tauri::command]
pub async fn render_plate_thumbnail(
    app: AppHandle,
    document_id: String,
) -> Result<Option<PlateThumbnail>> {
    let Ok(root) = root(&app) else {
        return Ok(None);
    };
    Ok(plate_thumbnail_at(root, document_id).await)
}

#[tauri::command]
pub async fn render_page(app: AppHandle, id: String, page: u32) -> Result<Response> {
    let (path, format) = local(root(&app)?, move |db| {
        let path = db.source(&id, page)?;
        Ok((path, db.format(&id)?))
    })
    .await?;
    renderable(format)?;
    Ok(Response::new(pdf::render(&path, page).await?))
}

/// Page-image rendering exists only for PDF sources. A text format still
/// has its full word index, search, notes and position; its reading surface uses read_page.
fn renderable(format: Format) -> Result<()> {
    if format == Format::Pdf {
        Ok(())
    } else {
        Err(Error(
            "Bitmap rendering requires a PDF. Open this document in the text reader.",
        ))
    }
}

#[tauri::command]
pub async fn save_position(app: AppHandle, id: String, page: u32, offset: f64) -> Result<()> {
    local(root(&app)?, move |db| db.position(&id, page, offset)).await
}

#[tauri::command]
pub async fn search_document(app: AppHandle, id: String, query: String) -> Result<Matches> {
    local(root(&app)?, move |db| db.search(&id, &query)).await
}

#[tauri::command]
pub async fn list_notes(app: AppHandle, id: String) -> Result<Vec<Note>> {
    local(root(&app)?, move |db| db.notes(&id)).await
}

#[tauri::command]
pub async fn save_note(
    app: AppHandle,
    id: String,
    note_id: Option<i64>,
    anchor: Anchor,
    body: String,
) -> Result<()> {
    local(root(&app)?, move |db| {
        db.save_note(&id, note_id, anchor, &body)
    })
    .await
}

#[tauri::command]
pub async fn delete_note(app: AppHandle, id: String, note_id: i64) -> Result<()> {
    local(root(&app)?, move |db| db.delete_note(&id, note_id)).await
}

#[allow(dead_code)]
fn require_scan(format: Format, page: &Page) -> Result<()> {
    if format != Format::Pdf || !page.sparse || page.transcription.is_some() {
        return Err(Error(
            "Extraction requires a sparse PDF page without a transcription.",
        ));
    }
    Ok(())
}

// Only the separate, deliberate extraction action can cross this boundary.
// Resolve the selected page in Rust. No document or arbitrary path is sent to the provider.
#[allow(dead_code)]
#[tauri::command]
pub async fn extract_page(app: AppHandle, id: String, page: u32) -> Result<String> {
    let selected = id.clone();
    let source = local(root(&app)?, move |db| {
        let baseline = db.page(&selected, page)?;
        require_scan(db.format(&selected)?, &baseline)?;
        db.source(&selected, page)
    })
    .await?;
    let image = pdf::render(&source, page).await?;
    let text = crate::sarvam::scan::scan_page(app.clone(), image)
        .await
        .map_err(Error)?;
    local(root(&app)?, move |db| {
        db.transcribe(&id, page, &text)?;
        Ok(text)
    })
    .await
}
