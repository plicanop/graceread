//! T06 central authorization and grant policy.
//!
//! Rust alone resolves authority from immutable IDs and local IR. Grants are
//! in-memory, single-use and window-bound; they are never persisted. The
//! public signatures are frozen on `feat/t06-integration`.

use super::{
    ActionKind, ActionPreview, ActionRequest, CredentialStore, DocumentCatalog, GrantBinding, Job,
    JobError, JobErrorCode, JobState, JobStore, JobTransition, NewJob, Provider, ProviderTransport,
    Scope, Secret, Triage,
};
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const GRANT_TTL: Duration = Duration::from_secs(120);
const CHAPTER_WORD_BUDGET: usize = 30_000;
const MAX_INTENTION_BYTES: usize = 2000;
const MAX_COMPOSITION_PAGES: u32 = 2000;
const MAX_CAPTURE_BYTES: usize = 1024 * 1024;
const MAX_BEAT_ID_BYTES: usize = 256;
const MAX_INVESTIGATION_BYTES: usize = 4096;

static JOB_COUNTER: AtomicU64 = AtomicU64::new(1);

struct StoredGrant {
    binding: GrantBinding,
    window_id: Option<String>,
    expires_at: Instant,
}

#[derive(Default)]
pub struct GrantStore {
    inner: Mutex<HashMap<String, StoredGrant>>,
    counter: AtomicU64,
}

impl GrantStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issue a grant without a window binding. Production previews use
    /// `issue_for_window`; this compatibility entry point remains for the
    /// frozen public seam.
    #[allow(dead_code)]
    pub fn issue(&self, binding: GrantBinding) -> Result<String, JobError> {
        self.insert(None, binding, GRANT_TTL)
    }

    pub fn issue_for_window(
        &self,
        window_id: &str,
        binding: GrantBinding,
    ) -> Result<String, JobError> {
        if window_id.is_empty() {
            return Err(JobError::invalid_scope());
        }
        self.insert(Some(window_id.to_owned()), binding, GRANT_TTL)
    }

    #[cfg(test)]
    pub fn issue_for_window_with_ttl(
        &self,
        window_id: &str,
        binding: GrantBinding,
        ttl: Duration,
    ) -> Result<String, JobError> {
        if window_id.is_empty() {
            return Err(JobError::invalid_scope());
        }
        self.insert(Some(window_id.to_owned()), binding, ttl)
    }

    fn insert(
        &self,
        window_id: Option<String>,
        binding: GrantBinding,
        ttl: Duration,
    ) -> Result<String, JobError> {
        let now = Instant::now();
        let expires_at = now + ttl;
        let mut inner = self.inner.lock().map_err(|_| JobError::busy())?;
        inner.retain(|_, grant| grant.expires_at > now);
        let id = loop {
            let counter = self.counter.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let candidate = format!("grant-{:x}-{:x}-{:x}", std::process::id(), nanos, counter);
            if !inner.contains_key(&candidate) {
                break candidate;
            }
        };
        inner.insert(
            id.clone(),
            StoredGrant {
                binding,
                window_id,
                expires_at,
            },
        );
        Ok(id)
    }

    #[allow(dead_code)]
    pub fn consume(
        &self,
        grant_id: &str,
        window_id: &str,
        binding: &GrantBinding,
    ) -> Result<(), JobError> {
        let grant = self.take_grant(grant_id, window_id)?;
        if grant.binding != *binding {
            return Err(JobError::invalid_scope());
        }
        Ok(())
    }

    /// Consume a grant and return its binding. Used by `start_job`, which
    /// does not receive the original request payload from the WebView.
    pub fn take(&self, grant_id: &str, window_id: &str) -> Result<GrantBinding, JobError> {
        Ok(self.take_grant(grant_id, window_id)?.binding)
    }

    fn take_grant(&self, grant_id: &str, window_id: &str) -> Result<StoredGrant, JobError> {
        let mut inner = self.inner.lock().map_err(|_| JobError::busy())?;
        let grant = inner.remove(grant_id).ok_or_else(JobError::invalid_scope)?;
        if Instant::now() >= grant.expires_at {
            return Err(JobError::invalid_scope());
        }
        if let Some(expected) = &grant.window_id
            && expected != window_id
        {
            return Err(JobError::invalid_scope());
        }
        Ok(grant)
    }

    pub fn invalidate_all(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.clear();
        }
    }

    pub fn invalidate_window(&self, window_id: &str) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.retain(|_, grant| grant.window_id.as_deref() != Some(window_id));
        }
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(std::thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

fn validate_loaded_key(key: Option<Secret>) -> Result<Secret, JobError> {
    let key = key.ok_or_else(JobError::missing_key)?;
    if key.trim().is_empty() {
        return Err(JobError::missing_key());
    }
    if !key.as_bytes().iter().all(|byte| byte.is_ascii_graphic()) {
        return Err(JobError::invalid_key());
    }
    Ok(key)
}

/// Replace any provider, catalog, credential or store message with a fixed
/// safe message while preserving the typed error code. Never echo raw
/// messages, secrets, document text, paths, provider IDs or payloads.
pub(crate) fn sanitize_error(error: JobError) -> JobError {
    match error.code {
        JobErrorCode::MissingKey => JobError::missing_key(),
        JobErrorCode::Keyring => JobError::keyring(),
        JobErrorCode::InvalidKey => JobError::invalid_key(),
        JobErrorCode::Denied => JobError::denied(),
        JobErrorCode::Credits => JobError::credits(),
        JobErrorCode::RateLimited => JobError::rate_limited(),
        JobErrorCode::Offline => JobError::offline(),
        JobErrorCode::Timeout => JobError::timeout(),
        JobErrorCode::Incomplete => JobError::incomplete(),
        JobErrorCode::InvalidScope => JobError::invalid_scope(),
        JobErrorCode::Busy => JobError::busy(),
        JobErrorCode::Storage => JobError::storage(),
        JobErrorCode::UnknownOutcome => JobError::unknown_outcome(),
    }
}

fn require_document(
    catalog: &dyn DocumentCatalog,
    document_id: &str,
) -> Result<super::DocumentInfo, JobError> {
    if document_id.is_empty() {
        return Err(JobError::invalid_scope());
    }
    let document = catalog.document(document_id).map_err(sanitize_error)?;
    if document.id != document_id || document.page_count == 0 {
        return Err(JobError::invalid_scope());
    }
    Ok(document)
}

fn validate_intention(intention: &Option<String>) -> Result<(), JobError> {
    if let Some(text) = intention
        && (text.trim().is_empty()
            || text.len() > MAX_INTENTION_BYTES
            || text.chars().any(char::is_control))
    {
        return Err(JobError::invalid_scope());
    }
    Ok(())
}

fn supported_composition_format(format: &str) -> bool {
    matches!(format, "pdf" | "epub" | "markdown" | "html")
}

fn validate_chapter_budget(
    catalog: &dyn DocumentCatalog,
    document_id: &str,
    first_page: u32,
    page_count: u32,
) -> Result<(), JobError> {
    let text = catalog
        .chapter_text(document_id, first_page, page_count)
        .map_err(|_| JobError::invalid_scope())?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(JobError::invalid_scope());
    }
    let words = trimmed.split_whitespace().count();
    if words == 0 || words > CHAPTER_WORD_BUDGET {
        return Err(JobError::invalid_scope());
    }
    Ok(())
}

