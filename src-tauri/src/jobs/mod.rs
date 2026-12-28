//! T06 shared job and authorization seam.
//!
//! The types and traits in this module are frozen on `feat/t06-integration`
//! so the storage, authority and fixture tracks can compile and test in
//! parallel. Production implementations live behind these traits; test
//! doubles are compiled only under `cfg(test)`.

pub mod commands;
pub mod policy;
pub mod runner;

#[cfg(test)]
mod base_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
pub mod test_support;

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type Secret = zeroize::Zeroizing<String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Sending,
    Submitted,
    Fetching,
    Completed,
    Uncertain,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Sending => "sending",
            JobState::Submitted => "submitted",
            JobState::Fetching => "fetching",
            JobState::Completed => "completed",
            JobState::Uncertain => "uncertain",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        Some(match value {
            "queued" => JobState::Queued,
            "sending" => JobState::Sending,
            "submitted" => JobState::Submitted,
            "fetching" => JobState::Fetching,
            "completed" => JobState::Completed,
            "uncertain" => JobState::Uncertain,
            "failed" => JobState::Failed,
            "cancelled" => JobState::Cancelled,
            _ => return None,
        })
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobState::Completed | JobState::Failed | JobState::Cancelled
        )
    }

    #[allow(dead_code)]
    pub fn is_active(self) -> bool {
        !self.is_terminal()
    }

    pub fn is_external_active(self) -> bool {
        matches!(
            self,
            JobState::Sending | JobState::Submitted | JobState::Fetching
        )
    }

    /// Allowed durable transitions. Recovery and explicit reconciliation use
    /// the same table so a stale or replayed transition fails closed.
    pub fn can_transition_to(self, next: Self) -> bool {
        use JobState::*;
        matches!(
            (self, next),
            (Queued, Sending)
                | (Queued, Cancelled)
                | (Queued, Failed)
                | (Sending, Submitted)
                | (Sending, Uncertain)
                | (Sending, Failed)
                | (Sending, Cancelled)
                | (Submitted, Fetching)
                | (Submitted, Failed)
                | (Submitted, Cancelled)
                | (Submitted, Uncertain)
                | (Fetching, Completed)
                | (Fetching, Failed)
                | (Fetching, Cancelled)
                | (Fetching, Uncertain)
                | (Uncertain, Fetching)
                | (Uncertain, Cancelled)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobErrorCode {
    MissingKey,
    Keyring,
    InvalidKey,
    Denied,
    Credits,
    RateLimited,
    Offline,
    Timeout,
    Incomplete,
    InvalidScope,
    Busy,
    Storage,
    UnknownOutcome,
}

impl JobErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            JobErrorCode::MissingKey => "missingKey",
            JobErrorCode::Keyring => "keyring",
            JobErrorCode::InvalidKey => "invalidKey",
            JobErrorCode::Denied => "denied",
            JobErrorCode::Credits => "credits",
            JobErrorCode::RateLimited => "rateLimited",
            JobErrorCode::Offline => "offline",
            JobErrorCode::Timeout => "timeout",
            JobErrorCode::Incomplete => "incomplete",
            JobErrorCode::InvalidScope => "invalidScope",
            JobErrorCode::Busy => "busy",
            JobErrorCode::Storage => "storage",
            JobErrorCode::UnknownOutcome => "unknownOutcome",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        Some(match value {
            "missingKey" => JobErrorCode::MissingKey,
            "keyring" => JobErrorCode::Keyring,
            "invalidKey" => JobErrorCode::InvalidKey,
            "denied" => JobErrorCode::Denied,
            "credits" => JobErrorCode::Credits,
            "rateLimited" => JobErrorCode::RateLimited,
            "offline" => JobErrorCode::Offline,
            "timeout" => JobErrorCode::Timeout,
            "incomplete" => JobErrorCode::Incomplete,
            "invalidScope" => JobErrorCode::InvalidScope,
            "busy" => JobErrorCode::Busy,
            "storage" => JobErrorCode::Storage,
            "unknownOutcome" => JobErrorCode::UnknownOutcome,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobError {
    pub code: JobErrorCode,
    pub message: String,
}

impl JobError {
    pub fn new(code: JobErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn missing_key() -> Self {
        Self::new(
            JobErrorCode::MissingKey,
            "Connect Sarvam AI in Settings first.",
        )
    }

    pub fn keyring() -> Self {
        Self::new(
            JobErrorCode::Keyring,
            "Secure storage is unavailable. Enable and unlock your system keyring, then retry.",
        )
    }

    pub fn invalid_key() -> Self {
        Self::new(
            JobErrorCode::InvalidKey,
            "Sarvam rejected the key. Check your subscription key.",
        )
    }

    pub fn denied() -> Self {
        Self::new(
            JobErrorCode::Denied,
            "Sarvam denied access. Check your key and model permissions.",
        )
    }

    pub fn credits() -> Self {
        Self::new(
            JobErrorCode::Credits,
            "Check your Sarvam credits and billing settings.",
        )
    }

    pub fn rate_limited() -> Self {
        Self::new(
            JobErrorCode::RateLimited,
            "Sarvam's rate limit was reached. Wait a moment and retry.",
        )
    }

    pub fn offline() -> Self {
        Self::new(
            JobErrorCode::Offline,
            "Could not reach Sarvam. Check your internet connection.",
        )
    }

    pub fn timeout() -> Self {
        Self::new(JobErrorCode::Timeout, "Sarvam timed out. Try again.")
    }

    pub fn incomplete() -> Self {
        Self::new(
            JobErrorCode::Incomplete,
            "Sarvam returned incomplete or unusable output.",
        )
    }

    pub fn invalid_scope() -> Self {
        Self::new(
            JobErrorCode::InvalidScope,
            "This action is not available for the selected target.",
        )
    }

    pub fn busy() -> Self {
        Self::new(
            JobErrorCode::Busy,
            "Another operation is already in progress. Try again shortly.",
        )
    }

    pub fn storage() -> Self {
        Self::new(
            JobErrorCode::Storage,
            "Could not access the local library. Check free space and folder permissions, then retry.",
        )
    }

    pub fn unknown_outcome() -> Self {
        Self::new(
            JobErrorCode::UnknownOutcome,
            "The request may already have been charged. Check the existing job before starting a new one.",
        )
    }
}

impl std::fmt::Display for JobError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for JobError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    Sarvam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    Test,
    Ocr,
    ComposeFull,
    ComposeChapter,
    Question,
    Capture,
    Narration,
    Thinking,
    Investigation,
}

impl ActionKind {
    #[allow(dead_code)]
    pub fn as_str(self) -> &'static str {
        match self {
            ActionKind::Test => "test",
            ActionKind::Ocr => "ocr",
            ActionKind::ComposeFull => "composeFull",
            ActionKind::ComposeChapter => "composeChapter",
            ActionKind::Question => "question",
            ActionKind::Capture => "capture",
            ActionKind::Narration => "narration",
            ActionKind::Thinking => "thinking",
            ActionKind::Investigation => "investigation",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ActionRequest {
    Test,
    #[serde(rename_all = "camelCase")]
    Ocr {
        document_id: String,
        page: u32,
    },
    #[serde(rename_all = "camelCase")]
    ComposeFull {
        intention: Option<String>,
        document_id: String,
    },
    #[serde(rename_all = "camelCase")]
    ComposeChapter {
        intention: Option<String>,
        document_id: String,
        chapter_index: u32,
    },
    #[serde(rename_all = "camelCase")]
    Question {
        document_id: String,
        page: u32,
        range: Option<[u32; 2]>,
    },
    #[serde(rename_all = "camelCase")]
    Capture {
        supplied: String,
    },
    #[serde(rename_all = "camelCase")]
    Narration {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Thinking {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Investigation {
        query: String,
    },
}

/// Deserialization mirror that rejects unknown fields on every variant,
/// including the unit `test` action (serde's internally tagged unit variants
/// otherwise ignore extra map keys).
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum ActionRequestDe {
    Test {},
    #[serde(rename_all = "camelCase")]
    Ocr {
        document_id: String,
        page: u32,
    },
    #[serde(rename_all = "camelCase")]
    ComposeFull {
        intention: Option<String>,
        document_id: String,
    },
    #[serde(rename_all = "camelCase")]
    ComposeChapter {
        intention: Option<String>,
        document_id: String,
        chapter_index: u32,
    },
    #[serde(rename_all = "camelCase")]
    Question {
        document_id: String,
        page: u32,
        range: Option<[u32; 2]>,
    },
    #[serde(rename_all = "camelCase")]
    Capture {
        supplied: String,
    },
    #[serde(rename_all = "camelCase")]
    Narration {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Thinking {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Investigation {
        query: String,
    },
}

impl<'de> Deserialize<'de> for ActionRequest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let request = ActionRequestDe::deserialize(deserializer)?;
        Ok(match request {
            ActionRequestDe::Test {} => ActionRequest::Test,
            ActionRequestDe::Ocr { document_id, page } => ActionRequest::Ocr { document_id, page },
            ActionRequestDe::ComposeFull {
                document_id,
                intention,
            } => ActionRequest::ComposeFull {
                document_id,
                intention,
            },
            ActionRequestDe::ComposeChapter {
                intention,
                document_id,
                chapter_index,
            } => ActionRequest::ComposeChapter {
                intention,
                document_id,
                chapter_index,
            },
            ActionRequestDe::Question {
                document_id,
                page,
                range,
            } => ActionRequest::Question {
                document_id,
                page,
                range,
            },
            ActionRequestDe::Capture { supplied } => ActionRequest::Capture { supplied },
            ActionRequestDe::Narration {
                document_id,
                beat_id,
            } => ActionRequest::Narration {
                document_id,
                beat_id,
            },
            ActionRequestDe::Thinking {
                document_id,
                beat_id,
            } => ActionRequest::Thinking {
                document_id,
                beat_id,
            },
            ActionRequestDe::Investigation { query } => ActionRequest::Investigation { query },
        })
    }
}

impl ActionRequest {
    pub fn kind(&self) -> ActionKind {
        match self {
            ActionRequest::Test => ActionKind::Test,
            ActionRequest::Ocr { .. } => ActionKind::Ocr,
            ActionRequest::ComposeFull { .. } => ActionKind::ComposeFull,
            ActionRequest::ComposeChapter { .. } => ActionKind::ComposeChapter,
            ActionRequest::Question { .. } => ActionKind::Question,
            ActionRequest::Capture { .. } => ActionKind::Capture,
            ActionRequest::Narration { .. } => ActionKind::Narration,
            ActionRequest::Thinking { .. } => ActionKind::Thinking,
            ActionRequest::Investigation { .. } => ActionKind::Investigation,
        }
    }

    pub fn target_id(&self) -> Option<String> {
        match self {
            ActionRequest::Test
            | ActionRequest::Capture { .. }
            | ActionRequest::Investigation { .. } => None,
            ActionRequest::Ocr { document_id, .. }
            | ActionRequest::ComposeFull { document_id, .. }
            | ActionRequest::ComposeChapter { document_id, .. }
            | ActionRequest::Question { document_id, .. }
            | ActionRequest::Narration { document_id, .. }
            | ActionRequest::Thinking { document_id, .. } => Some(document_id.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Scope {
    Test,
    #[serde(rename_all = "camelCase")]
    Ocr {
        document_id: String,
        page: u32,
    },
    #[serde(rename_all = "camelCase")]
    ComposeFull {
        intention: Option<String>,
        document_id: String,
    },
    #[serde(rename_all = "camelCase")]
    ComposeChapter {
        intention: Option<String>,
        document_id: String,
        chapter_index: u32,
        first_page: u32,
        page_count: u32,
    },
    #[serde(rename_all = "camelCase")]
    Question {
        document_id: String,
        page: u32,
        range: Option<[u32; 2]>,
    },
    #[serde(rename_all = "camelCase")]
    Capture {
        supplied: String,
    },
    #[serde(rename_all = "camelCase")]
    Narration {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Thinking {
        document_id: String,
        beat_id: String,
    },
    #[serde(rename_all = "camelCase")]
    Investigation {
        query: String,
    },
}

impl Scope {
    pub fn kind(&self) -> ActionKind {
        match self {
            Scope::Test => ActionKind::Test,
            Scope::Ocr { .. } => ActionKind::Ocr,
            Scope::ComposeFull { .. } => ActionKind::ComposeFull,
            Scope::ComposeChapter { .. } => ActionKind::ComposeChapter,
            Scope::Question { .. } => ActionKind::Question,
            Scope::Capture { .. } => ActionKind::Capture,
            Scope::Narration { .. } => ActionKind::Narration,
            Scope::Thinking { .. } => ActionKind::Thinking,
            Scope::Investigation { .. } => ActionKind::Investigation,
        }
    }

    pub fn target_id(&self) -> Option<String> {
        match self {
            Scope::Test | Scope::Capture { .. } | Scope::Investigation { .. } => None,
            Scope::Ocr { document_id, .. }
            | Scope::ComposeFull { document_id, .. }
            | Scope::ComposeChapter { document_id, .. }
            | Scope::Question { document_id, .. }
            | Scope::Narration { document_id, .. }
            | Scope::Thinking { document_id, .. } => Some(document_id.clone()),
        }
    }

    pub fn is_composition(&self) -> bool {
        matches!(self, Self::ComposeFull { .. } | Self::ComposeChapter { .. })
    }

    /// The original connection test and single-page OCR allowlist.
    pub fn is_supported_in_t06(&self) -> bool {
        matches!(self, Scope::Test | Scope::Ocr { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub scope: Scope,
    pub state: JobState,
    pub version: u64,
    pub external_active: bool,
    pub error_code: Option<JobErrorCode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPreview {
    pub grant_id: String,
    pub scope: Scope,
    pub provider: Provider,
    pub may_cost: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantBinding {
    pub action: ActionKind,
    pub target_id: Option<String>,
    pub scope: Scope,
    pub params: ActionRequest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewJob {
    pub id: String,
    pub scope: Scope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobTransition {
    pub state: JobState,
    pub provider_job_id: Option<String>,
    pub error_code: Option<JobErrorCode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Triage {
    Full,
    Chapters,
    Deferred,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterInfo {
    pub title: String,
    pub first_page: u32,
    pub page_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EligibilityInfo {
    pub triage: Triage,
    pub chapters: Vec<ChapterInfo>,
    pub observations: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentInfo {
    pub id: String,
    pub format: String,
    pub page_count: u32,
    pub eligibility: Option<EligibilityInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageInfo {
    pub sparse: bool,
    pub transcription: Option<String>,
    pub word_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderStatus {
    Pending,
    Completed,
    PartiallyCompleted,
    Failed,
}

pub trait JobStore: Send + Sync {
    fn create(&self, job: NewJob) -> Result<Job, JobError>;
    fn get(&self, id: &str) -> Result<Option<Job>, JobError>;
    fn list(&self) -> Result<Vec<Job>, JobError>;
    fn transition(
        &self,
        id: &str,
        expected_version: u64,
        next: JobTransition,
    ) -> Result<Job, JobError>;
    fn commit_transcription(
        &self,
        id: &str,
        expected_version: u64,
        document_id: &str,
        page: u32,
        text: &str,
    ) -> Result<Job, JobError>;
    fn provider_job_id(&self, id: &str) -> Result<Option<String>, JobError>;
    fn recover(&self) -> Result<Vec<Job>, JobError>;
}

pub trait DocumentCatalog: Send + Sync {
    /// One page in baseline word order. SQL catalogs override this to preserve IR boundaries.
    fn source_page(
        &self,
        document_id: &str,
        page: u32,
    ) -> Result<crate::composition::SourcePage, JobError> {
        let text = self.chapter_text(document_id, page, 1)?;
        Ok(crate::composition::SourcePage {
            page,
            words: text.split_whitespace().map(String::from).collect(),
        })
    }
    fn document(&self, document_id: &str) -> Result<DocumentInfo, JobError>;
    fn page(&self, document_id: &str, page: u32) -> Result<PageInfo, JobError>;
    fn chapter_text(
        &self,
        document_id: &str,
        first_page: u32,
        page_count: u32,
    ) -> Result<String, JobError>;
}

pub trait PageRenderer: Send + Sync {
    fn render_png<'a>(
        &'a self,
        document_id: &'a str,
        page: u32,
    ) -> BoxFuture<'a, Result<Vec<u8>, JobError>>;
}

pub trait CredentialStore: Send + Sync {
    fn load<'a>(&'a self) -> BoxFuture<'a, Result<Option<Secret>, JobError>>;
    #[allow(dead_code)]
    fn save<'a>(&'a self, key: Secret) -> BoxFuture<'a, Result<(), JobError>>;
    #[allow(dead_code)]
    fn delete<'a>(&'a self) -> BoxFuture<'a, Result<(), JobError>>;
}

pub trait ProviderTransport: Send + Sync {
    fn submit_ocr<'a>(
        &'a self,
        key: &'a str,
        image: Vec<u8>,
    ) -> BoxFuture<'a, Result<String, JobError>>;
    fn fetch_status<'a>(
        &'a self,
        key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<ProviderStatus, JobError>>;
    fn fetch_results<'a>(
        &'a self,
        key: &'a str,
        provider_job_id: &'a str,
    ) -> BoxFuture<'a, Result<String, JobError>>;
    fn test_connection<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), JobError>>;
}

pub struct RunnerContext<'a> {
    pub store: &'a dyn JobStore,
    pub catalog: &'a dyn DocumentCatalog,
    pub renderer: &'a dyn PageRenderer,
    pub credentials: &'a dyn CredentialStore,
    pub transport: &'a dyn ProviderTransport,
    pub on_change: &'a (dyn Fn(Job) + Send + Sync),
}
