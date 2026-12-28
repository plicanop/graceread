mod adapters;
pub(crate) mod editions;
mod ir;
pub(crate) mod job_store;
mod pdf;
mod store;

#[cfg(test)]
mod tests;

use adapters::Format;
use base64::{Engine, engine::general_purpose::STANDARD};
use ir::{Anchor, Document, Matches, Note, Page};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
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

fn root(app: &AppHandle) -> Result<PathBuf> {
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
    local(path, move |db| {
        let title = Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled document");
        db.insert(&id, title, temp, format, parsed)
    })
    .await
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
