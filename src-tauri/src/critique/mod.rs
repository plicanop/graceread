//! Pure-Rust T10 foundation for sketch reconstruction and blueprint critique.
//!
//! Three contracts back T10's stage switcher:
//! 1. [`UserSketchModel`] is a bounded, validated node and directed-edge graph
//!    extracted from a reader's sketch.
//! 2. [`BlueprintReferenceProjection`] is a read-only snapshot of the active
//!    edition beat's verified blueprint, including epistemic status and source
//!    anchor references.
//! 3. [`CritiqueOverlay`] classifies every node and directed edge and produces
//!    a deterministic [`CleanReconstruction`] without mutating the published
//!    edition.
//!
//! This module is intentionally independent of Tauri, SQLite, composition
//! storage and provider clients. It performs no network, AI, filesystem or OS
//! access and adds no dependencies.

pub mod blueprint;
pub mod diff;
pub mod model;

pub use blueprint::{
    BlueprintReferenceProjection, MAX_ANCHOR_QUOTE_CHARS, MAX_ANCHORS_PER_ITEM,
    MAX_PROJECTION_EDGES, MAX_PROJECTION_NODES, PROJECTION_VERSION, ProjectionEdge,
    ProjectionError, ProjectionNode, SourceAnchorRef,
};
pub use diff::{
    CRITIQUE_VERSION, CleanReconstruction, CritiqueEngine, CritiqueError, CritiqueOverlay,
    CritiqueSummary, EdgeClassification, EdgeFinding, MisconceptionKind, NodeClassification,
    NodeFinding, ReconstructionCorrection, ReconstructionEdge, ReconstructionNode,
    ResolvedMisconception, compare_sketch,
};
pub use model::{
    EpistemicStatus, MAX_ALIASES_PER_ITEM, MAX_ID_CHARS, MAX_LABEL_CHARS, MAX_NOTE_CHARS,
    MAX_SKETCH_EDGES, MAX_SKETCH_JSON_BYTES, MAX_SKETCH_NODES, MAX_TITLE_CHARS, SKETCH_VERSION,
    SketchEdge, SketchError, SketchNode, UserConfidence, UserSketchModel, decode_sketch_json,
    normalize_label,
};
