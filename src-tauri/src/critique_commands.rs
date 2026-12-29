//! Tauri commands for the T10 sketch critique foundation.
//!
//! The command reads a published edition from SQLite, projects the requested
//! beat into the read-only `BlueprintReferenceProjection` contract and runs
//! the deterministic comparison. It never mutates the published edition.

use crate::composition::{Blueprint, EditionStore, Status};
use crate::critique::{
    BlueprintReferenceProjection, CleanReconstruction, CritiqueError, CritiqueOverlay,
    EpistemicStatus as CritiqueStatus, PROJECTION_VERSION, ProjectionEdge, ProjectionError,
    ProjectionNode, SketchError, SourceAnchorRef, compare_sketch, decode_sketch_json,
};
use crate::ipc::CommandError;
use crate::library::job_store::SqliteJobStore;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CritiqueComparison {
    pub overlay: CritiqueOverlay,
    pub reconstruction: CleanReconstruction,
}

fn storage_error() -> CommandError {
    CommandError::new(
        "storage",
        "Could not read the published edition. Check local storage access and retry.",
    )
}

fn sketch_error(error: SketchError) -> CommandError {
    let code = match error {
        SketchError::Schema => "sketchSchema",
        SketchError::Version => "sketchVersion",
        SketchError::Budget => "sketchBudget",
        SketchError::InvalidField => "sketchInvalidField",
        SketchError::DuplicateId => "sketchDuplicateId",
        SketchError::DanglingEdge => "sketchDanglingEdge",
    };
    CommandError::new(code, error.to_string())
}

fn projection_error(error: ProjectionError) -> CommandError {
    CommandError::new("blueprintProjection", error.to_string())
}

fn critique_error(error: CritiqueError) -> CommandError {
    match error {
        CritiqueError::Sketch(error) => sketch_error(error),
        CritiqueError::Blueprint(error) => projection_error(error),
    }
}

fn map_status(status: Status) -> CritiqueStatus {
    match status {
        Status::Demonstrated => CritiqueStatus::Demonstrated,
        Status::Asserted => CritiqueStatus::Asserted,
        Status::Inference => CritiqueStatus::Inference,
        Status::Interpretation => CritiqueStatus::Interpretation,
        Status::Hypothesis => CritiqueStatus::Hypothesis,
        Status::Uncertain => CritiqueStatus::Uncertain,
    }
}

fn weakness_rank(status: CritiqueStatus) -> u8 {
    match status {
        CritiqueStatus::Demonstrated => 0,
        CritiqueStatus::Asserted => 1,
        CritiqueStatus::Inference => 2,
        CritiqueStatus::Interpretation => 3,
        CritiqueStatus::Hypothesis => 4,
        CritiqueStatus::Uncertain => 5,
    }
}

pub(crate) fn project_beat(
    edition_id: &str,
    beat_id: &str,
    blueprint: &Blueprint,
) -> Result<BlueprintReferenceProjection, CommandError> {
    let beat = blueprint
        .beats
        .iter()
        .find(|beat| beat.id == beat_id)
        .ok_or_else(|| {
            CommandError::new(
                "beatNotFound",
                "The requested edition beat was not found in this edition.",
            )
        })?;
    let visual = beat
        .visual_id
        .as_deref()
        .and_then(|id| blueprint.visuals.iter().find(|visual| visual.id == id));
    let mut eligible: HashSet<&str> = beat.node_ids.iter().map(String::as_str).collect();
    if let Some(visual) = visual {
        eligible.extend(visual.node_ids.iter().map(String::as_str));
    }
    let claims: HashMap<&str, _> = blueprint
        .claims
        .iter()
        .map(|claim| (claim.id.as_str(), claim))
        .collect();

    let mut used_ids: HashSet<String> = blueprint
        .nodes
        .iter()
        .filter(|node| eligible.contains(node.id.as_str()))
        .map(|node| node.id.clone())
        .collect();
    let mut node_status: HashMap<&str, CritiqueStatus> = HashMap::new();
    let mut edges = Vec::new();
    for (index, edge) in blueprint.edges.iter().enumerate() {
        if !eligible.contains(edge.from.as_str()) || !eligible.contains(edge.to.as_str()) {
            continue;
        }
        let claim = claims.get(edge.claim_id.as_str()).ok_or_else(|| {
            CommandError::new(
                "blueprintProjection",
                "The published blueprint edge references a missing claim.",
            )
        })?;
        let status = map_status(claim.status);
        for id in [edge.from.as_str(), edge.to.as_str()] {
            node_status
                .entry(id)
                .and_modify(|existing| {
                    if weakness_rank(status) > weakness_rank(*existing) {
                        *existing = status;
                    }
                })
                .or_insert(status);
        }
        let base = format!("blueprint-edge-{index}");
        let mut edge_id = base.clone();
        let mut suffix = 2u32;
        while !used_ids.insert(edge_id.clone()) {
            edge_id = format!("{base}-{suffix}");
            suffix += 1;
        }
        let source_anchors = claim
            .evidence
            .iter()
            .map(|evidence| SourceAnchorRef {
                page: evidence.page,
                range: evidence.range,
                quote: Some(evidence.quote.clone()),
            })
            .collect();
        edges.push(ProjectionEdge {
            id: edge_id,
            from: edge.from.clone(),
            to: edge.to.clone(),
            label: edge.label.clone(),
            aliases: Vec::new(),
            status,
            source_anchors,
        });
    }

    let nodes = blueprint
        .nodes
        .iter()
        .filter(|node| eligible.contains(node.id.as_str()))
        .map(|node| ProjectionNode {
            id: node.id.clone(),
            label: node.label.clone(),
            aliases: Vec::new(),
            status: node_status
                .get(node.id.as_str())
                .copied()
                .unwrap_or(CritiqueStatus::Uncertain),
            source_anchors: vec![SourceAnchorRef {
                page: node.evidence.page,
                range: node.evidence.range,
                quote: Some(node.evidence.quote.clone()),
            }],
        })
        .collect();

    let projection = BlueprintReferenceProjection {
        schema_version: PROJECTION_VERSION,
        edition_id: edition_id.to_string(),
        beat_id: beat_id.to_string(),
        nodes,
        edges,
    };
    projection.validate().map_err(projection_error)?;
    Ok(projection)
}

