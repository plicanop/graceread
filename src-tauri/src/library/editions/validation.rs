//! Pure reading-state validation against the saved immutable blueprint.
use super::{Blueprint, EditionState, StateError};
use std::collections::HashSet;

const MAX_ID_BYTES: usize = 200;
const MAX_STATE_BYTES: usize = 16_384;
const MAX_EXPANDED_BYTES: usize = 16_384;

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= MAX_ID_BYTES
}

pub(super) fn validate(blueprint: &Blueprint, state: &EditionState) -> Result<(), StateError> {
    if !state.offset.is_finite() || !(0.0..=1.0).contains(&state.offset) {
        return Err(StateError::Invalid);
    }
    if state.selected_node_id.is_some() && state.selected_edge_index.is_some() {
        return Err(StateError::Invalid);
    }
    if !valid_id(&state.beat_id) {
        return Err(StateError::Invalid);
    }
    let beat = blueprint
        .beats
        .iter()
        .find(|beat| beat.id == state.beat_id)
        .ok_or(StateError::Invalid)?;

    let mut eligible: HashSet<&str> = beat.node_ids.iter().map(String::as_str).collect();
    if let Some(visual_id) = beat.visual_id.as_deref()
        && let Some(visual) = blueprint
            .visuals
            .iter()
            .find(|visual| visual.id == visual_id)
    {
        eligible.extend(visual.node_ids.iter().map(String::as_str));
    }

    if let Some(node_id) = state.selected_node_id.as_deref()
        && (!valid_id(node_id) || !eligible.contains(node_id))
    {
        return Err(StateError::Invalid);
    }
    if let Some(index) = state.selected_edge_index {
        let edge = usize::try_from(index)
            .ok()
            .and_then(|index| blueprint.edges.get(index))
            .ok_or(StateError::Invalid)?;
        if !eligible.contains(edge.from.as_str()) || !eligible.contains(edge.to.as_str()) {
            return Err(StateError::Invalid);
        }
    }

    let beat_ids: HashSet<&str> = blueprint
        .beats
        .iter()
        .map(|beat| beat.id.as_str())
        .collect();
    let mut expanded = HashSet::with_capacity(state.expanded_beat_ids.len());
    for id in &state.expanded_beat_ids {
        if !valid_id(id) || !beat_ids.contains(id.as_str()) || !expanded.insert(id.as_str()) {
            return Err(StateError::Invalid);
        }
    }
    let expanded_json =
        serde_json::to_vec(&state.expanded_beat_ids).map_err(|_| StateError::Invalid)?;
    if expanded_json.len() > MAX_EXPANDED_BYTES {
        return Err(StateError::Invalid);
    }
    let encoded = serde_json::to_vec(state).map_err(|_| StateError::Invalid)?;
    if encoded.len() > MAX_STATE_BYTES {
        return Err(StateError::Invalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::Beat;
    use crate::composition::test_support::sample;

    fn initial() -> EditionState {
        EditionState {
            beat_id: "b".into(),
            offset: 0.0,
            selected_node_id: None,
            selected_edge_index: None,
            expanded_beat_ids: Vec::new(),
            guidance_snoozed: false,
            revision: 0,
        }
    }

    #[test]
    fn accepts_offset_bounds_and_rejects_malformed_ids() {
        let blueprint = sample();
        assert_eq!(
            validate(
                &blueprint,
                &EditionState {
                    offset: 0.0,
                    ..initial()
                }
            ),
            Ok(())
        );
        assert_eq!(
            validate(
                &blueprint,
                &EditionState {
                    offset: 1.0,
                    ..initial()
                }
            ),
            Ok(())
        );
        let overlong = "x".repeat(MAX_ID_BYTES + 1);
        for state in [
            EditionState {
                beat_id: String::new(),
                ..initial()
            },
            EditionState {
                beat_id: "   ".into(),
                ..initial()
            },
            EditionState {
                beat_id: overlong.clone(),
                ..initial()
            },
            EditionState {
                selected_node_id: Some(String::new()),
                ..initial()
            },
            EditionState {
                selected_node_id: Some("x".repeat(MAX_ID_BYTES + 1)),
                ..initial()
            },
            EditionState {
                expanded_beat_ids: vec!["b".into(), "b".into()],
                ..initial()
            },
            EditionState {
                expanded_beat_ids: vec![String::new()],
                ..initial()
            },
        ] {
            assert_eq!(validate(&blueprint, &state), Err(StateError::Invalid));
        }
    }

    #[test]
    fn rejects_ineligible_edge_endpoints_and_large_indices() {
        let mut blueprint = sample();
        blueprint.visuals[0].node_ids = vec!["Heat".into()];
        assert_eq!(
            validate(
                &blueprint,
                &EditionState {
                    selected_edge_index: Some(0),
                    ..initial()
                }
            ),
            Err(StateError::Invalid)
        );
        assert_eq!(
            validate(
                &sample(),
                &EditionState {
                    selected_edge_index: Some(u32::MAX),
                    ..initial()
                }
            ),
            Err(StateError::Invalid)
        );
    }

    #[test]
    fn rejects_state_payload_over_limit_even_when_expansion_fits() {
        let mut blueprint = sample();
        let base = blueprint.beats[0].clone();
        let long_id = |index: usize| format!("{index:0180}");
        for index in 0..89 {
            blueprint.beats.push(Beat {
                id: long_id(index),
                ..base.clone()
            });
        }
        let expanded: Vec<String> = (0..89).map(long_id).collect();
        let expanded_json = serde_json::to_vec(&expanded).unwrap();
        assert!(expanded_json.len() <= MAX_EXPANDED_BYTES);
        let state = EditionState {
            beat_id: long_id(89),
            expanded_beat_ids: expanded,
            ..initial()
        };
        blueprint.beats.push(Beat {
            id: state.beat_id.clone(),
            ..base
        });
        assert!(serde_json::to_vec(&state).unwrap().len() > MAX_STATE_BYTES);
        assert_eq!(validate(&blueprint, &state), Err(StateError::Invalid));
    }
}
