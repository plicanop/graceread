//! T06 SQLite job journal and document catalog.
//!
//! The journal stores only durable job identity, scope, state, version,
//! provider handle and safe error code. Grants, credentials, images, prompts
//! and responses never enter SQLite. `externalActive` is derived from state.

use super::{
    adapters::{Eligibility, Format, Triage as AdapterTriage},
    ir::Page,
    pdf,
    store::Store,
};
use crate::jobs::{
    BoxFuture, ChapterInfo, DocumentCatalog, DocumentInfo, EligibilityInfo, Job, JobError,
    JobErrorCode, JobState, JobStore, JobTransition, NewJob, PageInfo, PageRenderer, Scope, Triage,
};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

pub struct SqliteJobStore {
    store: Mutex<Store>,
}

impl SqliteJobStore {
    pub fn open(root: &Path) -> Result<Self, JobError> {
        let store = Store::open(root).map_err(|_| JobError::storage())?;
        Ok(Self {
            store: Mutex::new(store),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Store>, JobError> {
        self.store.lock().map_err(|_| JobError::storage())
    }

    pub(super) fn lock_store(&self) -> Result<MutexGuard<'_, Store>, JobError> {
        self.lock()
    }
}

pub(super) fn map_db_error(_: rusqlite::Error) -> JobError {
    JobError::storage()
}

pub(super) fn is_constraint(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(code, _)
            if code.code == rusqlite::ErrorCode::ConstraintViolation
    )
}

pub(super) fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

const MAX_INTENTION_CHARS: usize = 2000;

fn validate_intention(intention: &Option<String>) -> Result<(), JobError> {
    if intention
        .as_ref()
        .is_some_and(|value| value.chars().count() > MAX_INTENTION_CHARS)
    {
        return Err(JobError::invalid_scope());
    }
    Ok(())
}

struct RawJob {
    id: String,
    kind: String,
    document: Option<String>,
    page: Option<i64>,
    intention: Option<String>,
    chapter_index: Option<i64>,
    first_page: Option<i64>,
    page_count: Option<i64>,
    state: String,
    version: i64,
    provider_job_id: Option<String>,
    error_code: Option<String>,
}

pub(super) struct JobRow {
    pub(super) job: Job,
    pub(super) provider_job_id: Option<String>,
}

fn raw_job(row: &Row<'_>) -> rusqlite::Result<RawJob> {
    Ok(RawJob {
        id: row.get(0)?,
        kind: row.get(1)?,
        document: row.get(2)?,
        page: row.get(3)?,
        intention: row.get(4)?,
        chapter_index: row.get(5)?,
        first_page: row.get(6)?,
        page_count: row.get(7)?,
        state: row.get(8)?,
        version: row.get(9)?,
        provider_job_id: row.get(10)?,
        error_code: row.get(11)?,
    })
}

impl RawJob {
    fn into_job(self) -> Result<JobRow, JobError> {
        let scope = match self.kind.as_str() {
            "test" => {
                if self.document.is_some()
                    || self.page.is_some()
                    || self.intention.is_some()
                    || self.chapter_index.is_some()
                    || self.first_page.is_some()
                    || self.page_count.is_some()
                {
                    return Err(JobError::storage());
                }
                Scope::Test
            }
            "ocr" => {
                if self.intention.is_some()
                    || self.chapter_index.is_some()
                    || self.first_page.is_some()
                    || self.page_count.is_some()
                {
                    return Err(JobError::storage());
                }
                let document_id = self.document.ok_or_else(JobError::storage)?;
                let page = self.page.ok_or_else(JobError::storage)?;
                let page = u32::try_from(page).map_err(|_| JobError::storage())?;
                Scope::Ocr { document_id, page }
            }
            "composeFull" => {
                if self.page.is_some()
                    || self.chapter_index.is_some()
                    || self.first_page.is_some()
                    || self.page_count.is_some()
                {
                    return Err(JobError::storage());
                }
                let document_id = self.document.ok_or_else(JobError::storage)?;
                Scope::ComposeFull {
                    intention: self.intention,
                    document_id,
                }
            }
            "composeChapter" => {
                if self.page.is_some() {
                    return Err(JobError::storage());
                }
                let document_id = self.document.ok_or_else(JobError::storage)?;
                let chapter_index =
                    u32::try_from(self.chapter_index.ok_or_else(JobError::storage)?)
                        .map_err(|_| JobError::storage())?;
                let first_page = u32::try_from(self.first_page.ok_or_else(JobError::storage)?)
                    .map_err(|_| JobError::storage())?;
                let page_count = u32::try_from(self.page_count.ok_or_else(JobError::storage)?)
                    .map_err(|_| JobError::storage())?;
                Scope::ComposeChapter {
                    intention: self.intention,
                    document_id,
                    chapter_index,
                    first_page,
                    page_count,
                }
            }
            _ => return Err(JobError::storage()),
        };
        let state = JobState::from_str(&self.state).ok_or_else(JobError::storage)?;
        let version = u64::try_from(self.version).map_err(|_| JobError::storage())?;
        let error_code = match self.error_code {
            Some(code) => Some(JobErrorCode::from_str(&code).ok_or_else(JobError::storage)?),
            None => None,
        };
        Ok(JobRow {
            job: Job {
                id: self.id,
                scope,
                state,
                version,
                external_active: state.is_external_active(),
                error_code,
            },
            provider_job_id: self.provider_job_id,
        })
    }
}

const JOB_COLUMNS: &str = "id,kind,document,page,intention,chapter_index,first_page,page_count,state,version,provider_job_id,error_code";

pub(super) fn load_job(connection: &Connection, id: &str) -> Result<Option<JobRow>, JobError> {
    let raw = connection
        .query_row(
            &format!("SELECT {JOB_COLUMNS} FROM jobs WHERE id=?"),
            [id],
            raw_job,
        )
        .optional()
        .map_err(map_db_error)?;
    match raw {
        Some(raw) => Ok(Some(raw.into_job()?)),
        None => Ok(None),
    }
}

impl JobStore for SqliteJobStore {
    fn create(&self, job: NewJob) -> Result<Job, JobError> {
        if job.id.is_empty() || job.id.len() > 200 {
            return Err(JobError::invalid_scope());
        }
        let (kind, document, page, intention, chapter_index, first_page, page_count) =
            match &job.scope {
                Scope::Test => ("test", None, None, None, None, None, None),
                Scope::Ocr { document_id, page } => (
                    "ocr",
                    Some(document_id.clone()),
                    Some(i64::from(*page)),
                    None,
                    None,
                    None,
                    None,
                ),
                Scope::ComposeFull {
                    intention,
                    document_id,
                } => {
                    validate_intention(intention)?;
                    (
                        "composeFull",
                        Some(document_id.clone()),
                        None,
                        intention.clone(),
                        None,
                        None,
                        None,
                    )
                }
                Scope::ComposeChapter {
                    intention,
                    document_id,
                    chapter_index,
                    first_page,
                    page_count,
                } => {
                    validate_intention(intention)?;
                    (
                        "composeChapter",
                        Some(document_id.clone()),
                        None,
                        intention.clone(),
                        Some(i64::from(*chapter_index)),
                        Some(i64::from(*first_page)),
                        Some(i64::from(*page_count)),
                    )
                }
                _ => return Err(JobError::invalid_scope()),
            };
        let mut store = self.lock()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM jobs WHERE id=?)",
                [&job.id],
                |row| row.get(0),
            )
            .map_err(map_db_error)?;
        if exists {
            return Err(JobError::busy());
        }
        if let Scope::Ocr { document_id, page } = &job.scope {
            let target_exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM pages WHERE document=? AND page=?)",
                    (document_id, *page),
                    |row| row.get(0),
                )
                .map_err(map_db_error)?;
            if !target_exists {
                return Err(JobError::invalid_scope());
            }
            let active: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM jobs
                     WHERE kind='ocr' AND document=? AND page=?
                       AND state NOT IN ('completed','failed','cancelled'))",
                    (document_id, *page),
                    |row| row.get(0),
                )
                .map_err(map_db_error)?;
            if active {
                return Err(JobError::busy());
            }
        }
        if job.scope.is_composition() {
            let document_id = document.as_deref().ok_or_else(JobError::invalid_scope)?;
            let row: Option<(i64, Option<String>)> = tx
                .query_row(
                    "SELECT page_count, eligibility FROM documents WHERE id=?",
                    [document_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(map_db_error)?;
            let (total_pages, eligibility_json) = row.ok_or_else(JobError::invalid_scope)?;
            let total_pages = u32::try_from(total_pages).map_err(|_| JobError::storage())?;
            let eligibility: Eligibility = eligibility_json
                .and_then(|json| serde_json::from_str(&json).ok())
                .ok_or_else(JobError::invalid_scope)?;
            match &job.scope {
                Scope::ComposeFull { .. } => {
                    if eligibility.triage != AdapterTriage::Full || !eligibility.chapters.is_empty()
                    {
                        return Err(JobError::invalid_scope());
                    }
                }
                Scope::ComposeChapter {
                    chapter_index,
                    first_page,
                    page_count: scope_pages,
                    ..
                } => {
                    if eligibility.triage != AdapterTriage::Chapters {
                        return Err(JobError::invalid_scope());
                    }
                    let chapter = eligibility
                        .chapters
                        .get(*chapter_index as usize)
                        .ok_or_else(JobError::invalid_scope)?;
                    if chapter.first_page != *first_page
                        || chapter.page_count != *scope_pages
                        || *first_page == 0
                        || *scope_pages == 0
                    {
                        return Err(JobError::invalid_scope());
                    }
                    let last_page = first_page
                        .checked_add(*scope_pages - 1)
                        .ok_or_else(JobError::invalid_scope)?;
                    if last_page > total_pages {
                        return Err(JobError::invalid_scope());
                    }
                }
                _ => return Err(JobError::invalid_scope()),
            }
            let active: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM jobs
                     WHERE kind IN ('composeFull','composeChapter') AND document=?
                       AND state NOT IN ('completed','failed','cancelled'))",
                    [document_id],
                    |row| row.get(0),
                )
                .map_err(map_db_error)?;
            if active {
                return Err(JobError::busy());
            }
        }
        let now = now_millis();
        let inserted = tx.execute(
            "INSERT INTO jobs(id,kind,document,page,intention,chapter_index,first_page,page_count,state,version,provider_job_id,error_code,created_at,updated_at)
             VALUES(?,?,?,?,?,?,?,?,'queued',1,NULL,NULL,?,?)",
            params![
                job.id.as_str(),
                kind,
                document.as_deref(),
                page,
                intention.as_deref(),
                chapter_index,
                first_page,
                page_count,
                now,
                now
            ],
        );
        if let Err(error) = inserted {
            return Err(if is_constraint(&error) {
                JobError::busy()
            } else {
                map_db_error(error)
            });
        }
        tx.commit().map_err(map_db_error)?;
        Ok(Job {
            id: job.id,
            scope: job.scope,
            state: JobState::Queued,
            version: 1,
            external_active: false,
            error_code: None,
        })
    }

    fn get(&self, id: &str) -> Result<Option<Job>, JobError> {
        let store = self.lock()?;
        Ok(load_job(store.connection(), id)?.map(|row| row.job))
    }

    fn list(&self) -> Result<Vec<Job>, JobError> {
        let store = self.lock()?;
        let mut stmt = store
            .connection()
            .prepare(&format!("SELECT {JOB_COLUMNS} FROM jobs ORDER BY id"))
            .map_err(map_db_error)?;
        let rows = stmt.query_map([], raw_job).map_err(map_db_error)?;
        let mut jobs = Vec::new();
        for row in rows {
            let raw = row.map_err(map_db_error)?;
            jobs.push(raw.into_job()?.job);
        }
        Ok(jobs)
    }

    fn transition(
        &self,
        id: &str,
        expected_version: u64,
        next: JobTransition,
    ) -> Result<Job, JobError> {
        let mut store = self.lock()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let current = load_job(&tx, id)?.ok_or_else(JobError::storage)?;
        if current.job.version != expected_version {
            return Err(JobError::busy());
        }
        let composition_resume = current.job.scope.is_composition()
            && current.job.state == JobState::Fetching
            && next.state == JobState::Sending;
        if !current.job.state.can_transition_to(next.state) && !composition_resume {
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
        if next
            .provider_job_id
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err(JobError::new(
                JobErrorCode::Incomplete,
                "A provider identifier cannot be empty.",
            ));
        }
        let provider_job_id = next.provider_job_id.or(current.provider_job_id);
        let version = current
            .job
            .version
            .checked_add(1)
            .ok_or_else(JobError::storage)?;
        let version_db = i64::try_from(version).map_err(|_| JobError::storage())?;
        let expected_db = i64::try_from(expected_version).map_err(|_| JobError::storage())?;
        let now = now_millis();
        let changed = tx
            .execute(
                "UPDATE jobs SET state=?,version=?,provider_job_id=?,error_code=?,updated_at=?
                 WHERE id=? AND version=?",
                params![
                    next.state.as_str(),
                    version_db,
                    provider_job_id.as_deref(),
                    next.error_code.map(JobErrorCode::as_str),
                    now,
                    id,
                    expected_db
                ],
            )
            .map_err(map_db_error)?;
        if changed != 1 {
            return Err(JobError::busy());
        }
        tx.commit().map_err(map_db_error)?;
        Ok(Job {
            id: current.job.id,
            scope: current.job.scope,
            state: next.state,
            version,
            external_active: next.state.is_external_active(),
            error_code: next.error_code,
        })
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
        let mut store = self.lock()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let current = load_job(&tx, id)?.ok_or_else(JobError::storage)?;
        if current.job.version != expected_version {
            return Err(JobError::busy());
        }
        if current.job.state != JobState::Fetching {
            return Err(JobError::new(
                JobErrorCode::Busy,
                "Only a fetching job can commit a transcription.",
            ));
        }
        match &current.job.scope {
            Scope::Ocr {
                document_id: job_document,
                page: job_page,
            } if job_document == document_id && *job_page == page => {}
            _ => return Err(JobError::invalid_scope()),
        }
        let existing: Option<Option<String>> = tx
            .query_row(
                "SELECT transcription FROM pages WHERE document=? AND page=?",
                (document_id, page),
                |row| row.get(0),
            )
            .optional()
            .map_err(map_db_error)?;
        match existing {
            None => return Err(JobError::invalid_scope()),
            Some(Some(_)) => {
                return Err(JobError::new(
                    JobErrorCode::Busy,
                    "This page already has a committed transcription.",
                ));
            }
            Some(None) => {}
        }
        let updated_pages = tx
            .execute(
                "UPDATE pages SET transcription=? WHERE document=? AND page=? AND transcription IS NULL",
                params![text, document_id, page],
            )
            .map_err(map_db_error)?;
        if updated_pages != 1 {
            return Err(JobError::new(
                JobErrorCode::Busy,
                "This page already has a committed transcription.",
            ));
        }
        let version = current
            .job
            .version
            .checked_add(1)
            .ok_or_else(JobError::storage)?;
        let version_db = i64::try_from(version).map_err(|_| JobError::storage())?;
        let expected_db = i64::try_from(expected_version).map_err(|_| JobError::storage())?;
        let now = now_millis();
        let changed = tx
            .execute(
                "UPDATE jobs SET state='completed',version=?,error_code=NULL,updated_at=?
                 WHERE id=? AND version=?",
                params![version_db, now, id, expected_db],
            )
            .map_err(map_db_error)?;
        if changed != 1 {
            return Err(JobError::busy());
        }
        tx.commit().map_err(map_db_error)?;
        Ok(Job {
            id: current.job.id,
            scope: current.job.scope,
            state: JobState::Completed,
            version,
            external_active: false,
            error_code: None,
        })
    }

    fn provider_job_id(&self, id: &str) -> Result<Option<String>, JobError> {
        let store = self.lock()?;
        let value: Option<Option<String>> = store
            .connection()
            .query_row("SELECT provider_job_id FROM jobs WHERE id=?", [id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(map_db_error)?;
        Ok(value.flatten())
    }

    fn recover(&self) -> Result<Vec<Job>, JobError> {
        let mut store = self.lock()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let now = now_millis();
        // Unsent queued work is abandoned; a fresh attempt needs confirmation.
        tx.execute(
            "UPDATE jobs SET state='cancelled',version=version+1,updated_at=?
             WHERE state='queued'",
            [now],
        )
        .map_err(map_db_error)?;
        // A send without a durable acknowledgement may already have been charged.
        tx.execute(
            "UPDATE jobs SET state='uncertain',version=version+1,error_code='unknownOutcome',updated_at=?
             WHERE state='sending'",
            [now],
        )
        .map_err(map_db_error)?;
        // Submitted and fetching jobs stay dormant until explicit reconciliation.
        let jobs = {
            let mut stmt = tx
                .prepare(&format!("SELECT {JOB_COLUMNS} FROM jobs ORDER BY id"))
                .map_err(map_db_error)?;
            let rows = stmt.query_map([], raw_job).map_err(map_db_error)?;
            let mut jobs = Vec::new();
            for row in rows {
                let raw = row.map_err(map_db_error)?;
                jobs.push(raw.into_job()?.job);
            }
            jobs
        };
        tx.commit().map_err(map_db_error)?;
        Ok(jobs)
    }
}

impl DocumentCatalog for SqliteJobStore {
    fn source_page(
        &self,
        document_id: &str,
        page: u32,
    ) -> Result<crate::composition::SourcePage, JobError> {
        let baseline = self
            .lock()?
            .page(document_id, page)
            .map_err(|_| JobError::storage())?;
        Ok(crate::composition::SourcePage {
            page,
            words: baseline.words.into_iter().map(|word| word.text).collect(),
        })
    }

    fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError> {
        let store = self.lock()?;
        let row = store
            .connection()
            .query_row(
                "SELECT format,page_count,eligibility FROM documents WHERE id=?",
                [document_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(map_db_error)?;
        let (format, page_count, eligibility) = row.ok_or_else(JobError::invalid_scope)?;
        let page_count = u32::try_from(page_count).map_err(|_| JobError::storage())?;
        let eligibility = eligibility.and_then(|json| {
            let eligibility: Eligibility = serde_json::from_str(&json).ok()?;
            Some(EligibilityInfo {
                triage: match eligibility.triage {
                    AdapterTriage::Full => Triage::Full,
                    AdapterTriage::Chapters => Triage::Chapters,
                    AdapterTriage::Deferred => Triage::Deferred,
                },
                chapters: eligibility
                    .chapters
                    .into_iter()
                    .map(|chapter| ChapterInfo {
                        title: chapter.title,
                        first_page: chapter.first_page,
                        page_count: chapter.page_count,
                    })
                    .collect(),
                observations: eligibility.observations,
            })
        });
        Ok(DocumentInfo {
            id: document_id.to_string(),
            format,
            page_count,
            eligibility,
        })
    }

    fn page(&self, document_id: &str, page: u32) -> Result<PageInfo, JobError> {
        let store = self.lock()?;
        let row = store
            .connection()
            .query_row(
                "SELECT baseline,transcription FROM pages WHERE document=? AND page=?",
                (document_id, page),
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
            )
            .optional()
            .map_err(map_db_error)?;
        let (baseline, transcription) = row.ok_or_else(JobError::invalid_scope)?;
        let parsed: Page = serde_json::from_str(&baseline).map_err(|_| JobError::storage())?;
        Ok(PageInfo {
            sparse: parsed.sparse,
            transcription,
            word_count: parsed.words.len(),
        })
    }

    fn chapter_text(
        &self,
        document_id: &str,
        first_page: u32,
        page_count: u32,
    ) -> Result<String, JobError> {
        if first_page == 0 || page_count == 0 {
            return Err(JobError::invalid_scope());
        }
        let last_page = first_page
            .checked_add(page_count - 1)
            .ok_or_else(JobError::invalid_scope)?;
        let store = self.lock()?;
        let total: Option<i64> = store
            .connection()
            .query_row(
                "SELECT page_count FROM documents WHERE id=?",
                [document_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_db_error)?;
        let total = total.ok_or_else(JobError::invalid_scope)?;
        let total = u32::try_from(total).map_err(|_| JobError::storage())?;
        if last_page > total {
            return Err(JobError::invalid_scope());
        }
        let mut stmt = store
            .connection()
            .prepare(
                "SELECT text,transcription FROM pages
                 WHERE document=? AND page BETWEEN ? AND ? ORDER BY page",
            )
            .map_err(map_db_error)?;
        let rows = stmt
            .query_map((document_id, first_page, last_page), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(map_db_error)?;
        let mut pages = Vec::new();
        for row in rows {
            let (text, transcription) = row.map_err(map_db_error)?;
            pages.push(transcription.unwrap_or(text));
        }
        let expected = usize::try_from(page_count).map_err(|_| JobError::invalid_scope())?;
        if pages.len() != expected {
            return Err(JobError::storage());
        }
        Ok(pages.join("\n\n"))
    }
}

impl PageRenderer for SqliteJobStore {
    fn render_png<'a>(
        &'a self,
        document_id: &'a str,
        page: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, JobError>> {
        Box::pin(async move {
            let source = {
                let store = self.lock()?;
                let format = store
                    .format(document_id)
                    .map_err(|_| JobError::invalid_scope())?;
                if format != Format::Pdf {
                    return Err(JobError::invalid_scope());
                }
                store
                    .source(document_id, page)
                    .map_err(|_| JobError::invalid_scope())?
            };
            pdf::render(&source, page)
                .await
                .map_err(|_| JobError::storage())
        })
    }
}