fn compare_at(
    root: &Path,
    edition_id: &str,
    beat_id: &str,
    sketch_model: Value,
) -> Result<CritiqueComparison, CommandError> {
    if edition_id.trim().is_empty() || edition_id.len() > 200 {
        return Err(CommandError::new(
            "invalidEditionId",
            "The edition reference is invalid.",
        ));
    }
    let json =
        serde_json::to_string(&sketch_model).map_err(|_| sketch_error(SketchError::Schema))?;
    let sketch = decode_sketch_json(&json).map_err(sketch_error)?;
    let store = SqliteJobStore::open(root).map_err(|_| storage_error())?;
    let edition = store
        .get_edition(edition_id)
        .map_err(|_| storage_error())?
        .ok_or_else(|| {
            CommandError::new(
                "editionNotFound",
                "The requested published edition was not found.",
            )
        })?;
    let projection = project_beat(edition_id, beat_id, &edition.blueprint)?;
    let overlay = compare_sketch(&sketch, &projection).map_err(critique_error)?;
    let reconstruction = overlay.clean_reconstruction.clone();
    Ok(CritiqueComparison {
        overlay,
        reconstruction,
    })
}

fn root_for(app: &AppHandle) -> Result<PathBuf, CommandError> {
    crate::library::root(app).map_err(|_| storage_error())
}

