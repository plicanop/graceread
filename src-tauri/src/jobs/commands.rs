//! Tauri command wiring for the frozen T06 IPC surface.
//!
//! The command layer is intentionally thin: it opens the local store, reads
//! the in-memory grant state and delegates all authority decisions to
//! `jobs::policy` and `jobs::runner`.

use super::{
    ActionPreview, ActionRequest, Job, JobError, JobErrorCode, JobStore, RunnerContext,
    policy::{self, GrantStore},
    runner,
};
use crate::library::job_store::SqliteJobStore;
use crate::sarvam::{KeyringCredentialStore, scan::SarvamTransport};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub struct Runtime {
    pub grants: GrantStore,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            grants: GrantStore::new(),
        }
    }
}

fn root(app: &AppHandle) -> Result<PathBuf, JobError> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| JobError::new(JobErrorCode::Storage, "Could not locate local app data."))?
        .join("v1"))
}

fn open_store(app: &AppHandle) -> Result<SqliteJobStore, JobError> {
    SqliteJobStore::open(&root(app)?)
}

#[tauri::command]
pub async fn preview_action(
    app: AppHandle,
    window: WebviewWindow,
    request: ActionRequest,
) -> Result<ActionPreview, JobError> {
    let store = open_store(&app)?;
    let runtime = app.state::<Runtime>();
    policy::preview_action(&store, &runtime.grants, window.label(), request)
}

#[tauri::command]
pub async fn start_job(
    app: AppHandle,
    window: WebviewWindow,
    grant_id: String,
) -> Result<Job, JobError> {
    let store = open_store(&app)?;
    let credentials = KeyringCredentialStore::new(app.config().identifier.clone());
    let transport = SarvamTransport::new();
    let job = {
        let runtime = app.state::<Runtime>();
        policy::start_job(
            &store,
            &credentials,
            &runtime.grants,
            &transport,
            window.label(),
            &grant_id,
        )?
    };
    spawn_runner(app, job.id.clone(), false);
    Ok(job)
}

#[tauri::command]
pub async fn list_jobs(app: AppHandle) -> Result<Vec<Job>, JobError> {
    let store = open_store(&app)?;
    store.list()
}

#[tauri::command]
pub async fn cancel_job(app: AppHandle, job_id: String) -> Result<Job, JobError> {
    let store = open_store(&app)?;
    let runtime = app.state::<Runtime>();
    runtime.grants.invalidate_all();
    policy::cancel_job(&store, &job_id)
}

#[tauri::command]
pub async fn resume_job(app: AppHandle, job_id: String) -> Result<Job, JobError> {
    let store = open_store(&app)?;
    let credentials = KeyringCredentialStore::new(app.config().identifier.clone());
    let transport = SarvamTransport::new();
    let job = policy::resume_job(&store, &credentials, &transport, &job_id)?;
    spawn_runner(app, job.id.clone(), true);
    Ok(job)
}

fn spawn_runner(app: AppHandle, job_id: String, resume: bool) {
    tauri::async_runtime::spawn(async move {
        let Ok(store) = open_store(&app) else {
            return;
        };
        let credentials = KeyringCredentialStore::new(app.config().identifier.clone());
        let transport = SarvamTransport::new();
        let on_change = |job: Job| {
            let _ = app.emit("job_changed", &job);
        };
        let ctx = RunnerContext {
            store: &store,
            catalog: &store,
            renderer: &store,
            credentials: &credentials,
            transport: &transport,
            on_change: &on_change,
        };
        let _ = if resume {
            runner::resume_job(&ctx, &job_id).await
        } else {
            runner::run_job(&ctx, &job_id).await
        };
    });
}
