//! Track C (`test/t06-scope-fixtures`) owns this file exclusively.
//!
//! Deterministic, offline adversarial contract tests for the frozen T06 seam.
//! These tests never perform network I/O and use only the traits in
//! `jobs/mod.rs` plus test doubles defined here or in `jobs/test_support.rs`.
//!
//! Branch-local notes:
//! - Tests that depend on Track A/B production behavior are expected to fail
//!   on `test/t06-scope-fixtures` until those tracks are integrated.
//! - `preview_action` has no transport parameter, so zero-outbound assertions
//!   for preview cover the `ProviderTransport` given to `start_job` and any
//!   runner context.
//! - The frozen `ProviderTransport` returns an already-decoded `String`.
//!   Oversized-response behavior is therefore tested at the runner boundary;
//!   the bounded gzip source guard in this file protects the transport parser
//!   until a raw-byte seam exists.
//! - Prompt cancellation is represented by leaving an existing credential
//!   entry untouched, because the native prompt itself is outside the frozen
//!   jobs trait.

use super::test_support::MemoryJobStore;
use super::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const SECRET_KEY: &str = "sv-secret-KEY-9f8e7d-never-log";
const OLD_KEY: &str = "sv-old-key-1111111111111111";
const NEW_KEY: &str = "sv-new-key-2222222222222222";
const DOC_TEXT: &str = "PRIVATE-DOCUMENT-TEXT-SENTINEL";
const PROVIDER_JOB_ID: &str = "provider-job-SENTINEL-123456";
const IMAGE_SENTINEL: &[u8] = b"IMAGE-PAYLOAD-SENTINEL";
const PATH_SENTINEL: &str = "/home/reader/Private/Thesis-Secret.pdf";
const SENTINEL_BEFORE: &str = "ADJACENT-PAGE-SENTINEL-BEFORE";
const SENTINEL_AFTER: &str = "ADJACENT-PAGE-SENTINEL-AFTER";

fn png_image() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(IMAGE_SENTINEL);
    bytes
}

fn valid_document(
    id: &str,
    format: &str,
    page_count: u32,
    eligibility: Option<EligibilityInfo>,
) -> DocumentInfo {
    DocumentInfo {
        id: id.to_string(),
        format: format.to_string(),
        page_count,
        eligibility,
    }
}

fn full_eligibility() -> EligibilityInfo {
    EligibilityInfo {
        triage: Triage::Full,
        chapters: Vec::new(),
        observations: Vec::new(),
    }
}

struct FakeCatalog {
    document: Option<DocumentInfo>,
    document_error: Option<JobError>,
    default_page: PageInfo,
    pages: HashMap<u32, PageInfo>,
    chapter_texts: HashMap<(u32, u32), Result<String, JobError>>,
    #[allow(dead_code)]
    chapter_fallback: String,
    chapter_calls: Arc<Mutex<Vec<(u32, u32)>>>,
    render: Result<Vec<u8>, JobError>,
    render_calls: Arc<Mutex<Vec<(String, u32)>>>,
}

impl FakeCatalog {
    fn for_ocr() -> Self {
        Self {
            document: Some(valid_document("doc-1", "pdf", 3, Some(full_eligibility()))),
            document_error: None,
            default_page: PageInfo {
                sparse: true,
                transcription: None,
                word_count: 0,
            },
            pages: HashMap::new(),
            chapter_texts: HashMap::new(),
            chapter_fallback: format!("{SENTINEL_BEFORE} {SENTINEL_AFTER}"),
            chapter_calls: Arc::new(Mutex::new(Vec::new())),
            render: Ok(png_image()),
            render_calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn for_chapters() -> Self {
        let mut catalog = Self::for_ocr();
        catalog.document = Some(valid_document(
            "doc-1",
            "pdf",
            6,
            Some(EligibilityInfo {
                triage: Triage::Chapters,
                chapters: vec![
                    ChapterInfo {
                        title: "Chapter One".into(),
                        first_page: 2,
                        page_count: 2,
                    },
                    ChapterInfo {
                        title: "Chapter Two".into(),
                        first_page: 5,
                        page_count: 2,
                    },
                ],
                observations: Vec::new(),
            }),
        ));
        catalog
            .chapter_texts
            .insert((2, 2), Ok("CHAPTER-ONE-BODY".into()));
        catalog
            .chapter_texts
            .insert((5, 2), Ok("CHAPTER-TWO-BODY".into()));
        catalog
    }

    fn with_render(mut self, render: Result<Vec<u8>, JobError>) -> Self {
        self.render = render;
        self
    }

    fn with_eligibility(mut self, eligibility: Option<EligibilityInfo>) -> Self {
        if let Some(doc) = &mut self.document {
            doc.eligibility = eligibility;
        }
        self
    }

    fn with_chapters(self, chapters: Vec<ChapterInfo>, triage: Triage) -> Self {
        self.with_eligibility(Some(EligibilityInfo {
            triage,
            chapters,
            observations: Vec::new(),
        }))
    }

    fn render_call_count(&self) -> usize {
        self.render_calls.lock().unwrap().len()
    }

    fn chapter_calls(&self) -> Vec<(u32, u32)> {
        self.chapter_calls.lock().unwrap().clone()
    }
}

impl DocumentCatalog for FakeCatalog {
    fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError> {
        if let Some(error) = &self.document_error {
            return Err(error.clone());
        }
        match &self.document {
            Some(document) if document.id == document_id => Ok(document.clone()),
            _ => Err(JobError::invalid_scope()),
        }
    }

    fn page(&self, document_id: &str, page: u32) -> Result<PageInfo, JobError> {
        let document = self.document(document_id)?;
        if page == 0 || page > document.page_count {
            return Err(JobError::invalid_scope());
        }
        Ok(self
            .pages
            .get(&page)
            .cloned()
            .unwrap_or_else(|| self.default_page.clone()))
    }

    fn chapter_text(
        &self,
        _document_id: &str,
        first_page: u32,
        page_count: u32,
    ) -> Result<String, JobError> {
        self.chapter_calls
            .lock()
            .unwrap()
            .push((first_page, page_count));
        if let Some(text) = self.chapter_texts.get(&(first_page, page_count)) {
            return text.clone();
        }
        Ok(self.chapter_fallback.clone())
    }
}

impl PageRenderer for FakeCatalog {
    fn render_png<'a>(
        &'a self,
        document_id: &'a str,
        page: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, JobError>> {
        self.render_calls
            .lock()
            .unwrap()
            .push((document_id.to_string(), page));
        let result = self.render.clone();
        Box::pin(async move { result })
    }
}

#[derive(Clone)]
struct TestKeyring {
    mode: Arc<Mutex<CredMode>>,
    loads: Arc<AtomicUsize>,
    saves: Arc<AtomicUsize>,
}

#[derive(Clone)]
enum CredMode {
    Missing,
    Present(String),
    Unavailable,
    CancelledPrompt(Option<String>),
}

impl TestKeyring {
    fn new(mode: CredMode) -> Self {
        Self {
            mode: Arc::new(Mutex::new(mode)),
            loads: Arc::new(AtomicUsize::new(0)),
            saves: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn missing() -> Self {
        Self::new(CredMode::Missing)
    }

    fn with_key(key: &str) -> Self {
        Self::new(CredMode::Present(key.to_string()))
    }

    fn unavailable() -> Self {
        Self::new(CredMode::Unavailable)
    }

    fn set_key(&self, key: &str) {
        *self.mode.lock().unwrap() = CredMode::Present(key.to_string());
    }

    fn remove_key(&self) {
        *self.mode.lock().unwrap() = CredMode::Missing;
    }

    fn lock(&self) {
        *self.mode.lock().unwrap() = CredMode::Unavailable;
    }

    fn cancel_prompt(&self) {
        let current = match &*self.mode.lock().unwrap() {
            CredMode::Present(key) => Some(key.clone()),
            CredMode::CancelledPrompt(key) => key.clone(),
            _ => None,
        };
        *self.mode.lock().unwrap() = CredMode::CancelledPrompt(current);
    }

    fn save_count(&self) -> usize {
        self.saves.load(Ordering::SeqCst)
    }
}

impl CredentialStore for TestKeyring {
    fn load<'a>(&'a self) -> BoxFuture<'a, Result<Option<Secret>, JobError>> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        let result = match &*self.mode.lock().unwrap() {
            CredMode::Missing => Ok(None),
            CredMode::Present(key) => Ok(Some(Secret::new(key.clone()))),
            CredMode::Unavailable => Err(JobError::keyring()),
            CredMode::CancelledPrompt(key) => Ok(key.clone().map(Secret::new)),
        };
        Box::pin(async move { result })
    }

    fn save<'a>(&'a self, key: Secret) -> BoxFuture<'a, Result<(), JobError>> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        let mut mode = self.mode.lock().unwrap();
        let result = if matches!(*mode, CredMode::Unavailable) {
            Err(JobError::keyring())
        } else {
            *mode = CredMode::Present(key.to_string());
            Ok(())
        };
        Box::pin(async move { result })
    }

    fn delete<'a>(&'a self) -> BoxFuture<'a, Result<(), JobError>> {
        let mut mode = self.mode.lock().unwrap();
        let result = if matches!(*mode, CredMode::Unavailable) {
            Err(JobError::keyring())
        } else {
            *mode = CredMode::Missing;
            Ok(())
        };
        Box::pin(async move { result })
    }
}

