//! Durable per-edition reading state with optimistic concurrency.
use super::{Edition, EditionState, SqliteJobStore, StateError};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

type StateRow = (String, f64, Option<String>, Option<i64>, String, i64, i64);

pub(super) fn load(store: &SqliteJobStore, edition: &Edition) -> Result<EditionState, StateError> {
    let store = store.lock_store().map_err(|_| StateError::Storage)?;
    let row: Option<StateRow> = store
        .connection()
        .query_row(
            "SELECT beat_id,offset,selected_node_id,selected_edge_index,
                    expanded_beat_ids,guidance_snoozed,revision
             FROM edition_reading_state WHERE edition=?",
            [edition.summary.id.as_str()],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .optional()
        .map_err(|_| StateError::Storage)?;
    let Some((
        beat_id,
        offset,
        selected_node_id,
        selected_edge_index,
        expanded_beat_ids,
        guidance_snoozed,
        revision,
    )) = row
    else {
        let first_beat = edition.blueprint.beats.first().ok_or(StateError::Storage)?;
        return Ok(EditionState {
            beat_id: first_beat.id.clone(),
            offset: 0.0,
            selected_node_id: None,
            selected_edge_index: None,
            expanded_beat_ids: Vec::new(),
            guidance_snoozed: false,
            revision: 0,
        });
    };
    let selected_edge_index = selected_edge_index
        .map(|value| u32::try_from(value).map_err(|_| StateError::Storage))
        .transpose()?;
    let expanded_beat_ids: Vec<String> =
        serde_json::from_str(&expanded_beat_ids).map_err(|_| StateError::Storage)?;
    let guidance_snoozed = match guidance_snoozed {
        0 => false,
        1 => true,
        _ => return Err(StateError::Storage),
    };
    let revision = u32::try_from(revision).map_err(|_| StateError::Storage)?;
    Ok(EditionState {
        beat_id,
        offset,
        selected_node_id,
        selected_edge_index,
        expanded_beat_ids,
        guidance_snoozed,
        revision,
    })
}

pub(super) fn save(
    store: &SqliteJobStore,
    edition: &Edition,
    state: EditionState,
) -> Result<EditionState, StateError> {
    let expected = state.revision;
    let next = expected.checked_add(1).ok_or(StateError::Storage)?;
    // A decimal revision can gain a digit. Bound the snapshot that will
    // actually be reopened, before the transaction touches the previous row.
    let state = EditionState {
        revision: next,
        ..state
    };
    super::validation::validate(&edition.blueprint, &state)?;
    let expanded_beat_ids =
        serde_json::to_string(&state.expanded_beat_ids).map_err(|_| StateError::Storage)?;
    let guidance_snoozed = if state.guidance_snoozed { 1_i64 } else { 0_i64 };
    let selected_edge_index = state.selected_edge_index.map(i64::from);
    let next_db = i64::from(next);
    let expected_db = i64::from(expected);
    let mut store = store.lock_store().map_err(|_| StateError::Storage)?;
    let tx = store
        .connection_mut()
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| StateError::Storage)?;
    if expected == 0 {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM edition_reading_state WHERE edition=?)",
                [edition.summary.id.as_str()],
                |row| row.get(0),
            )
            .map_err(|_| StateError::Storage)?;
        if exists {
            return Err(StateError::Conflict);
        }
        tx.execute(
            "INSERT INTO edition_reading_state(
                edition,beat_id,offset,selected_node_id,selected_edge_index,
                expanded_beat_ids,guidance_snoozed,revision
             ) VALUES(?,?,?,?,?,?,?,?)",
            params![
                edition.summary.id.as_str(),
                state.beat_id,
                state.offset,
                state.selected_node_id,
                selected_edge_index,
                expanded_beat_ids,
                guidance_snoozed,
                next_db,
            ],
        )
        .map_err(|_| StateError::Storage)?;
    } else {
        let changed = tx
            .execute(
                "UPDATE edition_reading_state SET
                    beat_id=?,offset=?,selected_node_id=?,selected_edge_index=?,
                    expanded_beat_ids=?,guidance_snoozed=?,revision=?
                 WHERE edition=? AND revision=?",
                params![
                    state.beat_id,
                    state.offset,
                    state.selected_node_id,
                    selected_edge_index,
                    expanded_beat_ids,
                    guidance_snoozed,
                    next_db,
                    edition.summary.id.as_str(),
                    expected_db,
                ],
            )
            .map_err(|_| StateError::Storage)?;
        if changed != 1 {
            return Err(StateError::Conflict);
        }
    }
    tx.commit().map_err(|_| StateError::Storage)?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::test_support::sample;
    use crate::composition::{Edition, EditionSummary};
    use crate::jobs::Scope;
    use rusqlite::{Connection, params};
    use tempfile::tempdir;

    fn fixture() -> (tempfile::TempDir, SqliteJobStore, Edition) {
        let root = tempdir().unwrap();
        let _ = SqliteJobStore::open(root.path()).unwrap();
        let db = Connection::open(root.path().join("library.sqlite3")).unwrap();
        let table_exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='edition_reading_state')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        if !table_exists {
            db.execute_batch(include_str!("../edition_reading_state.sql"))
                .unwrap();
        }
        let document = "a".repeat(64);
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
        let blueprint = sample();
        let scope = Scope::ComposeFull {
            document_id: document.clone(),
            intention: None,
        };
        db.execute(
            "INSERT INTO editions(id,document,version,scope_json,title,blueprint_json,topology_svg,job_id,created_at)
             VALUES('edition-1',?,1,?,?,?,?, 'job-1',1)",
            params![
                document,
                serde_json::to_string(&scope).unwrap(),
                blueprint.title,
                serde_json::to_string(&blueprint).unwrap(),
                "<svg/>"
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO edition_beats(edition,id,ordinal,prose,claim_ids,visual_id,node_ids)
             VALUES('edition-1','b',0,'prose','[]','v','[]')",
            [],
        )
        .unwrap();
        let edition = Edition {
            summary: EditionSummary {
                id: "edition-1".into(),
                version: 1,
                scope,
                title: blueprint.title.clone(),
            },
            blueprint,
            topology_svg: "<svg/>".into(),
        };
        let store = SqliteJobStore::open(root.path()).unwrap();
        (root, store, edition)
    }

    #[test]
    fn revision_growth_cannot_make_a_saved_snapshot_unreadable() {
        let (_root, store, mut edition) = fixture();
        let mut current = load(&store, &edition).unwrap();
        for _ in 0..9 {
            current = save(&store, &edition, current).unwrap();
        }
        let mut candidate = current.clone();
        let base = edition.blueprint.beats[0].clone();
        let size = |state: &EditionState| serde_json::to_vec(state).unwrap().len();
        while size(&candidate) < 16_384 {
            let remaining = 16_384 - size(&candidate);
            let overhead = if candidate.expanded_beat_ids.is_empty() {
                2
            } else {
                3
            };
            let width = (remaining - overhead).min(128);
            let id = format!("{:0width$}", candidate.expanded_beat_ids.len());
            let mut beat = base.clone();
            beat.id = id.clone();
            edition.blueprint.beats.push(beat);
            candidate.expanded_beat_ids.push(id);
        }
        assert_eq!(size(&candidate), 16_384);
        assert!(super::super::validation::validate(&edition.blueprint, &candidate).is_ok());
        assert_eq!(save(&store, &edition, candidate), Err(StateError::Invalid));
        assert_eq!(load(&store, &edition), Ok(current));
    }

    #[test]
    fn revision_overflow_is_rejected_without_wrapping() {
        let (root, store, edition) = fixture();
        let db = Connection::open(root.path().join("library.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO edition_reading_state(edition,beat_id,offset,selected_node_id,selected_edge_index,expanded_beat_ids,guidance_snoozed,revision)
             VALUES('edition-1','b',0.25,NULL,NULL,'[]',0,4294967295)",
            [],
        )
        .unwrap();
        let current = load(&store, &edition).unwrap();
        assert_eq!(current.revision, u32::MAX);
        assert_eq!(
            save(
                &store,
                &edition,
                EditionState {
                    offset: 0.5,
                    ..current.clone()
                }
            ),
            Err(StateError::Storage)
        );
        assert_eq!(load(&store, &edition), Ok(current));
    }

    #[test]
    fn malformed_expanded_payload_is_storage_error() {
        let (root, store, edition) = fixture();
        let db = Connection::open(root.path().join("library.sqlite3")).unwrap();
        db.execute(
            "INSERT INTO edition_reading_state(edition,beat_id,offset,selected_node_id,selected_edge_index,expanded_beat_ids,guidance_snoozed,revision)
             VALUES('edition-1','b',0,NULL,NULL,'[1]',0,1)",
            [],
        )
        .unwrap();
        assert_eq!(load(&store, &edition), Err(StateError::Storage));
    }

    #[test]
    fn missing_state_without_beats_is_storage_error() {
        let (_root, store, mut edition) = fixture();
        edition.blueprint.beats.clear();
        assert_eq!(load(&store, &edition), Err(StateError::Storage));
    }
}
