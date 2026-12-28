use super::{Blueprint, BlueprintVerifier, SourcePage, VerificationError};

pub struct Verifier;

impl BlueprintVerifier for Verifier {
    fn verify(
        &self,
        _candidate: &Blueprint,
        _source: &[SourcePage],
    ) -> Result<(), VerificationError> {
        // Phase 0 rejects all output until Track C implements verification.
        Err(VerificationError::Schema)
    }
}
