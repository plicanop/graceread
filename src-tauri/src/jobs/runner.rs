//! T06 job runner.
//!
//! Journal before dispatch, never replay an uncertain submission, commit
//! transcription atomically and emit `job_changed` on every durable
//! transition. The public signatures are frozen on `feat/t06-integration`.

use super::{
    ActionRequest, BoxFuture, Job, JobError, JobErrorCode, JobState, JobTransition, ProviderStatus,
    RunnerContext, Scope, Secret,
};
use std::time::{Duration, Instant};
use tokio::time::sleep;

const MAX_IMAGE_BYTES: usize = 6 * 1024 * 1024;
const MAX_TRANSCRIPTION_BYTES: usize = 1024 * 1024;
const TEST_PROVIDER_ID: &str = "connection-test";

#[cfg(test)]
const POLL_INTERVAL: Duration = Duration::from_millis(5);
#[cfg(not(test))]
const POLL_INTERVAL: Duration = Duration::from_secs(2);
#[cfg(test)]
const POLL_TIMEOUT: Duration = Duration::from_millis(100);
#[cfg(not(test))]
const POLL_TIMEOUT: Duration = Duration::from_secs(120);
#[cfg(test)]
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(5);
#[cfg(not(test))]
const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(100);

enum Step {
    Updated(Job),
    Cancelled(Job),
}

enum Race<T> {
    Cancelled(Job),
    Done(Result<T, JobError>),
}

fn emit(ctx: &RunnerContext<'_>, job: &Job) {
    (ctx.on_change)(job.clone());
}

fn get_job(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Job, JobError> {
    ctx.store
        .get(job_id)
        .map_err(super::policy::sanitize_error)?
        .ok_or_else(JobError::storage)
}

fn cancelled_job(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Option<Job>, JobError> {
    let job = get_job(ctx, job_id)?;
    if job.state == JobState::Cancelled {
        Ok(Some(job))
    } else {
        Ok(None)
    }
}

fn transition_step(
    ctx: &RunnerContext<'_>,
    job: &Job,
    next: JobTransition,
) -> Result<Step, JobError> {
    match ctx.store.transition(&job.id, job.version, next) {
        Ok(updated) => {
            emit(ctx, &updated);
            Ok(Step::Updated(updated))
        }
        Err(error) => {
            if let Some(cancelled) = cancelled_job(ctx, &job.id)? {
                Ok(Step::Cancelled(cancelled))
            } else {
                Err(super::policy::sanitize_error(error))
            }
        }
    }
}

fn mark_failed(
    ctx: &RunnerContext<'_>,
    job: &Job,
    error: &JobError,
) -> Result<Option<Job>, JobError> {
    match transition_step(
        ctx,
        job,
        JobTransition {
            state: JobState::Failed,
            provider_job_id: None,
            error_code: Some(error.code),
        },
    )? {
        Step::Updated(_) => Ok(None),
        Step::Cancelled(cancelled) => Ok(Some(cancelled)),
    }
}

fn mark_uncertain(
    ctx: &RunnerContext<'_>,
    job: &Job,
    code: JobErrorCode,
) -> Result<Option<Job>, JobError> {
    match transition_step(
        ctx,
        job,
        JobTransition {
            state: JobState::Uncertain,
            provider_job_id: None,
            error_code: Some(code),
        },
    )? {
        Step::Updated(_) => Ok(None),
        Step::Cancelled(cancelled) => Ok(Some(cancelled)),
    }
}

async fn race_cancel<T>(
    ctx: &RunnerContext<'_>,
    job_id: &str,
    future: BoxFuture<'_, Result<T, JobError>>,
) -> Result<Race<T>, JobError> {
    let mut future = future;
    loop {
        if let Some(job) = cancelled_job(ctx, job_id)? {
            return Ok(Race::Cancelled(job));
        }
        tokio::select! {
            result = future.as_mut() => return Ok(Race::Done(result)),
            _ = sleep(CANCEL_POLL_INTERVAL) => {}
        }
    }
}

async fn sleep_or_cancel(
    ctx: &RunnerContext<'_>,
    job_id: &str,
    duration: Duration,
) -> Result<Option<Job>, JobError> {
    let deadline = Instant::now() + duration;
    loop {
        if let Some(job) = cancelled_job(ctx, job_id)? {
            return Ok(Some(job));
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(None);
        }
        let chunk = (deadline - now).min(CANCEL_POLL_INTERVAL);
        sleep(chunk).await;
    }
}

fn invalid_image() -> JobError {
    JobError::new(
        JobErrorCode::InvalidScope,
        "Use a JPEG or PNG page photo up to 6 MB.",
    )
}

fn validate_image(bytes: &[u8]) -> Result<(), JobError> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err(invalid_image());
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[255, 216, 255]) {
        Ok(())
    } else {
        Err(invalid_image())
    }
}

