//! Durable composition checkpoints and immutable local editions.
//!
//! Checkpoints store only the structured draft and progress snapshot; raw
//! prompts, provider payloads, grants and credentials never enter SQLite.
//! Publishing requires a verified, scope-matched checkpoint and commits the
//! edition, primary pointer, job completion and checkpoint removal in one
//! transaction. Verification and SVG generation remain Track C's contract;
//! these reads are local and never invoke a model or require a key.

use super::job_store::{SqliteJobStore, is_constraint, load_job, map_db_error, now_millis};
use crate::composition::{
    BLUEPRINT_VERSION, Blueprint, Checkpoint, CompositionProgress, Edition, EditionStore,
    EditionSummary, Evidence, VisualKind,
};
use crate::jobs::{Job, JobError, JobState, Scope};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::HashSet;
use tauri::AppHandle;
mod state;
mod validation;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditionState {
    pub beat_id: String,
    pub offset: f64,
    pub selected_node_id: Option<String>,
    pub selected_edge_index: Option<u32>,
    pub expanded_beat_ids: Vec<String>,
    pub guidance_snoozed: bool,
    /// Expected on save, committed on return. Zero means no stored row.
    pub revision: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StateError {
    Invalid,
    Missing,
    Conflict,
    Storage,
}

async fn access_state(
    app: AppHandle,
    id: String,
    update: Option<EditionState>,
) -> Result<EditionState, StateError> {
    if !valid_id(&id) {
        return Err(StateError::Invalid);
    }
    let root = super::root(&app).map_err(|_| StateError::Storage)?;
    tauri::async_runtime::spawn_blocking(move || {
        let store = SqliteJobStore::open(&root).map_err(|_| StateError::Storage)?;
        let edition = store
            .get_edition(&id)
            .map_err(|_| StateError::Storage)?
            .ok_or(StateError::Missing)?;
        match update {
            Some(value) => {
                validation::validate(&edition.blueprint, &value)?;
                state::save(&store, &edition, value)
            }
            None => {
                let value = state::load(&store, &edition)?;
                validation::validate(&edition.blueprint, &value)
                    .map_err(|_| StateError::Storage)?;
                Ok(value)
            }
        }
    })
    .await
    .map_err(|_| StateError::Storage)?
}

#[tauri::command]
pub async fn get_edition_state(
    app: AppHandle,
    edition_id: String,
) -> Result<EditionState, StateError> {
    access_state(app, edition_id, None).await
}

#[tauri::command]
pub async fn save_edition_state(
    app: AppHandle,
    edition_id: String,
    state: EditionState,
) -> Result<EditionState, StateError> {
    access_state(app, edition_id, Some(state)).await
}

const MAX_PROGRESS_BYTES: usize = 1_048_576;
const MAX_DRAFT_BYTES: usize = 4_194_304;
const MAX_BLUEPRINT_BYTES: usize = 4_194_304;
const MAX_SVG_BYTES: usize = 4_194_304;

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 200
}

fn insert_evidence(
    tx: &Connection,
    edition_id: &str,
    owner_kind: &str,
    owner_id: &str,
    evidence: &[Evidence],
) -> Result<(), JobError> {
    for (ordinal, item) in evidence.iter().enumerate() {
        if item.page == 0 || item.range[0] > item.range[1] {
            return Err(JobError::incomplete());
        }
        let ordinal = i64::try_from(ordinal).map_err(|_| JobError::storage())?;
        tx.execute(
            "INSERT INTO edition_evidence(edition,owner_kind,owner_id,ordinal,page,range_start,range_end,quote)
             VALUES(?,?,?,?,?,?,?,?)",
            params![
                edition_id,
                owner_kind,
                owner_id,
                ordinal,
                i64::from(item.page),
                i64::from(item.range[0]),
                i64::from(item.range[1]),
                item.quote
            ],
        )
        .map_err(map_db_error)?;
    }
    Ok(())
}

