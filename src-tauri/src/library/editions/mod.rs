use super::job_store::SqliteJobStore;
use crate::composition::{Checkpoint, CompositionProgress, Edition, EditionStore, EditionSummary};
use crate::jobs::{Job, JobError};
use tauri::AppHandle;

// Phase 0 fails closed. Track B replaces these bodies with transactional operations.
impl EditionStore for SqliteJobStore {
    fn checkpoint(&self, _job_id: &str) -> Result<Option<Checkpoint>, JobError> {
        Err(JobError::storage())
    }
    fn save_checkpoint(
        &self,
        _expected_version: u64,
        _checkpoint: &Checkpoint,
    ) -> Result<Job, JobError> {
        Err(JobError::storage())
    }
    fn publish(
        &self,
        _job_id: &str,
        _expected_version: u64,
        _edition: &Edition,
    ) -> Result<Job, JobError> {
        Err(JobError::storage())
    }
    fn list_editions(&self, _document_id: &str) -> Result<Vec<EditionSummary>, JobError> {
        Err(JobError::storage())
    }
    fn get_edition(&self, _edition_id: &str) -> Result<Option<Edition>, JobError> {
        Err(JobError::storage())
    }
}

async fn read<T: Send + 'static>(
    app: AppHandle,
    id: String,
    query: impl FnOnce(&SqliteJobStore, &str) -> Result<T, JobError> + Send + 'static,
) -> Result<T, JobError> {
    if id.trim().is_empty() || id.len() > 200 {
        return Err(JobError::invalid_scope());
    }
    let root = super::root(&app).map_err(|_| JobError::storage())?;
    tauri::async_runtime::spawn_blocking(move || query(&SqliteJobStore::open(&root)?, &id))
        .await
        .map_err(|_| JobError::storage())?
}

#[tauri::command]
pub async fn list_editions(
    app: AppHandle,
    document_id: String,
) -> Result<Vec<EditionSummary>, JobError> {
    read(app, document_id, SqliteJobStore::list_editions).await
}

#[tauri::command]
pub async fn get_edition(app: AppHandle, edition_id: String) -> Result<Option<Edition>, JobError> {
    read(app, edition_id, SqliteJobStore::get_edition).await
}

#[tauri::command]
pub async fn get_composition_progress(
    app: AppHandle,
    job_id: String,
) -> Result<Option<CompositionProgress>, JobError> {
    read(app, job_id, |db, id| {
        Ok(db.checkpoint(id)?.map(|c| c.progress))
    })
    .await
}