#[derive(Clone)]
struct RecordingTransport {
    submits: Arc<AtomicUsize>,
    statuses: Arc<AtomicUsize>,
    results: Arc<AtomicUsize>,
    tests: Arc<AtomicUsize>,
    keys_seen: Arc<Mutex<Vec<String>>>,
    test_keys_seen: Arc<Mutex<Vec<String>>>,
    images_seen: Arc<Mutex<Vec<Vec<u8>>>>,
    provider_ids_seen: Arc<Mutex<Vec<String>>>,
    submit_result: Arc<Mutex<Result<String, JobError>>>,
    status_result: Arc<Mutex<Result<ProviderStatus, JobError>>>,
    results_result: Arc<Mutex<Result<String, JobError>>>,
    test_result: Arc<Mutex<Result<(), JobError>>>,
}

impl Default for RecordingTransport {
    fn default() -> Self {
        Self {
            submits: Arc::new(AtomicUsize::new(0)),
            statuses: Arc::new(AtomicUsize::new(0)),
            results: Arc::new(AtomicUsize::new(0)),
            tests: Arc::new(AtomicUsize::new(0)),
            keys_seen: Arc::new(Mutex::new(Vec::new())),
            test_keys_seen: Arc::new(Mutex::new(Vec::new())),
            images_seen: Arc::new(Mutex::new(Vec::new())),
            provider_ids_seen: Arc::new(Mutex::new(Vec::new())),
            submit_result: Arc::new(Mutex::new(Ok(PROVIDER_JOB_ID.to_string()))),
            status_result: Arc::new(Mutex::new(Ok(ProviderStatus::Completed))),
            results_result: Arc::new(Mutex::new(Ok("transcribed text".to_string()))),
            test_result: Arc::new(Mutex::new(Ok(()))),
        }
    }
}

impl RecordingTransport {
    fn set_submit(&self, result: Result<String, JobError>) {
        *self.submit_result.lock().unwrap() = result;
    }

    fn set_status(&self, result: Result<ProviderStatus, JobError>) {
        *self.status_result.lock().unwrap() = result;
    }

    fn set_results(&self, result: Result<String, JobError>) {
        *self.results_result.lock().unwrap() = result;
    }

    fn set_test(&self, result: Result<(), JobError>) {
        *self.test_result.lock().unwrap() = result;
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

    fn total_calls(&self) -> usize {
        self.submit_calls() + self.status_calls() + self.result_calls() + self.test_calls()
    }

    fn submitted_keys(&self) -> Vec<String> {
        self.keys_seen.lock().unwrap().clone()
    }

    fn test_keys(&self) -> Vec<String> {
        self.test_keys_seen.lock().unwrap().clone()
    }

    fn submitted_images(&self) -> Vec<Vec<u8>> {
        self.images_seen.lock().unwrap().clone()
    }

    fn provider_ids(&self) -> Vec<String> {
        self.provider_ids_seen.lock().unwrap().clone()
    }
}

impl ProviderTransport for RecordingTransport {
    fn submit_ocr<'a>(
        &'a self,
        key: &'a str,
        image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        self.submits.fetch_add(1, Ordering::SeqCst);
        self.keys_seen.lock().unwrap().push(key.to_string());
        self.images_seen.lock().unwrap().push(image);
        let result = self.submit_result.lock().unwrap().clone();
        Box::pin(async move { result })
    }

    fn fetch_status<'a>(
        &'a self,
        _key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.provider_ids_seen
            .lock()
            .unwrap()
            .push(provider_job_id.to_string());
        let result = self.status_result.lock().unwrap().clone();
        Box::pin(async move { result })
    }

    fn fetch_results<'a>(
        &'a self,
        _key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        self.results.fetch_add(1, Ordering::SeqCst);
        self.provider_ids_seen
            .lock()
            .unwrap()
            .push(provider_job_id.to_string());
        let result = self.results_result.lock().unwrap().clone();
        Box::pin(async move { result })
    }

    fn test_connection<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
        self.tests.fetch_add(1, Ordering::SeqCst);
        self.test_keys_seen.lock().unwrap().push(key.to_string());
        let result = self.test_result.lock().unwrap().clone();
        Box::pin(async move { result })
    }
}

fn context<'a>(
    store: &'a dyn JobStore,
    catalog: &'a dyn DocumentCatalog,
    renderer: &'a dyn PageRenderer,
    credentials: &'a dyn CredentialStore,
    transport: &'a dyn ProviderTransport,
    on_change: &'a (dyn Fn(Job) + Send + Sync),
) -> RunnerContext<'a> {
    RunnerContext {
        store,
        catalog,
        renderer,
        credentials,
        transport,
        on_change,
    }
}

fn preview_and_start_ocr(
    store: &dyn JobStore,
    credentials: &dyn CredentialStore,
    grants: &policy::GrantStore,
    transport: &dyn ProviderTransport,
    catalog: &dyn DocumentCatalog,
    document_id: &str,
    page: u32,
) -> Result<Job, JobError> {
    let preview = policy::preview_action(
        catalog,
        grants,
        "main",
        ActionRequest::Ocr {
            document_id: document_id.to_string(),
            page,
        },
    )?;
    policy::start_job(
        store,
        credentials,
        grants,
        transport,
        "main",
        &preview.grant_id,
    )
}

fn assert_no_sensitive(value: &str, label: &str) {
    for needle in [
        SECRET_KEY,
        OLD_KEY,
        NEW_KEY,
        DOC_TEXT,
        PROVIDER_JOB_ID,
        PATH_SENTINEL,
        SENTINEL_BEFORE,
        SENTINEL_AFTER,
        "IMAGE-PAYLOAD-SENTINEL",
    ] {
        assert!(
            !value.contains(needle),
            "{label} leaked sensitive sentinel {needle:?}: {value}"
        );
    }
}

#[test]
fn chapter_scope_resolves_only_stored_range_and_excludes_adjacent_sentinels() {
    let catalog = FakeCatalog::for_chapters();
    let grants = policy::GrantStore::new();
    let request = ActionRequest::ComposeChapter {
        intention: None,
        document_id: "doc-1".into(),
        chapter_index: 0,
    };
    let scope = policy::resolve_scope(&catalog, &request).expect("chapter scope must resolve");
    match &scope {
        Scope::ComposeChapter {
            intention: None,
            document_id,
            chapter_index,
            first_page,
            page_count,
        } => {
            assert_eq!(document_id, "doc-1");
            assert_eq!(*chapter_index, 0);
            assert_eq!(*first_page, 2);
            assert_eq!(*page_count, 2);
        }
        other => panic!("expected resolved chapter scope, got {other:?}"),
    }
    let wire = serde_json::to_string(&scope).unwrap();
    assert!(!wire.contains(SENTINEL_BEFORE));
    assert!(!wire.contains(SENTINEL_AFTER));
    assert!(!wire.contains(DOC_TEXT));
    for (first_page, page_count) in catalog.chapter_calls() {
        assert_eq!(
            (first_page, page_count),
            (2, 2),
            "scope resolution may only read the stored chapter range"
        );
    }

    assert_composition_grant(&catalog, request.clone());
    let preview = policy::preview_action(&catalog, &grants, "main", request)
        .expect("eligible chapter must receive a bounded grant");
    assert_eq!(preview.scope, scope);
    let wire = serde_json::to_string(&preview).unwrap();
    assert!(!wire.contains(SENTINEL_BEFORE));
    assert!(!wire.contains(SENTINEL_AFTER));
}

#[test]
fn chapter_scope_rejects_out_of_range_indices() {
    let catalog = FakeCatalog::for_chapters();
    for chapter_index in [2, 3, u32::MAX] {
        let request = ActionRequest::ComposeChapter {
            intention: None,
            document_id: "doc-1".into(),
            chapter_index,
        };
        let result = policy::resolve_scope(&catalog, &request);
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "chapter index {chapter_index} must be rejected: {result:?}"
        );
    }
}