fn insert_edition_children(
    tx: &Connection,
    edition_id: &str,
    blueprint: &Blueprint,
) -> Result<(), JobError> {
    let mut node_ids = HashSet::new();
    for node in &blueprint.nodes {
        if !node_ids.insert(node.id.as_str()) {
            return Err(JobError::incomplete());
        }
        insert_evidence(
            tx,
            edition_id,
            "node",
            &node.id,
            std::slice::from_ref(&node.evidence),
        )?;
    }
    let mut claim_ids = HashSet::new();
    for claim in &blueprint.claims {
        if !claim_ids.insert(claim.id.as_str()) {
            return Err(JobError::incomplete());
        }
        insert_evidence(tx, edition_id, "claim", &claim.id, &claim.evidence)?;
    }
    let mut visual_ids = HashSet::new();
    for (ordinal, visual) in blueprint.visuals.iter().enumerate() {
        if !visual_ids.insert(visual.id.as_str()) {
            return Err(JobError::incomplete());
        }
        insert_evidence(tx, edition_id, "visual", &visual.id, &visual.evidence)?;
        let kind = match visual.kind {
            VisualKind::SourceFigure => "sourceFigure",
            VisualKind::Topology => "topology",
            VisualKind::Table => "table",
        };
        let node_ids = serde_json::to_string(&visual.node_ids).map_err(|_| JobError::storage())?;
        let ordinal = i64::try_from(ordinal).map_err(|_| JobError::storage())?;
        tx.execute(
            "INSERT INTO edition_assets(edition,id,ordinal,kind,caption,node_ids)
             VALUES(?,?,?,?,?,?)",
            params![
                edition_id,
                visual.id,
                ordinal,
                kind,
                visual.caption,
                node_ids
            ],
        )
        .map_err(map_db_error)?;
    }
    let mut beat_ids = HashSet::new();
    for (ordinal, beat) in blueprint.beats.iter().enumerate() {
        if !beat_ids.insert(beat.id.as_str()) {
            return Err(JobError::incomplete());
        }
        let claim_ids = serde_json::to_string(&beat.claim_ids).map_err(|_| JobError::storage())?;
        let node_ids = serde_json::to_string(&beat.node_ids).map_err(|_| JobError::storage())?;
        let ordinal = i64::try_from(ordinal).map_err(|_| JobError::storage())?;
        tx.execute(
            "INSERT INTO edition_beats(edition,id,ordinal,prose,claim_ids,visual_id,node_ids)
             VALUES(?,?,?,?,?,?,?)",
            params![
                edition_id,
                beat.id,
                ordinal,
                beat.prose,
                claim_ids,
                beat.visual_id,
                node_ids
            ],
        )
        .map_err(map_db_error)?;
    }
    Ok(())
}

