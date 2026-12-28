//! Test-only in-memory doubles for the frozen T06 traits.

use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct MemoryJobStore {
    inner: Mutex<MemoryJobState>,
}

#[derive(Default)]
struct MemoryJobState {
    checkpoints: HashMap<String, Checkpoint>,
    editions: Vec<Edition>,
    jobs: HashMap<String, StoredJob>,
    transcriptions: HashMap<(String, u32), String>,
}

#[derive(Clone)]
struct StoredJob {
    job: Job,
    provider_job_id: Option<String>,
}

impl MemoryJobStore {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn transcription(&self, document_id: &str, page: u32) -> Option<String> {
        self.inner
            .lock()
            .unwrap()
            .transcriptions
            .get(&(document_id.to_string(), page))
            .cloned()
    }

    fn active_ocr_exists(state: &MemoryJobState, document_id: &str, page: u32) -> bool {
        state.jobs.values().any(|stored| {
            stored.job.state.is_active()
                && matches!(
                    &stored.job.scope,
                    Scope::Ocr {
                        document_id: existing_document,
                        page: existing_page,
                    } if existing_document == document_id && *existing_page == page
                )
        })
    }
}

impl JobStore for MemoryJobStore {
    fn create(&self, job: NewJob) -> Result<Job, JobError> {
        if !job.scope.is_supported_in_t06() && !job.scope.is_composition() {
            return Err(JobError::invalid_scope());
        }
        let mut state = self.inner.lock().unwrap();
        if state.jobs.contains_key(&job.id) {
            return Err(JobError::busy());
        }
        if let Scope::Ocr { document_id, page } = &job.scope
            && Self::active_ocr_exists(&state, document_id, *page)
        {
            return Err(JobError::busy());
        }
        let created = Job {
            id: job.id.clone(),
            scope: job.scope,
            state: JobState::Queued,
            version: 1,
            external_active: false,
            error_code: None,
        };
        state.jobs.insert(
            job.id,
            StoredJob {
                job: created.clone(),
                provider_job_id: None,
            },
        );
        Ok(created)
    }

    fn get(&self, id: &str) -> Result<Option<Job>, JobError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .jobs
            .get(id)
            .map(|stored| stored.job.clone()))
    }

    fn list(&self) -> Result<Vec<Job>, JobError> {
        let state = self.inner.lock().unwrap();
        let mut jobs: Vec<Job> = state
            .jobs
            .values()
            .map(|stored| stored.job.clone())
            .collect();
        jobs.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(jobs)
    }

    fn transition(
        &self,
        id: &str,
        expected_version: u64,
        next: JobTransition,
    ) -> Result<Job, JobError> {
        let mut state = self.inner.lock().unwrap();
        let stored = state.jobs.get_mut(id).ok_or_else(JobError::storage)?;
        if stored.job.version != expected_version {
            return Err(JobError::busy());
        }
        let next_pass = stored.job.scope.is_composition()
            && stored.job.state == JobState::Fetching
            && next.state == JobState::Sending;
        if !(next_pass || stored.job.state.can_transition_to(next.state)) {
            return Err(JobError::new(
                JobErrorCode::Busy,
                "This job cannot move to that state.",
            ));
        }
        if next.state == JobState::Submitted && next.provider_job_id.is_none() {
            return Err(JobError::new(
                JobErrorCode::Incomplete,
                "A submitted job needs a provider identifier.",
            ));
        }
        if let Some(provider_job_id) = next.provider_job_id {
            stored.provider_job_id = Some(provider_job_id);
        }
        stored.job.state = next.state;
        stored.job.version += 1;
        stored.job.error_code = next.error_code;
        stored.job.external_active = next.state.is_external_active();
        Ok(stored.job.clone())
    }

    fn commit_transcription(
        &self,
        id: &str,
        expected_version: u64,
        document_id: &str,
        page: u32,
        text: &str,
    ) -> Result<Job, JobError> {
        if text.trim().is_empty() || text.len() > 1024 * 1024 {
            return Err(JobError::incomplete());
        }
        let mut state = self.inner.lock().unwrap();
        let (version, job_state, scope) = {
            let stored = state.jobs.get(id).ok_or_else(JobError::storage)?;
            (
                stored.job.version,
                stored.job.state,
                stored.job.scope.clone(),
            )
        };
        if version != expected_version {
            return Err(JobError::busy());
        }
        if job_state != JobState::Fetching {
            return Err(JobError::new(
                JobErrorCode::Busy,
                "Only a fetching job can commit a transcription.",
            ));
        }
        match &scope {
            Scope::Ocr {
                document_id: job_document,
                page: job_page,
            } if job_document == document_id && *job_page == page => {}
            _ => return Err(JobError::invalid_scope()),
        }
        let key = (document_id.to_string(), page);
        if state.transcriptions.contains_key(&key) {
            return Err(JobError::new(
                JobErrorCode::Busy,
                "This page already has a committed transcription.",
            ));
        }
        state.transcriptions.insert(key, text.to_string());
        let stored = state.jobs.get_mut(id).ok_or_else(JobError::storage)?;
        stored.job.state = JobState::Completed;
        stored.job.version += 1;
        stored.job.error_code = None;
        stored.job.external_active = false;
        Ok(stored.job.clone())
    }

    fn provider_job_id(&self, id: &str) -> Result<Option<String>, JobError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .jobs
            .get(id)
            .and_then(|stored| stored.provider_job_id.clone()))
    }

    fn recover(&self) -> Result<Vec<Job>, JobError> {
        let mut state = self.inner.lock().unwrap();
        for stored in state.jobs.values_mut() {
            match stored.job.state {
                JobState::Queued => {
                    stored.job.state = JobState::Cancelled;
                    stored.job.version += 1;
                    stored.job.external_active = false;
                }
                JobState::Sending => {
                    stored.job.state = JobState::Uncertain;
                    stored.job.version += 1;
                    stored.job.error_code = Some(JobErrorCode::UnknownOutcome);
                    stored.job.external_active = false;
                }
                _ => {}
            }
        }
        let mut jobs: Vec<Job> = state
            .jobs
            .values()
            .map(|stored| stored.job.clone())
            .collect();
        jobs.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(jobs)
    }
}