#[test]
fn chapter_scope_rejects_missing_deferred_and_mismatched_eligibility() {
    for eligibility in [
        None,
        Some(EligibilityInfo {
            triage: Triage::Deferred,
            chapters: vec![ChapterInfo {
                title: "Stale chapter".into(),
                first_page: 2,
                page_count: 2,
            }],
            observations: vec!["deferred".into()],
        }),
        Some(EligibilityInfo {
            triage: Triage::Full,
            chapters: vec![ChapterInfo {
                title: "Not separable".into(),
                first_page: 2,
                page_count: 2,
            }],
            observations: Vec::new(),
        }),
    ] {
        let catalog = FakeCatalog::for_chapters().with_eligibility(eligibility.clone());
        let result = policy::resolve_scope(
            &catalog,
            &ActionRequest::ComposeChapter {
                intention: None,
                document_id: "doc-1".into(),
                chapter_index: 0,
            },
        );
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "eligibility {eligibility:?} must not offer chapters: {result:?}"
        );
        let full = policy::resolve_scope(
            &catalog,
            &ActionRequest::ComposeFull {
                intention: None,
                document_id: "doc-1".into(),
            },
        );
        assert!(
            matches!(
                full,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "full composition requires full eligibility: {full:?}"
        );
    }

    let catalog = FakeCatalog::for_chapters().with_eligibility(Some(full_eligibility()));
    let full = policy::resolve_scope(
        &catalog,
        &ActionRequest::ComposeFull {
            intention: None,
            document_id: "doc-1".into(),
        },
    );
    assert_eq!(
        full.expect("full eligibility should resolve full composition"),
        Scope::ComposeFull {
            intention: None,
            document_id: "doc-1".into()
        }
    );
}

#[test]
fn chapter_scope_rejects_unsafe_ranges() {
    let unsafe_chapters = [
        ChapterInfo {
            title: "Zero first page".into(),
            first_page: 0,
            page_count: 2,
        },
        ChapterInfo {
            title: "Zero length".into(),
            first_page: 2,
            page_count: 0,
        },
        ChapterInfo {
            title: "Past end".into(),
            first_page: 5,
            page_count: 3,
        },
        ChapterInfo {
            title: "Overflow".into(),
            first_page: u32::MAX,
            page_count: 2,
        },
    ];
    for chapter in unsafe_chapters {
        let label = chapter.title.clone();
        let catalog = FakeCatalog::for_chapters().with_chapters(vec![chapter], Triage::Chapters);
        let result = policy::resolve_scope(
            &catalog,
            &ActionRequest::ComposeChapter {
                intention: None,
                document_id: "doc-1".into(),
                chapter_index: 0,
            },
        );
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "{label} must be rejected as an unsafe chapter range: {result:?}"
        );
    }
}

#[test]
fn chapter_scope_rejects_unreadable_or_non_separable_chapters() {
    for chapter_text in [
        Ok(String::new()),
        Ok("   \n\t ".into()),
        Err(JobError::storage()),
    ] {
        let mut catalog = FakeCatalog::for_chapters();
        catalog.chapter_texts.insert((2, 2), chapter_text.clone());
        let result = policy::resolve_scope(
            &catalog,
            &ActionRequest::ComposeChapter {
                intention: None,
                document_id: "doc-1".into(),
                chapter_index: 0,
            },
        );
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "unreadable chapter {chapter_text:?} must be rejected: {result:?}"
        );
    }

    let mut overlapping = FakeCatalog::for_chapters().with_chapters(
        vec![
            ChapterInfo {
                title: "First".into(),
                first_page: 2,
                page_count: 3,
            },
            ChapterInfo {
                title: "Second".into(),
                first_page: 4,
                page_count: 2,
            },
        ],
        Triage::Chapters,
    );
    overlapping
        .chapter_texts
        .insert((2, 3), Ok("FIRST-BODY".into()));
    overlapping
        .chapter_texts
        .insert((4, 2), Ok("SECOND-BODY".into()));
    let result = policy::resolve_scope(
        &overlapping,
        &ActionRequest::ComposeChapter {
            intention: None,
            document_id: "doc-1".into(),
            chapter_index: 0,
        },
    );
    assert!(
        matches!(
            result,
            Err(JobError {
                code: JobErrorCode::InvalidScope,
                ..
            })
        ),
        "overlapping chapters are not cleanly separable: {result:?}"
    );
}

#[test]
fn dropped_submit_acknowledgement_becomes_uncertain() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_submit(Err(JobError::unknown_outcome()));
        let grants = policy::GrantStore::new();

        let job = preview_and_start_ocr(
            &store,
            &credentials,
            &grants,
            &transport,
            &catalog,
            "doc-1",
            1,
        )
        .expect("grant must start an authorised job");
        assert_eq!(
            transport.total_calls(),
            0,
            "start_job must not call the provider before the runner"
        );

        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let outcome = runner::run_job(&ctx, &job.id).await;
        assert_eq!(transport.submit_calls(), 1);
        assert_eq!(transport.status_calls(), 0);
        assert_eq!(transport.result_calls(), 0);
        if let Err(error) = &outcome {
            assert_eq!(error.code, JobErrorCode::UnknownOutcome);
        }

        let after = store.get(&job.id).unwrap().expect("job must exist");
        assert_eq!(after.state, JobState::Uncertain);
        assert_eq!(after.error_code, Some(JobErrorCode::UnknownOutcome));
        assert!(!after.external_active);

        let changes2 = Mutex::new(Vec::new());
        let on_change2 = |job: Job| changes2.lock().unwrap().push(job);
        let ctx2 = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change2,
        );
        runner::recover_jobs(&ctx2)
            .await
            .expect("recovery must succeed");
        assert_eq!(
            transport.submit_calls(),
            1,
            "recovery must never auto-replay an uncertain submission"
        );
        let after_recovery = store.get(&job.id).unwrap().expect("job must exist");
        assert_eq!(after_recovery.state, JobState::Uncertain);
        for emitted in changes.lock().unwrap().iter() {
            assert_no_sensitive(&serde_json::to_string(emitted).unwrap(), "job_changed");
        }
    });
}

struct AckFailureStore {
    inner: MemoryJobStore,
    fail_submitted: std::sync::atomic::AtomicBool,
}

impl AckFailureStore {
    fn new() -> Self {
        Self {
            inner: MemoryJobStore::default(),
            fail_submitted: std::sync::atomic::AtomicBool::new(true),
        }
    }
}

impl JobStore for AckFailureStore {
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
        if next.state == JobState::Submitted && self.fail_submitted.load(Ordering::SeqCst) {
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

#[test]
fn failed_acknowledgement_write_marks_job_uncertain() {
    tauri::async_runtime::block_on(async {
        let store = AckFailureStore::new();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();
        let job = preview_and_start_ocr(
            &store,
            &credentials,
            &grants,
            &transport,
            &catalog,
            "doc-1",
            1,
        )
        .expect("grant must start an authorised job");
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let outcome = runner::run_job(&ctx, &job.id).await;
        if let Err(error) = &outcome {
            assert!(
                matches!(
                    error.code,
                    JobErrorCode::UnknownOutcome | JobErrorCode::Storage
                ),
                "unexpected error: {error:?}"
            );
        }
        let after = store.get(&job.id).unwrap().expect("job must exist");
        assert_eq!(
            after.state,
            JobState::Uncertain,
            "a failed durable acknowledgement must not fall back to a retryable state"
        );
        assert_eq!(after.error_code, Some(JobErrorCode::UnknownOutcome));
        assert_eq!(transport.submit_calls(), 1);
        assert_eq!(transport.status_calls(), 0);
        assert_eq!(transport.result_calls(), 0);
    });
}

#[test]
fn stale_write_after_cancel_is_rejected() {
    let store = MemoryJobStore::default();
    let job = store
        .create(NewJob {
            id: "job-cancel".into(),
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
    let cancelled = policy::cancel_job(&store, &job.id).expect("cancel must succeed");
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert_eq!(cancelled.version, sending.version + 1);

    let stale = store.transition(
        &job.id,
        sending.version,
        JobTransition {
            state: JobState::Fetching,
            provider_job_id: Some("provider-job".into()),
            error_code: None,
        },
    );
    assert!(
        matches!(
            stale,
            Err(JobError {
                code: JobErrorCode::Busy,
                ..
            })
        ),
        "stale transition must be rejected after cancellation: {stale:?}"
    );
    let stale_commit =
        store.commit_transcription(&job.id, sending.version, "doc-1", 1, "late transcription");
    assert!(
        stale_commit.is_err(),
        "stale transcription write must be rejected after cancellation"
    );
    assert_eq!(store.transcription("doc-1", 1), None);
    assert_eq!(
        store.get(&job.id).unwrap().unwrap().state,
        JobState::Cancelled
    );
}

#[allow(dead_code)]
struct CancelDuringStatusTransport {
    store: Arc<MemoryJobStore>,
    job_id: String,
    submits: AtomicUsize,
    statuses: AtomicUsize,
    results: AtomicUsize,
}

impl ProviderTransport for CancelDuringStatusTransport {
    fn submit_ocr<'a>(
        &'a self,
        _key: &'a str,
        _image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        self.submits.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok("unexpected-submit".into()) })
    }

    fn fetch_status<'a>(
        &'a self,
        _key: &'a str,
        _provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        let current = self.store.get(&self.job_id).unwrap().unwrap();
        let _ = policy::cancel_job(self.store.as_ref(), &self.job_id);
        let _ = current;
        Box::pin(async { Ok(ProviderStatus::Completed) })
    }