impl EditionStore for SqliteJobStore {
    fn checkpoint(&self, job_id: &str) -> Result<Option<Checkpoint>, JobError> {
        if !valid_id(job_id) {
            return Err(JobError::invalid_scope());
        }
        let store = self.lock_store()?;
        let row: Option<(i64, String, String)> = store
            .connection()
            .query_row(
                "SELECT progress_version,progress_json,draft_json
                 FROM composition_checkpoints WHERE job_id=?",
                [job_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(map_db_error)?;
        let Some((progress_version, progress_json, draft_json)) = row else {
            return Ok(None);
        };
        let progress: CompositionProgress =
            serde_json::from_str(&progress_json).map_err(|_| JobError::storage())?;
        let draft: Blueprint =
            serde_json::from_str(&draft_json).map_err(|_| JobError::storage())?;
        let progress_version = u32::try_from(progress_version).map_err(|_| JobError::storage())?;
        if progress.job_id != job_id
            || progress.version != progress_version
            || draft.schema_version != BLUEPRINT_VERSION
        {
            return Err(JobError::storage());
        }
        Ok(Some(Checkpoint { progress, draft }))
    }

    fn save_checkpoint(
        &self,
        expected_version: u64,
        checkpoint: &Checkpoint,
    ) -> Result<Job, JobError> {
        let job_id = checkpoint.progress.job_id.as_str();
        if !valid_id(job_id) {
            return Err(JobError::invalid_scope());
        }
        if checkpoint.progress.version == 0 || checkpoint.draft.schema_version != BLUEPRINT_VERSION
        {
            return Err(JobError::incomplete());
        }
        let progress_json =
            serde_json::to_string(&checkpoint.progress).map_err(|_| JobError::storage())?;
        let draft_json =
            serde_json::to_string(&checkpoint.draft).map_err(|_| JobError::storage())?;
        if progress_json.len() > MAX_PROGRESS_BYTES || draft_json.len() > MAX_DRAFT_BYTES {
            return Err(JobError::incomplete());
        }
        let mut store = self.lock_store()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let current = load_job(&tx, job_id)?.ok_or_else(JobError::storage)?;
        if !current.job.scope.is_composition() {
            return Err(JobError::invalid_scope());
        }
        if current.job.version != expected_version || current.job.state != JobState::Sending {
            return Err(JobError::busy());
        }
        let existing: Option<i64> = tx
            .query_row(
                "SELECT progress_version FROM composition_checkpoints WHERE job_id=?",
                [job_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_db_error)?;
        let progress_version = i64::from(checkpoint.progress.version);
        if existing.is_some_and(|previous| progress_version <= previous) {
            return Err(JobError::busy());
        }
        let now = now_millis();
        tx.execute(
            "INSERT INTO composition_checkpoints(job_id,progress_version,progress_json,draft_json,updated_at)
             VALUES(?,?,?,?,?)
             ON CONFLICT(job_id) DO UPDATE SET
               progress_version=excluded.progress_version,
               progress_json=excluded.progress_json,
               draft_json=excluded.draft_json,
               updated_at=excluded.updated_at",
            params![job_id, progress_version, progress_json, draft_json, now],
        )
        .map_err(map_db_error)?;
        let version = current
            .job
            .version
            .checked_add(1)
            .ok_or_else(JobError::storage)?;
        let version_db = i64::try_from(version).map_err(|_| JobError::storage())?;
        let expected_db = i64::try_from(expected_version).map_err(|_| JobError::storage())?;
        let changed = tx
            .execute(
                "UPDATE jobs SET state='fetching',version=?,error_code=NULL,updated_at=?
                 WHERE id=? AND version=?",
                params![version_db, now, job_id, expected_db],
            )
            .map_err(map_db_error)?;
        if changed != 1 {
            return Err(JobError::busy());
        }
        tx.commit().map_err(map_db_error)?;
        Ok(Job {
            id: current.job.id,
            scope: current.job.scope,
            state: JobState::Fetching,
            version,
            external_active: JobState::Fetching.is_external_active(),
            error_code: None,
        })
    }

    fn publish(
        &self,
        job_id: &str,
        expected_version: u64,
        edition: &Edition,
    ) -> Result<Job, JobError> {
        if !valid_id(job_id) {
            return Err(JobError::invalid_scope());
        }
        let summary = &edition.summary;
        if !valid_id(&summary.id) || summary.version == 0 {
            return Err(JobError::invalid_scope());
        }
        if !summary.scope.is_composition() || edition.blueprint.schema_version != BLUEPRINT_VERSION
        {
            return Err(JobError::invalid_scope());
        }
        if edition.topology_svg.trim().is_empty() || edition.topology_svg.len() > MAX_SVG_BYTES {
            return Err(JobError::incomplete());
        }
        let blueprint_json =
            serde_json::to_string(&edition.blueprint).map_err(|_| JobError::storage())?;
        if blueprint_json.len() > MAX_BLUEPRINT_BYTES {
            return Err(JobError::incomplete());
        }
        let scope_json = serde_json::to_string(&summary.scope).map_err(|_| JobError::storage())?;
        let document_id = summary
            .scope
            .target_id()
            .ok_or_else(JobError::invalid_scope)?;
        let mut store = self.lock_store()?;
        let tx = store
            .connection_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(map_db_error)?;
        let current = load_job(&tx, job_id)?.ok_or_else(JobError::storage)?;
        if !current.job.scope.is_composition() {
            return Err(JobError::invalid_scope());
        }
        if current.job.version != expected_version || current.job.state != JobState::Fetching {
            return Err(JobError::busy());
        }
        if current.job.scope != summary.scope {
            return Err(JobError::invalid_scope());
        }
        let checkpoint: Option<(String, String)> = tx
            .query_row(
                "SELECT progress_json,draft_json FROM composition_checkpoints WHERE job_id=?",
                [job_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(map_db_error)?;
        let (progress_json, draft_json) = checkpoint.ok_or_else(JobError::incomplete)?;
        let progress: CompositionProgress =
            serde_json::from_str(&progress_json).map_err(|_| JobError::storage())?;
        let draft: Blueprint =
            serde_json::from_str(&draft_json).map_err(|_| JobError::storage())?;
        if progress.job_id != job_id || !progress.verified || draft != edition.blueprint {
            return Err(JobError::incomplete());
        }
        let duplicate: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM editions
                 WHERE id=? OR (document=? AND version=?))",
                params![summary.id, document_id, i64::from(summary.version)],
                |row| row.get(0),
            )
            .map_err(map_db_error)?;
        if duplicate {
            return Err(JobError::busy());
        }
        let now = now_millis();
        let inserted = tx.execute(
            "INSERT INTO editions(id,document,version,scope_json,title,blueprint_json,topology_svg,job_id,created_at)
             VALUES(?,?,?,?,?,?,?,?,?)",
            params![
                summary.id,
                document_id,
                i64::from(summary.version),
                scope_json,
                summary.title,
                blueprint_json,
                edition.topology_svg,
                job_id,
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
        insert_edition_children(&tx, &summary.id, &edition.blueprint)?;
        tx.execute(
            "INSERT INTO primary_editions(document,edition,updated_at) VALUES(?,?,?)
             ON CONFLICT(document) DO UPDATE SET
               edition=excluded.edition,
               updated_at=excluded.updated_at",
            params![document_id, summary.id, now],
        )
        .map_err(map_db_error)?;
        let version = current
            .job
            .version
            .checked_add(1)
            .ok_or_else(JobError::storage)?;
        let version_db = i64::try_from(version).map_err(|_| JobError::storage())?;
        let expected_db = i64::try_from(expected_version).map_err(|_| JobError::storage())?;
        let changed = tx
            .execute(
                "UPDATE jobs SET state='completed',version=?,error_code=NULL,updated_at=?
                 WHERE id=? AND version=?",
                params![version_db, now, job_id, expected_db],
            )
            .map_err(map_db_error)?;
        if changed != 1 {
            return Err(JobError::busy());
        }
        tx.execute(
            "DELETE FROM composition_checkpoints WHERE job_id=?",
            [job_id],
        )
        .map_err(map_db_error)?;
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

    fn list_editions(&self, document_id: &str) -> Result<Vec<EditionSummary>, JobError> {
        if !valid_id(document_id) {
            return Err(JobError::invalid_scope());
        }
        let store = self.lock_store()?;
        let mut stmt = store
            .connection()
            .prepare(
                "SELECT e.id,e.version,e.scope_json,e.title
                 FROM editions e
                 LEFT JOIN primary_editions p
                   ON p.document=e.document AND p.edition=e.id
                 WHERE e.document=?
                 ORDER BY (p.edition IS NOT NULL) DESC, e.version DESC, e.created_at DESC, e.id DESC",
            )
            .map_err(map_db_error)?;
        let rows = stmt
            .query_map([document_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(map_db_error)?;
        let mut editions = Vec::new();
        for row in rows {
            let (id, version, scope_json, title) = row.map_err(map_db_error)?;
            let version = u32::try_from(version).map_err(|_| JobError::storage())?;
            let scope: Scope =
                serde_json::from_str(&scope_json).map_err(|_| JobError::storage())?;
            editions.push(EditionSummary {
                id,
                version,
                scope,
                title,
            });
        }
        Ok(editions)
    }

    fn get_edition(&self, edition_id: &str) -> Result<Option<Edition>, JobError> {
        if !valid_id(edition_id) {
            return Err(JobError::invalid_scope());
        }
        let store = self.lock_store()?;
        let row: Option<(String, i64, String, String, String, String)> = store
            .connection()
            .query_row(
                "SELECT id,version,scope_json,title,blueprint_json,topology_svg
                 FROM editions WHERE id=?",
                [edition_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(map_db_error)?;
        let Some((id, version, scope_json, title, blueprint_json, topology_svg)) = row else {
            return Ok(None);
        };
        let version = u32::try_from(version).map_err(|_| JobError::storage())?;
        let scope: Scope = serde_json::from_str(&scope_json).map_err(|_| JobError::storage())?;
        let blueprint: Blueprint =
            serde_json::from_str(&blueprint_json).map_err(|_| JobError::storage())?;
        if blueprint.schema_version != BLUEPRINT_VERSION {
            return Err(JobError::storage());
        }
        Ok(Some(Edition {
            summary: EditionSummary {
                id,
                version,
                scope,
                title,
            },
            blueprint,
            topology_svg,
        }))
    }
}

async fn read<T: Send + 'static>(
    app: AppHandle,
    id: String,
    query: impl FnOnce(&SqliteJobStore, &str) -> Result<T, JobError> + Send + 'static,
) -> Result<T, JobError> {
    if id.trim().is_empty() || id.len() > 200 {
        return Err(JobError::invalid_scope());
    }
    let root = super::root(&app).map_err(|_| JobError::storage())?;
    tauri::async_runtime::spawn_blocking(move || query(&SqliteJobStore::open(&root)?, &id))
        .await
        .map_err(|_| JobError::storage())?
}

#[tauri::command]
pub async fn list_editions(
    app: AppHandle,
    document_id: String,
) -> Result<Vec<EditionSummary>, JobError> {
    read(app, document_id, SqliteJobStore::list_editions).await
}

#[tauri::command]
pub async fn get_edition(app: AppHandle, edition_id: String) -> Result<Option<Edition>, JobError> {
    read(app, edition_id, SqliteJobStore::get_edition).await
}

#[tauri::command]
pub async fn get_composition_progress(
    app: AppHandle,
    job_id: String,
) -> Result<Option<CompositionProgress>, JobError> {
    read(app, job_id, |db, id| {
        Ok(db.checkpoint(id)?.map(|c| c.progress))
    })
    .await
}

#[cfg(test)]
mod tests {
    mod contracts;
    use super::*;
    use crate::composition::test_support::sample;
    use crate::jobs::{JobErrorCode, JobStore, JobTransition, NewJob};
    use rusqlite::params;
    use tempfile::tempdir;

    fn seed_document(root: &std::path::Path, id: &str) {
        let _ = SqliteJobStore::open(root).unwrap();
        let db = Connection::open(root.join("library.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO documents(id,title,ir_version,page_count,page,offset,opened,format,origin,revision,eligibility)
             VALUES(?,?,?,?,1,0,1,'pdf',NULL,NULL,?)",
            params![
                id,
                "Synthetic",
                1,
                2,
                r#"{"triage":"full","chapters":[],"observations":[]}"#
            ],
        )
        .unwrap();
    }

    fn compose_job(store: &SqliteJobStore, id: &str, document: &str) -> Job {
        let job = store
            .create(NewJob {
                id: id.into(),
                scope: Scope::ComposeFull {
                    document_id: document.into(),
                    intention: None,
                },
            })
            .unwrap();
        store
            .transition(
                id,
                job.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap()
    }

    fn checkpoint_for(job_id: &str, progress_version: u32, verified: bool) -> Checkpoint {
        let draft = sample();
        Checkpoint {
            progress: CompositionProgress {
                job_id: job_id.into(),
                version: progress_version,
                pass: crate::composition::Pass::Verification,
                nodes: draft.nodes.clone(),
                edges: draft.edges.clone(),
                verified,
            },
            draft,
        }
    }

    fn edition_for(id: &str, version: u32, document: &str, blueprint: Blueprint) -> Edition {
        Edition {
            summary: EditionSummary {
                id: id.into(),
                version,
                scope: Scope::ComposeFull {
                    document_id: document.into(),
                    intention: None,
                },
                title: blueprint.title.clone(),
            },
            blueprint,
            topology_svg: "<svg xmlns=\"http://www.w3.org/2000/svg\"/>".into(),
        }
    }

    #[test]
    fn recomposition_preserves_predecessors_and_primary_order() {
        let temp = tempdir().unwrap();
        let document = "a".repeat(64);
        seed_document(temp.path(), &document);
        let store = SqliteJobStore::open(temp.path()).unwrap();

        let first_job = compose_job(&store, "compose-1", &document);
        let first_checkpoint = checkpoint_for("compose-1", 1, true);
        let ready = store
            .save_checkpoint(first_job.version, &first_checkpoint)
            .unwrap();
        let first = edition_for("edition-1", 1, &document, sample());
        store.publish("compose-1", ready.version, &first).unwrap();

        let second_job = compose_job(&store, "compose-2", &document);
        let mut revised = sample();
        revised.title = "Revised thermal expansion".into();
        let second_checkpoint = Checkpoint {
            progress: CompositionProgress {
                job_id: "compose-2".into(),
                version: 1,
                pass: crate::composition::Pass::Verification,
                nodes: revised.nodes.clone(),
                edges: revised.edges.clone(),
                verified: true,
            },
            draft: revised.clone(),
        };
        let ready = store
            .save_checkpoint(second_job.version, &second_checkpoint)
            .unwrap();
        let second = edition_for("edition-2", 2, &document, revised);
        store.publish("compose-2", ready.version, &second).unwrap();

        assert_eq!(
            store.list_editions(&document).unwrap(),
            vec![second.summary.clone(), first.summary.clone()]
        );
        assert_eq!(store.get_edition("edition-1").unwrap(), Some(first.clone()));
        assert_eq!(
            store.get_edition("edition-2").unwrap(),
            Some(second.clone())
        );

        // Earlier editions stay readable after restart and cannot be mutated.
        drop(store);
        let reopened = SqliteJobStore::open(temp.path()).unwrap();
        assert_eq!(
            reopened.list_editions(&document).unwrap(),
            vec![second.summary.clone(), first.summary.clone()]
        );
        assert_eq!(
            reopened.get_edition("edition-1").unwrap(),
            Some(first.clone())
        );
        let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        assert!(
            raw.execute(
                "UPDATE editions SET title='tampered' WHERE id='edition-1'",
                [],
            )
            .is_err()
        );
        assert!(
            raw.execute("DELETE FROM editions WHERE id='edition-1'", [])
                .is_err()
        );
        let evidence: i64 = raw
            .query_row(
                "SELECT count(*) FROM edition_evidence WHERE edition='edition-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let assets: i64 = raw
            .query_row(
                "SELECT count(*) FROM edition_assets WHERE edition='edition-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let beats: i64 = raw
            .query_row(
                "SELECT count(*) FROM edition_beats WHERE edition='edition-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(evidence >= 4 && assets == 1 && beats == 1);
    }

    #[test]
    fn publish_requires_verified_scope_matched_draft_and_unique_ids() {
        let temp = tempdir().unwrap();
        let document = "b".repeat(64);
        let other = "c".repeat(64);
        seed_document(temp.path(), &document);
        seed_document(temp.path(), &other);
        let store = SqliteJobStore::open(temp.path()).unwrap();
        assert_eq!(store.checkpoint("missing").unwrap(), None);
        assert_eq!(store.get_edition("missing").unwrap(), None);
        assert!(store.list_editions(&document).unwrap().is_empty());

        let job = compose_job(&store, "compose-1", &document);
        let unverified = checkpoint_for("compose-1", 1, false);
        let ready = store.save_checkpoint(job.version, &unverified).unwrap();
        let edition = edition_for("edition-1", 1, &document, sample());
        assert_eq!(
            store
                .publish("compose-1", ready.version, &edition)
                .unwrap_err()
                .code,
            JobErrorCode::Incomplete
        );
        assert!(store.list_editions(&document).unwrap().is_empty());
        assert_eq!(
            store.get("compose-1").unwrap().unwrap().state,
            JobState::Fetching
        );

        // Only composition may resume Fetching -> Sending.
        let resumed = store
            .transition(
                "compose-1",
                ready.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let verified = checkpoint_for("compose-1", 2, true);
        let ready = store.save_checkpoint(resumed.version, &verified).unwrap();

        let mut wrong_scope = edition.clone();
        wrong_scope.summary.scope = Scope::ComposeFull {
            document_id: other,
            intention: None,
        };
        assert_eq!(
            store
                .publish("compose-1", ready.version, &wrong_scope)
                .unwrap_err()
                .code,
            JobErrorCode::InvalidScope
        );
        let mut wrong_draft = edition.clone();
        wrong_draft.blueprint.title = "Different".into();
        assert_eq!(
            store
                .publish("compose-1", ready.version, &wrong_draft)
                .unwrap_err()
                .code,
            JobErrorCode::Incomplete
        );
        let done = store.publish("compose-1", ready.version, &edition).unwrap();
        assert_eq!(done.state, JobState::Completed);

        let second_job = compose_job(&store, "compose-2", &document);
        let second_checkpoint = checkpoint_for("compose-2", 1, true);
        let ready = store
            .save_checkpoint(second_job.version, &second_checkpoint)
            .unwrap();
        assert_eq!(
            store
                .publish("compose-2", ready.version, &edition)
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        let same_version = edition_for("edition-2", 1, &document, sample());
        assert_eq!(
            store
                .publish("compose-2", ready.version, &same_version)
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        assert_eq!(store.list_editions(&document).unwrap().len(), 1);
    }

    #[test]
    fn checkpoint_progress_version_is_monotonic_and_stale_versions_fail() {
        let temp = tempdir().unwrap();
        let document = "d".repeat(64);
        seed_document(temp.path(), &document);
        let store = SqliteJobStore::open(temp.path()).unwrap();
        let job = compose_job(&store, "compose-1", &document);
        let first = checkpoint_for("compose-1", 2, true);
        let ready = store.save_checkpoint(job.version, &first).unwrap();
        assert_eq!(store.checkpoint("compose-1").unwrap(), Some(first.clone()));

        assert_eq!(
            store
                .transition(
                    "compose-1",
                    job.version,
                    JobTransition {
                        state: JobState::Sending,
                        provider_job_id: None,
                        error_code: None,
                    },
                )
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        let sending = store
            .transition(
                "compose-1",
                ready.version,
                JobTransition {
                    state: JobState::Sending,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        let repeated = checkpoint_for("compose-1", 2, true);
        assert_eq!(
            store
                .save_checkpoint(sending.version, &repeated)
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        let next = checkpoint_for("compose-1", 3, true);
        let ready = store.save_checkpoint(sending.version, &next).unwrap();
        assert_eq!(store.checkpoint("compose-1").unwrap(), Some(next));
        assert_eq!(
            store
                .publish(
                    "compose-1",
                    ready.version - 1,
                    &edition_for("edition-1", 1, &document, sample()),
                )
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
    }

    #[test]
    fn active_composition_target_is_exclusive_across_connections() {
        let temp = tempdir().unwrap();
        let document = "e".repeat(64);
        seed_document(temp.path(), &document);
        let first = SqliteJobStore::open(temp.path()).unwrap();
        let second = SqliteJobStore::open(temp.path()).unwrap();
        let job = first
            .create(NewJob {
                id: "compose-1".into(),
                scope: Scope::ComposeFull {
                    document_id: document.clone(),
                    intention: None,
                },
            })
            .unwrap();
        assert_eq!(
            second
                .create(NewJob {
                    id: "compose-2".into(),
                    scope: Scope::ComposeFull {
                        document_id: document.clone(),
                        intention: None,
                    },
                })
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        assert_eq!(
            second
                .create(NewJob {
                    id: "compose-1".into(),
                    scope: Scope::Test,
                })
                .unwrap_err()
                .code,
            JobErrorCode::Busy
        );
        first
            .transition(
                &job.id,
                job.version,
                JobTransition {
                    state: JobState::Cancelled,
                    provider_job_id: None,
                    error_code: None,
                },
            )
            .unwrap();
        second
            .create(NewJob {
                id: "compose-2".into(),
                scope: Scope::ComposeFull {
                    document_id: document,
                    intention: None,
                },
            })
            .unwrap();
    }

    #[test]
    fn concurrent_starts_and_writers_converge_without_corruption() {
        let temp = tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let root = root.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    SqliteJobStore::open(&root)
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap().unwrap();
        }
        let document = "f".repeat(64);
        seed_document(temp.path(), &document);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|index| {
                let root = root.clone();
                let barrier = barrier.clone();
                let document = document.clone();
                std::thread::spawn(move || {
                    let store = SqliteJobStore::open(&root).unwrap();
                    barrier.wait();
                    store.create(NewJob {
                        id: format!("compose-{index}"),
                        scope: Scope::ComposeFull {
                            document_id: document,
                            intention: None,
                        },
                    })
                })
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter_map(|result| result.as_ref().err())
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            vec![JobErrorCode::Busy]
        );
        let raw = Connection::open(temp.path().join("library.sqlite3")).unwrap();
        assert_eq!(
            raw.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
                .unwrap(),
            5
        );
    }
}
