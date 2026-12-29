use super::*;

fn initial() -> EditionState {
    EditionState {
        beat_id: "b".into(),
        offset: 0.,
        selected_node_id: None,
        selected_edge_index: None,
        expanded_beat_ids: vec![],
        guidance_snoozed: false,
        revision: 0,
    }
}

mod persistence {
    use super::*;

    fn fixture() -> (tempfile::TempDir, SqliteJobStore, [Edition; 2]) {
        let root = tempdir().unwrap();
        let document = "a".repeat(64);
        seed_document(root.path(), &document);
        let store = SqliteJobStore::open(root.path()).unwrap();
        let editions = [1, 2].map(|v| {
            let id = format!("job-{v}");
            let job = compose_job(&store, &id, &document);
            let ready = store
                .save_checkpoint(job.version, &checkpoint_for(&id, 1, true))
                .unwrap();
            let edition = edition_for(&format!("edition-{v}"), v, &document, sample());
            store.publish(&id, ready.version, &edition).unwrap();
            edition
        });
        let db = Connection::open(root.path().join("library.sqlite3")).unwrap();
        // Track B can exercise the frozen DDL on its unmerged v4 base.
        if db
            .query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
            .unwrap()
            == 4
        {
            db.execute_batch(include_str!("../../edition_reading_state.sql"))
                .unwrap();
        }
        (root, store, editions)
    }

    #[test]
    fn missing_state_defaults_to_first_beat() {
        let (_root, store, [first, _]) = fixture();
        assert_eq!(state::load(&store, &first), Ok(initial()));
    }

    #[test]
    fn stale_revision_cannot_overwrite_committed_state() {
        let (root, store, [first, _]) = fixture();
        let other = SqliteJobStore::open(root.path()).unwrap();
        let mut value = initial();
        value.offset = 0.25;
        value.selected_edge_index = Some(0);
        value.guidance_snoozed = true;
        value.expanded_beat_ids.push("b".into());
        let saved = state::save(&store, &first, value.clone()).unwrap();
        value.revision = 1;
        assert_eq!(saved, value);
        assert_eq!(
            state::save(&other, &first, initial()),
            Err(StateError::Conflict)
        );
        assert_eq!(state::load(&other, &first), Ok(value.clone()));
        let next = state::save(
            &other,
            &first,
            EditionState {
                offset: 0.75,
                ..value.clone()
            },
        )
        .unwrap();
        assert_eq!(next.revision, 2);
        assert_eq!(
            state::save(&store, &first, value),
            Err(StateError::Conflict)
        );
        drop(store);
        drop(other);
        let reopened = SqliteJobStore::open(root.path()).unwrap();
        assert_eq!(state::load(&reopened, &first), Ok(next));
    }

    #[test]
    fn failed_write_preserves_revision_and_snapshot() {
        let (root, store, [first, _]) = fixture();
        let saved = state::save(&store, &first, initial()).unwrap();
        let db = Connection::open(root.path().join("library.sqlite3")).unwrap();
        db.execute_batch(
            "CREATE TRIGGER fail_update AFTER UPDATE ON edition_reading_state
            BEGIN SELECT RAISE(ABORT,'forced update failure'); END;
            CREATE TRIGGER fail_insert AFTER INSERT ON edition_reading_state
            BEGIN SELECT RAISE(ABORT,'forced insert failure'); END;",
        )
        .unwrap();
        let changed = EditionState {
            offset: 0.5,
            guidance_snoozed: true,
            ..saved.clone()
        };
        assert_eq!(
            state::save(&store, &first, changed),
            Err(StateError::Storage)
        );
        let other = SqliteJobStore::open(root.path()).unwrap();
        assert_eq!(state::load(&other, &first), Ok(saved));
    }

    #[test]
    fn versions_and_direct_position_are_independent() {
        let (_root, store, [first, second]) = fixture();
        let document = "a".repeat(64);
        store
            .lock_store()
            .unwrap()
            .position(&document, 2, 0.625)
            .unwrap();
        let a = state::save(
            &store,
            &first,
            EditionState {
                offset: 0.1,
                ..initial()
            },
        )
        .unwrap();
        let b = state::save(
            &store,
            &second,
            EditionState {
                offset: 0.9,
                ..initial()
            },
        )
        .unwrap();
        assert_eq!(
            (a.offset, b.offset, a.revision, b.revision),
            (0.1, 0.9, 1, 1)
        );
        let direct = store.lock_store().unwrap().list().unwrap().remove(0);
        assert_eq!((direct.page, direct.offset), (2, 0.625));
        assert_eq!(state::load(&store, &first), Ok(a));
        assert_eq!(state::load(&store, &second), Ok(b));
    }
}

mod membership {
    use super::*;
    fn reject(value: EditionState) {
        assert_eq!(
            validation::validate(&sample(), &value),
            Err(StateError::Invalid)
        );
    }

    #[test]
    fn valid_visual_selections_and_endpoints() {
        for value in [
            initial(),
            EditionState {
                offset: 1.,
                selected_node_id: Some("Metal".into()),
                ..initial()
            },
            EditionState {
                selected_edge_index: Some(0),
                ..initial()
            },
        ] {
            assert_eq!(validation::validate(&sample(), &value), Ok(()));
        }
    }

    #[test]
    fn unknown_ids() {
        reject(EditionState {
            beat_id: "absent".into(),
            ..initial()
        });
        reject(EditionState {
            selected_node_id: Some("absent".into()),
            ..initial()
        });
        reject(EditionState {
            selected_edge_index: Some(1),
            ..initial()
        });
        reject(EditionState {
            expanded_beat_ids: vec!["absent".into()],
            ..initial()
        });
    }

    #[test]
    fn invalid_offsets() {
        for offset in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
            reject(EditionState {
                offset,
                ..initial()
            });
        }
    }

    #[test]
    fn oversized_payload() {
        let mut bp = sample();
        let mut value = initial();
        for i in 0..100 {
            let mut beat = bp.beats[0].clone();
            beat.id = format!("{i:0180}");
            value.expanded_beat_ids.push(beat.id.clone());
            bp.beats.push(beat);
        }
        assert_eq!(validation::validate(&bp, &value), Err(StateError::Invalid));
    }

    #[test]
    fn cross_beat_and_ambiguous_selections() {
        let mut bp = sample();
        let mut other = bp.beats[0].clone();
        other.id = "other".into();
        other.visual_id = None;
        bp.beats.push(other);
        let value = EditionState {
            beat_id: "other".into(),
            ..initial()
        };
        for selection in [
            EditionState {
                selected_node_id: Some("Metal".into()),
                ..value.clone()
            },
            EditionState {
                selected_edge_index: Some(0),
                ..value
            },
        ] {
            assert_eq!(
                validation::validate(&bp, &selection),
                Err(StateError::Invalid)
            );
        }
        reject(EditionState {
            selected_edge_index: Some(0),
            selected_node_id: Some("Heat".into()),
            ..initial()
        });
    }
}