    fn fetch_results<'a>(
        &'a self,
        _key: &'a str,
        _provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        self.results.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok("late transcription must not commit".into()) })
    }

    fn test_connection<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), JobError>> {
        Box::pin(async { Ok(()) })
    }
}

#[test]
fn runner_late_write_after_cancel_keeps_cancelled_state_without_transcription() {
    tauri::async_runtime::block_on(async {
        let store = Arc::new(MemoryJobStore::default());
        let job = store
            .create(NewJob {
                id: "job-late".into(),
                scope: Scope::Ocr {
                    document_id: "doc-1".into(),
                    page: 1,
                },
            })
            .unwrap();
        let mut version = job.version;
        for next in [
            JobTransition {
                state: JobState::Sending,
                provider_job_id: None,
                error_code: None,
            },
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some(PROVIDER_JOB_ID.into()),
                error_code: None,
            },
            JobTransition {
                state: JobState::Fetching,
                provider_job_id: None,
                error_code: None,
            },
        ] {
            let current = store.transition(&job.id, version, next).unwrap();
            version = current.version;
        }

        let transport = CancelDuringStatusTransport {
            store: store.clone(),
            job_id: job.id.clone(),
            submits: AtomicUsize::new(0),
            statuses: AtomicUsize::new(0),
            results: AtomicUsize::new(0),
        };
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            store.as_ref(),
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let _ = runner::resume_job(&ctx, &job.id).await;
        let after = store.get(&job.id).unwrap().unwrap();
        assert_eq!(after.state, JobState::Cancelled);
        assert_eq!(
            store.transcription("doc-1", 1),
            None,
            "late results must not be committed after cancellation"
        );
        assert_eq!(transport.submits.load(Ordering::SeqCst), 0);
        assert!(transport.statuses.load(Ordering::SeqCst) >= 1);
        assert!(transport.results.load(Ordering::SeqCst) <= 1);
    });
}

#[test]
fn expired_or_invalidated_and_replayed_grants_are_rejected() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();

        let preview = policy::preview_action(
            &catalog,
            &grants,
            "main",
            ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        )
        .unwrap();
        policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .expect("first use of a fresh grant must succeed");
        let replay = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        );
        assert!(
            matches!(
                replay,
                Err(JobError {
                    code: JobErrorCode::InvalidScope | JobErrorCode::Busy,
                    ..
                })
            ),
            "a replayed grant must be rejected: {replay:?}"
        );
        assert_eq!(transport.total_calls(), 0);

        let second =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        grants.invalidate_all();
        let invalidated = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &second.grant_id,
        );
        assert!(
            matches!(
                invalidated,
                Err(JobError {
                    code: JobErrorCode::InvalidScope | JobErrorCode::Busy,
                    ..
                })
            ),
            "grants invalidated by key change/cancel/teardown must be rejected: {invalidated:?}"
        );

        let unknown = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            "never-issued-grant",
        );
        assert!(unknown.is_err(), "unknown grant must be rejected");
        assert_eq!(transport.total_calls(), 0);

        let wrong_window =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let mismatched = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "overlay",
            &wrong_window.grant_id,
        );
        assert!(
            matches!(
                mismatched,
                Err(JobError {
                    code: JobErrorCode::InvalidScope | JobErrorCode::Busy,
                    ..
                })
            ),
            "a grant is bound to its originating window: {mismatched:?}"
        );
        assert_eq!(transport.total_calls(), 0);
    });
}

#[test]
fn grant_binding_mismatch_is_rejected() {
    let grants = policy::GrantStore::new();
    let binding = GrantBinding {
        action: ActionKind::Ocr,
        target_id: Some("doc-1".into()),
        scope: Scope::Ocr {
            document_id: "doc-1".into(),
            page: 1,
        },
        params: ActionRequest::Ocr {
            document_id: "doc-1".into(),
            page: 1,
        },
    };
    let grant = grants.issue_for_window("main", binding.clone()).unwrap();
    let mut wrong = binding.clone();
    wrong.scope = Scope::Ocr {
        document_id: "doc-2".into(),
        page: 1,
    };
    assert!(
        grants.consume(&grant, "main", &wrong).is_err(),
        "a grant cannot be consumed for a different target binding"
    );

    let grant = grants.issue_for_window("main", binding.clone()).unwrap();
    assert!(
        grants.consume(&grant, "other-window", &binding).is_err(),
        "a grant cannot be consumed from another window"
    );

    let grant = grants.issue_for_window("main", binding.clone()).unwrap();
    grants
        .consume(&grant, "main", &binding)
        .expect("matching binding, window and live grant must consume");
    assert!(
        grants.consume(&grant, "main", &binding).is_err(),
        "a consumed grant must never be reusable"
    );
}

#[test]
fn duplicate_active_ocr_submission_is_rejected() {
    let store = MemoryJobStore::default();
    let catalog = FakeCatalog::for_ocr();
    let credentials = TestKeyring::with_key(SECRET_KEY);
    let transport = RecordingTransport::default();
    let grants = policy::GrantStore::new();

    let first = preview_and_start_ocr(
        &store,
        &credentials,
        &grants,
        &transport,
        &catalog,
        "doc-1",
        1,
    )
    .expect("first OCR job starts");
    assert_eq!(first.state, JobState::Queued);
    let second = preview_and_start_ocr(
        &store,
        &credentials,
        &grants,
        &transport,
        &catalog,
        "doc-1",
        1,
    );
    assert!(
        matches!(
            second,
            Err(JobError {
                code: JobErrorCode::Busy,
                ..
            })
        ),
        "a duplicate active OCR job for the same page must be rejected: {second:?}"
    );
    assert_eq!(transport.total_calls(), 0);
}

#[test]
fn version_mismatch_and_invalid_transitions_are_rejected() {
    let store = MemoryJobStore::default();
    let job = store
        .create(NewJob {
            id: "job-version".into(),
            scope: Scope::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        })
        .unwrap();
    let wrong_version = store.transition(
        &job.id,
        job.version + 5,
        JobTransition {
            state: JobState::Sending,
            provider_job_id: None,
            error_code: None,
        },
    );
    assert!(
        matches!(
            wrong_version,
            Err(JobError {
                code: JobErrorCode::Busy,
                ..
            })
        ),
        "version mismatch must be rejected: {wrong_version:?}"
    );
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
    assert_eq!(sending.version, job.version + 1);
    let stale = store.transition(
        &job.id,
        job.version,
        JobTransition {
            state: JobState::Submitted,
            provider_job_id: Some("provider".into()),
            error_code: None,
        },
    );
    assert!(stale.is_err(), "stale version must be rejected");
    let invalid_jump = store.transition(
        &job.id,
        sending.version,
        JobTransition {
            state: JobState::Completed,
            provider_job_id: None,
            error_code: None,
        },
    );
    assert!(
        invalid_jump.is_err(),
        "illegal state transition must be rejected"
    );
    let commit_wrong_version =
        store.commit_transcription(&job.id, sending.version + 9, "doc-1", 1, "text");
    assert!(commit_wrong_version.is_err());
    assert_eq!(store.transcription("doc-1", 1), None);
}

