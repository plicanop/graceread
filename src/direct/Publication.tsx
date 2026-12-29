import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Activity } from "./Activity";
import { useBeatScroll } from "./beatScroll";
import type { Evidence } from "./editions";
import type { Source } from "./library";
import { ReadingContext, reset, useEditionPosition, usePublicationSnapshot, type Opening,
  type PreparedBeat, type Selection } from "./readingState";
import { inScope, scopeLabel } from "./scope";
import { SourcePage } from "./SourcePage";
import { VisualStage, type Inspect } from "./VisualStage";
import "./publication.css";

// Preserve the published string. Only exact, unambiguous mentions within the
// beat become controls. No generated HTML, math interpreter or inferred links.
const Prose = memo(function Prose({item, selected, inspect, index}: {
  item: PreparedBeat; selected?: Selection; inspect: (index: number, selection: Selection) => void; index: number;
}) {
  const {beat, nodes, edges} = item;
  const terms = [
    ...nodes.map(node => ({label: node.label, selection: {...reset, selectedNodeId: node.id}})),
    ...edges.map(edge => ({label: edge.label, selection: {...reset, selectedEdgeIndex: edge.index}})),
  ];
  const tokens = new Map<string, Selection | undefined>();
  for (const {label, selection} of terms) {
    if (label && beat.prose.includes(label)) tokens.set(label, tokens.has(label) ? undefined : selection);
  }
  const parts: ReactNode[] = [];
  // Delimiters remain visible. Mathematical notation is text, even when malformed.
  const math = /\$\$[^$]+\$\$|\\\([\s\S]*?\\\)|\\\[[\s\S]*?\\\]|\$[^$\n]+\$/g;
  function text(value: string) {
    if (!tokens.size) return parts.push(value);
    const labels = Array.from(tokens.keys()).sort((a,b) => b.length - a.length)
      .map(label => label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    const pattern = new RegExp("(?<![\\p{L}\\p{N}])(" + labels.join("|") + ")(?![\\p{L}\\p{N}])", "gu");
    for (const part of value.split(pattern)) {
      const selection = tokens.get(part);
      parts.push(selection ? <button key={parts.length} className="mention"
        aria-pressed={selected?.selectedNodeId === selection.selectedNodeId &&
          selected?.selectedEdgeIndex === selection.selectedEdgeIndex}
        onClick={() => inspect(index, selection)}>{part}</button> : part);
    }
  }
  let at = 0;
  for (const match of beat.prose.matchAll(math)) {
    text(beat.prose.slice(at, match.index));
    parts.push(<span className="notation" key={parts.length}>{match[0]}</span>);
    at = match.index! + match[0].length;
  }
  text(beat.prose.slice(at));
  return <p className="prose">{parts}</p>;
});

function EvidenceDialog({item, source, opening, dismiss}: {
  item: Evidence; source: Source; opening: Opening; dismiss: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => { dialog.current?.showModal(); }, []);
  return <dialog ref={dialog} aria-label="Source evidence" onClose={dismiss}
    onKeyDown={e => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.currentTarget.close();
      }
    }}>
    <div className="row">
      <button className="solid" onClick={() => dialog.current?.close()}>Back to edition</button>
      <small>Page {item.page} · Read only</small>
    </div>
    <blockquote>{item.quote}</blockquote>
    {inScope(opening.edition.summary.scope, source, item.page) ?
      <div className="evidence">
        <SourcePage source={source} page={item.page} notes={[]} evidence={item} offset={0} zoom={760} />
      </div> : <p role="alert">Unresolved evidence. This page is outside the edition’s scope.</p>}
  </dialog>;
}

