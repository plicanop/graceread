use super::{JobError, Scope, SourcePage};
use crate::jobs::DocumentCatalog;

/// Track A must use this bounded input for every pass, including any cached prefix.
pub fn scoped_pages(
    _catalog: &dyn DocumentCatalog,
    _scope: &Scope,
) -> Result<Vec<SourcePage>, JobError> {
    Err(JobError::invalid_scope())
}
