//! Permanent T06 regression tests frozen on `feat/t06-integration`.
//!
//! These tests compile against the frozen seam and are expected to fail on
//! the integration base for the stated reasons. Tracks A and B make them
//! pass without weakening or deleting them.

use super::test_support::{MemoryCredentialStore, MemoryJobStore};
use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct TestCatalog {
    chapters: bool,
}

impl TestCatalog {
    fn with_chapters() -> Self {
        Self { chapters: true }
    }
}

impl DocumentCatalog for TestCatalog {
    fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError> {
        if self.chapters {
            Ok(DocumentInfo {
                id: document_id.to_string(),
                format: "pdf".into(),
                page_count: 4,
                eligibility: Some(EligibilityInfo {
                    triage: Triage::Chapters,
                    chapters: vec![ChapterInfo {
                        title: "Chapter One".into(),
                        first_page: 2,
                        page_count: 2,
                    }],
                    observations: Vec::new(),
                }),
            })
        } else {
            Ok(DocumentInfo {
                id: document_id.to_string(),
                format: "pdf".into(),
                page_count: 1,
                eligibility: Some(EligibilityInfo {
                    triage: Triage::Full,
                    chapters: Vec::new(),
                    observations: Vec::new(),
                }),
            })
        }
    }

    fn page(&self, _document_id: &str, page: u32) -> Result<PageInfo, JobError> {
        if self.chapters && (page == 1 || page == 4) {
            return Ok(PageInfo {
                sparse: false,
                transcription: None,
                word_count: 10,
            });
        }
        Ok(PageInfo {
            sparse: true,
            transcription: None,
            word_count: 0,
        })
    }

    fn chapter_text(
        &self,
        _document_id: &str,
        first_page: u32,
        page_count: u32,
    ) -> Result<String, JobError> {
        if self.chapters && first_page == 2 && page_count == 2 {
            Ok("chapter body".into())
        } else {
            Ok("SENTINEL-BEFORE SENTINEL-AFTER".into())
        }
    }
}

impl PageRenderer for TestCatalog {
    fn render_png<'a>(
        &'a self,
        _document_id: &'a str,
        _page: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, JobError>> {
        Box::pin(async { Ok(vec![0x89, b'P', b'N', b'G']) })
    }
}

#[derive(Default)]
struct RecordingTransport {
    submits: AtomicUsize,
    statuses: AtomicUsize,
    results: AtomicUsize,
    tests: AtomicUsize,
}

impl RecordingTransport {
    fn submit_calls(&self) -> usize {
        self.submits.load(Ordering::SeqCst)
    }
}

impl ProviderTransport for RecordingTransport {
    fn submit_ocr<'a>(
        &'a self,
        _key: &'a str,
        _image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>> {
        self.submits.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok("provider-job-1".into()) })
    }

    fn fetch_status<'a>(
        &'a self,
        _key: &'a str,
        _provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(ProviderStatus::Completed) })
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
        self.tests.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(()) })
    }
}

#[test]
fn central_authorization_rejects_unsupported_actions() {
    let catalog = TestCatalog::default();
    let grants = policy::GrantStore::new();
    let result = policy::preview_action(
        &catalog,
        &grants,
        "main",
        ActionRequest::Question {
            document_id: "doc-1".into(),
            page: 1,
            range: None,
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
        "unsupported actions must be rejected at IPC: {result:?}"
    );
}

#[test]
fn legacy_provider_bypass_is_closed() {
    for legacy in [
        "sarvam_chat",
        "translate",
        "start_voice",
        "control_voice",
        "memory_links",
        "extract_page",
        "sarvam_test",
    ] {
        assert!(
            !policy::command_allowed(legacy),
            "legacy command {legacy} must not be allowed"
        );
    }
    for current in [
        "preview_action",
        "start_job",
        "list_jobs",
        "cancel_job",
        "resume_job",
    ] {
        assert!(
            policy::command_allowed(current),
            "current command {current} must be allowed"
        );
    }

    let lib = include_str!("../lib.rs");
    for legacy in [
        "sarvam_chat",
        "translate",
        "start_voice",
        "control_voice",
        "memory_links",
        "extract_page",
        "sarvam_test",
    ] {
        assert!(
            !lib.contains(legacy),
            "legacy command {legacy} is still registered in lib.rs"
        );
    }
}

#[test]
fn single_use_grant_is_consumed_once() {
    let catalog = TestCatalog::default();
    let grants = policy::GrantStore::new();
    let store = MemoryJobStore::default();
    let credentials = MemoryCredentialStore::with_key("test-key");
    let transport = RecordingTransport::default();

    let preview = policy::preview_action(&catalog, &grants, "main", ActionRequest::Test)
        .expect("preview must succeed");
    let first = policy::start_job(
        &store,
        &credentials,
        &grants,
        &transport,
        "main",
        &preview.grant_id,
    );
    assert!(first.is_ok(), "first start_job must succeed: {first:?}");
    let second = policy::start_job(
        &store,
        &credentials,
        &grants,
        &transport,
        "main",
        &preview.grant_id,
    );
    assert!(
        matches!(
            second,
            Err(JobError {
                code: JobErrorCode::InvalidScope | JobErrorCode::Busy,
                ..
            })
        ),
        "a replayed grant must be rejected: {second:?}"
    );
}

#[test]
fn chapter_scope_resolves_only_stored_chapter_and_excludes_adjacent_sentinels() {
    let catalog = TestCatalog::with_chapters();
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
    assert!(!wire.contains("SENTINEL-BEFORE"));
    assert!(!wire.contains("SENTINEL-AFTER"));

    let unsafe_request = ActionRequest::ComposeChapter {
        intention: None,
        document_id: "doc-1".into(),
        chapter_index: 9,
    };
    assert!(
        matches!(
            policy::resolve_scope(&catalog, &unsafe_request),
            Err(JobError {
                code: JobErrorCode::InvalidScope,
                ..
            })
        ),
        "an out-of-range chapter index must be rejected"
    );
}

#[test]
fn uncertain_job_is_never_auto_replayed_on_recovery() {
    tauri::async_runtime::block_on(async {
        let store = MemoryJobStore::default();
        let job = store
            .create(NewJob {
                id: "job-1".into(),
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
        assert_eq!(sending.state, JobState::Sending);

        let transport = RecordingTransport::default();
        let catalog = TestCatalog::default();
        let credentials = MemoryCredentialStore::with_key("test-key");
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
        let recovered = runner::recover_jobs(&ctx).await.expect("recovery must run");
        let after = store.get("job-1").unwrap().unwrap();
        assert_eq!(
            after.state,
            JobState::Uncertain,
            "an interrupted send must become uncertain"
        );
        assert_eq!(after.error_code, Some(JobErrorCode::UnknownOutcome));
        assert_eq!(
            transport.submit_calls(),
            0,
            "recovery must never replay a paid submission"
        );
        assert!(
            recovered
                .iter()
                .any(|job| job.id == "job-1" && job.state == JobState::Uncertain),
            "recovery must report the uncertain job"
        );
    });
}