async fn load_key(ctx: &RunnerContext<'_>) -> Result<Secret, JobError> {
    let key = ctx.credentials.load().await?;
    let key = key.ok_or_else(JobError::missing_key)?;
    if key.trim().is_empty() {
        return Err(JobError::missing_key());
    }
    if !key.as_bytes().iter().all(|byte| byte.is_ascii_graphic()) {
        return Err(JobError::invalid_key());
    }
    Ok(key)
}

// A key may have been removed or replaced while rendering or awaiting Sarvam.
async fn recheck_key(ctx: &RunnerContext<'_>, expected: &str) -> Result<(), JobError> {
    if load_key(ctx).await?.as_str() == expected {
        Ok(())
    } else {
        Err(JobError::denied())
    }
}

fn is_ambiguous_submit(code: JobErrorCode) -> bool {
    matches!(
        code,
        JobErrorCode::Offline
            | JobErrorCode::Timeout
            | JobErrorCode::UnknownOutcome
            | JobErrorCode::Incomplete
    )
}

fn is_transient_poll(code: JobErrorCode) -> bool {
    matches!(
        code,
        JobErrorCode::Offline
            | JobErrorCode::Timeout
            | JobErrorCode::RateLimited
            | JobErrorCode::UnknownOutcome
    )
}

fn is_retainable_poll(code: JobErrorCode) -> bool {
    matches!(
        code,
        JobErrorCode::MissingKey
            | JobErrorCode::Keyring
            | JobErrorCode::InvalidKey
            | JobErrorCode::Denied
            | JobErrorCode::Credits
    )
}

fn valid_provider_job_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && id != "." && id != ".."
}

