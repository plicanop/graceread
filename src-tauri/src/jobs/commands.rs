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
use crate::composition::{CompositionProgress, PROGRESS_EVENT, pipeline};
use crate::library::job_store::SqliteJobStore;
use crate::sarvam::{KeyringCredentialStore, scan::SarvamTransport};
use std::{collections::HashSet, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub struct Runtime {
    pub grants: GrantStore,
    running: Mutex<HashSet<String>>,
    recovered: Mutex<bool>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            grants: GrantStore::new(),
            running: Mutex::default(),
            recovered: Mutex::default(),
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
    let store = SqliteJobStore::open(&root(app)?)?;
    // Serialize the first journal access before any command can enqueue work.
    // A failed transaction leaves recovery pending for the next local access.
    let runtime = app.state::<Runtime>();
    let mut recovered = runtime.recovered.lock().map_err(|_| JobError::busy())?;
    if !*recovered {
        store.recover()?;
        *recovered = true;
    }
    Ok(store)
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
    app.state::<Runtime>()
        .running
        .lock()
        .map_err(|_| JobError::busy())?
        .insert(job.id.clone());
    spawn_runner(app, job.id.clone(), false);
    Ok(job)
}

#[tauri::command]
pub async fn list_jobs(app: AppHandle) -> Result<Vec<Job>, JobError> {
    let store = open_store(&app)?;
    let mut jobs = store.list()?;
    let runtime = app.state::<Runtime>();
    let running = runtime.running.lock().map_err(|_| JobError::busy())?;
    for job in &mut jobs {
        // Durable checkpoints survive a restart. Live requests do not.
        job.external_active &= running.contains(&job.id);
    }
    Ok(jobs)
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
    let runtime = app.state::<Runtime>();
    if !runtime
        .running
        .lock()
        .map_err(|_| JobError::busy())?
        .insert(job_id.clone())
    {
        return Err(JobError::busy());
    }
    let job = match policy::resume_job(&store, &credentials, &transport, &job_id) {
        Ok(job) => job,
        Err(error) => {
            runtime
                .running
                .lock()
                .map_err(|_| JobError::busy())?
                .remove(&job_id);
            return Err(error);
        }
    };
    spawn_runner(app, job.id.clone(), true);
    Ok(job)
}

fn spawn_runner(app: AppHandle, job_id: String, resume: bool) {
    tauri::async_runtime::spawn(async move {
        run(&app, &job_id, resume).await;
        if let Ok(mut running) = app.state::<Runtime>().running.lock() {
            running.remove(&job_id);
            // A single status check can finish while the remote job is pending.
            if let Ok(store) = open_store(&app)
                && let Ok(Some(mut job)) = store.get(&job_id)
                && job.external_active
            {
                job.external_active = false;
                let _ = app.emit("job_changed", &job);
            }
        }
    });
}

// The desktop harness enables this cfg only for its isolated debug build.
#[allow(unexpected_cfgs)]
async fn run(app: &AppHandle, job_id: &str, resume: bool) {
    let Ok(store) = open_store(app) else {
        return;
    };
    let Ok(Some(job)) = store.get(job_id) else {
        return;
    };
    let credentials = KeyringCredentialStore::new(app.config().identifier.clone());
    if job.scope.is_composition() {
        #[cfg(not(all(debug_assertions, graceread_desktop_test)))]
        let transport = crate::sarvam::composition::SarvamCompositionTransport::new();
        #[cfg(all(debug_assertions, graceread_desktop_test))]
        let transport = pipeline::harness::desktop::Offline;
        let verifier = crate::composition::verification::Verifier;
        let renderer = crate::composition::topology::Renderer;
        let on_job = |job: Job| {
            let _ = app.emit("job_changed", &job);
        };
        let on_progress = |progress: CompositionProgress| {
            let _ = app.emit(PROGRESS_EVENT, &progress);
            #[cfg(all(debug_assertions, graceread_desktop_test))]
            if progress.version == 2 {
                // Give the test time to cancel or close at a committed pass boundary.
                std::thread::sleep(std::time::Duration::from_secs(10));
            }
        };
        let ctx = pipeline::CompositionContext {
            store: &store,
            catalog: &store,
            editions: &store,
            credentials: &credentials,
            transport: &transport,
            verifier: &verifier,
            renderer: &renderer,
            on_job: &on_job,
            on_progress: &on_progress,
        };
        let _ = if resume {
            pipeline::resume_composition(&ctx, job_id).await
        } else {
            pipeline::run_composition(&ctx, job_id).await
        };
        return;
    }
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
        runner::resume_job(&ctx, job_id).await
    } else {
        runner::run_job(&ctx, job_id).await
    };
}
