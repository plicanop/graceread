//! Tauri commands for the T12 Kept workspace.
//!
//! The durable ledger and Excalidraw scene live in
//! `<library_root>/kept_workspace.json`, written atomically with a temporary
//! file and rename. SQLite schema 5 is never touched by these commands.

use crate::ipc::CommandError;
use crate::kept::{
    DiffClassification, ExcalidrawSceneSnapshot, KeepCard, KeepDecision, KeptCandidate, KeptError,
    KeptItem, KnownGroundDiff, KnownGroundLedger, diff_known_ground,
    project_kept_item_to_excalidraw,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::AppHandle;
use tempfile::NamedTempFile;

const WORKSPACE_FILE: &str = "kept_workspace.json";
const WORKSPACE_VERSION: u32 = 1;
const MAX_WORKSPACE_BYTES: usize = 16 * 1024 * 1024;

static WORKSPACE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptWorkspaceFile {
    version: u32,
    ledger: KnownGroundLedger,
    scene: ExcalidrawSceneSnapshot,
}

impl KeptWorkspaceFile {
    fn fresh() -> Result<Self, CommandError> {
        let scene = ExcalidrawSceneSnapshot::new(&json!([]), &json!({})).map_err(kept_error)?;
        Ok(Self {
            version: WORKSPACE_VERSION,
            ledger: KnownGroundLedger::default(),
            scene,
        })
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.version != WORKSPACE_VERSION {
            return Err(storage_error());
        }
        let mut ids = BTreeSet::new();
        for item in &self.ledger.items {
            item.validate().map_err(kept_error)?;
            if !ids.insert(item.id.as_str()) {
                return Err(kept_error(KeptError::DuplicateExistingId(item.id.clone())));
            }
        }
        for revision in &self.ledger.revisions {
            revision.previous.validate().map_err(kept_error)?;
            revision.current.validate().map_err(kept_error)?;
        }
        self.scene.validate().map_err(kept_error)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct KeptCommitResult {
    pub items: Vec<KeptItem>,
    pub scene: ExcalidrawSceneSnapshot,
}

fn storage_error() -> CommandError {
    CommandError::new(
        "storage",
        "Could not access the local Kept workspace. Check free space and folder permissions, then retry.",
    )
}

fn kept_error(error: KeptError) -> CommandError {
    let code = match &error {
        KeptError::TooManyCandidates { .. } => "tooManyCandidates",
        KeptError::DuplicateCandidateId(_) => "duplicateCandidateId",
        KeptError::InvalidField { .. } => "invalidField",
        KeptError::InvalidWordRange => "invalidWordRange",
        KeptError::InvalidCitationDate => "invalidCitationDate",
        KeptError::UnknownSelectedId(_) => "unknownSelectedId",
        KeptError::DuplicateSelectedId(_) => "duplicateSelectedId",
        KeptError::DuplicateProposedId(_) => "duplicateProposedId",
        KeptError::DuplicateExistingId(_) => "duplicateExistingId",
        KeptError::InvalidSceneJson { .. } => "invalidSceneJson",
        KeptError::SceneTooLarge { .. } => "sceneTooLarge",
        KeptError::UnsafeSceneContent(_) => "unsafeSceneContent",
        KeptError::InvalidSceneShape(_) => "invalidSceneShape",
        KeptError::InvalidSceneVersion(_) => "invalidSceneVersion",
        KeptError::InvalidRevision(_) => "invalidRevision",
        KeptError::RevisionConflict { .. } => "revisionConflict",
        KeptError::RevisionOverflow => "revisionOverflow",
        KeptError::UnresolvedConflict(_) => "unresolvedConflict",
        KeptError::CannotKeepBothDuplicateId(_) => "cannotKeepBothDuplicateId",
        KeptError::ConflictEntryNotFound(_) => "conflictEntryNotFound",
    };
    CommandError::new(code, error.to_string())
}

fn workspace_path(root: &Path) -> PathBuf {
    root.join(WORKSPACE_FILE)
}

fn lock_workspace() -> Result<MutexGuard<'static, ()>, CommandError> {
    WORKSPACE_LOCK.lock().map_err(|_| storage_error())
}

fn load_workspace_unlocked(root: &Path) -> Result<KeptWorkspaceFile, CommandError> {
    let bytes = match fs::read(workspace_path(root)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return KeptWorkspaceFile::fresh();
        }
        Err(_) => return Err(storage_error()),
    };
    if bytes.len() > MAX_WORKSPACE_BYTES {
        return Err(storage_error());
    }
    let workspace: KeptWorkspaceFile =
        serde_json::from_slice(&bytes).map_err(|_| storage_error())?;
    workspace.validate()?;
    Ok(workspace)
}

fn save_workspace_unlocked(root: &Path, workspace: &KeptWorkspaceFile) -> Result<(), CommandError> {
    workspace.validate()?;
    let bytes = serde_json::to_vec(workspace).map_err(|_| storage_error())?;
    if bytes.len() > MAX_WORKSPACE_BYTES {
        return Err(storage_error());
    }
    let path = workspace_path(root);
    let parent = path.parent().ok_or_else(storage_error)?;
    fs::create_dir_all(parent).map_err(|_| storage_error())?;
    let mut temp = NamedTempFile::new_in(parent).map_err(|_| storage_error())?;
    temp.write_all(&bytes).map_err(|_| storage_error())?;
    temp.as_file().sync_all().map_err(|_| storage_error())?;
    temp.persist(&path).map_err(|_| storage_error())?;
    Ok(())
}

fn list_items_at(root: &Path) -> Result<Vec<KeptItem>, CommandError> {
    let _guard = lock_workspace()?;
    Ok(load_workspace_unlocked(root)?.ledger.items)
}

fn preview_diff_at(
    root: &Path,
    candidates: Vec<KeptCandidate>,
) -> Result<KnownGroundDiff, CommandError> {
    let card = KeepCard::new(candidates).map_err(kept_error)?;
    let proposed: Vec<KeptItem> = card
        .candidates()
        .iter()
        .cloned()
        .map(KeptItem::from)
        .collect();
    let _guard = lock_workspace()?;
    let workspace = load_workspace_unlocked(root)?;
    diff_known_ground(&workspace.ledger, &proposed).map_err(kept_error)
}

fn commit_card_at(
    root: &Path,
    candidates: Vec<KeptCandidate>,
    selected_ids: Vec<String>,
) -> Result<KeptCommitResult, CommandError> {
    let card = KeepCard::new(candidates).map_err(kept_error)?;
    let outcome = card
        .review(&KeepDecision::KeepSelected(selected_ids))
        .map_err(kept_error)?;

    let _guard = lock_workspace()?;
    let mut workspace = load_workspace_unlocked(root)?;

    if !outcome.kept.is_empty() {
        let diff = diff_known_ground(&workspace.ledger, &outcome.kept).map_err(kept_error)?;
        let mut remove_ids: BTreeSet<String> =
            outcome.kept.iter().map(|item| item.id.clone()).collect();
        for entry in &diff.entries {
            if let DiffClassification::Refined { previous } = &entry.classification {
                remove_ids.insert(previous.id.clone());
            }
        }
        workspace
            .ledger
            .apply(&diff, &BTreeMap::new())
            .map_err(kept_error)?;

        let mut elements = match workspace.scene.elements().map_err(kept_error)? {
            Value::Array(elements) => elements,
            _ => {
                return Err(kept_error(KeptError::InvalidSceneShape(
                    "elements_json must be a JSON array",
                )));
            }
        };
        let app_state = workspace.scene.app_state().map_err(kept_error)?;
        elements.retain(|element| {
            element
                .get("customData")
                .and_then(|data| data.get("gracereadKeptId"))
                .and_then(Value::as_str)
                .is_none_or(|id| !remove_ids.contains(id))
        });
        for item in &outcome.kept {
            let projected = project_kept_item_to_excalidraw(item, &elements).map_err(kept_error)?;
            elements.extend(projected);
        }
        let expected_revision = workspace.scene.revision;
        workspace.scene = workspace
            .scene
            .commit_values(expected_revision, &Value::Array(elements), &app_state)
            .map_err(kept_error)?;
    }

    save_workspace_unlocked(root, &workspace)?;
    Ok(KeptCommitResult {
        items: workspace.ledger.items,
        scene: workspace.scene,
    })
}

fn load_scene_at(root: &Path) -> Result<ExcalidrawSceneSnapshot, CommandError> {
    let _guard = lock_workspace()?;
    Ok(load_workspace_unlocked(root)?.scene)
}

fn save_scene_at(
    root: &Path,
    snapshot: ExcalidrawSceneSnapshot,
    expected_revision: u64,
) -> Result<ExcalidrawSceneSnapshot, CommandError> {
    let _guard = lock_workspace()?;
    let mut workspace = load_workspace_unlocked(root)?;
    snapshot.validate().map_err(kept_error)?;
    let updated = workspace
        .scene
        .commit(
            expected_revision,
            snapshot.elements_json,
            snapshot.app_state_json,
        )
        .map_err(kept_error)?;
    workspace.scene = updated.clone();
    save_workspace_unlocked(root, &workspace)?;
    Ok(updated)
}

fn root_for(app: &AppHandle) -> Result<PathBuf, CommandError> {
    crate::library::root(app).map_err(|_| storage_error())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| storage_error())?
}

