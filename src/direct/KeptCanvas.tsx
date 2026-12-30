import { Excalidraw } from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState, type ComponentProps, type RefObject } from "react";
import { getEdition, getEditionState } from "./editions";
import { listKeptItems, loadExcalidrawScene, saveExcalidrawScene,
  type ExcalidrawSceneSnapshot, type KeptItem } from "./kept";
import type { Source } from "./library";
import { reset, type Opening } from "./readingState";
import { isWebDemoMode } from "./webDemo";
import { completeStep, DEMO_EXAMPLE } from "./demo/demoState";
import "./kept.css";

type Change = NonNullable<ComponentProps<typeof Excalidraw>["onChange"]>;
type Elements = Parameters<Change>[0];
type Files = Parameters<Change>[2];
type Initial = {
  elements: Elements;
  appState: Record<string, unknown>;
  files: Files;
  scrollToContent: boolean;
};

function decode(snapshot: ExcalidrawSceneSnapshot): Initial {
  const elements = JSON.parse(snapshot.elements_json);
  const {files = {}, ...appState} = JSON.parse(snapshot.app_state_json);
  if (!Array.isArray(elements) || elements.some(element => !element || typeof element.id !== "string")) throw Error();
  // Let the desktop show through a new drawing without overriding a chosen paper color.
  appState.viewBackgroundColor ??= "transparent";
  delete appState.selectedElementIds;
  delete appState.collaborators;
  return {elements, files, appState, scrollToContent: appState.scrollX === undefined};
}

function signature(elements: Elements, files: Files) {
  return JSON.stringify([elements.map(el => [el.id, el.version, el.versionNonce, el.isDeleted]), Object.keys(files)]);
}