#[test]
fn recovery_never_auto_replays_uncertain_or_sending_jobs() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();

        let create = |id: &str, page: u32| {
            store
                .create(NewJob {
                    id: id.into(),
                    scope: Scope::Ocr {
                        document_id: "doc-1".into(),
                        page,
                    },
                })
                .unwrap()
        };

        let sending = create("job-sending", 1);
        store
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

        let uncertain = create("job-uncertain", 2);
        let uncertain_sending = store
            .transition(
                &uncertain.id,
                uncertain.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        store
            .transition(
                &uncertain.id,
                uncertain_sending.version,
                JobTransition {
                    state: JobState::Uncertain,
                    provider_job_id: None,
                    error_code: Some(JobErrorCode::UnknownOutcome),
                },
            )
            .unwrap();

        let submitted = create("job-submitted", 3);
        let submitted_sending = store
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
        store
            .transition(
                &submitted.id,
                submitted_sending.version,
                JobTransition {
                    state: JobState::Submitted,
                    provider_job_id: Some(PROVIDER_JOB_ID.into()),
                    error_code: None,
                },
            )
            .unwrap();

        let queued = create("job-queued", 4);

        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let recovered = runner::recover_jobs(&ctx)
            .await
            .expect("recovery must succeed");
        assert_eq!(
            transport.total_calls(),
            0,
            "recovery must make zero provider calls"
        );

        let after_sending = store.get(&sending.id).unwrap().unwrap();
        assert_eq!(after_sending.state, JobState::Uncertain);
        assert_eq!(after_sending.error_code, Some(JobErrorCode::UnknownOutcome));
        let after_uncertain = store.get(&uncertain.id).unwrap().unwrap();
        assert_eq!(after_uncertain.state, JobState::Uncertain);
        let after_submitted = store.get(&submitted.id).unwrap().unwrap();
        assert_eq!(
            after_submitted.state,
            JobState::Submitted,
            "a submitted job stays dormant until an explicit resume"
        );
        assert_eq!(
            store.provider_job_id(&submitted.id).unwrap().as_deref(),
            Some(PROVIDER_JOB_ID)
        );
        let after_queued = store.get(&queued.id).unwrap().unwrap();
        assert_eq!(
            after_queued.state,
            JobState::Cancelled,
            "unsent queued work must be abandoned on restart"
        );
        for id in [
            "job-sending",
            "job-uncertain",
            "job-submitted",
            "job-queued",
        ] {
            assert!(
                recovered.iter().any(|job| job.id == id),
                "recovery must report job {id}"
            );
        }
        for emitted in changes.lock().unwrap().iter() {
            assert_no_sensitive(&serde_json::to_string(emitted).unwrap(), "recovery event");
        }
    });
}

async fn run_test_action_failure(
    credentials: &dyn CredentialStore,
    expected: JobErrorCode,
) -> (usize, Vec<Job>, Option<JobError>) {
    let store = MemoryJobStore::default();
    let catalog = FakeCatalog::for_ocr();
    let transport = RecordingTransport::default();
    let grants = policy::GrantStore::new();
    let preview = policy::preview_action(&catalog, &grants, "main", ActionRequest::Test)
        .expect("test preview is local");
    let started = policy::start_job(
        &store,
        credentials,
        &grants,
        &transport,
        "main",
        &preview.grant_id,
    );
    let changes = Mutex::new(Vec::new());
    let on_change = |job: Job| changes.lock().unwrap().push(job);
    let outcome = match started {
        Err(error) => {
            assert_eq!(error.code, expected);
            Some(error)
        }
        Ok(job) => {
            assert_eq!(transport.total_calls(), 0);
            let ctx = context(
                &store,
                &catalog,
                &catalog,
                credentials,
                &transport,
                &on_change,
            );
            let result = runner::run_job(&ctx, &job.id).await;
            let after = store.get(&job.id).unwrap().expect("started job must exist");
            assert_eq!(after.state, JobState::Failed);
            assert_eq!(after.error_code, Some(expected));
            if let Err(error) = &result {
                assert_eq!(error.code, expected);
            }
            result.err()
        }
    };
    let emitted = changes.into_inner().unwrap();
    (transport.total_calls(), emitted, outcome)
}

#[test]
fn missing_key_fails_closed_without_plaintext_fallback() {
    tauri::async_runtime::block_on(async {
        let credentials = TestKeyring::missing();
        let (calls, emitted, error) =
            run_test_action_failure(&credentials, JobErrorCode::MissingKey).await;
        assert_eq!(calls, 0, "no provider call may occur without a key");
        if let Some(error) = error {
            assert_eq!(error.code, JobErrorCode::MissingKey);
            assert_no_sensitive(&error.to_string(), "missing-key error");
        }
        for job in emitted {
            assert_no_sensitive(&serde_json::to_string(&job).unwrap(), "missing-key event");
        }
    });
}

#[test]
fn locked_or_unavailable_keyring_fails_closed_and_typed() {
    tauri::async_runtime::block_on(async {
        let credentials = TestKeyring::unavailable();
        let (calls, emitted, error) =
            run_test_action_failure(&credentials, JobErrorCode::Keyring).await;
        assert_eq!(calls, 0, "locked keyring must not reach the provider");
        if let Some(error) = error {
            assert_eq!(error.code, JobErrorCode::Keyring);
            assert_no_sensitive(&error.to_string(), "keyring error");
        }
        for job in emitted {
            assert_no_sensitive(&serde_json::to_string(&job).unwrap(), "keyring event");
        }
        assert_eq!(credentials.save_count(), 0);
    });
}

#[test]
fn invalid_key_is_reported_as_safe_typed_error() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_test(Err(JobError::invalid_key()));
        let grants = policy::GrantStore::new();
        let preview =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let job = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .expect("local start must not validate the key yet");
        assert_eq!(transport.total_calls(), 0);
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let outcome = runner::run_job(&ctx, &job.id).await;
        assert_eq!(transport.test_calls(), 1);
        assert_eq!(transport.submit_calls(), 0);
        let after = store.get(&job.id).unwrap().unwrap();
        assert_eq!(after.state, JobState::Failed);
        assert_eq!(after.error_code, Some(JobErrorCode::InvalidKey));
        if let Err(error) = &outcome {
            assert_eq!(error.code, JobErrorCode::InvalidKey);
            assert_no_sensitive(&error.to_string(), "invalid-key error");
        }
        for event in changes.lock().unwrap().iter() {
            assert_no_sensitive(&serde_json::to_string(event).unwrap(), "invalid-key event");
        }
    });
}

#[test]
fn cancelled_prompt_preserves_existing_key_and_stays_local() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(OLD_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();

        let preview =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let job = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(transport.total_calls(), 0);

        credentials.cancel_prompt();
        assert_eq!(credentials.save_count(), 0);
        let loaded = credentials
            .load()
            .await
            .unwrap()
            .expect("cancelling a prompt must keep the previous entry");
        assert_eq!(loaded.as_str(), OLD_KEY);

        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        runner::run_job(&ctx, &job.id)
            .await
            .expect("saved key remains usable after a cancelled prompt");
        assert_eq!(transport.test_calls(), 1);
        assert_eq!(transport.test_keys(), vec![OLD_KEY.to_string()]);
        assert_eq!(
            store.get(&job.id).unwrap().unwrap().state,
            JobState::Completed
        );
    });
}

#[test]
fn replaced_key_is_rechecked_before_dispatch() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(OLD_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();
        let preview =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let job = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        credentials.set_key(NEW_KEY);
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        runner::run_job(&ctx, &job.id)
            .await
            .expect("fresh key is valid");
        assert_eq!(transport.test_calls(), 1);
        assert_eq!(
            transport.test_keys(),
            vec![NEW_KEY.to_string()],
            "dispatch must use the current key and stop using the old one"
        );
        assert!(!transport.test_keys().iter().any(|key| key == OLD_KEY));
        assert_eq!(
            store.get(&job.id).unwrap().unwrap().state,
            JobState::Completed
        );
    });
}

#[test]
fn removed_or_locked_key_after_start_fails_before_provider() {
    tauri::async_runtime::block_on(async {
        for (label, expected, mutate) in [
            ("removed", JobErrorCode::MissingKey, 0),
            ("locked", JobErrorCode::Keyring, 1),
        ] {
            let store = MemoryJobStore::default();
            let catalog = FakeCatalog::for_ocr();
            let credentials = TestKeyring::with_key(OLD_KEY);
            let transport = RecordingTransport::default();
            let grants = policy::GrantStore::new();
            let preview =
                policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
            let job = policy::start_job(
                &store,
                &credentials,
                &grants,
                &transport,
                "main",
                &preview.grant_id,
            )
            .unwrap();
            if mutate == 0 {
                credentials.remove_key();
            } else {
                credentials.lock();
            }
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = context(
                &store,
                &catalog,
                &catalog,
                &credentials,
                &transport,
                &on_change,
            );
            let outcome = runner::run_job(&ctx, &job.id).await;
            assert_eq!(transport.total_calls(), 0, "{label}: no provider calls");
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Failed, "{label}");
            assert_eq!(after.error_code, Some(expected), "{label}");
            if let Err(error) = &outcome {
                assert_eq!(error.code, expected, "{label}");
                assert_no_sensitive(&error.to_string(), label);
            }
        }
    });
}

