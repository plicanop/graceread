import { invoke } from "@tauri-apps/api/core";

export type KeptKind = "explanation" | "critique" | "discovery" | "concept";

export type KeptEpistemicStatus =
  | "demonstrated"
  | "asserted"
  | "reconstructed"
  | "inferred"
  | "hypothetical";

export type WordRange = {
  start: number;
  end: number;
};

export type ExternalCitation = {
  url: string;
  date: string;
};

export type Provenance = {
  document_id: string;
  edition_id: string | null;
  beat_id: string | null;
  source_page: number | null;
  word_range: WordRange | null;
  citation: ExternalCitation | null;
};

export type KeptCandidate = {
  id: string;
  kind: KeptKind;
  title: string;
  body: string;
  provenance: Provenance;
  epistemic_status: KeptEpistemicStatus;
};

export type KeptItem = {
  id: string;
  kind: KeptKind;
  title: string;
  body: string;
  provenance: Provenance;
  epistemic_status: KeptEpistemicStatus;
};

export type ConflictReason =
  | "KindChanged"
  | "ProvenanceChanged"
  | {
      EpistemicPromotion: {
        from: KeptEpistemicStatus;
        to: KeptEpistemicStatus;
      };
    };

export type DiffClassification =
  | "Added"
  | { Refined: { previous: KeptItem } }
  | {
      ContradictsExisting: {
        existing: KeptItem;
        reasons: ConflictReason[];
      };
    };

export type KnownGroundDiffEntry = {
  proposed: KeptItem;
  classification: DiffClassification;
};

export type KnownGroundDiff = {
  entries: KnownGroundDiffEntry[];
};

export type ExcalidrawSceneSnapshot = {
  version: number;
  revision: number;
  elements_json: string;
  app_state_json: string;
};

export type KeptCommitResult = {
  items: KeptItem[];
  scene: ExcalidrawSceneSnapshot;
};

export type KeptCommandError = {
  code: string;
  message: string;
};

let keptSaved = false;
let keptSavedTimer: number | undefined;
const keptSavedListeners = new Set<() => void>();

function notifyKeptSaved() {
  keptSavedListeners.forEach(listener => listener());
}

export function subscribeKeptSaved(listener: () => void) {
  keptSavedListeners.add(listener);
  return () => {
    keptSavedListeners.delete(listener);
  };
}

export function keptSavedNotice() {
  return keptSaved;
}

export function reportKeptSaved() {
  if (typeof window === "undefined") return;
  window.clearTimeout(keptSavedTimer);
  keptSaved = true;
  notifyKeptSaved();
  keptSavedTimer = window.setTimeout(() => {
    keptSaved = false;
    notifyKeptSaved();
  }, 6500);
}

export const listKeptItems = () => invoke<KeptItem[]>("kept_list_items");

export const previewKnownGroundDiff = (candidates: KeptCandidate[]) =>
  invoke<KnownGroundDiff>("kept_preview_diff", { candidates });

export const commitKeepCard = (
  candidates: KeptCandidate[],
  selectedIds: string[],
) =>
  invoke<KeptCommitResult>("kept_commit_card", {
    candidates,
    selectedIds,
  });

export const loadExcalidrawScene = () =>
  invoke<ExcalidrawSceneSnapshot>("kept_load_scene");

export const saveExcalidrawScene = (
  snapshot: ExcalidrawSceneSnapshot,
  expectedRevision: number,
) =>
  invoke<ExcalidrawSceneSnapshot>("kept_save_scene", {
    snapshot,
    expectedRevision,
  });
