import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Scope } from "./jobs";

export type CompositionScope = Extract<Scope, { kind: "composeFull" | "composeChapter" }>;

export type Pass =
  | "structure"
  | "dependencies"
  | "evidence"
  | "visuals"
  | "narrative"
  | "verification";

export type Status =
  | "demonstrated"
  | "asserted"
  | "inference"
  | "interpretation"
  | "hypothesis"
  | "uncertain";

export type Origin =
  | "source"
  | "commentary";

export type VisualKind =
  | "sourceFigure"
  | "topology"
  | "table";

export type VerificationError =
  | "schema"
  | "version"
  | "dangling"
  | "duplicate"
  | "anchor"
  | "quote"
  | "unsupported"
  | "status"
  | "executable"
  | "budget";

export type RenderError =
  | "invalidGraph"
  | "overflow";

export type Evidence = {
  page: number;
  range: [number, number];
  quote: string;
};

export type Node = {
  id: string;
  label: string;
  evidence: Evidence;
};

export type Edge = {
  from: string;
  to: string;
  label: string;
  claimId: string;
};

export type Claim = {
  id: string;
  text: string;
  origin: Origin;
  status: Status;
  evidence: Evidence[];
};

export type Visual = {
  id: string;
  kind: VisualKind;
  caption: string;
  nodeIds: string[];
  evidence: Evidence[];
};

export type Beat = {
  id: string;
  prose: string;
  claimIds: string[];
  visualId: string | null;
  nodeIds: string[];
};

export type Blueprint = {
  schemaVersion: number;
  title: string;
  nodes: Node[];
  edges: Edge[];
  claims: Claim[];
  visuals: Visual[];
  beats: Beat[];
};

export type EditionSummary = {
  id: string;
  version: number;
  scope: CompositionScope;
  title: string;
};

export type Edition = {
  summary: EditionSummary;
  blueprint: Blueprint;
  topologySvg: string;
};

export type CompositionProgress = {
  jobId: string;
  version: number;
  pass: Pass;
  nodes: Node[];
  edges: Edge[];
  verified: boolean;
};

export type Checkpoint = {
  progress: CompositionProgress;
  draft: Blueprint;
};

export const listEditions = (documentId: string) =>
  invoke<EditionSummary[]>("list_editions", { documentId });

export const getEdition = (editionId: string) =>
  invoke<Edition | null>("get_edition", { editionId });

export const getCompositionProgress = (jobId: string) =>
  invoke<CompositionProgress | null>("get_composition_progress", { jobId });

export const onCompositionProgress = (
  handler: (progress: CompositionProgress) => void,
): Promise<UnlistenFn> =>
  listen<CompositionProgress>("composition_progress", event => handler(event.payload));

// revision is the expected revision on save. Zero denotes an unsaved position.
export type EditionState = {
  beatId: string;
  offset: number;
  selectedNodeId: string | null;
  selectedEdgeIndex: number | null;
  expandedBeatIds: string[];
  guidanceSnoozed: boolean;
  revision: number;
};

export type EditionStateError = "invalid" | "missing" | "conflict" | "storage";

export const getEditionState = (editionId: string) =>
  invoke<EditionState>("get_edition_state", { editionId });

export const saveEditionState = (editionId: string, state: EditionState) =>
  invoke<EditionState>("save_edition_state", { editionId, state });