#[test]
fn preview_and_local_paths_make_zero_provider_calls() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();

        policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        policy::preview_action(
            &catalog,
            &grants,
            "main",
            ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        )
        .unwrap();
        assert_eq!(transport.total_calls(), 0);

        let job = store
            .create(NewJob {
                id: "local-job".into(),
                scope: Scope::Test,
            })
            .unwrap();
        let _ = store.list().unwrap();
        let _ = store.get(&job.id).unwrap();
        policy::cancel_job(&store, &job.id).expect("cancel is local");
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        runner::recover_jobs(&ctx).await.expect("recovery is local");
        assert_eq!(
            transport.total_calls(),
            0,
            "preview, listing, cancel and recovery must be zero-outbound local paths"
        );
    });
}

#[test]
fn start_job_consumes_grant_once_and_defers_transport_to_runner() {
    let store = MemoryJobStore::default();
    let catalog = FakeCatalog::for_ocr();
    let credentials = TestKeyring::with_key(SECRET_KEY);
    let transport = RecordingTransport::default();
    let grants = policy::GrantStore::new();

    let preview = policy::preview_action(
        &catalog,
        &grants,
        "main",
        ActionRequest::Ocr {
            document_id: "doc-1".into(),
            page: 1,
        },
    )
    .unwrap();
    let job = policy::start_job(
        &store,
        &credentials,
        &grants,
        &transport,
        "main",
        &preview.grant_id,
    )
    .expect("fresh grant must start one job");
    assert_eq!(job.state, JobState::Queued);
    assert_eq!(job.version, 1);
    assert_eq!(transport.total_calls(), 0);
    assert_eq!(
        store
            .list()
            .unwrap()
            .iter()
            .filter(|j| j.id == job.id)
            .count(),
        1
    );
    let replay = policy::start_job(
        &store,
        &credentials,
        &grants,
        &transport,
        "main",
        &preview.grant_id,
    );
    assert!(
        replay.is_err(),
        "the same grant must not create a second job: {replay:?}"
    );
    assert_eq!(store.list().unwrap().len(), 1);
    assert_eq!(transport.total_calls(), 0);
}

#[test]
fn test_job_makes_exactly_one_synthetic_connection_call() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        let grants = policy::GrantStore::new();
        let preview =
            policy::preview_action(&catalog, &grants, "main", ActionRequest::Test).unwrap();
        let job = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(transport.total_calls(), 0);
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        runner::run_job(&ctx, &job.id)
            .await
            .expect("synthetic connection test completes");
        assert_eq!(transport.submit_calls(), 0);
        assert_eq!(transport.status_calls(), 0);
        assert_eq!(transport.result_calls(), 0);
        assert_eq!(transport.test_calls(), 1);
        assert_eq!(transport.test_keys(), vec![SECRET_KEY.to_string()]);
        let after = store.get(&job.id).unwrap().unwrap();
        assert_eq!(after.state, JobState::Completed);
        assert_eq!(after.error_code, None);
        for event in changes.lock().unwrap().iter() {
            assert_no_sensitive(&serde_json::to_string(event).unwrap(), "test event");
        }
    });
}

#[test]
fn ocr_job_makes_exact_scoped_calls_and_sends_only_rendered_page() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_results(Ok("OCR-PAGE-TEXT".into()));
        let grants = policy::GrantStore::new();
        let preview = policy::preview_action(
            &catalog,
            &grants,
            "main",
            ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        )
        .unwrap();
        let job = policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
        .unwrap();
        assert_eq!(transport.total_calls(), 0);
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let finished = runner::run_job(&ctx, &job.id)
            .await
            .expect("OCR job completes");
        assert_eq!(finished.state, JobState::Completed);
        assert_eq!(transport.submit_calls(), 1);
        assert_eq!(transport.status_calls(), 1);
        assert_eq!(transport.result_calls(), 1);
        assert_eq!(transport.test_calls(), 0);
        assert_eq!(
            catalog.render_calls.lock().unwrap().as_slice(),
            [("doc-1".to_string(), 1)],
            "only the authorised page may be rendered"
        );
        assert_eq!(
            transport.submitted_images(),
            vec![png_image()],
            "the provider receives only the locally rendered page image"
        );
        assert_eq!(transport.submitted_keys(), vec![SECRET_KEY.to_string()]);
        assert_eq!(
            transport.provider_ids(),
            vec![PROVIDER_JOB_ID.to_string(), PROVIDER_JOB_ID.to_string()]
        );
        assert_eq!(
            store.transcription("doc-1", 1).as_deref(),
            Some("OCR-PAGE-TEXT")
        );
        assert_eq!(store.get(&job.id).unwrap().unwrap().error_code, None);
    });
}

fn create_acknowledged_ocr_job(store: &MemoryJobStore, id: &str) -> Job {
    let job = store
        .create(NewJob {
            id: id.into(),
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
    store
        .transition(
            &job.id,
            sending.version,
            JobTransition {
                state: JobState::Submitted,
                provider_job_id: Some(PROVIDER_JOB_ID.into()),
                error_code: None,
            },
        )
        .unwrap()
}

#[test]
fn resume_job_retrieves_acknowledged_job_without_new_post() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let job = create_acknowledged_ocr_job(&store, "job-resume");
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_results(Ok("RESUMED-OCR-TEXT".into()));

        let _accepted = policy::resume_job(&store, &credentials, &transport, &job.id)
            .expect("an acknowledged provider job may be resumed");
        assert_eq!(
            transport.total_calls(),
            0,
            "policy resume is local and must not call the provider"
        );

        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let finished = runner::resume_job(&ctx, &job.id)
            .await
            .expect("resume retrieves the acknowledged job");
        assert_eq!(finished.state, JobState::Completed);
        assert_eq!(
            transport.submit_calls(),
            0,
            "resume must never submit a new POST"
        );
        assert_eq!(transport.status_calls(), 1);
        assert_eq!(transport.result_calls(), 1);
        assert_eq!(transport.test_calls(), 0);
        assert_eq!(
            transport.provider_ids(),
            vec![PROVIDER_JOB_ID.to_string(), PROVIDER_JOB_ID.to_string()]
        );
        assert_eq!(
            store.transcription("doc-1", 1).as_deref(),
            Some("RESUMED-OCR-TEXT")
        );
    });
}

#[test]
fn resume_job_without_provider_id_is_rejected_without_post() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let job = store
            .create(NewJob {
                id: "job-no-provider".into(),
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
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        assert!(
            policy::resume_job(&store, &credentials, &transport, &job.id).is_err(),
            "unacknowledged work cannot be resumed as a remote handle"
        );
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let _ = runner::resume_job(&ctx, &job.id).await;
        assert_eq!(
            transport.submit_calls(),
            0,
            "resume without an acknowledged provider id must never POST"
        );
        assert_eq!(transport.total_calls(), 0);
        assert!(!store.get(&job.id).unwrap().unwrap().state.is_terminal());
        assert_eq!(sending.version, 2);
    });
}

#[test]
fn failed_resume_status_lookup_never_turns_into_new_post() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let job = create_acknowledged_ocr_job(&store, "job-resume-fail");
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_status(Err(JobError::offline()));
        let _ = policy::resume_job(&store, &credentials, &transport, &job.id)
            .expect("resume is allowed to attempt status retrieval");
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let _ = runner::resume_job(&ctx, &job.id).await;
        assert_eq!(transport.submit_calls(), 0);
        assert_eq!(transport.status_calls(), 1);
        assert_eq!(transport.result_calls(), 0);
        assert_eq!(
            store.provider_job_id(&job.id).unwrap().as_deref(),
            Some(PROVIDER_JOB_ID),
            "failed lookup must retain the known provider handle"
        );
        assert_ne!(
            store.get(&job.id).unwrap().unwrap().state,
            JobState::Completed
        );
    });
}

#[test]
fn job_changed_events_are_bounded_to_frozen_job_shape_and_exclude_transcript() {
    tauri::async_runtime::block_on(async {
        const TRANSCRIPT: &str = "TRANSCRIPT-SENTINEL-PRIVATE-OCR-TEXT";
        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_results(Ok(TRANSCRIPT.into()));
        let grants = policy::GrantStore::new();
        let job = preview_and_start_ocr(
            &store,
            &credentials,
            &grants,
            &transport,
            &catalog,
            "doc-1",
            1,
        )
        .unwrap();
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let finished = runner::run_job(&ctx, &job.id).await.expect("OCR completes");
        assert_eq!(finished.state, JobState::Completed);
        assert_eq!(store.transcription("doc-1", 1).as_deref(), Some(TRANSCRIPT));

        let events = changes.into_inner().unwrap();
        assert!(!events.is_empty(), "job_changed events must be emitted");
        for event in events {
            let value = serde_json::to_value(&event).unwrap();
            let object = value.as_object().expect("Job serializes as object");
            let mut keys: Vec<_> = object.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                vec![
                    "errorCode",
                    "externalActive",
                    "id",
                    "scope",
                    "state",
                    "version"
                ],
                "job_changed payload must be bounded to the frozen Job shape"
            );
            if let Some(scope) = object.get("scope").and_then(|s| s.as_object()) {
                assert!(
                    !scope.contains_key("text")
                        && !scope.contains_key("transcript")
                        && !scope.contains_key("providerJobId"),
                    "scope must not add hidden payload fields: {scope:?}"
                );
            }
            let wire = serde_json::to_string(&event).unwrap();
            assert!(
                !wire.contains(TRANSCRIPT),
                "Job events must never carry the transcript"
            );
            assert_no_sensitive(&wire, "job_changed payload");
            assert!(wire.len() < 1024, "Job event payload must stay bounded");
        }
        assert!(
            !serde_json::to_string(&finished)
                .unwrap()
                .contains(TRANSCRIPT)
        );
    });
}