fn supported_scope(scope: &Scope) -> bool {
    matches!(
        scope,
        Scope::Test | Scope::Ocr { .. } | Scope::ComposeFull { .. } | Scope::ComposeChapter { .. }
    )
}

pub fn resolve_scope(
    catalog: &dyn DocumentCatalog,
    request: &ActionRequest,
) -> Result<Scope, JobError> {
    match request {
        ActionRequest::Test => Ok(Scope::Test),
        ActionRequest::Ocr { document_id, page } => {
            let document = require_document(catalog, document_id)?;
            if document.format != "pdf" || *page == 0 || *page > document.page_count {
                return Err(JobError::invalid_scope());
            }
            let page_info = catalog.page(document_id, *page).map_err(sanitize_error)?;
            if !page_info.sparse || page_info.transcription.is_some() {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Ocr {
                document_id: document_id.clone(),
                page: *page,
            })
        }
        ActionRequest::ComposeFull {
            document_id,
            intention,
        } => {
            validate_intention(intention)?;
            let document = require_document(catalog, document_id)?;
            if !supported_composition_format(&document.format)
                || document.page_count > MAX_COMPOSITION_PAGES
            {
                return Err(JobError::invalid_scope());
            }
            let eligibility = document
                .eligibility
                .as_ref()
                .ok_or_else(JobError::invalid_scope)?;
            if eligibility.triage != Triage::Full || !eligibility.chapters.is_empty() {
                return Err(JobError::invalid_scope());
            }
            validate_chapter_budget(catalog, document_id, 1, document.page_count)?;
            Ok(Scope::ComposeFull {
                intention: intention.clone(),
                document_id: document_id.clone(),
            })
        }
        ActionRequest::ComposeChapter {
            intention,
            document_id,
            chapter_index,
        } => {
            validate_intention(intention)?;
            let document = require_document(catalog, document_id)?;
            if !supported_composition_format(&document.format)
                || document.page_count > MAX_COMPOSITION_PAGES
            {
                return Err(JobError::invalid_scope());
            }
            let eligibility = document
                .eligibility
                .as_ref()
                .ok_or_else(JobError::invalid_scope)?;
            if eligibility.triage != Triage::Chapters {
                return Err(JobError::invalid_scope());
            }
            let chapter_position = *chapter_index as usize;
            let chapter = eligibility
                .chapters
                .get(chapter_position)
                .ok_or_else(JobError::invalid_scope)?;
            let first_page = chapter.first_page;
            let page_count = chapter.page_count;
            if first_page == 0 || page_count == 0 {
                return Err(JobError::invalid_scope());
            }
            let last_page = first_page
                .checked_add(page_count - 1)
                .ok_or_else(JobError::invalid_scope)?;
            if last_page > document.page_count {
                return Err(JobError::invalid_scope());
            }
            // Chapters must be cleanly separable: no stored chapter range may
            // overlap another stored chapter range.
            for (index, other) in eligibility.chapters.iter().enumerate() {
                if index == chapter_position {
                    continue;
                }
                if other.first_page == 0 || other.page_count == 0 {
                    return Err(JobError::invalid_scope());
                }
                let other_last = other
                    .first_page
                    .checked_add(other.page_count - 1)
                    .ok_or_else(JobError::invalid_scope)?;
                if first_page <= other_last && other.first_page <= last_page {
                    return Err(JobError::invalid_scope());
                }
            }
            // Recheck readability, separability and the reasoning budget from
            // the local IR. Only the stored chapter range is ever requested.
            validate_chapter_budget(catalog, document_id, first_page, page_count)?;
            Ok(Scope::ComposeChapter {
                intention: intention.clone(),
                document_id: document_id.clone(),
                chapter_index: *chapter_index,
                first_page,
                page_count,
            })
        }
        ActionRequest::Question {
            document_id,
            page,
            range,
        } => {
            let document = require_document(catalog, document_id)?;
            if *page == 0 || *page > document.page_count {
                return Err(JobError::invalid_scope());
            }
            let page_info = catalog.page(document_id, *page).map_err(sanitize_error)?;
            if let Some([start, end]) = range
                && (start >= end || *end as usize > page_info.word_count)
            {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Question {
                document_id: document_id.clone(),
                page: *page,
                range: *range,
            })
        }
        ActionRequest::Capture { supplied } => {
            if supplied.trim().is_empty() || supplied.len() > MAX_CAPTURE_BYTES {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Capture {
                supplied: supplied.clone(),
            })
        }
        ActionRequest::Narration {
            document_id,
            beat_id,
        } => {
            let _document = require_document(catalog, document_id)?;
            if beat_id.trim().is_empty() || beat_id.len() > MAX_BEAT_ID_BYTES {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Narration {
                document_id: document_id.clone(),
                beat_id: beat_id.clone(),
            })
        }
        ActionRequest::Thinking {
            document_id,
            beat_id,
        } => {
            let _document = require_document(catalog, document_id)?;
            if beat_id.trim().is_empty() || beat_id.len() > MAX_BEAT_ID_BYTES {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Thinking {
                document_id: document_id.clone(),
                beat_id: beat_id.clone(),
            })
        }
        ActionRequest::Investigation { query } => {
            if query.trim().is_empty() || query.len() > MAX_INVESTIGATION_BYTES {
                return Err(JobError::invalid_scope());
            }
            Ok(Scope::Investigation {
                query: query.clone(),
            })
        }
    }
}