export function Publication({source, opening, close}: {
  source: Source; opening: Opening; close: () => void;
}) {
  const {edition} = opening;
  const {summary, blueprint} = edition;
  const position = useEditionPosition(opening);
  const {state, latest, update, error} = position;
  const current = usePublicationSnapshot(edition, state);
  const {index, visual, prepared} = current;
  const {ready, pane, jump, sample} = useBeatScroll(opening, position);
  const select = useCallback((i: number, selection: Selection) => {
    if (latest.current.beatId !== prepared[i].beat.id) jump(i);
    update(selection);
  }, [prepared, latest, jump, update]);
  const [anchor, setAnchor] = useState<Evidence>();
  useLayoutEffect(() => {
    if (ready) pane.current?.focus({preventScroll: true});
  }, [ready, pane]);
  const trigger = useRef<HTMLButtonElement>(null);
  const [leaving, setLeaving] = useState(false);
  const exit = useRef<(() => void) | undefined>(undefined);

  async function leave(done: () => void) {
    if (exit.current) return;
    sample();
    exit.current = done;
    setLeaving(true);
    if (await position.flush()) done();
  }

  const requestClose = useRef(leave);
  useLayoutEffect(() => { requestClose.current = leave; });
  useEffect(() => {
    const app = getCurrentWindow();
    const listener = app.onCloseRequested(event => {
      event.preventDefault();
      document.querySelector<HTMLDialogElement>(".publication dialog")?.close();
      void requestClose.current(async () => {
        // This window has close permission. Remove the guard before reissuing
        // the request so the normal native close path runs after the flush.
        (await listener)();
        await app.close();
      });
    });
    return () => { void listener.then(stop => stop(), () => {}); };
  }, []);

  useLayoutEffect(() => {
    function key(event: KeyboardEvent) {
      if (anchor || leaving || event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey ||
          event.target instanceof HTMLSelectElement) return;
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        jump(prepared.findIndex(item => item.beat.id === latest.current.beatId) +
          (event.key === "ArrowRight" ? 1 : -1));
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [anchor, leaving, jump, latest, prepared]);

  function cite(item: Evidence, i: number) {
    return <button className="citation" key={i} title={item.quote} onClick={e => {
      trigger.current = e.currentTarget;
      setAnchor(item);
    }}>View source · p. {item.page} · words {item.range[0] + 1}–{item.range[1]} ↗</button>;
  }
  function toggle(id: string) {
    const ids = latest.current.expandedBeatIds;
    update({expandedBeatIds: ids.includes(id) ? ids.filter(item => item !== id) : [...ids, id]});
  }

  return <ReadingContext.Provider value={current}>
  <main className="publication" data-edition-id={current.edition_id} data-beat-id={current.beat_id}
    aria-busy={!ready}>
    <header className="edition-head" inert={leaving}>
      <button autoFocus onClick={() => void leave(close)}>← Desk</button>
      <nav className="glass" aria-label="Beat navigation">
        <button disabled={!ready || !index} onClick={() => jump(index - 1)}>Previous beat</button>
        <select aria-label="Jump to beat" value={index} disabled={!ready}
          onChange={event => jump(Number(event.target.value))}>
          {prepared.map(({beat}, i) => <option key={beat.id} value={i}>
            {i + 1} / {prepared.length} · {beat.prose.slice(0, 72)}
          </option>)}
        </select>
        <button disabled={!ready || index === prepared.length - 1} onClick={() => jump(index + 1)}>Next beat</button>
      </nav>
      <button disabled={!ready} onClick={() => update({guidanceSnoozed: !state.guidanceSnoozed})}>
        {state.guidanceSnoozed ? "Restore guidance" : "Snooze guidance"}
      </button>
    </header>
    <div className="spread" inert={!ready || leaving}>
      <div className="narrative" ref={pane} tabIndex={0} aria-label="Edition text" onScroll={sample}>
        {prepared.map((item, i) => {
          const {beat, claims, edges} = item;
          const expanded = state.expandedBeatIds.includes(beat.id);
          const active = i === index;
          const inspect: Inspect = selection => select(i, selection);
          return <section data-inspecting={active && (visual.selectedNodeId !== null || visual.selectedEdgeIndex !== null)}
            key={beat.id} aria-label={"Beat " + (i + 1)} aria-current={active ? "step" : undefined}>
            {!i && <header>
              <small>{source.title} · {scopeLabel(summary.scope, source)} · Edition {summary.version}</small>
              <h1>{blueprint.title}</h1>
              {summary.scope.intention && <p>{summary.scope.intention}</p>}
              <Activity />
            </header>}
            <button className="folio" aria-label={"Go to beat " + (i + 1)}
              onClick={() => jump(i)}>{String(i + 1).padStart(2, "0")}</button>
            <Prose item={item} selected={active ? visual : undefined} inspect={select} index={i} />
            {claims.map(claim => {
              const caveat = claim.status !== "demonstrated" && claim.status !== "asserted";
              if (!expanded && !caveat) return null;
              return <div className="claim" key={claim.id} data-status={claim.status}
                data-linked={active && edges.some(edge => edge.index === state.selectedEdgeIndex && edge.claimId === claim.id)}>
                <small>{claim.origin} · {claim.status}</small>
                <p>{claim.text}</p>
                {claim.evidence.map(cite)}
              </div>;
            })}
            {expanded && <div className="relationships">
              {item.nodes.map(node => <div key={node.id}>
                <button onClick={() => inspect({...reset, selectedNodeId: node.id})}>{node.label}</button>
                {cite(node.evidence, 0)}
              </div>)}
              {edges.map(edge => <div key={edge.index} data-status={edge.claim.status}>
                <button onClick={() => inspect({...reset, selectedEdgeIndex: edge.index})}>{edge.description}</button>
                <small>{edge.claim.origin} · {edge.claim.status}</small>
                {edge.claim.evidence.map(cite)}
              </div>)}
              {item.visual?.evidence.map(cite)}
            </div>}
            <div className="depth">
              <button aria-expanded={expanded} onClick={() => toggle(beat.id)}>
                {expanded ? "Hide detail" : "Show detail"}
              </button>
              {!expanded && claims[0]?.evidence[0] && ["demonstrated", "asserted"].includes(claims[0].status) &&
                <><small>{claims[0].origin} · {claims[0].status}</small>{cite(claims[0].evidence[0], 0)}</>}
            </div>
          </section>;
        })}
      </div>
      <div className="companion">
        <VisualStage edition={edition} source={source} snapshot={visual} inspect={update} cite={cite} />
        {!state.guidanceSnoozed && <small>Use ← and → to move between beats. Select a term or link to inspect its evidence.</small>}
      </div>
    </div>
    {error && <div role="alert" className="notice">
      {error}
      <button onClick={async () => { if (await position.retry()) exit.current?.(); }}>Retry</button>
      <button onClick={() => (exit.current ?? close)()}>Leave without saving</button>
    </div>}
    {anchor && <EvidenceDialog item={anchor} source={source} opening={opening} dismiss={() => {
      setAnchor(undefined);
      trigger.current?.focus({preventScroll: true});
    }} />}
  </main>
  </ReadingContext.Provider>;
}