#[test]
fn provider_and_catalog_errors_are_sanitized_before_surface() {
    tauri::async_runtime::block_on(async {
        let poisoned = format!(
            "leak {SECRET_KEY} {DOC_TEXT} {PATH_SENTINEL} {PROVIDER_JOB_ID} \
             {SENTINEL_BEFORE} IMAGE-PAYLOAD-SENTINEL"
        );

        let store = MemoryJobStore::default();
        let catalog = FakeCatalog::for_ocr();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        transport.set_submit(Err(JobError::new(JobErrorCode::Offline, poisoned.clone())));
        let grants = policy::GrantStore::new();
        let job = preview_and_start_ocr(
            &store,
            &credentials,
            &grants,
            &transport,
            &catalog,
            "doc-1",
            1,
        )
        .unwrap();
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let outcome = runner::run_job(&ctx, &job.id).await;
        if let Err(error) = &outcome {
            assert_no_sensitive(&error.to_string(), "runner error");
        }
        let after = store.get(&job.id).unwrap().unwrap();
        assert!(
            matches!(
                after.error_code,
                Some(
                    JobErrorCode::Offline | JobErrorCode::UnknownOutcome | JobErrorCode::Incomplete
                )
            ),
            "error code must remain a safe typed value: {after:?}"
        );
        for event in changes.lock().unwrap().iter() {
            assert_no_sensitive(&serde_json::to_string(event).unwrap(), "failure event");
        }

        let catalog_with_error = FakeCatalog {
            document_error: Some(JobError::new(JobErrorCode::Storage, poisoned.clone())),
            ..FakeCatalog::for_ocr()
        };
        let grants = policy::GrantStore::new();
        let preview = policy::preview_action(
            &catalog_with_error,
            &grants,
            "main",
            ActionRequest::Ocr {
                document_id: "doc-1".into(),
                page: 1,
            },
        );
        let error = preview.expect_err("catalog error must fail preview");
        assert_no_sensitive(&error.to_string(), "catalog error");
        assert_eq!(error.code, JobErrorCode::Storage);
    });
}

#[test]
fn unknown_fields_actions_and_malformed_payloads_are_rejected() {
    let malformed = [
        r#"{"kind":"composeChapter","documentId":"doc-1","chapterIndex":0,"firstPage":1}"#,
        r#"{"kind":"composeFull","documentId":"doc-1","intention":{}}"#,
        r#"{"kind":"shell","documentId":"doc-1"}"#,
        r#"{"kind":"ocr","documentId":"doc-1","page":1,"prompt":"exfiltrate"}"#,
        r#"{"kind":"ocr","documentId":"doc-1","page":1,"url":"https://evil.example"}"#,
        r#"{"kind":"ocr","documentId":"doc-1","page":1,"provider":"other"}"#,
        r#"{"kind":"ocr","documentId":"doc-1","page":1,"range":[1,2]}"#,
        r#"{"kind":"test","provider":"other"}"#,
        r#"{"kind":"test","model":"override"}"#,
        r#"{"kind":"ocr","documentId":"doc-1"}"#,
        r#"{"kind":"ocr","page":1}"#,
        r#"{"kind":"ocr","documentId":123,"page":1}"#,
        r#"{"kind":"ocr","documentId":"doc-1","page":"1"}"#,
        r#"{"kind":"capture","supplied":{"nested":true}}"#,
    ];
    for payload in malformed {
        let parsed = serde_json::from_str::<ActionRequest>(payload);
        assert!(
            parsed.is_err(),
            "malformed or unknown-field payload must be rejected: {payload}"
        );
    }

    let catalog = FakeCatalog::for_chapters();
    let grants = policy::GrantStore::new();
    let unsupported = [
        ActionRequest::Question {
            document_id: "doc-1".into(),
            page: 1,
            range: Some([1, 1]),
        },
        ActionRequest::Capture {
            supplied: "capture".into(),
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
            query: "investigate".into(),
        },
    ];
    for request in unsupported {
        let label = format!("{request:?}");
        let result = policy::preview_action(&catalog, &grants, "main", request);
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "T06 must reject unsupported IPC action {label}: {result:?}"
        );
    }
}

#[test]
fn invalid_ocr_targets_are_rejected_before_render_or_network() {
    let mut readable = FakeCatalog::for_ocr();
    readable.pages.insert(
        2,
        PageInfo {
            sparse: false,
            transcription: None,
            word_count: 25,
        },
    );
    let mut transcribed = FakeCatalog::for_ocr();
    transcribed.pages.insert(
        1,
        PageInfo {
            sparse: true,
            transcription: Some("EXISTING-TRANSCRIPTION".into()),
            word_count: 0,
        },
    );
    let mut epub = FakeCatalog::for_ocr();
    if let Some(document) = &mut epub.document {
        document.format = "epub".into();
    }
    let cases = vec![
        ("non-pdf", epub, "doc-1", 1),
        ("page zero", FakeCatalog::for_ocr(), "doc-1", 0),
        ("page past end", FakeCatalog::for_ocr(), "doc-1", 4),
        ("page max", FakeCatalog::for_ocr(), "doc-1", u32::MAX),
        ("readable page", readable, "doc-1", 2),
        ("already transcribed", transcribed, "doc-1", 1),
        ("unknown document", FakeCatalog::for_ocr(), "doc-missing", 1),
    ];
    for (label, catalog, document_id, page) in cases {
        let grants = policy::GrantStore::new();
        let result = policy::preview_action(
            &catalog,
            &grants,
            "main",
            ActionRequest::Ocr {
                document_id: document_id.into(),
                page,
            },
        );
        assert!(
            matches!(
                result,
                Err(JobError {
                    code: JobErrorCode::InvalidScope,
                    ..
                })
            ),
            "{label} must be rejected before any work: {result:?}"
        );
        assert_eq!(
            catalog.render_call_count(),
            0,
            "{label} must not render a page"
        );
    }
}

#[test]
fn runner_rechecks_ocr_target_eligibility_before_network() {
    tauri::async_runtime::block_on(async {
        let mut catalog = FakeCatalog::for_ocr();
        catalog.pages.insert(
            1,
            PageInfo {
                sparse: true,
                transcription: Some("EXISTING".into()),
                word_count: 0,
            },
        );
        let store = MemoryJobStore::default();
        let job = store
            .create(NewJob {
                id: "bypass-target".into(),
                scope: Scope::Ocr {
                    document_id: "doc-1".into(),
                    page: 1,
                },
            })
            .unwrap();
        let credentials = TestKeyring::with_key(SECRET_KEY);
        let transport = RecordingTransport::default();
        let changes = Mutex::new(Vec::new());
        let on_change = |job: Job| changes.lock().unwrap().push(job);
        let ctx = context(
            &store,
            &catalog,
            &catalog,
            &credentials,
            &transport,
            &on_change,
        );
        let _ = runner::run_job(&ctx, &job.id).await;
        assert_eq!(transport.total_calls(), 0);
        assert_eq!(catalog.render_call_count(), 0);
        let after = store.get(&job.id).unwrap().unwrap();
        assert_eq!(after.state, JobState::Failed);
        assert_eq!(after.error_code, Some(JobErrorCode::InvalidScope));
        assert_eq!(store.transcription("doc-1", 1), None);
    });
}

