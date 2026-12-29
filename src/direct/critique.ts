import { invoke } from "@tauri-apps/api/core";

export type EpistemicStatus =
  | "demonstrated"
  | "asserted"
  | "inference"
  | "interpretation"
  | "hypothesis"
  | "uncertain";

export type UserConfidence = "certain" | "tentative" | "uncertain";

export type SketchNode = {
  id: string;
  label: string;
  aliases?: string[];
  confidence?: UserConfidence | null;
  note?: string | null;
};

export type SketchEdge = {
  id: string;
  from: string;
  to: string;
  label: string;
  aliases?: string[];
  confidence?: UserConfidence | null;
  note?: string | null;
};

export type UserSketchModel = {
  schemaVersion: number;
  title?: string | null;
  nodes: SketchNode[];
  edges: SketchEdge[];
};

export type SourceAnchorRef = {
  page: number;
  range: [number, number];
  quote: string | null;
};

export type NodeClassification =
  | "aligned"
  | "missingCoreConcept"
  | "unsupportedAddition"
  | "epistemicMismatch";

export type EdgeClassification =
  | "aligned"
  | "reversedDependency"
  | "missingLink"
  | "unsupportedAddition"
  | "epistemicMismatch";

export type MisconceptionKind =
  | "reversedDependency"
  | "missingCoreConcept"
  | "missingLink"
  | "unsupportedAddition"
  | "epistemicMismatch";

export type NodeFinding = {
  classification: NodeClassification;
  blueprintNodeId: string | null;
  userNodeId: string | null;
  label: string;
  sourceAnchors: SourceAnchorRef[];
  epistemicMismatch: boolean;
  userConfidence: UserConfidence | null;
  sourceStatus: EpistemicStatus | null;
  userNote: string | null;
};

export type EdgeFinding = {
  classification: EdgeClassification;
  blueprintEdgeId: string | null;
  userEdgeId: string | null;
  blueprintFrom: string | null;
  blueprintTo: string | null;
  userFrom: string | null;
  userTo: string | null;
  label: string;
  sourceAnchors: SourceAnchorRef[];
  epistemicMismatch: boolean;
  userConfidence: UserConfidence | null;
  sourceStatus: EpistemicStatus | null;
  userNote: string | null;
};

export type CritiqueSummary = {
  alignedNodes: number;
  missingCoreConcepts: number;
  unsupportedNodeAdditions: number;
  epistemicNodeMismatches: number;
  alignedEdges: number;
  reversedDependencies: number;
  missingLinks: number;
  unsupportedEdgeAdditions: number;
  epistemicEdgeMismatches: number;
};

export type ReconstructionCorrection = {
  kind: MisconceptionKind;
  userItemId: string | null;
  summary: string;
};

export type ReconstructionNode = {
  id: string;
  label: string;
  status: EpistemicStatus;
  sourceAnchors: SourceAnchorRef[];
  corrections: ReconstructionCorrection[];
};

export type ReconstructionEdge = {
  id: string;
  from: string;
  to: string;
  label: string;
  status: EpistemicStatus;
  sourceAnchors: SourceAnchorRef[];
  corrections: ReconstructionCorrection[];
};

export type ResolvedMisconception = {
  kind: MisconceptionKind;
  userItemId: string | null;
  blueprintItemId: string | null;
  summary: string;
  sourceAnchors: SourceAnchorRef[];
  includedInReconstruction: boolean;
};

export type CleanReconstruction = {
  schemaVersion: number;
  editionId: string;
  beatId: string;
  nodes: ReconstructionNode[];
  edges: ReconstructionEdge[];
  resolvedMisconceptions: ResolvedMisconception[];
};

export type CritiqueOverlay = {
  schemaVersion: number;
  editionId: string;
  beatId: string;
  nodeFindings: NodeFinding[];
  edgeFindings: EdgeFinding[];
  summary: CritiqueSummary;
  cleanReconstruction: CleanReconstruction;
};

export type CritiqueComparison = {
  overlay: CritiqueOverlay;
  reconstruction: CleanReconstruction;
};

export type CritiqueCommandError = {
  code: string;
  message: string;
};

export const compareSketch = (
  editionId: string,
  beatId: string,
  sketchModel: UserSketchModel,
) =>
  invoke<CritiqueComparison>("critique_compare_sketch", {
    editionId,
    beatId,
    sketchModel,
  });
