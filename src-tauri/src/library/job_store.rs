//! T06 SQLite job journal and document catalog.
//!
//! Track A replaces the stubs below with the schema-3 `jobs` table,
//! atomic transitions, transcription commit and recovery. The public
//! signatures are frozen on `feat/t06-integration`.

use crate::jobs::{
    BoxFuture, DocumentCatalog, DocumentInfo, Job, JobError, JobErrorCode, JobStore, JobTransition,
    NewJob, PageInfo, PageRenderer,
};
use std::path::Path;

pub struct SqliteJobStore;

impl SqliteJobStore {
    pub fn open(_root: &Path) -> Result<Self, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }
}

impl JobStore for SqliteJobStore {
    fn create(&self, _job: NewJob) -> Result<Job, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn get(&self, _id: &str) -> Result<Option<Job>, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn list(&self) -> Result<Vec<Job>, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn transition(
        &self,
        _id: &str,
        _expected_version: u64,
        _next: JobTransition,
    ) -> Result<Job, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn commit_transcription(
        &self,
        _id: &str,
        _expected_version: u64,
        _document_id: &str,
        _page: u32,
        _text: &str,
    ) -> Result<Job, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn provider_job_id(&self, _id: &str) -> Result<Option<String>, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn recover(&self) -> Result<Vec<Job>, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }
}

impl DocumentCatalog for SqliteJobStore {
    fn document(&self, _document_id: &str) -> Result<DocumentInfo, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn page(&self, _document_id: &str, _page: u32) -> Result<PageInfo, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }

    fn chapter_text(
        &self,
        _document_id: &str,
        _first_page: u32,
        _page_count: u32,
    ) -> Result<String, JobError> {
        Err(JobError::new(
            JobErrorCode::Storage,
            "Job store is not implemented.",
        ))
    }
}

impl PageRenderer for SqliteJobStore {
    fn render_png<'a>(
        &'a self,
        _document_id: &'a str,
        _page: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, JobError>> {
        Box::pin(async {
            Err(JobError::new(
                JobErrorCode::Storage,
                "Job store is not implemented.",
            ))
        })
    }
}