export default function KeptCanvas({documents, open, beforeLeave}: {
  documents: Source[];
  open: (source: Source, edition?: Opening) => void;
  beforeLeave: RefObject<(() => Promise<boolean>) | null>;
}) {
  const [initial, setInitial] = useState<Initial>();
  const demo = isWebDemoMode();
  const [items, setItems] = useState<KeptItem[]>([]);
  const [selected, setSelected] = useState<KeptItem>();
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  const [blocked, setBlocked] = useState(false);
  const [opening, setOpening] = useState(false);
  const saved = useRef<ExcalidrawSceneSnapshot | null>(null);
  const pending = useRef<Pick<ExcalidrawSceneSnapshot, "elements_json" | "app_state_json"> | null>(null);
  const writing = useRef<Promise<boolean> | null>(null);
  const last = useRef("");
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    let closed = false;
    setError("");
    void Promise.all([loadExcalidrawScene(), listKeptItems()]).then(([snapshot, kept]) => {
      if (closed) return;
      const data = decode(snapshot);
      last.current = signature(data.elements, data.files);
      saved.current = snapshot;
      setItems(kept);
      setInitial(data);
    }).catch(() => { if (!closed) setError("Could not open your local canvas."); });
    return () => { closed = true; };
  }, [attempt]);

  // Keep newer edits pending while Rust acknowledges the previous revision.
  const flush = useCallback(async function drain(): Promise<boolean> {
    window.clearTimeout(timer.current);
    if (writing.current) return await writing.current && drain();
    const base = saved.current;
    const change = pending.current;
    if (!base || !change) return true;
    writing.current = saveExcalidrawScene({...base, ...change}, base.revision).then(next => {
      if (next.revision <= base.revision) throw Error();
      saved.current = next;
      if (pending.current === change) pending.current = null;
      setBlocked(false);
      return true;
    }).catch(() => {
      setBlocked(true);
      return false;
    }).finally(() => { writing.current = null; });
    return await writing.current && drain();
  }, []);

  useEffect(() => {
    beforeLeave.current = flush;
    const app = getCurrentWindow();
    const listener = app.onCloseRequested(async event => {
      if (!pending.current) return;
      event.preventDefault();
      if (await flush()) {
        (await listener)();
        await app.close();
      }
    });
    return () => {
      beforeLeave.current = null;
      void listener.then(stop => stop(), () => {});
      void flush();
    };
  }, [beforeLeave, flush]);

  const change = useCallback<Change>((elements, state, files) => {
    if ("isLoading" in state && state.isLoading) return;
    const projection = elements.find(el => !el.isDeleted && state.selectedElementIds[el.id] &&
      typeof el.customData?.gracereadKeptId === "string");
    const keptId = projection?.customData?.gracereadKeptId;
    setSelected(keptId ? items.find(item => item.id === keptId) : undefined);
    const version = signature(elements, files);
    if (last.current === version) return;
    last.current = version;
    const {scrollX, scrollY, zoom, viewBackgroundColor, gridSize} = state;
    pending.current = {
      elements_json: JSON.stringify(elements),
      app_state_json: JSON.stringify({scrollX, scrollY, zoom, viewBackgroundColor, gridSize, files}),
    };
    window.clearTimeout(timer.current);
    if (!blocked) timer.current = window.setTimeout(() => void flush(), 450);
  }, [items, blocked, flush]);

  async function follow(item: KeptItem) {
    setOpening(true);
    setError("");
    const {document_id, edition_id, beat_id, source_page} = item.provenance;
    const source = documents.find(doc => doc.id === document_id);
    try {
      if (!source) throw Error();
      if (edition_id && beat_id) {
        const edition = await getEdition(edition_id);
        if (edition?.summary.scope.documentId === source.id && edition.summary.id === edition_id &&
            edition.blueprint.beats.some(beat => beat.id === beat_id)) {
          const state = await getEditionState(edition_id);
          if (await flush()) {
            open(source, {edition, state: {...state, ...reset, beatId: beat_id, offset: 0}});
            if (demo) completeStep("kept");
          }
          return;
        }
      }
      if (!source_page || source_page < 1 || source_page > source.pageCount) throw Error();
      if (await flush()) open({...source, page: source_page, offset: 0});
    } catch { setError("This source is unavailable in the local library."); }
    finally { setOpening(false); }
  }

  const linked = items.filter(item => item.provenance.beat_id || item.provenance.source_page);
  function destination(item: KeptItem) {
    if (item.provenance.beat_id) return "Open source beat ↗";
    if (item.provenance.source_page) return "Open source page ↗";
    return "Source unavailable";
  }
  function canFollow(item: KeptItem) {
    return !!(item.provenance.beat_id || item.provenance.source_page);
  }
  function sourceHint(item: KeptItem) {
    const doc = documents.find(entry => entry.id === item.provenance.document_id);
    const parts: string[] = [];
    if (doc?.title) parts.push(doc.title);
    if (item.provenance.beat_id) parts.push(item.provenance.source_page ? "beat · p. " + item.provenance.source_page : "beat");
    else if (item.provenance.source_page) parts.push("p. " + item.provenance.source_page);
    else if (item.provenance.citation) parts.push(item.provenance.citation.url);
    return parts.join(" · ") || "No linked source";
  }
  const isSeededExample = (item: KeptItem) => demo && item.id === DEMO_EXAMPLE;

  return <>
    {initial ? <Excalidraw initialData={initial} theme="light" onChange={change}
      validateEmbeddable={false} onLinkOpen={(_,event) => event.preventDefault()}
      UIOptions={{tools: {image: true}}} />
      : !error && <div className="waiting" role="status">Opening Kept…</div>}
    {initial && <div className="glass provenance">
      {selected ? <>
        <span className="badge">{isSeededExample(selected) ? "Seeded example" : selected.epistemic_status}</span>
        <small>{sourceHint(selected)}</small>
        {canFollow(selected) && <button disabled={opening} onClick={() => void follow(selected)}>{destination(selected)}</button>}
      </> : <small>{linked.length ? "Select a card to return to its source" : "Keep a beat to link it here"}</small>}
      {!!linked.length && <details onKeyDown={event => {
        if (event.key !== "Escape") return;
        event.currentTarget.open = false;
        event.currentTarget.querySelector("summary")?.focus();
      }} onBlur={event => {
        if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.open = false;
      }}>
        <summary>Linked items · {linked.length}</summary>
        <nav aria-label="Linked Kept items">
          {linked.map(item => <button key={item.id} disabled={opening} onClick={() => void follow(item)}>
            <strong>{isSeededExample(item) && !item.title.startsWith("Example") && "Seeded example · "}{item.title}</strong>
            <small>{sourceHint(item)} · {destination(item)}</small>
          </button>)}
        </nav>
      </details>}
    </div>}
    {blocked ? <div className="notice" role="alert">
      Canvas unsaved. Storage may be unavailable or another window saved a newer revision.
      <button onClick={() => void flush()}>Retry</button>
      <button onClick={() => {
        pending.current = null;
        setBlocked(false);
        setInitial(undefined);
        setSelected(undefined);
        setAttempt(n => n + 1);
      }}>Discard edits and reload</button>
    </div> : error && <div className="notice" role="alert">
      {error}
      <button onClick={() => initial ? setError("") : setAttempt(n => n + 1)}>{initial ? "Dismiss" : "Retry"}</button>
    </div>}
  </>;
}
