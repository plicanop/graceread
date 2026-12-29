import { createContext, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { saveEditionState, type Beat, type Blueprint, type Edition, type EditionState,
  type EditionStateError } from "./editions";

export type Opening = { edition: Edition; state: EditionState };
export type Selection = Pick<EditionState, "selectedNodeId" | "selectedEdgeIndex">;
export const reset: Selection = {selectedNodeId: null, selectedEdgeIndex: null};

function prepare(blueprint: Blueprint, beat: Beat) {
  const visual = blueprint.visuals.find(item => item.id === beat.visualId);
  const ids = new Set([...beat.nodeIds, ...(visual?.nodeIds ?? [])]);
  const nodes = blueprint.nodes.filter(node => ids.has(node.id));
  const edges = blueprint.edges.flatMap((edge, index) => {
    if (!ids.has(edge.from) || !ids.has(edge.to)) return [];
    const claim = blueprint.claims.find(item => item.id === edge.claimId)!;
    const label = (id: string) => nodes.find(node => node.id === id)!.label;
    return [{...edge, index, claim, description: [label(edge.from), edge.label, label(edge.to)].join(" → ")}];
  });
  const claims = blueprint.claims.filter(claim => beat.claimIds.includes(claim.id));
  return {beat, visual, nodes, edges, claims};
}

export type PreparedBeat = ReturnType<typeof prepare>;

// Shared context for narration, critique and Kept. Always derive from the immutable
// version and one reading position, including when arriving by reverse scroll.
export function usePublicationSnapshot(edition: Edition, state: EditionState) {
  const prepared = useMemo(() => edition.blueprint.beats.map(beat =>
    prepare(edition.blueprint, beat)), [edition]);
  const {beatId, selectedNodeId, selectedEdgeIndex} = state;
  const index = prepared.findIndex(item => item.beat.id === beatId);
  const visual = useMemo(() => ({
    ...prepared[index], selectedNodeId, selectedEdgeIndex,
  }), [prepared, index, selectedNodeId, selectedEdgeIndex]);
  return {edition_id: edition.summary.id, beat_id: beatId, visual, index, prepared};
}

type PublicationSnapshot = ReturnType<typeof usePublicationSnapshot>;
export type Snapshot = PublicationSnapshot["visual"];
export const ReadingContext = createContext<Pick<PublicationSnapshot, "edition_id" | "beat_id" | "visual"> | null>(null);

const errors: Record<EditionStateError, string> = {
  storage: "Could not save your place. Check free space and folder permissions.",
  conflict: "Another window saved a newer position. Leave without saving and reopen to use it.",
  invalid: "This reading state could not be saved. Try closing some details.",
  missing: "This edition is no longer in the local library.",
};

// One in-flight write per reader. The next sample uses the acknowledged revision,
// even when it was captured before the preceding write returned.
export function useEditionPosition({edition, state: initial}: Opening) {
  const [state, setState] = useState(initial);
  const [error, setError] = useState("");
  const latest = useRef(initial);
  const committed = useRef(initial);
  const writing = useRef<Promise<boolean> | null>(null);
  const blocked = useRef(false);
  const timer = useRef<number | undefined>(undefined);

  const flush = useCallback(async function flush(drain = true): Promise<boolean> {
    window.clearTimeout(timer.current);
    timer.current = undefined;
    if (blocked.current) return false;
    if (writing.current) return await writing.current && flush(drain);
    const sample = latest.current;
    if (sample === committed.current) return true;
    const revision = committed.current.revision;
    const payload = {...sample, revision};
    if (new TextEncoder().encode(JSON.stringify(payload)).length > 16 * 1024) {
      blocked.current = true;
      setError(errors.invalid);
      return false;
    }
    writing.current = saveEditionState(edition.summary.id, payload)
      .then(saved => {
        if (saved.revision !== revision + 1) throw "conflict";
        committed.current = saved;
        if (latest.current === sample) latest.current = saved;
        return true;
      })
      .catch(reason => {
        blocked.current = true;
        setError(typeof reason === "string" && Object.prototype.hasOwnProperty.call(errors, reason)
          ? errors[reason as EditionStateError] : errors.storage);
        return false;
      })
      .finally(() => { writing.current = null; });
    return await writing.current && (!drain || flush());
  }, [edition]);

  const update = useCallback((patch: Partial<Omit<EditionState, "revision">>) => {
    const next = {...latest.current, ...patch};
    // Within a beat only the persistence cursor moves, not the visual.
    latest.current = next;
    if (Object.keys(patch).some(key => key !== "offset")) setState(next);
    // Bound the loss window even during continuous scrolling.
    if (timer.current === undefined && !blocked.current)
      timer.current = window.setTimeout(() => void flush(false), 400);
  }, [flush]);

  useEffect(() => {
    const save = () => { void flush(); };
    window.addEventListener("pagehide", save);
    return () => {
      window.removeEventListener("pagehide", save);
      window.clearTimeout(timer.current);
    };
  }, [flush]);

  function retry() {
    blocked.current = false;
    setError("");
    return flush();
  }
  return {state, latest, update, flush, error, retry};
}
