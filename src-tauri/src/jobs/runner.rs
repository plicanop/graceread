//! T06 job runner.
//!
//! Track B replaces the stubs below with the real cancellable, resumable
//! runner: journal before dispatch, never replay an uncertain submission,
//! commit transcription atomically and emit `job_changed` on every durable
//! transition. The public signatures are frozen on `feat/t06-integration`.

use super::{Job, JobError, JobErrorCode, RunnerContext};

pub async fn run_job(_ctx: &RunnerContext<'_>, _job_id: &str) -> Result<Job, JobError> {
    Err(JobError::new(
        JobErrorCode::Busy,
        "Job runner is not implemented.",
    ))
}

pub async fn resume_job(_ctx: &RunnerContext<'_>, _job_id: &str) -> Result<Job, JobError> {
    Err(JobError::new(
        JobErrorCode::Busy,
        "Job resume is not implemented.",
    ))
}

pub async fn recover_jobs(_ctx: &RunnerContext<'_>) -> Result<Vec<Job>, JobError> {
    // Stub: does not recover any jobs and never replays a submission.
    Ok(Vec::new())
}