pub async fn run_job(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Job, JobError> {
    run_job_inner(ctx, job_id)
        .await
        .map_err(super::policy::sanitize_error)
}

async fn run_job_inner(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Job, JobError> {
    let job = get_job(ctx, job_id)?;
    if job.state != JobState::Queued {
        return Ok(job);
    }
    match &job.scope {
        Scope::Test => run_test(ctx, job).await,
        Scope::Ocr { document_id, page } => {
            let document_id = document_id.clone();
            let page = *page;
            run_ocr(ctx, job, document_id, page).await
        }
        _ => {
            let error = JobError::invalid_scope();
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            Err(error)
        }
    }
}

async fn run_test(ctx: &RunnerContext<'_>, job: Job) -> Result<Job, JobError> {
    let key = match load_key(ctx).await {
        Ok(key) => key,
        Err(error) => {
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    let sending = match transition_step(
        ctx,
        &job,
        JobTransition {
            state: JobState::Sending,
            provider_job_id: None,
            error_code: None,
        },
    )? {
        Step::Updated(job) => job,
        Step::Cancelled(job) => return Ok(job),
    };
    let result = match race_cancel(ctx, &sending.id, ctx.transport.test_connection(&key)).await? {
        Race::Cancelled(job) => return Ok(job),
        Race::Done(result) => result,
    };
    match result {
        Ok(()) => {
            // A connection test has no remote handle. The frozen state machine
            // reaches Completed through a synthetic internal marker; resume
            // rejects non-OCR scopes so it can never be fetched.
            let submitted = match transition_step(
                ctx,
                &sending,
                JobTransition {
                    state: JobState::Submitted,
                    provider_job_id: Some(TEST_PROVIDER_ID.into()),
                    error_code: None,
                },
            )? {
                Step::Updated(job) => job,
                Step::Cancelled(job) => return Ok(job),
            };
            let fetching = match transition_step(
                ctx,
                &submitted,
                JobTransition {
                    state: JobState::Fetching,
                    provider_job_id: None,
                    error_code: None,
                },
            )? {
                Step::Updated(job) => job,
                Step::Cancelled(job) => return Ok(job),
            };
            match transition_step(
                ctx,
                &fetching,
                JobTransition {
                    state: JobState::Completed,
                    provider_job_id: None,
                    error_code: None,
                },
            )? {
                Step::Updated(job) | Step::Cancelled(job) => Ok(job),
            }
        }
        Err(error) => {
            if is_ambiguous_submit(error.code) {
                if let Some(cancelled) = mark_uncertain(ctx, &sending, error.code)? {
                    return Ok(cancelled);
                }
                return Err(error);
            }
            if let Some(cancelled) = mark_failed(ctx, &sending, &error)? {
                return Ok(cancelled);
            }
            Err(error)
        }
    }
}

async fn run_ocr(
    ctx: &RunnerContext<'_>,
    job: Job,
    document_id: String,
    page: u32,
) -> Result<Job, JobError> {
    // Recheck local eligibility before any dispatch.
    let request = ActionRequest::Ocr {
        document_id: document_id.clone(),
        page,
    };
    match super::policy::resolve_scope(ctx.catalog, &request) {
        Ok(scope) if scope == job.scope => {}
        Ok(_) => {
            let error = JobError::invalid_scope();
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
        Err(error) => {
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    }
    let key = match load_key(ctx).await {
        Ok(key) => key,
        Err(error) => {
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    let image = match ctx.renderer.render_png(&document_id, page).await {
        Ok(image) => image,
        Err(error) => {
            if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    if let Some(cancelled) = cancelled_job(ctx, &job.id)? {
        return Ok(cancelled);
    }
    if let Err(error) = validate_image(&image) {
        if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
            return Ok(cancelled);
        }
        return Err(error);
    }
    if let Err(error) = recheck_key(ctx, &key).await {
        if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
            return Ok(cancelled);
        }
        return Err(error);
    }
    let sending = match transition_step(
        ctx,
        &job,
        JobTransition {
            state: JobState::Sending,
            provider_job_id: None,
            error_code: None,
        },
    )? {
        Step::Updated(job) => job,
        Step::Cancelled(job) => return Ok(job),
    };
    let submitted_result =
        match race_cancel(ctx, &sending.id, ctx.transport.submit_ocr(&key, image)).await? {
            Race::Cancelled(job) => return Ok(job),
            Race::Done(result) => result,
        };
    let provider_job_id = match submitted_result {
        Ok(id) => id,
        Err(error) => {
            if is_ambiguous_submit(error.code) {
                if let Some(cancelled) = mark_uncertain(ctx, &sending, error.code)? {
                    return Ok(cancelled);
                }
                return Err(error);
            }
            if let Some(cancelled) = mark_failed(ctx, &sending, &error)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    if !valid_provider_job_id(&provider_job_id) {
        let error = JobError::incomplete();
        if let Some(cancelled) = mark_uncertain(ctx, &sending, error.code)? {
            return Ok(cancelled);
        }
        return Err(error);
    }
    let submitted = match transition_step(
        ctx,
        &sending,
        JobTransition {
            state: JobState::Submitted,
            provider_job_id: Some(provider_job_id.clone()),
            error_code: None,
        },
    ) {
        Ok(Step::Updated(job)) => job,
        Ok(Step::Cancelled(job)) => return Ok(job),
        Err(_) => {
            // The POST may already have been charged. Never leave the job in
            // Sending or retry the submission; record the unknown outcome.
            let error = JobError::unknown_outcome();
            if let Some(cancelled) = mark_uncertain(ctx, &sending, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    let fetching = match transition_step(
        ctx,
        &submitted,
        JobTransition {
            state: JobState::Fetching,
            provider_job_id: None,
            error_code: None,
        },
    )? {
        Step::Updated(job) => job,
        Step::Cancelled(job) => return Ok(job),
    };
    poll_and_commit(
        ctx,
        fetching,
        &key,
        &provider_job_id,
        document_id,
        page,
        false,
    )
    .await
}

async fn poll_and_commit(
    ctx: &RunnerContext<'_>,
    job: Job,
    key: &str,
    provider_job_id: &str,
    document_id: String,
    page: u32,
    single_status_attempt: bool,
) -> Result<Job, JobError> {
    let deadline = Instant::now() + POLL_TIMEOUT;
    let mut status_attempts = 0usize;
    loop {
        if let Some(cancelled) = cancelled_job(ctx, &job.id)? {
            return Ok(cancelled);
        }
        if Instant::now() >= deadline {
            let error = JobError::timeout();
            if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
        if single_status_attempt && status_attempts >= 1 {
            return Ok(job);
        }
        status_attempts += 1;
        if let Err(error) = recheck_key(ctx, key).await {
            if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
        let status = match race_cancel(
            ctx,
            &job.id,
            ctx.transport.fetch_status(key, provider_job_id),
        )
        .await?
        {
            Race::Cancelled(job) => return Ok(job),
            Race::Done(result) => result,
        };
        match status {
            Ok(ProviderStatus::Pending) => {
                if single_status_attempt {
                    return Ok(job);
                }
                if let Some(cancelled) = sleep_or_cancel(ctx, &job.id, POLL_INTERVAL).await? {
                    return Ok(cancelled);
                }
            }
            Ok(ProviderStatus::Completed) => break,
            Ok(ProviderStatus::PartiallyCompleted) | Ok(ProviderStatus::Failed) => {
                let error = JobError::incomplete();
                if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                    return Ok(cancelled);
                }
                return Err(error);
            }
            Err(error) => {
                if is_transient_poll(error.code) {
                    if single_status_attempt {
                        if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                            return Ok(cancelled);
                        }
                        return Err(error);
                    }
                    if let Some(cancelled) = sleep_or_cancel(ctx, &job.id, POLL_INTERVAL).await? {
                        return Ok(cancelled);
                    }
                } else if is_retainable_poll(error.code) {
                    if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                        return Ok(cancelled);
                    }
                    return Err(error);
                } else if error.code == JobErrorCode::Incomplete
                    || error.code == JobErrorCode::InvalidScope
                {
                    if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                        return Ok(cancelled);
                    }
                    return Err(error);
                } else {
                    return Err(error);
                }
            }
        }
    }
    loop {
        if let Some(cancelled) = cancelled_job(ctx, &job.id)? {
            return Ok(cancelled);
        }
        if Instant::now() >= deadline {
            let error = JobError::timeout();
            if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
        if let Err(error) = recheck_key(ctx, key).await {
            if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
        let result = match race_cancel(
            ctx,
            &job.id,
            ctx.transport.fetch_results(key, provider_job_id),
        )
        .await?
        {
            Race::Cancelled(job) => return Ok(job),
            Race::Done(result) => result,
        };
        match result {
            Ok(text) => {
                if text.trim().is_empty() || text.len() > MAX_TRANSCRIPTION_BYTES {
                    let error = JobError::incomplete();
                    if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                        return Ok(cancelled);
                    }
                    return Err(error);
                }
                match ctx.store.commit_transcription(
                    &job.id,
                    job.version,
                    &document_id,
                    page,
                    &text,
                ) {
                    Ok(completed) => {
                        emit(ctx, &completed);
                        return Ok(completed);
                    }
                    Err(error) => {
                        if error.code == JobErrorCode::Busy {
                            if let Some(cancelled) = cancelled_job(ctx, &job.id)? {
                                return Ok(cancelled);
                            }
                            if let Some(current) = ctx.store.get(&job.id)?
                                && current.state == JobState::Completed
                            {
                                return Ok(current);
                            }
                            return Err(error);
                        }
                        if (error.code == JobErrorCode::Incomplete
                            || error.code == JobErrorCode::InvalidScope)
                            && let Some(cancelled) = mark_failed(ctx, &job, &error)?
                        {
                            return Ok(cancelled);
                        }
                        return Err(error);
                    }
                }
            }
            Err(error) => {
                if is_transient_poll(error.code) {
                    if let Some(cancelled) = sleep_or_cancel(ctx, &job.id, POLL_INTERVAL).await? {
                        return Ok(cancelled);
                    }
                } else if is_retainable_poll(error.code) {
                    if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                        return Ok(cancelled);
                    }
                    return Err(error);
                } else if error.code == JobErrorCode::Incomplete
                    || error.code == JobErrorCode::InvalidScope
                {
                    if let Some(cancelled) = mark_failed(ctx, &job, &error)? {
                        return Ok(cancelled);
                    }
                    return Err(error);
                } else {
                    return Err(error);
                }
            }
        }
    }
}

pub async fn resume_job(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Job, JobError> {
    resume_job_inner(ctx, job_id)
        .await
        .map_err(super::policy::sanitize_error)
}

async fn resume_job_inner(ctx: &RunnerContext<'_>, job_id: &str) -> Result<Job, JobError> {
    let job = get_job(ctx, job_id)?;
    let (document_id, page) = match &job.scope {
        Scope::Ocr { document_id, page } if !document_id.is_empty() && *page > 0 => {
            (document_id.clone(), *page)
        }
        _ => return Err(JobError::invalid_scope()),
    };
    match job.state {
        JobState::Completed | JobState::Cancelled => return Ok(job),
        JobState::Submitted | JobState::Fetching | JobState::Uncertain => {}
        _ => return Err(JobError::busy()),
    }
    let provider_job_id = ctx
        .store
        .provider_job_id(&job.id)
        .map_err(super::policy::sanitize_error)?
        .filter(|id| valid_provider_job_id(id))
        .ok_or_else(|| {
            if job.state == JobState::Uncertain {
                JobError::unknown_outcome()
            } else {
                JobError::invalid_scope()
            }
        })?;
    let job = match job.state {
        JobState::Submitted | JobState::Uncertain => match transition_step(
            ctx,
            &job,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        )? {
            Step::Updated(job) => job,
            Step::Cancelled(job) => return Ok(job),
        },
        JobState::Fetching => job,
        _ => unreachable!(),
    };
    let key = match load_key(ctx).await {
        Ok(key) => key,
        Err(error) => {
            if let Some(cancelled) = mark_uncertain(ctx, &job, error.code)? {
                return Ok(cancelled);
            }
            return Err(error);
        }
    };
    poll_and_commit(ctx, job, &key, &provider_job_id, document_id, page, true).await
}

#[allow(dead_code)]
pub async fn recover_jobs(ctx: &RunnerContext<'_>) -> Result<Vec<Job>, JobError> {
    recover_jobs_inner(ctx)
        .await
        .map_err(super::policy::sanitize_error)
}

async fn recover_jobs_inner(ctx: &RunnerContext<'_>) -> Result<Vec<Job>, JobError> {
    let before = ctx.store.list()?;
    let recovered = ctx.store.recover()?;
    for job in &recovered {
        let changed = match before.iter().find(|old| old.id == job.id) {
            None => true,
            Some(old) => {
                old.version != job.version
                    || old.state != job.state
                    || old.error_code != job.error_code
                    || old.external_active != job.external_active
            }
        };
        if changed {
            emit(ctx, job);
        }
    }
    Ok(recovered)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{MemoryCredentialStore, MemoryJobStore};
    use super::super::{
        DocumentCatalog, DocumentInfo, EligibilityInfo, JobStore, NewJob, PageInfo, PageRenderer,
        ProviderTransport, Triage,
    };
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct Catalog {
        page: PageInfo,
        image: Vec<u8>,
        render_error: bool,
    }

    impl Catalog {
        fn sparse() -> Self {
            Self {
                page: PageInfo {
                    sparse: true,
                    transcription: None,
                    word_count: 0,
                },
                image: b"\x89PNG\r\n\x1a\npage".to_vec(),
                render_error: false,
            }
        }
    }

    impl DocumentCatalog for Catalog {
        fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError> {
            Ok(DocumentInfo {
                id: document_id.to_string(),
                format: "pdf".into(),
                page_count: 4,
                eligibility: Some(EligibilityInfo {
                    triage: Triage::Full,
                    chapters: Vec::new(),
                    observations: Vec::new(),
                }),
            })
        }

        fn page(&self, _document_id: &str, _page: u32) -> Result<PageInfo, JobError> {
            Ok(self.page.clone())
        }

        fn chapter_text(
            &self,
            _document_id: &str,
            _first_page: u32,
            _page_count: u32,
        ) -> Result<String, JobError> {
            Ok("chapter body".into())
        }
    }

    impl PageRenderer for Catalog {
        fn render_png<'a>(
            &'a self,
            _document_id: &'a str,
            _page: u32,
        ) -> BoxFuture<'a, Result<Vec<u8>, JobError>> {
            let image = self.image.clone();
            let render_error = self.render_error;
            Box::pin(async move {
                if render_error {
                    Err(JobError::storage())
                } else {
                    Ok(image)
                }
            })
        }
    }

    struct MockTransport {
        submits: AtomicUsize,
        statuses: AtomicUsize,
        results: AtomicUsize,
        tests: AtomicUsize,
        submit: Mutex<Result<String, JobError>>,
        status_queue: Mutex<VecDeque<Result<ProviderStatus, JobError>>>,
        result: Mutex<Result<String, JobError>>,
        test: Mutex<Result<(), JobError>>,
    }

    impl MockTransport {
        fn success() -> Self {
            Self {
                submits: AtomicUsize::new(0),
                statuses: AtomicUsize::new(0),
                results: AtomicUsize::new(0),
                tests: AtomicUsize::new(0),
                submit: Mutex::new(Ok("provider-1".into())),
                status_queue: Mutex::new(VecDeque::from([Ok(ProviderStatus::Completed)])),
                result: Mutex::new(Ok("transcribed text".into())),
                test: Mutex::new(Ok(())),
            }
        }

        fn set_statuses(&self, statuses: Vec<Result<ProviderStatus, JobError>>) {
            *self.status_queue.lock().unwrap() = statuses.into();
        }

        fn set_result(&self, result: Result<String, JobError>) {
            *self.result.lock().unwrap() = result;
        }

        fn submit_calls(&self) -> usize {
            self.submits.load(Ordering::SeqCst)
        }

        fn status_calls(&self) -> usize {
            self.statuses.load(Ordering::SeqCst)
        }

        fn result_calls(&self) -> usize {
            self.results.load(Ordering::SeqCst)
        }

        fn test_calls(&self) -> usize {
            self.tests.load(Ordering::SeqCst)
        }
    }

    impl ProviderTransport for MockTransport {
        fn submit_ocr<'a>(
            &'a self,
            _key: &'a str,
            _image: Vec<u8>,
        ) -> BoxFuture<'a, Result<String, JobError>> {
            self.submits.fetch_add(1, Ordering::SeqCst);
            let result = self.submit.lock().unwrap().clone();
            Box::pin(async move { result })
        }

        fn fetch_status<'a>(
            &'a self,
            _key: &'a str,
            _provider_job_id: &'a str,
        ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
            self.statuses.fetch_add(1, Ordering::SeqCst);
            let result = self
                .status_queue
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(ProviderStatus::Completed));
            Box::pin(async move { result })
        }

        fn fetch_results<'a>(
            &'a self,
            _key: &'a str,
            _provider_job_id: &'a str,
        ) -> BoxFuture<'a, Result<String, JobError>> {
            self.results.fetch_add(1, Ordering::SeqCst);
            let result = self.result.lock().unwrap().clone();
            Box::pin(async move { result })
        }

        fn test_connection<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
            self.tests.fetch_add(1, Ordering::SeqCst);
            let result = self.test.lock().unwrap().clone();
            Box::pin(async move { result })
        }
    }

    struct FailingStore {
        inner: MemoryJobStore,
    }

    impl FailingStore {
        fn new() -> Self {
            Self {
                inner: MemoryJobStore::default(),
            }
        }
    }

    impl JobStore for FailingStore {
        fn create(&self, job: NewJob) -> Result<Job, JobError> {
            self.inner.create(job)
        }

        fn get(&self, id: &str) -> Result<Option<Job>, JobError> {
            self.inner.get(id)
        }

        fn list(&self) -> Result<Vec<Job>, JobError> {
            self.inner.list()
        }

        fn transition(
            &self,
            id: &str,
            expected_version: u64,
            next: JobTransition,
        ) -> Result<Job, JobError> {
            if next.state == JobState::Sending {
                return Err(JobError::storage());
            }
            self.inner.transition(id, expected_version, next)
        }

        fn commit_transcription(
            &self,
            id: &str,
            expected_version: u64,
            document_id: &str,
            page: u32,
            text: &str,
        ) -> Result<Job, JobError> {
            self.inner
                .commit_transcription(id, expected_version, document_id, page, text)
        }

        fn provider_job_id(&self, id: &str) -> Result<Option<String>, JobError> {
            self.inner.provider_job_id(id)
        }

        fn recover(&self) -> Result<Vec<Job>, JobError> {
            self.inner.recover()
        }
    }

    fn ocr_job(store: &dyn JobStore, id: &str, page: u32) -> Job {
        store
            .create(NewJob {
                id: id.into(),
                scope: Scope::Ocr {
                    document_id: "doc-1".into(),
                    page,
                },
            })
            .unwrap()
    }

    #[test]
    fn ocr_job_submits_polls_commits_and_emits_changes() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-1", 1);
            let completed = run_job(&ctx, &job.id).await.unwrap();
            assert_eq!(completed.state, JobState::Completed);
            assert_eq!(completed.error_code, None);
            assert_eq!(
                store.transcription("doc-1", 1).as_deref(),
                Some("transcribed text")
            );
            assert_eq!(transport.submit_calls(), 1);
            assert_eq!(transport.status_calls(), 1);
            assert_eq!(transport.result_calls(), 1);
            let states: Vec<_> = changes
                .lock()
                .unwrap()
                .iter()
                .map(|job| job.state)
                .collect();
            assert_eq!(
                states,
                vec![
                    JobState::Sending,
                    JobState::Submitted,
                    JobState::Fetching,
                    JobState::Completed
                ]
            );
        });
    }

    #[test]
    fn removal_after_acknowledgement_stops_all_followup_requests() {
        use super::super::CredentialStore;
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let on_change = |job: Job| {
                if job.state == JobState::Submitted {
                    let mut deletion = credentials.delete();
                    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
                    assert!(matches!(
                        deletion.as_mut().poll(&mut cx),
                        std::task::Poll::Ready(Ok(()))
                    ));
                }
            };
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "removed", 1);
            assert_eq!(
                run_job(&ctx, &job.id).await.unwrap_err().code,
                JobErrorCode::MissingKey
            );
            assert_eq!(
                store.get(&job.id).unwrap().unwrap().state,
                JobState::Uncertain
            );
            assert_eq!(transport.submit_calls(), 1);
            assert_eq!(transport.status_calls() + transport.result_calls(), 0);
        });
    }

    #[test]
    fn test_job_runs_fixed_connection_test_and_completes() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = store
                .create(NewJob {
                    id: "test-job".into(),
                    scope: Scope::Test,
                })
                .unwrap();
            let completed = run_job(&ctx, &job.id).await.unwrap();
            assert_eq!(completed.state, JobState::Completed);
            assert_eq!(transport.test_calls(), 1);
            assert_eq!(transport.submit_calls(), 0);
        });
    }

    #[test]
    fn missing_key_and_invalid_image_fail_before_dispatch() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);

            let missing = MemoryCredentialStore::new();
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &missing,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-missing", 1);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::MissingKey,
                    ..
                })
            ));
            assert_eq!(store.get(&job.id).unwrap().unwrap().state, JobState::Failed);
            assert_eq!(transport.submit_calls(), 0);

            let credentials = MemoryCredentialStore::with_key("test-key");
            let mut bad_catalog = Catalog::sparse();
            bad_catalog.image = b"not an image".to_vec();
            let ctx = RunnerContext {
                store: &store,
                catalog: &bad_catalog,
                renderer: &bad_catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-image", 2);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ));
            assert_eq!(store.get(&job.id).unwrap().unwrap().state, JobState::Failed);
            assert_eq!(transport.submit_calls(), 0);
        });
    }

    #[test]
    fn journaling_failure_fails_closed_before_submit() {
        tauri::async_runtime::block_on(async {
            let store = FailingStore::new();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-fail", 1);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::Storage,
                    ..
                })
            ));
            assert_eq!(transport.submit_calls(), 0);
            assert_eq!(store.get(&job.id).unwrap().unwrap().state, JobState::Queued);
        });
    }

    #[test]
    fn cancellation_during_polling_stops_late_writes() {
        tauri::async_runtime::block_on(async {
            let store = Arc::new(MemoryJobStore::default());
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            transport.set_statuses((0..1000).map(|_| Ok(ProviderStatus::Pending)).collect());
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &*store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&*store, "job-cancel", 1);
            let cancel_store = store.clone();
            let cancel = tokio::spawn(async move {
                sleep(Duration::from_millis(20)).await;
                let _ = super::super::policy::cancel_job(&*cancel_store, "job-cancel");
            });
            let result = run_job(&ctx, &job.id).await.unwrap();
            cancel.await.unwrap();
            assert_eq!(result.state, JobState::Cancelled);
            assert_eq!(
                store.get(&job.id).unwrap().unwrap().state,
                JobState::Cancelled
            );
            assert!(store.transcription("doc-1", 1).is_none());
            assert_eq!(transport.submit_calls(), 1);
            assert_eq!(transport.result_calls(), 0);
        });
    }

    #[test]
    fn recovery_never_replays_and_emits_only_changed_jobs() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let queued = ocr_job(&store, "queued", 1);
            let sending = ocr_job(&store, "sending", 2);
            let sending = store
                .transition(
                    &sending.id,
                    sending.version,
                    JobTransition {
                        state: JobState::Sending,
                        provider_job_id: None,
                        error_code: None,
                    },
                )
                .unwrap();
            let submitted = ocr_job(&store, "submitted", 3);
            let sending2 = store
                .transition(
                    &submitted.id,
                    submitted.version,
                    JobTransition {
                        state: JobState::Sending,
                        provider_job_id: None,
                        error_code: None,
                    },
                )
                .unwrap();
            let submitted = store
                .transition(
                    &sending2.id,
                    sending2.version,
                    JobTransition {
                        state: JobState::Submitted,
                        provider_job_id: Some("provider-3".into()),
                        error_code: None,
                    },
                )
                .unwrap();
            let recovered = recover_jobs(&ctx).await.unwrap();
            assert_eq!(
                store.get(&queued.id).unwrap().unwrap().state,
                JobState::Cancelled
            );
            let after_sending = store.get(&sending.id).unwrap().unwrap();
            assert_eq!(after_sending.state, JobState::Uncertain);
            assert_eq!(after_sending.error_code, Some(JobErrorCode::UnknownOutcome));
            assert_eq!(
                store.get(&submitted.id).unwrap().unwrap().state,
                JobState::Submitted
            );
            assert_eq!(transport.submit_calls(), 0);
            assert!(recovered.iter().any(|job| job.id == sending.id));
            let emitted: Vec<_> = changes
                .lock()
                .unwrap()
                .iter()
                .map(|job| job.id.clone())
                .collect();
            assert!(emitted.contains(&queued.id));
            assert!(emitted.contains(&sending.id));
            assert!(!emitted.contains(&submitted.id));
        });
    }

    #[test]
    fn resume_with_known_provider_id_fetches_without_submit() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-resume", 1);
            let sending = store
                .transition(
                    &job.id,
                    job.version,
                    JobTransition {
                        state: JobState::Sending,
                        provider_job_id: None,
                        error_code: None,
                    },
                )
                .unwrap();
            let submitted = store
                .transition(
                    &job.id,
                    sending.version,
                    JobTransition {
                        state: JobState::Submitted,
                        provider_job_id: Some("provider-resume".into()),
                        error_code: None,
                    },
                )
                .unwrap();
            let resumed =
                super::super::policy::resume_job(&store, &credentials, &transport, &submitted.id)
                    .unwrap();
            assert_eq!(resumed.state, JobState::Fetching);
            let completed = resume_job(&ctx, &resumed.id).await.unwrap();
            assert_eq!(completed.state, JobState::Completed);
            assert_eq!(transport.submit_calls(), 0);
            assert_eq!(transport.status_calls(), 1);
            assert_eq!(transport.result_calls(), 1);
            assert_eq!(
                store.transcription("doc-1", 1).as_deref(),
                Some("transcribed text")
            );
        });
    }

    #[test]
    fn resume_without_known_handle_is_rejected() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-uncertain", 1);
            let sending = store
                .transition(
                    &job.id,
                    job.version,
                    JobTransition {
                        state: JobState::Sending,
                        provider_job_id: None,
                        error_code: None,
                    },
                )
                .unwrap();
            store
                .transition(
                    &job.id,
                    sending.version,
                    JobTransition {
                        state: JobState::Uncertain,
                        provider_job_id: None,
                        error_code: Some(JobErrorCode::UnknownOutcome),
                    },
                )
                .unwrap();
            let result = resume_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::UnknownOutcome,
                    ..
                })
            ));
            assert_eq!(transport.submit_calls(), 0);
            assert_eq!(transport.status_calls(), 0);
        });
    }

    #[test]
    fn poll_timeout_marks_uncertain_and_retains_handle() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            transport.set_statuses((0..1000).map(|_| Ok(ProviderStatus::Pending)).collect());
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-timeout", 1);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::Timeout,
                    ..
                })
            ));
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Uncertain);
            assert_eq!(after.error_code, Some(JobErrorCode::Timeout));
            assert_eq!(
                store.provider_job_id(&job.id).unwrap().as_deref(),
                Some("provider-1")
            );
            assert_eq!(transport.submit_calls(), 1);
            assert_eq!(transport.result_calls(), 0);
        });
    }

    #[test]
    fn partial_or_empty_output_is_incomplete() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            transport.set_statuses(vec![Ok(ProviderStatus::PartiallyCompleted)]);
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-partial", 1);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::Incomplete,
                    ..
                })
            ));
            assert_eq!(store.get(&job.id).unwrap().unwrap().state, JobState::Failed);

            let transport = MockTransport::success();
            transport.set_result(Ok("   ".into()));
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-empty", 2);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::Incomplete,
                    ..
                })
            ));
            assert_eq!(store.get(&job.id).unwrap().unwrap().state, JobState::Failed);
        });
    }

    #[test]
    fn invalid_key_during_polling_marks_uncertain_without_replay() {
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("test-key");
            let transport = MockTransport::success();
            transport.set_statuses(vec![Err(JobError::invalid_key())]);
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-key", 1);
            let result = run_job(&ctx, &job.id).await;
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidKey,
                    ..
                })
            ));
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Uncertain);
            assert_eq!(after.error_code, Some(JobErrorCode::InvalidKey));
            assert_eq!(transport.submit_calls(), 1);
            assert_eq!(transport.result_calls(), 0);
        });
    }

    #[test]
    fn credential_replacement_during_in_flight_status_read_stops_follow_up() {
        use tokio::sync::Notify;
        struct GatedTransport {
            submits: AtomicUsize,
            statuses: AtomicUsize,
            results: AtomicUsize,
            status_started: Notify,
            release_status: Notify,
        }
        impl ProviderTransport for GatedTransport {
            fn submit_ocr<'a>(
                &'a self,
                _key: &'a str,
                _image: Vec<u8>,
            ) -> BoxFuture<'a, Result<String, JobError>> {
                self.submits.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Ok("provider-1".into()) })
            }
            fn fetch_status<'a>(
                &'a self,
                _key: &'a str,
                _provider_job_id: &'a str,
            ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
                self.statuses.fetch_add(1, Ordering::SeqCst);
                Box::pin(async move {
                    self.status_started.notify_one();
                    self.release_status.notified().await;
                    Ok(ProviderStatus::Completed)
                })
            }
            fn fetch_results<'a>(
                &'a self,
                _key: &'a str,
                _provider_job_id: &'a str,
            ) -> BoxFuture<'a, Result<String, JobError>> {
                self.results.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Ok("transcribed text".into()) })
            }
            fn test_connection<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
                Box::pin(async { Ok(()) })
            }
        }
        tauri::async_runtime::block_on(async {
            let store = MemoryJobStore::default();
            let catalog = Catalog::sparse();
            let credentials = MemoryCredentialStore::with_key("old-key");
            let transport = GatedTransport {
                submits: AtomicUsize::new(0),
                statuses: AtomicUsize::new(0),
                results: AtomicUsize::new(0),
                status_started: Notify::new(),
                release_status: Notify::new(),
            };
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = RunnerContext {
                store: &store,
                catalog: &catalog,
                renderer: &catalog,
                credentials: &credentials,
                transport: &transport,
                on_change: &on_change,
            };
            let job = ocr_job(&store, "job-status-swap", 1);
            let swap = async {
                transport.status_started.notified().await;
                credentials.set("new-key");
                transport.release_status.notify_one();
            };
            let (result, ()) = tokio::join!(run_job(&ctx, &job.id), swap);
            assert!(matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::Denied,
                    ..
                })
            ));
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Uncertain);
            assert_eq!(after.error_code, Some(JobErrorCode::Denied));
            assert_eq!(transport.submits.load(Ordering::SeqCst), 1);
            assert_eq!(transport.statuses.load(Ordering::SeqCst), 1);
            assert_eq!(transport.results.load(Ordering::SeqCst), 0);
            assert_eq!(store.transcription("doc-1", 1), None);
        });
    }
}
