//! Pure-Rust T12 foundation for Kept Items, Known Ground diffs and the
//! Excalidraw scene bridge.
//!
//! This module is intentionally independent of Tauri and of the existing
//! library/edition store. It carries bounded, validated contracts only: no
//! network access, no filesystem writes and no mutation of immutable source
//! editions.

pub mod excalidraw;
pub mod known_ground;
pub mod model;

pub use excalidraw::{
    EXCALIDRAW_SCENE_VERSION, ExcalidrawSceneSnapshot, MAX_SAFE_JSON_INTEGER, MAX_SCENE_BYTES,
    project_kept_item_to_excalidraw,
};
pub use known_ground::{
    ApplyReport, ConflictReason, ConflictResolution, DiffClassification, KeptRevision,
    KnownGroundDiff, KnownGroundDiffEntry, KnownGroundLedger, apply_known_ground_diff,
    diff_known_ground,
};
pub use model::{
    EpistemicStatus, ExternalCitation, KeepCard, KeepDecision, KeepResult, KeptCandidate, KeptItem,
    KeptKind, MAX_EXTERNAL_URL_LEN, MAX_KEEP_CARD_CANDIDATES, MAX_KEPT_BODY_CHARS, MAX_KEPT_ID_LEN,
    MAX_KEPT_TITLE_CHARS, Provenance, WordRange,
};

/// Typed validation failures. Messages deliberately avoid private document or
/// session text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptError {
    TooManyCandidates {
        count: usize,
        max: usize,
    },
    DuplicateCandidateId(String),
    InvalidField {
        field: &'static str,
        reason: &'static str,
    },
    InvalidWordRange,
    InvalidCitationDate,
    UnknownSelectedId(String),
    DuplicateSelectedId(String),
    DuplicateProposedId(String),
    DuplicateExistingId(String),
    InvalidSceneJson {
        field: &'static str,
        reason: &'static str,
    },
    SceneTooLarge {
        bytes: usize,
        max: usize,
    },
    UnsafeSceneContent(&'static str),
    InvalidSceneShape(&'static str),
    InvalidSceneVersion(u32),
    InvalidRevision(u64),
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    RevisionOverflow,
    UnresolvedConflict(String),
    CannotKeepBothDuplicateId(String),
    ConflictEntryNotFound(String),
}

impl std::fmt::Display for KeptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooManyCandidates { count, max } => {
                write!(f, "Keep Card has {count} candidates; the limit is {max}")
            }
            Self::DuplicateCandidateId(id) => write!(f, "duplicate candidate id: {id}"),
            Self::InvalidField { field, reason } => write!(f, "invalid {field}: {reason}"),
            Self::InvalidWordRange => write!(f, "word range must have 1-based start <= end"),
            Self::InvalidCitationDate => write!(f, "citation date must be YYYY-MM-DD"),
            Self::UnknownSelectedId(id) => write!(f, "selected id is not in this Keep Card: {id}"),
            Self::DuplicateSelectedId(id) => write!(f, "selected id is repeated: {id}"),
            Self::DuplicateProposedId(id) => write!(f, "proposed id is repeated: {id}"),
            Self::DuplicateExistingId(id) => write!(f, "existing ledger id is repeated: {id}"),
            Self::InvalidSceneJson { field, reason } => {
                write!(f, "invalid {field}: {reason}")
            }
            Self::SceneTooLarge { bytes, max } => {
                write!(f, "scene payload is {bytes} bytes; the limit is {max}")
            }
            Self::UnsafeSceneContent(reason) => write!(f, "unsafe scene content: {reason}"),
            Self::InvalidSceneShape(reason) => write!(f, "invalid scene shape: {reason}"),
            Self::InvalidSceneVersion(version) => {
                write!(f, "unsupported Excalidraw scene version: {version}")
            }
            Self::InvalidRevision(revision) => {
                write!(f, "invalid or non-finite revision: {revision}")
            }
            Self::RevisionConflict { expected, actual } => write!(
                f,
                "scene revision conflict: expected {expected}, actual {actual}"
            ),
            Self::RevisionOverflow => write!(f, "scene revision cannot advance safely"),
            Self::UnresolvedConflict(id) => {
                write!(
                    f,
                    "conflict for proposed item {id} needs an explicit choice"
                )
            }
            Self::CannotKeepBothDuplicateId(id) => {
                write!(f, "cannot keep both items with the same id: {id}")
            }
            Self::ConflictEntryNotFound(id) => write!(f, "conflict entry not found: {id}"),
        }
    }
}

impl std::error::Error for KeptError {}
