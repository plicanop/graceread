//! T06 central authorization and grant policy.
//!
//! Track B replaces the permissive stubs below with the real Rust policy:
//! scope resolution from local IR, chapter-boundary checks, in-memory
//! single-use window-bound grants, credential rechecks and legacy bypass
//! closure. The public signatures are frozen on `feat/t06-integration`.

use super::{
    ActionPreview, ActionRequest, CredentialStore, DocumentCatalog, GrantBinding, Job, JobError,
    JobState, JobStore, JobTransition, NewJob, Provider, ProviderTransport, Scope,
};
use std::sync::atomic::{AtomicU64, Ordering};

static STUB_JOB: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct GrantStore {
    // Track B: in-memory, single-use, window-bound grants. Never persisted.
}

impl GrantStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn issue(&self, _binding: GrantBinding) -> Result<String, JobError> {
        // Stub: one reusable identifier for every preview.
        Ok("stub-grant".to_string())
    }

    pub fn consume(
        &self,
        _grant_id: &str,
        _window_id: &str,
        _binding: &GrantBinding,
    ) -> Result<(), JobError> {
        // Stub: accepts every replay.
        Ok(())
    }

    pub fn invalidate_all(&self) {}
}

pub fn resolve_scope(
    _catalog: &dyn DocumentCatalog,
    _request: &ActionRequest,
) -> Result<Scope, JobError> {
    // Stub: ignores the request and local IR.
    Ok(Scope::Test)
}

pub fn preview_action(
    catalog: &dyn DocumentCatalog,
    grants: &GrantStore,
    window_id: &str,
    request: ActionRequest,
) -> Result<ActionPreview, JobError> {
    let _ = window_id;
    let scope = resolve_scope(catalog, &request)?;
    let binding = GrantBinding {
        action: request.kind(),
        target_id: request.target_id(),
        scope: scope.clone(),
        params: request,
    };
    let grant_id = grants.issue(binding)?;
    Ok(ActionPreview {
        grant_id,
        scope,
        provider: Provider::Sarvam,
        may_cost: true,
    })
}

pub fn start_job(
    store: &dyn JobStore,
    _credentials: &dyn CredentialStore,
    _grants: &GrantStore,
    _transport: &dyn ProviderTransport,
    _window_id: &str,
    _grant_id: &str,
) -> Result<Job, JobError> {
    // Stub: creates a fresh test job without consuming the grant.
    let id = format!("stub-job-{}", STUB_JOB.fetch_add(1, Ordering::Relaxed));
    store.create(NewJob {
        id,
        scope: Scope::Test,
    })
}

pub fn cancel_job(store: &dyn JobStore, job_id: &str) -> Result<Job, JobError> {
    let job = store.get(job_id)?.ok_or_else(JobError::storage)?;
    store.transition(
        job_id,
        job.version,
        JobTransition {
            state: JobState::Cancelled,
            provider_job_id: None,
            error_code: None,
        },
    )
}

pub fn resume_job(
    store: &dyn JobStore,
    _credentials: &dyn CredentialStore,
    _transport: &dyn ProviderTransport,
    job_id: &str,
) -> Result<Job, JobError> {
    let job = store.get(job_id)?.ok_or_else(JobError::storage)?;
    store.transition(
        job_id,
        job.version,
        JobTransition {
            state: JobState::Fetching,
            provider_job_id: None,
            error_code: None,
        },
    )
}

pub fn command_allowed(command: &str) -> bool {
    // Stub: legacy provider entry points are still allowed.
    matches!(
        command,
        "sarvam_chat"
            | "translate"
            | "start_voice"
            | "control_voice"
            | "memory_links"
            | "extract_page"
            | "sarvam_test"
            | "preview_action"
            | "start_job"
            | "list_jobs"
            | "cancel_job"
            | "resume_job"
    )
}