#[derive(Default)]
pub struct MemoryCredentialStore {
    inner: Mutex<Option<Secret>>,
}

impl MemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_key(key: &str) -> Self {
        Self {
            inner: Mutex::new(Some(Secret::new(key.to_string()))),
        }
    }

    #[allow(dead_code)]
    pub fn set(&self, key: &str) {
        *self.inner.lock().unwrap() = Some(Secret::new(key.to_string()));
    }

    #[allow(dead_code)]
    pub fn clear(&self) {
        *self.inner.lock().unwrap() = None;
    }
}

impl CredentialStore for MemoryCredentialStore {
    fn load<'a>(&'a self) -> BoxFuture<'a, Result<Option<Secret>, JobError>> {
        Box::pin(async move { Ok(self.inner.lock().unwrap().clone()) })
    }

    fn save<'a>(&'a self, key: Secret) -> BoxFuture<'a, Result<(), JobError>> {
        Box::pin(async move {
            *self.inner.lock().unwrap() = Some(key);
            Ok(())
        })
    }

    fn delete<'a>(&'a self) -> BoxFuture<'a, Result<(), JobError>> {
        Box::pin(async move {
            *self.inner.lock().unwrap() = None;
            Ok(())
        })
    }
}

use crate::composition::{Checkpoint, Edition, EditionStore, EditionSummary};

impl EditionStore for MemoryJobStore {
    fn checkpoint(&self, id: &str) -> Result<Option<Checkpoint>, JobError> {
        Ok(self.inner.lock().unwrap().checkpoints.get(id).cloned())
    }
    fn save_checkpoint(&self, version: u64, checkpoint: &Checkpoint) -> Result<Job, JobError> {
        let mut state = self.inner.lock().unwrap();
        let id = &checkpoint.progress.job_id;
        let job = &mut state.jobs.get_mut(id).ok_or_else(JobError::storage)?.job;
        if job.version != version || job.state != JobState::Sending || !job.scope.is_composition() {
            return Err(JobError::busy());
        }
        job.version += 1;
        job.state = JobState::Fetching;
        job.external_active = false;
        let updated = job.clone();
        state.checkpoints.insert(id.clone(), checkpoint.clone());
        Ok(updated)
    }
    fn publish(&self, id: &str, version: u64, edition: &Edition) -> Result<Job, JobError> {
        let mut state = self.inner.lock().unwrap();
        if state.editions.iter().any(|e| {
            e.summary.id == edition.summary.id
                || (e.summary.scope.target_id() == edition.summary.scope.target_id()
                    && e.summary.version == edition.summary.version)
        }) {
            return Err(JobError::busy());
        }
        let job = &mut state.jobs.get_mut(id).ok_or_else(JobError::storage)?.job;
        if job.version != version
            || job.state != JobState::Fetching
            || job.scope != edition.summary.scope
        {
            return Err(JobError::busy());
        }
        job.version += 1;
        job.state = JobState::Completed;
        job.external_active = false;
        let updated = job.clone();
        state.editions.push(edition.clone());
        state.checkpoints.remove(id);
        Ok(updated)
    }
    fn list_editions(&self, document: &str) -> Result<Vec<EditionSummary>, JobError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .editions
            .iter()
            .rev()
            .filter(|e| e.summary.scope.target_id().as_deref() == Some(document))
            .map(|e| e.summary.clone())
            .collect())
    }
    fn get_edition(&self, id: &str) -> Result<Option<Edition>, JobError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .editions
            .iter()
            .find(|e| e.summary.id == id)
            .cloned())
    }
}
