use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::KeptError;
use super::model::{EpistemicStatus, KeptItem};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptRevision {
    pub item_id: String,
    pub previous: KeptItem,
    pub current: KeptItem,
}

/// The reader's durable Kept ledger plus an append-only record of replaced
/// revisions. Applying a refinement never destroys the earlier revision.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownGroundLedger {
    pub items: Vec<KeptItem>,
    pub revisions: Vec<KeptRevision>,
}

impl KnownGroundLedger {
    pub fn new(items: Vec<KeptItem>) -> Result<Self, KeptError> {
        let mut seen = BTreeSet::new();
        for item in &items {
            item.validate()?;
            if !seen.insert(item.id.as_str()) {
                return Err(KeptError::DuplicateExistingId(item.id.clone()));
            }
        }
        Ok(Self {
            items,
            revisions: Vec::new(),
        })
    }

    pub fn diff(&self, proposed: &[KeptItem]) -> Result<KnownGroundDiff, KeptError> {
        diff_known_ground(self, proposed)
    }

    /// Applies a diff only after every contradiction has an explicit
    /// resolution. The operation is atomic: on error the ledger is unchanged.
    pub fn apply(
        &mut self,
        diff: &KnownGroundDiff,
        resolutions: &BTreeMap<String, ConflictResolution>,
    ) -> Result<ApplyReport, KeptError> {
        let mut next = self.clone();
        let report = apply_to_ledger(&mut next, diff, resolutions)?;
        *self = next;
        Ok(report)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictReason {
    EpistemicPromotion {
        from: EpistemicStatus,
        to: EpistemicStatus,
    },
    KindChanged,
    ProvenanceChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffClassification {
    Added,
    Refined {
        previous: KeptItem,
    },
    ContradictsExisting {
        existing: KeptItem,
        reasons: Vec<ConflictReason>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownGroundDiffEntry {
    pub proposed: KeptItem,
    pub classification: DiffClassification,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownGroundDiff {
    pub entries: Vec<KnownGroundDiffEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolution {
    KeepExisting,
    ReplaceWithProposed,
    KeepBoth,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyReport {
    pub added: usize,
    pub refined: usize,
    pub kept_existing: usize,
    pub replaced: usize,
    pub kept_both: usize,
    pub unchanged: usize,
}

fn normalize_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn natural_key_matches(existing: &KeptItem, proposed: &KeptItem) -> bool {
    existing.kind == proposed.kind
        && existing.provenance.anchor_matches(&proposed.provenance)
        && normalize_title(&existing.title) == normalize_title(&proposed.title)
}

fn classify(existing: Option<&KeptItem>, proposed: &KeptItem) -> DiffClassification {
    let Some(existing) = existing else {
        return DiffClassification::Added;
    };

    let mut reasons = Vec::new();
    if existing.kind != proposed.kind {
        reasons.push(ConflictReason::KindChanged);
    }
    if !existing.provenance.anchor_matches(&proposed.provenance) {
        reasons.push(ConflictReason::ProvenanceChanged);
    }
    if proposed
        .epistemic_status
        .is_promotion_from(existing.epistemic_status)
    {
        reasons.push(ConflictReason::EpistemicPromotion {
            from: existing.epistemic_status,
            to: proposed.epistemic_status,
        });
    }

    if !reasons.is_empty() {
        return DiffClassification::ContradictsExisting {
            existing: existing.clone(),
            reasons,
        };
    }

    DiffClassification::Refined {
        previous: existing.clone(),
    }
}

/// Deterministically compares proposed Keep Card items with the existing
/// ledger. Entries stay in proposal order; matching checks a stable id first,
/// then the same kind, source anchor and normalized title.
pub fn diff_known_ground(
    ledger: &KnownGroundLedger,
    proposed: &[KeptItem],
) -> Result<KnownGroundDiff, KeptError> {
    let mut proposed_ids = BTreeSet::new();
    for item in proposed {
        item.validate()?;
        if !proposed_ids.insert(item.id.as_str()) {
            return Err(KeptError::DuplicateProposedId(item.id.clone()));
        }
    }

    let mut entries = Vec::with_capacity(proposed.len());
    for item in proposed {
        let existing = ledger
            .items
            .iter()
            .find(|candidate| candidate.id == item.id)
            .or_else(|| {
                ledger
                    .items
                    .iter()
                    .find(|candidate| natural_key_matches(candidate, item))
            });
        entries.push(KnownGroundDiffEntry {
            proposed: item.clone(),
            classification: classify(existing, item),
        });
    }
    Ok(KnownGroundDiff { entries })
}

pub fn apply_known_ground_diff(
    ledger: &mut KnownGroundLedger,
    diff: &KnownGroundDiff,
    resolutions: &BTreeMap<String, ConflictResolution>,
) -> Result<ApplyReport, KeptError> {
    ledger.apply(diff, resolutions)
}

fn apply_to_ledger(
    ledger: &mut KnownGroundLedger,
    diff: &KnownGroundDiff,
    resolutions: &BTreeMap<String, ConflictResolution>,
) -> Result<ApplyReport, KeptError> {
    // Validate all contradictions before mutating anything.
    for entry in &diff.entries {
        entry.proposed.validate()?;
        if matches!(
            entry.classification,
            DiffClassification::ContradictsExisting { .. }
        ) && !resolutions.contains_key(&entry.proposed.id)
        {
            return Err(KeptError::UnresolvedConflict(entry.proposed.id.clone()));
        }
    }

    let mut report = ApplyReport::default();
    for entry in &diff.entries {
        match &entry.classification {
            DiffClassification::Added => {
                if ledger.items.iter().any(|item| item.id == entry.proposed.id) {
                    return Err(KeptError::DuplicateExistingId(entry.proposed.id.clone()));
                }
                ledger.items.push(entry.proposed.clone());
                report.added += 1;
            }
            DiffClassification::Refined { previous } => {
                let Some(index) = ledger.items.iter().position(|item| item.id == previous.id)
                else {
                    return Err(KeptError::ConflictEntryNotFound(previous.id.clone()));
                };
                if ledger.items[index] == entry.proposed {
                    report.unchanged += 1;
                    continue;
                }
                ledger.revisions.push(KeptRevision {
                    item_id: previous.id.clone(),
                    previous: previous.clone(),
                    current: entry.proposed.clone(),
                });
                ledger.items[index] = entry.proposed.clone();
                report.refined += 1;
            }
            DiffClassification::ContradictsExisting { existing, .. } => {
                let Some(resolution) = resolutions.get(&entry.proposed.id) else {
                    return Err(KeptError::UnresolvedConflict(entry.proposed.id.clone()));
                };
                match resolution {
                    ConflictResolution::KeepExisting => {
                        report.kept_existing += 1;
                    }
                    ConflictResolution::ReplaceWithProposed => {
                        let Some(index) =
                            ledger.items.iter().position(|item| item.id == existing.id)
                        else {
                            return Err(KeptError::ConflictEntryNotFound(existing.id.clone()));
                        };
                        ledger.revisions.push(KeptRevision {
                            item_id: existing.id.clone(),
                            previous: existing.clone(),
                            current: entry.proposed.clone(),
                        });
                        ledger.items[index] = entry.proposed.clone();
                        report.replaced += 1;
                    }
                    ConflictResolution::KeepBoth => {
                        if ledger.items.iter().any(|item| item.id == entry.proposed.id) {
                            return Err(KeptError::CannotKeepBothDuplicateId(
                                entry.proposed.id.clone(),
                            ));
                        }
                        ledger.items.push(entry.proposed.clone());
                        report.kept_both += 1;
                    }
                }
            }
        }
    }
    Ok(report)
}