#[tauri::command]
pub async fn critique_compare_sketch(
    app: AppHandle,
    edition_id: String,
    beat_id: String,
    sketch_model: Value,
) -> Result<CritiqueComparison, CommandError> {
    let root = root_for(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        compare_at(&root, &edition_id, &beat_id, sketch_model)
    })
    .await
    .map_err(|_| storage_error())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::test_support::sample;
    use crate::critique::NodeClassification;
    use crate::jobs::Scope;
    use rusqlite::{Connection, params};
    use serde_json::json;
    use tempfile::tempdir;

    #[test]
    fn projection_mirrors_beat_visual_nodes_and_edges_without_mutation() {
        let blueprint = sample();
        let before = blueprint.clone();
        let projection = project_beat("edition-1", "b", &blueprint).unwrap();
        assert_eq!(projection.edition_id, "edition-1");
        assert_eq!(projection.beat_id, "b");
        assert_eq!(
            projection
                .nodes
                .iter()
                .map(|node| node.id.as_str())
                .collect::<Vec<_>>(),
            vec!["Heat", "Metal"]
        );
        assert_eq!(projection.nodes.len(), 2);
        assert_eq!(projection.nodes[0].status, CritiqueStatus::Asserted);
        assert_eq!(projection.nodes[0].source_anchors.len(), 1);
        assert_eq!(projection.nodes[0].source_anchors[0].page, 1);
        assert_eq!(projection.nodes[0].source_anchors[0].range, [0, 3]);
        assert_eq!(projection.edges.len(), 1);
        assert_eq!(projection.edges[0].from, "Heat");
        assert_eq!(projection.edges[0].to, "Metal");
        assert_eq!(projection.edges[0].status, CritiqueStatus::Asserted);
        assert_eq!(projection.edges[0].source_anchors.len(), 1);
        assert_eq!(blueprint, before);

        let sketch = json!({
            "schemaVersion": 1,
            "title": "Reader sketch",
            "nodes": [
                {"id": "u-heat", "label": "Heat"},
                {"id": "u-metal", "label": "Metal"}
            ],
            "edges": [
                {"id": "u-edge", "from": "u-heat", "to": "u-metal", "label": "expands"}
            ]
        });
        let comparison = compare_at_with_blueprint(&blueprint, sketch).unwrap();
        assert_eq!(comparison.overlay.summary.aligned_nodes, 2);
        assert_eq!(comparison.overlay.summary.aligned_edges, 1);
        assert_eq!(comparison.reconstruction.nodes.len(), 2);
        assert_eq!(comparison.reconstruction.edges.len(), 1);
        assert_eq!(blueprint, before);
    }

    fn compare_at_with_blueprint(
        blueprint: &Blueprint,
        sketch_model: Value,
    ) -> Result<CritiqueComparison, CommandError> {
        let projection = project_beat("edition-1", "b", blueprint)?;
        let json =
            serde_json::to_string(&sketch_model).map_err(|_| sketch_error(SketchError::Schema))?;
        let sketch = decode_sketch_json(&json).map_err(sketch_error)?;
        let overlay = compare_sketch(&sketch, &projection).map_err(critique_error)?;
        let reconstruction = overlay.clean_reconstruction.clone();
        Ok(CritiqueComparison {
            overlay,
            reconstruction,
        })
    }

    #[test]
    fn command_reads_published_edition_and_never_mutates_it() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let _ = SqliteJobStore::open(root).unwrap();
        let document = "a".repeat(64);
        let blueprint = sample();
        let blueprint_json = serde_json::to_string(&blueprint).unwrap();
        let scope = Scope::ComposeFull {
            document_id: document.clone(),
            intention: None,
        };
        let db = Connection::open(root.join("library.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened,format,origin,revision,eligibility)
             VALUES(?,?,?,?,1,0,1,'pdf',NULL,NULL,?)",
            params![
                document,
                "Synthetic",
                1,
                2,
                r#"{"triage":"full","chapters":[],"observations":[]}"#
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO jobs(id,kind,document,page,intention,chapter_index,first_page,page_count,state,version,provider_job_id,error_code,created_at,updated_at)
             VALUES('job-1','composeFull',?,NULL,NULL,NULL,NULL,NULL,'completed',1,NULL,NULL,1,1)",
            params![document],
        )
        .unwrap();
        db.execute(
            "INSERT INTO editions(id,document,version,scope_json,title,blueprint_json,topology_svg,job_id,created_at)
             VALUES('edition-1',?,1,?,?,?,?, 'job-1',1)",
            params![
                document,
                serde_json::to_string(&scope).unwrap(),
                blueprint.title,
                blueprint_json,
                "<svg/>"
            ],
        )
        .unwrap();

        let sketch = json!({
            "schemaVersion": 1,
            "nodes": [
                {"id": "u-heat", "label": "Heat"},
                {"id": "u-metal", "label": "Metal"},
                {"id": "u-extra", "label": "Imaginary gate"}
            ],
            "edges": [
                {"id": "u-edge", "from": "u-heat", "to": "u-metal", "label": "expands"}
            ]
        });
        let comparison = compare_at(root, "edition-1", "b", sketch.clone()).unwrap();
        assert_eq!(comparison.overlay.edition_id, "edition-1");
        assert_eq!(comparison.overlay.beat_id, "b");
        assert_eq!(comparison.reconstruction.edition_id, "edition-1");
        assert_eq!(comparison.overlay.summary.aligned_nodes, 2);
        assert_eq!(comparison.overlay.summary.unsupported_node_additions, 1);
        assert!(comparison.overlay.node_findings.iter().any(|finding| {
            finding.classification == NodeClassification::UnsupportedAddition
                && finding.user_node_id.as_deref() == Some("u-extra")
        }));
        assert_eq!(
            compare_at(root, "edition-1", "b", sketch).unwrap(),
            comparison
        );

        let after: String = db
            .query_row(
                "SELECT blueprint_json FROM editions WHERE id='edition-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(after, serde_json::to_string(&blueprint).unwrap());
        assert_eq!(
            compare_at(
                root,
                "edition-1",
                "missing",
                json!({"schemaVersion":1,"nodes":[],"edges":[]})
            )
            .unwrap_err()
            .code,
            "beatNotFound"
        );
    }
}
