//! Track C. Fail closed until selection and payload validation is implemented.
use super::{Blueprint, EditionState, StateError};

pub(super) fn validate(_blueprint: &Blueprint, _state: &EditionState) -> Result<(), StateError> {
    Err(StateError::Storage)
}