#[test]
fn malformed_empty_partial_and_oversized_ocr_output_is_incomplete() {
    tauri::async_runtime::block_on(async {
        let oversized = format!(
            "OVERSIZED-PAYLOAD-SENTINEL-{}-TAIL",
            "x".repeat(1024 * 1024 + 32)
        );
        enum Case {
            Empty,
            Whitespace,
            TransportIncomplete,
            PartialStatus,
            Oversized,
        }
        let cases = vec![
            ("empty", Case::Empty),
            ("whitespace", Case::Whitespace),
            ("malformed", Case::TransportIncomplete),
            ("partial", Case::PartialStatus),
            ("oversized", Case::Oversized),
        ];
        for (label, case) in cases {
            let store = MemoryJobStore::default();
            let catalog = FakeCatalog::for_ocr();
            let credentials = TestKeyring::with_key(SECRET_KEY);
            let transport = RecordingTransport::default();
            match case {
                Case::Empty => transport.set_results(Ok(String::new())),
                Case::Whitespace => transport.set_results(Ok(" \n\t ".into())),
                Case::TransportIncomplete => {
                    transport.set_results(Err(JobError::incomplete()));
                }
                Case::PartialStatus => {
                    transport.set_status(Ok(ProviderStatus::PartiallyCompleted));
                }
                Case::Oversized => transport.set_results(Ok(oversized.clone())),
            }
            let grants = policy::GrantStore::new();
            let job = preview_and_start_ocr(
                &store,
                &credentials,
                &grants,
                &transport,
                &catalog,
                "doc-1",
                1,
            )
            .unwrap();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = context(
                &store,
                &catalog,
                &catalog,
                &credentials,
                &transport,
                &on_change,
            );
            let outcome = runner::run_job(&ctx, &job.id).await;
            assert_eq!(transport.submit_calls(), 1, "{label}");
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Failed, "{label}");
            assert_eq!(
                after.error_code,
                Some(JobErrorCode::Incomplete),
                "{label}: unusable provider output must be incomplete"
            );
            assert_eq!(store.transcription("doc-1", 1), None, "{label}");
            if let Err(error) = &outcome {
                assert_eq!(error.code, JobErrorCode::Incomplete, "{label}");
                assert_no_sensitive(&error.to_string(), label);
            }
            for event in changes.lock().unwrap().iter() {
                let wire = serde_json::to_string(event).unwrap();
                assert!(
                    !wire.contains("OVERSIZED-PAYLOAD-SENTINEL"),
                    "{label}: events must not carry provider output"
                );
                assert_no_sensitive(&wire, label);
            }
        }
    });
}

#[test]
fn invalid_image_type_and_oversized_image_are_rejected_before_network() {
    tauri::async_runtime::block_on(async {
        let mut oversized = png_image();
        oversized.resize(6 * 1024 * 1024 + 1, b'a');
        let cases = vec![
            ("empty", Vec::new()),
            ("gif", b"GIF89a-not-accepted".to_vec()),
            ("plain text", b"%PDF-1.7 source must never be sent".to_vec()),
            ("oversized png", oversized),
        ];
        for (label, image) in cases {
            let store = MemoryJobStore::default();
            let catalog = FakeCatalog::for_ocr().with_render(Ok(image));
            let credentials = TestKeyring::with_key(SECRET_KEY);
            let transport = RecordingTransport::default();
            let grants = policy::GrantStore::new();
            let job = preview_and_start_ocr(
                &store,
                &credentials,
                &grants,
                &transport,
                &catalog,
                "doc-1",
                1,
            )
            .unwrap();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = context(
                &store,
                &catalog,
                &catalog,
                &credentials,
                &transport,
                &on_change,
            );
            let outcome = runner::run_job(&ctx, &job.id).await;
            assert_eq!(
                transport.submit_calls(),
                0,
                "{label}: invalid image must not reach the provider"
            );
            assert_eq!(transport.total_calls(), 0, "{label}");
            let after = store.get(&job.id).unwrap().unwrap();
            assert_eq!(after.state, JobState::Failed, "{label}");
            assert!(
                matches!(
                    after.error_code,
                    Some(JobErrorCode::Incomplete | JobErrorCode::InvalidScope)
                ),
                "{label}: unexpected error code {:?}",
                after.error_code
            );
            assert_eq!(store.transcription("doc-1", 1), None, "{label}");
            if let Err(error) = &outcome {
                assert!(
                    matches!(
                        error.code,
                        JobErrorCode::Incomplete | JobErrorCode::InvalidScope
                    ),
                    "{label}: unexpected error {error:?}"
                );
                assert_no_sensitive(&error.to_string(), label);
            }
        }
    });
}

#[test]
fn jpeg_and_exact_six_mib_png_boundary_are_accepted() {
    tauri::async_runtime::block_on(async {
        let mut jpeg = b"\xff\xd8\xff\xe0".to_vec();
        jpeg.extend_from_slice(IMAGE_SENTINEL);
        let mut boundary = png_image();
        boundary.resize(6 * 1024 * 1024, b'a');
        for (label, image) in [("jpeg", jpeg), ("six mib png", boundary)] {
            let store = MemoryJobStore::default();
            let catalog = FakeCatalog::for_ocr().with_render(Ok(image.clone()));
            let credentials = TestKeyring::with_key(SECRET_KEY);
            let transport = RecordingTransport::default();
            let grants = policy::GrantStore::new();
            let job = preview_and_start_ocr(
                &store,
                &credentials,
                &grants,
                &transport,
                &catalog,
                "doc-1",
                1,
            )
            .unwrap();
            let changes = Mutex::new(Vec::new());
            let on_change = |job: Job| changes.lock().unwrap().push(job);
            let ctx = context(
                &store,
                &catalog,
                &catalog,
                &credentials,
                &transport,
                &on_change,
            );
            let finished = runner::run_job(&ctx, &job.id)
                .await
                .unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert_eq!(finished.state, JobState::Completed, "{label}");
            assert_eq!(transport.submit_calls(), 1, "{label}");
            assert_eq!(transport.submitted_images(), vec![image], "{label}");
        }
    });
}

#[test]
fn gzip_decompression_is_bounded_in_transport_source() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sarvam");
    let mut pending = vec![dir];
    let mut saw_gzip = false;
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).unwrap() {
                pending.push(entry.unwrap().path());
            }
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            if source.contains("GzDecoder") {
                saw_gzip = true;
                assert!(
                    source.contains(".take(") || source.contains(".take ("),
                    "gzip decompression in {} must be bounded with a read limit",
                    path.display()
                );
                assert!(
                    source.contains("1024 * 1024"),
                    "gzip decompression in {} must carry an explicit MiB cap",
                    path.display()
                );
            }
        }
    }
    assert!(
        saw_gzip,
        "Document AI gzip handling must exist and remain bounded"
    );
}

fn assert_composition_grant(catalog: &FakeCatalog, request: ActionRequest) {
    let grants = policy::GrantStore::new();
    let expected = policy::resolve_scope(catalog, &request).unwrap();
    assert_eq!(
        serde_json::to_value(&expected).unwrap()["intention"],
        serde_json::to_value(&request).unwrap()["intention"]
    );
    let preview = policy::preview_action(catalog, &grants, "main", request)
        .expect("eligible composition preview");
    assert_eq!(preview.scope, expected);
    assert!(preview.may_cost);
    let store = super::test_support::MemoryJobStore::default();
    let credentials = super::test_support::MemoryCredentialStore::with_key("test-key");
    let transport = RecordingTransport::default();
    let start = || {
        policy::start_job(
            &store,
            &credentials,
            &grants,
            &transport,
            "main",
            &preview.grant_id,
        )
    };
    let job = start().expect("single-use composition grant must enqueue");
    assert_eq!(job.scope, expected);
    assert_eq!(job.state, JobState::Queued);
    assert!(start().is_err());
}
#[test]
fn full_composition_grant_binds_intention() {
    let catalog = FakeCatalog::for_chapters().with_eligibility(Some(full_eligibility()));
    assert_composition_grant(
        &catalog,
        ActionRequest::ComposeFull {
            document_id: "doc-1".into(),
            intention: Some("Trace the mechanism".into()),
        },
    );
}
#[test]
fn chapter_input_excludes_adjacent_sentinels() {
    let mut catalog = FakeCatalog::for_chapters();
    catalog.chapter_texts.insert((2, 1), Ok("Alpha".into()));
    catalog.chapter_texts.insert((3, 1), Ok("Beta".into()));
    catalog
        .chapter_texts
        .insert((2, 2), Ok("Alpha Beta".into()));
    let request = ActionRequest::ComposeChapter {
        document_id: "doc-1".into(),
        chapter_index: 0,
        intention: None,
    };
    let scope = policy::resolve_scope(&catalog, &request).unwrap();
    let pages = crate::composition::pipeline::scoped_pages(&catalog, &scope)
        .expect("read only the two granted pages");
    assert_eq!(
        pages
            .iter()
            .map(|p| (p.page, p.words.join(" ")))
            .collect::<Vec<_>>(),
        vec![(2, "Alpha".into()), (3, "Beta".into())]
    );
    assert!(
        catalog
            .chapter_calls()
            .iter()
            .all(|&(first, count)| first >= 2 && first + count <= 4)
    );
}
