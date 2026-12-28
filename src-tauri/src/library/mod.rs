mod adapters;
mod ir;
mod pdf;
mod store;

#[cfg(test)]
mod tests;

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

async fn import(path: PathBuf, name: String, bytes: Vec<u8>) -> Result<Document> {
    if bytes.len() > pdf::MAX_BYTES || !bytes.starts_with(b"%PDF-") {
        return Err(Error("Choose a valid, unlocked PDF up to 128 MB."));
    }
    let (id, temp) = local(path.clone(), move |db| {
        let id = identity(&bytes);
        let temp = db.stage(&bytes)?;
        Ok((id, temp))
    })
    .await?;
    let parsed = pdf::parse(temp.path()).await?;
    local(path, move |db| {
        let title = Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled PDF");
        db.insert(&id, title, temp, parsed)
    })
    .await
}

#[tauri::command]
pub async fn import_pdf(app: AppHandle, request: Request<'_>) -> Result<Document> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(Error("Choose a PDF file."));
    };
    if bytes.len() > pdf::MAX_BYTES {
        return Err(Error("Choose a PDF up to 128 MB."));
    }
    let name = request
        .headers()
        .get("x-source-name")
        .filter(|v| v.len() <= 2048)
        .and_then(|v| STANDARD.decode(v.as_bytes()).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();
    import(root(&app)?, name, bytes.to_vec()).await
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
    let path = local(root(&app)?, move |db| db.source(&id, page)).await?;
    Ok(Response::new(pdf::render(&path, page).await?))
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

// Only the separate, deliberate extraction action can cross this boundary.
// Resolve the selected page in Rust. No document or arbitrary path is sent to the provider.
#[tauri::command]
pub async fn extract_page(app: AppHandle, id: String, page: u32) -> Result<String> {
    let selected = id.clone();
    let source = local(root(&app)?, move |db| {
        let baseline = db.page(&selected, page)?;
        if !baseline.sparse || baseline.transcription.is_some() {
            return Err(Error("This page already has readable text."));
        }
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