fn binding_consistent(binding: &GrantBinding) -> bool {
    if binding.action != binding.scope.kind()
        || binding.target_id != binding.scope.target_id()
        || binding.params.kind() != binding.action
    {
        return false;
    }
    match (&binding.params, &binding.scope) {
        (ActionRequest::Test, Scope::Test) => true,
        (
            ActionRequest::Ocr {
                document_id: request_document,
                page: request_page,
            },
            Scope::Ocr {
                document_id: scope_document,
                page: scope_page,
            },
        ) => request_document == scope_document && request_page == scope_page,
        (
            ActionRequest::ComposeFull {
                document_id: request_document,
                intention: request_intention,
            },
            Scope::ComposeFull {
                document_id: scope_document,
                intention: scope_intention,
            },
        ) => request_document == scope_document && request_intention == scope_intention,
        (
            ActionRequest::ComposeChapter {
                document_id: request_document,
                intention: request_intention,
                chapter_index: request_chapter,
            },
            Scope::ComposeChapter {
                document_id: scope_document,
                intention: scope_intention,
                chapter_index: scope_chapter,
                ..
            },
        ) => {
            request_document == scope_document
                && request_intention == scope_intention
                && request_chapter == scope_chapter
        }
        _ => false,
    }
}

pub fn preview_action(
    catalog: &dyn DocumentCatalog,
    grants: &GrantStore,
    window_id: &str,
    request: ActionRequest,
) -> Result<ActionPreview, JobError> {
    if !matches!(
        request.kind(),
        ActionKind::Test | ActionKind::Ocr | ActionKind::ComposeFull | ActionKind::ComposeChapter
    ) {
        return Err(JobError::invalid_scope());
    }
    let scope = resolve_scope(catalog, &request).map_err(sanitize_error)?;
    if !supported_scope(&scope) {
        return Err(JobError::invalid_scope());
    }
    let binding = GrantBinding {
        action: request.kind(),
        target_id: request.target_id(),
        scope: scope.clone(),
        params: request,
    };
    let grant_id = grants
        .issue_for_window(window_id, binding)
        .map_err(sanitize_error)?;
    Ok(ActionPreview {
        grant_id,
        scope,
        provider: Provider::Sarvam,
        may_cost: true,
    })
}

fn new_job_id() -> String {
    let counter = JOB_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("job-{:x}-{:x}-{:x}", std::process::id(), nanos, counter)
}

pub fn start_job(
    store: &dyn JobStore,
    credentials: &dyn CredentialStore,
    grants: &GrantStore,
    _transport: &dyn ProviderTransport,
    window_id: &str,
    grant_id: &str,
) -> Result<Job, JobError> {
    let binding = grants.take(grant_id, window_id).map_err(sanitize_error)?;
    if !binding_consistent(&binding) || !supported_scope(&binding.scope) {
        return Err(JobError::invalid_scope());
    }
    let key = block_on(credentials.load()).map_err(sanitize_error)?;
    let _key = validate_loaded_key(key)?;
    store
        .create(NewJob {
            id: new_job_id(),
            scope: binding.scope,
        })
        .map_err(sanitize_error)
}

pub fn cancel_job(store: &dyn JobStore, job_id: &str) -> Result<Job, JobError> {
    let job = store
        .get(job_id)
        .map_err(sanitize_error)?
        .ok_or_else(JobError::storage)?;
    if job.state == JobState::Cancelled {
        return Ok(job);
    }
    if job.state.is_terminal() {
        return Err(JobError::busy());
    }
    store
        .transition(
            job_id,
            job.version,
            JobTransition {
                state: JobState::Cancelled,
                provider_job_id: None,
                error_code: None,
            },
        )
        .map_err(sanitize_error)
}

pub fn resume_job(
    store: &dyn JobStore,
    credentials: &dyn CredentialStore,
    _transport: &dyn ProviderTransport,
    job_id: &str,
) -> Result<Job, JobError> {
    let job = store
        .get(job_id)
        .map_err(sanitize_error)?
        .ok_or_else(JobError::storage)?;
    if job.scope.is_composition() {
        let document_id = job.scope.target_id().unwrap_or_default();
        if document_id.is_empty() {
            return Err(JobError::invalid_scope());
        }
        match job.state {
            JobState::Completed | JobState::Cancelled => return Ok(job),
            JobState::Uncertain => return Err(JobError::unknown_outcome()),
            JobState::Fetching => {
                let key = block_on(credentials.load()).map_err(sanitize_error)?;
                let _key = validate_loaded_key(key)?;
                return Ok(job);
            }
            _ => return Err(JobError::busy()),
        }
    }
    match &job.scope {
        Scope::Ocr { document_id, page } if !document_id.is_empty() && *page > 0 => {}
        _ => return Err(JobError::invalid_scope()),
    }
    let provider_job_id = store.provider_job_id(job_id).map_err(sanitize_error)?;
    let has_handle = provider_job_id
        .as_deref()
        .is_some_and(|id| !id.is_empty() && id.len() <= 256 && id != "." && id != "..");
    match job.state {
        JobState::Completed | JobState::Cancelled => return Ok(job),
        JobState::Submitted | JobState::Fetching | JobState::Uncertain => {
            if !has_handle {
                return Err(if job.state == JobState::Uncertain {
                    JobError::unknown_outcome()
                } else {
                    JobError::invalid_scope()
                });
            }
        }
        _ => return Err(JobError::busy()),
    }
    let key = block_on(credentials.load()).map_err(sanitize_error)?;
    let _key = validate_loaded_key(key)?;
    if job.state == JobState::Fetching {
        return Ok(job);
    }
    store
        .transition(
            job_id,
            job.version,
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        )
        .map_err(sanitize_error)
}