#[tauri::command]
pub async fn kept_list_items(app: AppHandle) -> Result<Vec<KeptItem>, CommandError> {
    let root = root_for(&app)?;
    blocking(move || list_items_at(&root)).await
}

#[tauri::command]
pub async fn kept_preview_diff(
    app: AppHandle,
    candidates: Vec<KeptCandidate>,
) -> Result<KnownGroundDiff, CommandError> {
    let root = root_for(&app)?;
    blocking(move || preview_diff_at(&root, candidates)).await
}

#[tauri::command]
pub async fn kept_commit_card(
    app: AppHandle,
    candidates: Vec<KeptCandidate>,
    selected_ids: Vec<String>,
) -> Result<KeptCommitResult, CommandError> {
    let root = root_for(&app)?;
    blocking(move || commit_card_at(&root, candidates, selected_ids)).await
}

#[tauri::command]
pub async fn kept_load_scene(app: AppHandle) -> Result<ExcalidrawSceneSnapshot, CommandError> {
    let root = root_for(&app)?;
    blocking(move || load_scene_at(&root)).await
}

#[tauri::command]
pub async fn kept_save_scene(
    app: AppHandle,
    snapshot: ExcalidrawSceneSnapshot,
    expected_revision: u64,
) -> Result<ExcalidrawSceneSnapshot, CommandError> {
    let root = root_for(&app)?;
    blocking(move || save_scene_at(&root, snapshot, expected_revision)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::{EpistemicStatus, KeptKind, Provenance};
    use tempfile::tempdir;

    fn candidate(id: &str, status: EpistemicStatus) -> KeptCandidate {
        KeptCandidate {
            id: id.to_string(),
            kind: KeptKind::Explanation,
            title: format!("Title {id}"),
            body: format!("Body for {id}"),
            provenance: Provenance {
                document_id: "doc-1".to_string(),
                edition_id: Some("ed-1".to_string()),
                beat_id: Some("beat-1".to_string()),
                source_page: Some(2),
                word_range: None,
                citation: None,
            },
            epistemic_status: status,
        }
    }

    #[test]
    fn workspace_commit_persists_ledger_scene_and_provenance_atomically() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        assert!(list_items_at(root).unwrap().is_empty());
        assert_eq!(load_scene_at(root).unwrap().revision, 0);

        let candidates = vec![
            candidate("kept-1", EpistemicStatus::Asserted),
            candidate("kept-2", EpistemicStatus::Inferred),
        ];
        let preview = preview_diff_at(root, candidates.clone()).unwrap();
        assert!(matches!(
            preview.entries[0].classification,
            DiffClassification::Added
        ));
        assert!(matches!(
            preview.entries[1].classification,
            DiffClassification::Added
        ));

        let result = commit_card_at(root, candidates, vec!["kept-1".to_string()]).unwrap();
        assert_eq!(
            result
                .items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["kept-1"]
        );
        assert_eq!(result.scene.revision, 1);
        let elements = result.scene.elements().unwrap();
        let elements = elements.as_array().unwrap();
        assert_eq!(elements.len(), 2);
        for element in elements {
            let custom = &element["customData"];
            assert_eq!(custom["gracereadKeptId"], "kept-1");
            assert_eq!(custom["documentId"], "doc-1");
            assert_eq!(custom["editionId"], "ed-1");
            assert_eq!(custom["beatId"], "beat-1");
            assert_eq!(custom["epistemicStatus"], "asserted");
        }

        // Persisted file round-trips and no temporary files remain.
        let names: Vec<_> = fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from(WORKSPACE_FILE)]);
        assert_eq!(list_items_at(root).unwrap(), result.items);
        assert_eq!(load_scene_at(root).unwrap(), result.scene);

        let mut refined = candidate("kept-1", EpistemicStatus::Asserted);
        refined.body = "Refined body".to_string();
        let preview = preview_diff_at(root, vec![refined.clone()]).unwrap();
        assert!(matches!(
            &preview.entries[0].classification,
            DiffClassification::Refined { previous } if previous.id == "kept-1"
        ));
        let second = commit_card_at(root, vec![refined], vec!["kept-1".to_string()]).unwrap();
        assert_eq!(second.scene.revision, 2);
        assert_eq!(second.items[0].body, "Refined body");
        let elements = second.scene.elements().unwrap();
        let elements = elements.as_array().unwrap();
        assert_eq!(elements.len(), 2, "refinement replaces the card");
        assert!(
            elements
                .iter()
                .all(|element| element["customData"]["gracereadKeptId"] == "kept-1")
        );
    }

    #[test]
    fn workspace_enforces_card_limit_explicit_selection_and_conflicts() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let four = vec![
            candidate("a", EpistemicStatus::Asserted),
            candidate("b", EpistemicStatus::Asserted),
            candidate("c", EpistemicStatus::Asserted),
            candidate("d", EpistemicStatus::Asserted),
        ];
        assert_eq!(
            preview_diff_at(root, four.clone()).unwrap_err().code,
            "tooManyCandidates"
        );
        assert_eq!(
            commit_card_at(root, four, Vec::new()).unwrap_err().code,
            "tooManyCandidates"
        );

        let candidates = vec![candidate("a", EpistemicStatus::Asserted)];
        assert_eq!(
            commit_card_at(root, candidates.clone(), vec!["missing".into()])
                .unwrap_err()
                .code,
            "unknownSelectedId"
        );
        commit_card_at(root, candidates, vec!["a".into()]).unwrap();

        let mut promoted = candidate("a", EpistemicStatus::Demonstrated);
        promoted.body = "Promoted without consent".into();
        let preview = preview_diff_at(root, vec![promoted.clone()]).unwrap();
        assert!(matches!(
            preview.entries[0].classification,
            DiffClassification::ContradictsExisting { .. }
        ));
        assert_eq!(
            commit_card_at(root, vec![promoted], vec!["a".into()])
                .unwrap_err()
                .code,
            "unresolvedConflict"
        );
        assert_eq!(list_items_at(root).unwrap()[0].body, "Body for a");
    }

    #[test]
    fn scene_save_is_optimistic_and_preserves_the_committed_scene() {
        let temp = tempdir().unwrap();
        let root = temp.path();
        let loaded = load_scene_at(root).unwrap();
        let next_elements = json!([{
            "id": "rect-1",
            "type": "rectangle",
            "x": 0.0,
            "y": 0.0,
            "width": 10.0,
            "height": 10.0
        }]);
        let mut payload = loaded.clone();
        payload.elements_json = serde_json::to_string(&next_elements).unwrap();
        payload.app_state_json =
            serde_json::to_string(&json!({"viewBackgroundColor": "#fff"})).unwrap();

        let saved = save_scene_at(root, payload.clone(), 0).unwrap();
        assert_eq!(saved.revision, 1);
        assert_eq!(load_scene_at(root).unwrap(), saved);

        let mut stale = payload;
        stale.elements_json = "[]".to_string();
        assert_eq!(
            save_scene_at(root, stale, 0).unwrap_err().code,
            "revisionConflict"
        );
        assert_eq!(load_scene_at(root).unwrap(), saved);
    }
}