#[allow(dead_code)]
pub fn command_allowed(command: &str) -> bool {
    matches!(
        command,
        "ambient"
            | "list_documents"
            | "import_pdf"
            | "read_page"
            | "render_page"
            | "save_position"
            | "search_document"
            | "list_notes"
            | "save_note"
            | "delete_note"
            | "export_annotations"
            | "sarvam_status"
            | "sarvam_connect"
            | "sarvam_disconnect"
            | "preview_action"
            | "start_job"
            | "list_jobs"
            | "list_editions"
            | "get_edition"
            | "get_composition_progress"
            | "cancel_job"
            | "resume_job"
    )
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{MemoryCredentialStore, MemoryJobStore};
    use super::super::{
        ChapterInfo, DocumentInfo, EligibilityInfo, JobErrorCode, PageInfo, PageRenderer,
        ProviderStatus, ProviderTransport,
    };
    use super::*;

    #[derive(Clone)]
    struct Catalog {
        document: DocumentInfo,
        page: PageInfo,
        chapter_text: String,
        chapter_error: bool,
    }

    impl Catalog {
        fn pdf(page_count: u32, eligibility: Option<EligibilityInfo>) -> Self {
            Self {
                document: DocumentInfo {
                    id: "doc-1".into(),
                    format: "pdf".into(),
                    page_count,
                    eligibility,
                },
                page: PageInfo {
                    sparse: true,
                    transcription: None,
                    word_count: 0,
                },
                chapter_text: "chapter body".into(),
                chapter_error: false,
            }
        }

        fn full() -> Self {
            Self::pdf(
                4,
                Some(EligibilityInfo {
                    triage: Triage::Full,
                    chapters: Vec::new(),
                    observations: Vec::new(),
                }),
            )
        }

        fn chapters() -> Self {
            Self::pdf(
                4,
                Some(EligibilityInfo {
                    triage: Triage::Chapters,
                    chapters: vec![ChapterInfo {
                        title: "One".into(),
                        first_page: 2,
                        page_count: 2,
                    }],
                    observations: Vec::new(),
                }),
            )
        }
    }

    impl DocumentCatalog for Catalog {
        fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError> {
            if document_id == self.document.id {
                Ok(self.document.clone())
            } else {
                Err(JobError::storage())
            }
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
            if self.chapter_error {
                Err(JobError::storage())
            } else {
                Ok(self.chapter_text.clone())
            }
        }
    }

    impl PageRenderer for Catalog {
        fn render_png<'a>(
            &'a self,
            _document_id: &'a str,
            _page: u32,
        ) -> super::super::BoxFuture<'a, Result<Vec<u8>, JobError>> {
            Box::pin(async { Ok(vec![0x89, b'P', b'N', b'G']) })
        }
    }

    struct NoTransport;

    impl ProviderTransport for NoTransport {
        fn submit_ocr<'a>(
            &'a self,
            _key: &'a str,
            _image: Vec<u8>,
        ) -> super::super::BoxFuture<'a, Result<String, JobError>> {
            panic!("preview and start must not call the transport")
        }

        fn fetch_status<'a>(
            &'a self,
            _key: &'a str,
            _provider_job_id: &'a str,
        ) -> super::super::BoxFuture<'a, Result<ProviderStatus, JobError>> {
            panic!("preview and start must not call the transport")
        }

        fn fetch_results<'a>(
            &'a self,
            _key: &'a str,
            _provider_job_id: &'a str,
        ) -> super::super::BoxFuture<'a, Result<String, JobError>> {
            panic!("preview and start must not call the transport")
        }

        fn test_connection<'a>(
            &'a self,
            _key: &'a str,
        ) -> super::super::BoxFuture<'a, Result<(), JobError>> {
            panic!("preview and start must not call the transport")
        }
    }

    fn binding(request: ActionRequest) -> GrantBinding {
        let scope = match &request {
            ActionRequest::Test => Scope::Test,
            ActionRequest::Ocr { document_id, page } => Scope::Ocr {
                document_id: document_id.clone(),
                page: *page,
            },
            _ => Scope::Test,
        };
        GrantBinding {
            action: request.kind(),
            target_id: request.target_id(),
            scope,
            params: request,
        }
    }

    #[test]
    fn grants_are_single_use_bound_and_window_scoped() {
        let grants = GrantStore::new();
        let request = ActionRequest::Ocr {
            document_id: "doc-1".into(),
            page: 2,
        };
        let grant = binding(request.clone());
        let id = grants
            .issue_for_window("main", grant.clone())
            .expect("grant");
        assert!(grants.consume(&id, "other", &grant).is_err());
        // A mismatched window consumes the grant rather than leaving it live.
        assert!(grants.consume(&id, "main", &grant).is_err());

        let id = grants
            .issue_for_window("main", grant.clone())
            .expect("grant");
        assert!(grants.consume(&id, "main", &grant).is_ok());
        assert!(grants.consume(&id, "main", &grant).is_err());

        let id = grants
            .issue_for_window("main", grant.clone())
            .expect("grant");
        let mut wrong = grant.clone();
        wrong.scope = Scope::Ocr {
            document_id: "doc-1".into(),
            page: 3,
        };
        assert!(grants.consume(&id, "main", &wrong).is_err());
    }

    #[test]
    fn grants_expire_and_invalidate_on_key_change_or_window_teardown() {
        let grants = GrantStore::new();
        let grant = binding(ActionRequest::Test);
        let expired = grants
            .issue_for_window_with_ttl("main", grant.clone(), Duration::ZERO)
            .unwrap();
        assert!(grants.consume(&expired, "main", &grant).is_err());

        let id = grants.issue_for_window("main", grant.clone()).unwrap();
        grants.invalidate_all();
        assert!(grants.consume(&id, "main", &grant).is_err());

        let main = grants.issue_for_window("main", grant.clone()).unwrap();
        let overlay = grants.issue_for_window("overlay", grant.clone()).unwrap();
        grants.invalidate_window("main");
        assert!(grants.consume(&main, "main", &grant).is_err());
        assert!(grants.consume(&overlay, "overlay", &grant).is_ok());
    }

    #[test]
    fn preview_rejects_unsupported_actions_without_catalog_or_transport() {
        let catalog = Catalog::full();
        let grants = GrantStore::new();
        for request in [
            ActionRequest::Question {
                document_id: "doc-1".into(),
                page: 1,
                range: None,
            },
            ActionRequest::Capture {
                supplied: "sketch".into(),
            },
            ActionRequest::Narration {
                document_id: "doc-1".into(),
                beat_id: "beat-1".into(),
            },
            ActionRequest::Thinking {
                document_id: "doc-1".into(),
                beat_id: "beat-1".into(),
            },
            ActionRequest::Investigation {
                query: "search".into(),
            },
        ] {
            let result = preview_action(&catalog, &grants, "main", request);
            assert!(
                matches!(
                    result,
                    Err(JobError {
                        code: JobErrorCode::InvalidScope,
                        ..
                    })
                ),
                "unsupported action must be rejected: {result:?}"
            );
        }
    }

    #[test]
    fn preview_returns_grant_scope_provider_and_cost_without_network() {
        let catalog = Catalog::full();
        let grants = GrantStore::new();
        let preview = preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        assert_eq!(preview.scope, Scope::Test);
        assert_eq!(preview.provider, Provider::Sarvam);
        assert!(preview.may_cost);
        assert!(!preview.grant_id.is_empty());
    }

    #[test]
    fn ocr_preflight_rejects_non_pdf_out_of_bounds_readable_and_transcribed() {
        let grants = GrantStore::new();
        let request = ActionRequest::Ocr {
            document_id: "doc-1".into(),
            page: 1,
        };

        let mut non_pdf = Catalog::full();
        non_pdf.document.format = "epub".into();
        assert!(resolve_scope(&non_pdf, &request).is_err());

        let catalog = Catalog::full();
        for page in [0, 5] {
            let request = ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page,
            };
            assert!(resolve_scope(&catalog, &request).is_err());
        }

        let mut readable = Catalog::full();
        readable.page.sparse = false;
        assert!(resolve_scope(&readable, &request).is_err());

        let mut transcribed = Catalog::full();
        transcribed.page.transcription = Some("already".into());
        assert!(resolve_scope(&transcribed, &request).is_err());

        assert!(resolve_scope(&catalog, &request).is_ok());
        assert!(preview_action(&catalog, &grants, "main", request).is_ok());
    }

    #[test]
    fn full_composition_requires_full_eligibility() {
        let full = Catalog::full();
        assert_eq!(
            resolve_scope(
                &full,
                &ActionRequest::ComposeFull {
                    intention: None,
                    document_id: "doc-1".into()
                }
            )
            .unwrap(),
            Scope::ComposeFull {
                intention: None,
                document_id: "doc-1".into()
            }
        );
        let chapters = Catalog::chapters();
        assert!(
            resolve_scope(
                &chapters,
                &ActionRequest::ComposeFull {
                    intention: None,
                    document_id: "doc-1".into()
                }
            )
            .is_err()
        );
        let mut missing = Catalog::full();
        missing.document.eligibility = None;
        assert!(
            resolve_scope(
                &missing,
                &ActionRequest::ComposeFull {
                    intention: None,
                    document_id: "doc-1".into()
                }
            )
            .is_err()
        );
        let mut deferred = Catalog::full();
        deferred.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Deferred,
            chapters: Vec::new(),
            observations: vec!["deferred".into()],
        });
        assert!(
            resolve_scope(
                &deferred,
                &ActionRequest::ComposeFull {
                    intention: None,
                    document_id: "doc-1".into()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn chapter_scope_requires_stored_chapter_and_safe_range() {
        let catalog = Catalog::chapters();
        let scope = resolve_scope(
            &catalog,
            &ActionRequest::ComposeChapter {
                intention: None,
                document_id: "doc-1".into(),
                chapter_index: 0,
            },
        )
        .unwrap();
        assert_eq!(
            scope,
            Scope::ComposeChapter {
                intention: None,
                document_id: "doc-1".into(),
                chapter_index: 0,
                first_page: 2,
                page_count: 2,
            }
        );
        let wire = serde_json::to_string(&scope).unwrap();
        assert!(!wire.contains("SENTINEL"));

        assert!(
            resolve_scope(
                &catalog,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 1,
                }
            )
            .is_err()
        );

        let mut full = Catalog::full();
        full.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Full,
            chapters: vec![ChapterInfo {
                title: "One".into(),
                first_page: 1,
                page_count: 1,
            }],
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &full,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut deferred = Catalog::chapters();
        deferred.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Deferred,
            chapters: Vec::new(),
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &deferred,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut overflow = Catalog::chapters();
        overflow.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Chapters,
            chapters: vec![ChapterInfo {
                title: "Overflow".into(),
                first_page: u32::MAX,
                page_count: 2,
            }],
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &overflow,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut out_of_bounds = Catalog::chapters();
        out_of_bounds.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Chapters,
            chapters: vec![ChapterInfo {
                title: "Too long".into(),
                first_page: 3,
                page_count: 3,
            }],
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &out_of_bounds,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut empty = Catalog::chapters();
        empty.chapter_text = "   ".into();
        assert!(
            resolve_scope(
                &empty,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut over_budget = Catalog::chapters();
        over_budget.chapter_text = "word ".repeat(CHAPTER_WORD_BUDGET + 1);
        assert!(
            resolve_scope(
                &over_budget,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut unreadable = Catalog::chapters();
        unreadable.chapter_error = true;
        assert!(
            resolve_scope(
                &unreadable,
                &ActionRequest::ComposeChapter {
                    intention: None,
                    document_id: "doc-1".into(),
                    chapter_index: 0,
                }
            )
            .is_err()
        );
    }

    #[test]
    fn future_scopes_resolve_offline_from_validated_inputs() {
        let catalog = Catalog::full();
        let question = resolve_scope(
            &catalog,
            &ActionRequest::Question {
                document_id: "doc-1".into(),
                page: 1,
                range: Some([0, 0]),
            },
        );
        assert!(question.is_err());
        let question = resolve_scope(
            &catalog,
            &ActionRequest::Question {
                document_id: "doc-1".into(),
                page: 1,
                range: None,
            },
        )
        .unwrap();
        assert_eq!(
            question,
            Scope::Question {
                document_id: "doc-1".into(),
                page: 1,
                range: None,
            }
        );

        assert_eq!(
            resolve_scope(
                &catalog,
                &ActionRequest::Capture {
                    supplied: "only this".into()
                }
            )
            .unwrap(),
            Scope::Capture {
                supplied: "only this".into()
            }
        );
        assert!(
            resolve_scope(
                &catalog,
                &ActionRequest::Capture {
                    supplied: "  ".into()
                }
            )
            .is_err()
        );

        assert_eq!(
            resolve_scope(
                &catalog,
                &ActionRequest::Narration {
                    document_id: "doc-1".into(),
                    beat_id: "beat-1".into(),
                }
            )
            .unwrap(),
            Scope::Narration {
                document_id: "doc-1".into(),
                beat_id: "beat-1".into(),
            }
        );
        assert_eq!(
            resolve_scope(
                &catalog,
                &ActionRequest::Thinking {
                    document_id: "doc-1".into(),
                    beat_id: "beat-1".into(),
                }
            )
            .unwrap(),
            Scope::Thinking {
                document_id: "doc-1".into(),
                beat_id: "beat-1".into(),
            }
        );
        assert_eq!(
            resolve_scope(
                &catalog,
                &ActionRequest::Investigation {
                    query: "explicit query".into()
                }
            )
            .unwrap(),
            Scope::Investigation {
                query: "explicit query".into()
            }
        );
        assert!(
            resolve_scope(
                &catalog,
                &ActionRequest::Investigation { query: " ".into() }
            )
            .is_err()
        );
    }

    #[test]
    fn legacy_provider_commands_are_closed_and_direct_commands_allowed() {
        for legacy in [
            "sarvam_chat",
            "translate",
            "start_voice",
            "control_voice",
            "memory_links",
            "extract_page",
            "sarvam_test",
        ] {
            assert!(!command_allowed(legacy), "{legacy} must be closed");
        }
        for current in [
            "ambient",
            "list_documents",
            "import_pdf",
            "read_page",
            "render_page",
            "save_position",
            "search_document",
            "list_notes",
            "save_note",
            "delete_note",
            "export_annotations",
            "sarvam_status",
            "sarvam_connect",
            "sarvam_disconnect",
            "preview_action",
            "start_job",
            "list_jobs",
            "cancel_job",
            "resume_job",
        ] {
            assert!(command_allowed(current), "{current} must be allowed");
        }
        assert!(!command_allowed("unknown_command"));
    }

    #[test]
    fn start_job_consumes_grant_rechecks_credentials_and_creates_queued_job() {
        let catalog = Catalog::full();
        let grants = GrantStore::new();
        let store = MemoryJobStore::default();
        let transport = NoTransport;
        let credentials = MemoryCredentialStore::with_key("test-key");

        let preview = preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let job = start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(job.state, JobState::Queued);
        assert_eq!(job.scope, Scope::Test);
        assert_eq!(job.version, 1);
        assert!(store.get(&job.id).unwrap().is_some());
        assert!(
            start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "main",
                &preview.grant_id,
            )
            .is_err()
        );

        let preview = preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let missing = MemoryCredentialStore::new();
        let result = start_job(
            &store,
            &missing,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        );
        assert!(matches!(
            result,
            Err(JobError {
                code: JobErrorCode::MissingKey,
                ..
            })
        ));
        // The grant is consumed even when the credential recheck fails.
        assert!(
            start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "main",
                &preview.grant_id,
            )
            .is_err()
        );

        let preview = preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        assert!(
            start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "other",
                &preview.grant_id,
            )
            .is_err()
        );
    }

    #[test]
    fn cancel_transitions_active_job_and_rejects_terminal_jobs() {
        let store = MemoryJobStore::default();
        let job = store
            .create(NewJob {
                id: "job-1".into(),
                scope: Scope::Test,
            })
            .unwrap();
        let cancelled = cancel_job(&store, &job.id).unwrap();
        assert_eq!(cancelled.state, JobState::Cancelled);
        assert_eq!(
            cancel_job(&store, &job.id).unwrap().state,
            JobState::Cancelled
        );

        let completed = store
            .create(NewJob {
                id: "job-2".into(),
                scope: Scope::Test,
            })
            .unwrap();
        let sending = store
            .transition(
                &completed.id,
                completed.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let submitted = store
            .transition(
                &completed.id,
                sending.version,
                JobTransition {
                    state: JobState::Submitted,
                    provider_job_id: Some("provider-1".into()),
                    error_code: None,
                },
            )
            .unwrap();
        let fetching = store
            .transition(
                &completed.id,
                submitted.version,
                JobTransition {
                    state: JobState::Fetching,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let done = store
            .transition(
                &completed.id,
                fetching.version,
                JobTransition {
                    state: JobState::Completed,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        assert!(cancel_job(&store, &done.id).is_err());
    }

    #[test]
    fn resume_requires_ocr_handle_and_rechecks_credentials() {
        let store = MemoryJobStore::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
        let transport = NoTransport;

        let test_job = store
            .create(NewJob {
                id: "test-job".into(),
                scope: Scope::Test,
            })
            .unwrap();
        assert!(resume_job(&store, &credentials, &transport, &test_job.id).is_err());

        let job = store
            .create(NewJob {
                id: "ocr-job".into(),
                scope: Scope::Ocr {
                    document_id: "doc-1".into(),
                    page: 1,
                },
            })
            .unwrap();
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
        let uncertain = store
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
        assert!(matches!(
            resume_job(&store, &credentials, &transport, &uncertain.id),
            Err(JobError {
                code: JobErrorCode::UnknownOutcome,
                ..
            })
        ));

        let job = store
            .create(NewJob {
                id: "ocr-job-2".into(),
                scope: Scope::Ocr {
                    document_id: "doc-1".into(),
                    page: 2,
                },
            })
            .unwrap();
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
                    provider_job_id: Some("provider-2".into()),
                    error_code: None,
                },
            )
            .unwrap();
        let missing = MemoryCredentialStore::new();
        assert!(matches!(
            resume_job(&store, &missing, &transport, &submitted.id),
            Err(JobError {
                code: JobErrorCode::MissingKey,
                ..
            })
        ));
        let resumed = resume_job(&store, &credentials, &transport, &submitted.id).unwrap();
        assert_eq!(resumed.state, JobState::Fetching);
        assert_eq!(
            store.provider_job_id(&submitted.id).unwrap().as_deref(),
            Some("provider-2")
        );
        // Fetching is already resumable without another transition.
        let again = resume_job(&store, &credentials, &transport, &submitted.id).unwrap();
        assert_eq!(again.state, JobState::Fetching);
    }

    #[test]
    fn composition_preview_and_start_bind_intention_and_chapter_index() {
        let full = Catalog::full();
        let grants = GrantStore::new();
        let store = MemoryJobStore::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
        let transport = NoTransport;
        let request = ActionRequest::ComposeFull {
            document_id: "doc-1".into(),
            intention: Some("Trace the mechanism".into()),
        };
        let preview = preview_action(&full, &grants, "main", request.clone()).unwrap();
        assert_eq!(
            preview.scope,
            Scope::ComposeFull {
                document_id: "doc-1".into(),
                intention: Some("Trace the mechanism".into()),
            }
        );
        assert!(preview.may_cost);
        let job = start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(job.state, JobState::Queued);
        assert_eq!(job.scope, preview.scope);
        assert!(
            start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "main",
                &preview.grant_id,
            )
            .is_err()
        );

        let chapters = Catalog::chapters();
        let request = ActionRequest::ComposeChapter {
            document_id: "doc-1".into(),
            intention: Some("Focus on the proof".into()),
            chapter_index: 0,
        };
        let preview = preview_action(&chapters, &grants, "main", request.clone()).unwrap();
        assert_eq!(
            preview.scope,
            Scope::ComposeChapter {
                document_id: "doc-1".into(),
                intention: Some("Focus on the proof".into()),
                chapter_index: 0,
                first_page: 2,
                page_count: 2,
            }
        );
        let job = start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(job.scope, preview.scope);

        let preview = preview_action(&chapters, &grants, "main", request).unwrap();
        assert!(
            start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "overlay",
                &preview.grant_id,
            )
            .is_err()
        );
    }

    #[test]
    fn optional_question_intention_flows_through_preview_and_start() {
        let full = Catalog::full();
        let grants = GrantStore::new();
        let store = MemoryJobStore::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
        let transport = NoTransport;
        let question = "What drives the phase transition — and why does it fail?".to_owned();
        let request = ActionRequest::ComposeFull {
            document_id: "doc-1".into(),
            intention: Some(question.clone()),
        };
        let preview = preview_action(&full, &grants, "main", request).unwrap();
        assert_eq!(
            preview.scope,
            Scope::ComposeFull {
                document_id: "doc-1".into(),
                intention: Some(question.clone()),
            }
        );
        let job = start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(job.state, JobState::Queued);
        assert_eq!(
            job.scope,
            Scope::ComposeFull {
                document_id: "doc-1".into(),
                intention: Some(question),
            }
        );
    }

    #[test]
    fn composition_rejects_invalid_intention_and_unsafe_targets() {
        let full = Catalog::full();
        let chapters = Catalog::chapters();
        let grants = GrantStore::new();
        for intention in [
            Some(String::new()),
            Some("   ".into()),
            Some("line\nbreak".into()),
            Some("x".repeat(MAX_INTENTION_BYTES + 1)),
        ] {
            let request = ActionRequest::ComposeFull {
                document_id: "doc-1".into(),
                intention: intention.clone(),
            };
            assert!(matches!(
                resolve_scope(&full, &request),
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ));
            assert!(preview_action(&full, &grants, "main", request).is_err());
            let request = ActionRequest::ComposeChapter {
                document_id: "doc-1".into(),
                intention,
                chapter_index: 0,
            };
            assert!(resolve_scope(&chapters, &request).is_err());
        }

        let mut deferred = Catalog::full();
        deferred.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Deferred,
            chapters: Vec::new(),
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &deferred,
                &ActionRequest::ComposeFull {
                    document_id: "doc-1".into(),
                    intention: None,
                }
            )
            .is_err()
        );

        let mut over_budget = Catalog::full();
        over_budget.chapter_text = "word ".repeat(CHAPTER_WORD_BUDGET + 1);
        assert!(
            resolve_scope(
                &over_budget,
                &ActionRequest::ComposeFull {
                    document_id: "doc-1".into(),
                    intention: None,
                }
            )
            .is_err()
        );

        let mut unreadable = Catalog::chapters();
        unreadable.chapter_error = true;
        assert!(
            resolve_scope(
                &unreadable,
                &ActionRequest::ComposeChapter {
                    document_id: "doc-1".into(),
                    intention: None,
                    chapter_index: 0,
                }
            )
            .is_err()
        );

        let mut overlapping = Catalog::chapters();
        overlapping.document.eligibility = Some(EligibilityInfo {
            triage: Triage::Chapters,
            chapters: vec![
                ChapterInfo {
                    title: "First".into(),
                    first_page: 2,
                    page_count: 2,
                },
                ChapterInfo {
                    title: "Second".into(),
                    first_page: 3,
                    page_count: 2,
                },
            ],
            observations: Vec::new(),
        });
        assert!(
            resolve_scope(
                &overlapping,
                &ActionRequest::ComposeChapter {
                    document_id: "doc-1".into(),
                    intention: None,
                    chapter_index: 0,
                }
            )
            .is_err()
        );
    }

    #[test]
    fn composition_grant_binding_mismatch_is_rejected() {
        let store = MemoryJobStore::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
        let transport = NoTransport;
        let grants = GrantStore::new();
        let scope = Scope::ComposeFull {
            document_id: "doc-1".into(),
            intention: Some("Trace".into()),
        };
        let forged = GrantBinding {
            action: ActionKind::ComposeFull,
            target_id: Some("doc-1".into()),
            scope: scope.clone(),
            params: ActionRequest::ComposeFull {
                document_id: "doc-1".into(),
                intention: Some("Different".into()),
            },
        };
        let grant = grants.issue_for_window("main", forged).unwrap();
        assert!(matches!(
            start_job(&store, &credentials, &grants, &transport, "main", &grant,),
            Err(JobError {
                code: JobErrorCode::InvalidScope,
                ..
            })
        ));

        let forged = GrantBinding {
            action: ActionKind::Ocr,
            target_id: Some("doc-1".into()),
            scope,
            params: ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        };
        let grant = grants.issue_for_window("main", forged).unwrap();
        assert!(start_job(&store, &credentials, &grants, &transport, "main", &grant,).is_err());
    }

    #[test]
    fn composition_resume_requires_fetching_and_refuses_uncertain() {
        let store = MemoryJobStore::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
        let transport = NoTransport;
        let job = store
            .create(NewJob {
                id: "compose-resume".into(),
                scope: Scope::ComposeFull {
                    document_id: "doc-1".into(),
                    intention: None,
                },
            })
            .unwrap();
        assert!(resume_job(&store, &credentials, &transport, &job.id).is_err());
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
        use crate::composition::{Checkpoint, CompositionProgress, EditionStore, Pass};
        let fetching = store
            .save_checkpoint(
                sending.version,
                &Checkpoint {
                    progress: CompositionProgress {
                        job_id: job.id.clone(),
                        version: 1,
                        pass: Pass::Structure,
                        nodes: Vec::new(),
                        edges: Vec::new(),
                        verified: false,
                    },
                    draft: crate::composition::Blueprint {
                        schema_version: crate::composition::BLUEPRINT_VERSION,
                        title: String::new(),
                        nodes: Vec::new(),
                        edges: Vec::new(),
                        claims: Vec::new(),
                        visuals: Vec::new(),
                        beats: Vec::new(),
                    },
                },
            )
            .unwrap();
        assert_eq!(
            resume_job(&store, &credentials, &transport, &fetching.id)
                .unwrap()
                .state,
            JobState::Fetching
        );
        let uncertain = store
            .transition(
                &job.id,
                fetching.version,
                JobTransition {
                    state: JobState::Uncertain,
                    provider_job_id: None,
                    error_code: Some(JobErrorCode::UnknownOutcome),
                },
            )
            .unwrap();
        assert!(matches!(
            resume_job(&store, &credentials, &transport, &uncertain.id),
            Err(JobError {
                code: JobErrorCode::UnknownOutcome,
                ..
            })
        ));
    }

    const CHILD_DIR_ENV: &str = "GRACEREAD_T07_SIMULTANEOUS_START_DIR";
    const CHILD_ID_ENV: &str = "GRACEREAD_T07_SIMULTANEOUS_START_ID";
    const SIMULTANEOUS_DOC_ID: &str =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn wait_for_file(path: &std::path::Path, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if path.exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    #[test]
    fn simultaneous_start_child() {
        let Ok(dir) = std::env::var(CHILD_DIR_ENV) else {
            return;
        };
        let id = std::env::var(CHILD_ID_ENV).unwrap_or_else(|_| "child".into());
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::write(dir.join(format!("ready-{id}")), b"ready");
        let result = if wait_for_file(&dir.join("go"), Duration::from_secs(10)) {
            match crate::library::job_store::SqliteJobStore::open(&dir) {
                Ok(store) => {
                    let grants = GrantStore::new();
                    let credentials = MemoryCredentialStore::with_key("test-key");
                    let transport = NoTransport;
                    match preview_action(
                        &store,
                        &grants,
                        "main",
                        ActionRequest::Ocr {
                            document_id: SIMULTANEOUS_DOC_ID.into(),
                            page: 1,
                        },
                    ) {
                        Ok(preview) => match start_job(
                            &store,
                            &credentials,
                            &grants,
                            &transport,
                            "main",
                            &preview.grant_id,
                        ) {
                            Ok(_) => "ok".to_owned(),
                            Err(error) if error.code == JobErrorCode::Busy => "busy".to_owned(),
                            Err(error) => format!("error-{}", error.code.as_str()),
                        },
                        Err(error) => format!("preview-{}", error.code.as_str()),
                    }
                }
                Err(_) => "storage".to_owned(),
            }
        } else {
            "timeout".to_owned()
        };
        let _ = std::fs::write(dir.join(format!("result-{id}")), result);
        std::process::exit(0);
    }

    #[test]
    fn separate_process_simultaneous_starts_allow_only_one_active_ocr() {
        use std::process::{Command, Stdio};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let store = crate::library::job_store::SqliteJobStore::open(dir).unwrap();
        let db = rusqlite::Connection::open(dir.join("library.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened,format,origin,revision,eligibility)
             VALUES(?,'Synthetic',1,1,1,0,1,'pdf',NULL,NULL,NULL)",
            [SIMULTANEOUS_DOC_ID],
        )
        .unwrap();
        db.execute(
            "INSERT INTO pages(document,page,baseline,text) VALUES(?,1,?,'')",
            rusqlite::params![
                SIMULTANEOUS_DOC_ID,
                r#"{"words":[],"sparse":true,"transcription":null}"#
            ],
        )
        .unwrap();
        drop(db);
        drop(store);

        let exe = std::env::current_exe().unwrap();
        let spawn = |id: &str| {
            Command::new(&exe)
                .args([
                    "--exact",
                    "jobs::policy::tests::simultaneous_start_child",
                    "--test-threads=1",
                ])
                .env(CHILD_DIR_ENV, dir)
                .env(CHILD_ID_ENV, id)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        };
        let mut first = spawn("a");
        let mut second = spawn("b");
        assert!(wait_for_file(&dir.join("ready-a"), Duration::from_secs(10)));
        assert!(wait_for_file(&dir.join("ready-b"), Duration::from_secs(10)));
        std::fs::write(dir.join("go"), b"go").unwrap();
        assert!(first.wait().unwrap().success());
        assert!(second.wait().unwrap().success());
        let result_a = std::fs::read_to_string(dir.join("result-a")).unwrap();
        let result_b = std::fs::read_to_string(dir.join("result-b")).unwrap();
        let mut results = vec![result_a, result_b];
        results.sort();
        assert_eq!(results, vec!["busy".to_owned(), "ok".to_owned()]);
        let store = crate::library::job_store::SqliteJobStore::open(dir).unwrap();
        let jobs = store.list().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].state, JobState::Queued);
    }
}
