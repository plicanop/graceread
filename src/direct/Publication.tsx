import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ActivityPill } from "./Activity";
import { useBeatScroll } from "./beatScroll";
import type { Evidence } from "./editions";
import type { Source } from "./library";
import { ReadingContext, reset, useEditionPosition, usePublicationSnapshot, type Opening,
  type PreparedBeat, type Selection } from "./readingState";
import { inScope, scopeLabel } from "./scope";
import { SourcePage } from "./SourcePage";
import { VisualStage } from "./VisualStage";
import { KeepCard } from "./KeepCard";
import type { KeptCandidate } from "./kept";
import { VoiceCapsule } from "./VoiceCapsule";
import { SketchCritique } from "./SketchCritique";
import "./publication.css";

// Preserve the published string. Only exact, unambiguous mentions within the
// beat become controls. No generated HTML, math interpreter or inferred links.
const Prose = memo(function Prose({item, selected, inspect, index, hover, citation}: {
  hover: (index: number, selection?: Selection) => void; citation: ReactNode;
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
        onPointerEnter={() => hover(index, selection)} onPointerLeave={() => hover(index)}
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
  return <p className="prose">{parts}{citation}</p>;
});

const motion = matchMedia("(prefers-reduced-motion: reduce)");
function subscribe(callback: () => void) {
  motion.addEventListener("change", callback);
  return () => motion.removeEventListener("change", callback);
}

function ElevationRail({prepared, index, jump}: {
  prepared: PreparedBeat[]; index: number; jump: (index: number) => void;
}) {
  const rail = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const current = rail.current?.children[index] as HTMLElement;
    current.scrollIntoView({block:"nearest"});
  }, [index]);
  return <nav className="elevation" aria-label="Jump to beat" ref={rail} onKeyDown={event => {
    const keys: Record<string, number> = {ArrowUp:index - 1, ArrowLeft:index - 1, ArrowDown:index + 1,
      ArrowRight:index + 1, Home:0, End:prepared.length - 1};
    if (!Object.prototype.hasOwnProperty.call(keys, event.key)) return;
    event.preventDefault();
    const next = keys[event.key];
    if (!prepared[next]) return;
    jump(next);
    (rail.current?.children[next] as HTMLElement).focus({preventScroll:true});
  }}>
    {prepared.map(({beat}, i) => <button key={beat.id} tabIndex={i === index ? 0 : -1}
      aria-label={"Beat " + (i + 1) + " · " + beat.prose.slice(0, 100)}
      aria-current={index === i ? "step" : undefined} onClick={() => jump(i)}>
      <span className="glass">{String(i + 1).padStart(2, "0")} · {beat.prose.slice(0, 100)}</span>
    </button>)}
  </nav>;
}

function Aperture({item, source, opening, index, dismiss}: {
  item: Evidence; source: Source; opening: Opening; index: number; dismiss: () => void;
}) {
  return <section className="aperture" aria-label="Source evidence">
    <div className="row">
      <button className="glass" autoFocus onClick={dismiss}>← Return to Beat {index + 1}</button>
      <small>p. {item.page} · {item.range[0] + 1}–{item.range[1]} · Read only</small>
    </div>
    <blockquote tabIndex={0}>{item.quote}</blockquote>
    {inScope(opening.edition.summary.scope, source, item.page) ?
      <div className="evidence">
        <SourcePage source={source} page={item.page} notes={[]} evidence={item} offset={0} zoom={760} />
      </div> : <p role="alert">Unresolved evidence. This page is outside the edition’s scope.</p>}
  </section>;
}

export function Publication({source, opening, reduce, close}: {
  source: Source; opening: Opening; reduce: boolean; close: () => void;
}) {
  const prefersReduced = useSyncExternalStore(subscribe, () => motion.matches);
  const inline = reduce || prefersReduced;
  const {edition} = opening;
  const {summary, blueprint} = edition;
  const position = useEditionPosition(opening);
  const {state, latest, update, error} = position;
  const current = usePublicationSnapshot(edition, state);
  const {index, visual, prepared} = current;
  const {ready, pane, jump, sample, place} = useBeatScroll(opening, position);
  const select = useCallback((i: number, selection: Selection) => {
    if (latest.current.beatId !== prepared[i].beat.id) jump(i);
    update(selection);
  }, [prepared, latest, jump, update]);
  const [anchor, setAnchor] = useState<{item: Evidence; beat: number}>();
  const [preview, setPreview] = useState<{index: number; selection: Selection}>();
  const hover = useCallback((index: number, selection?: Selection) => {
    setPreview(selection ? {index, selection} : undefined);
  }, []);
  useLayoutEffect(() => setPreview(undefined), [index, anchor]);
  useLayoutEffect(() => {
    if (ready) pane.current?.focus({preventScroll: true});
  }, [ready, pane]);
  const trigger = useRef<HTMLButtonElement>(null);
  const [leaving, setLeaving] = useState(false);
  const exit = useRef<(() => void) | undefined>(undefined);

  const [spoken, setSpoken] = useState<string | null>(null);
  const [sketch, setSketch] = useState<number>();
  const [items, setItems] = useState<KeptCandidate[]>([]);
  const [card, setCard] = useState(false);
  const pendingExit = useRef<(() => void) | undefined>(undefined);

  function stageItem(i: number, reconstruction?: string) {
    const {beat, claims, nodes, visual} = prepared[i];
    const evidence = claims[0]?.evidence[0] ?? visual?.evidence[0] ?? nodes[0]?.evidence;
    const kind = reconstruction ? "critique" : "explanation";
    const candidate: KeptCandidate = {
      id: [summary.id, beat.id, kind].join("-"),
      title: (reconstruction ? "Reconstruction" : blueprint.title) + " · Beat " + (i + 1),
      body: reconstruction ?? beat.prose,
      kind,
      epistemic_status: "reconstructed",
      provenance: {
        document_id: source.id, edition_id: summary.id, beat_id: beat.id,
        source_page: evidence?.page ?? null,
        word_range: evidence ? {start: evidence.range[0], end: evidence.range[1]} : null,
        citation: null,
      },
    };
    setItems(previous => {
      const others = previous.filter(item => item.id !== candidate.id);
      return others.length < 3 ? [...others, candidate] : previous;
    });
    setCard(true);
  }

  function requestLeave(done: () => void) {
    if (!items.length) return leave(done);
    pendingExit.current = done;
    setCard(true);
  }

  async function leave(done: () => void) {
    if (exit.current) return;
    if (!anchor) sample();
    exit.current = done;
    setLeaving(true);
    if (await position.flush()) done();
  }

  const requestClose = useRef(requestLeave);
  useLayoutEffect(() => { requestClose.current = requestLeave; });
  useEffect(() => {
    const app = getCurrentWindow();
    const listener = app.onCloseRequested(event => {
      event.preventDefault();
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
      if (card) return;
      if (sketch !== undefined) {
        if (event.key === "Escape") setSketch(undefined);
        return;
      }
      if (anchor && event.key === "Escape") {
        event.preventDefault();
        setAnchor(undefined);
      }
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
  }, [anchor, leaving, jump, latest, prepared, card, sketch]);

  // Keep the trigger mounted while the source occupies its stage. Inline
  // diagrams may need a temporary scroll, isolated from the saved cursor.

  useLayoutEffect(() => {
    if (!pane.current || !trigger.current) return;
    if (anchor) {
      if (inline) pane.current.querySelector(".aperture")?.scrollIntoView({block:"center"});
    } else {
      place();
      trigger.current.focus({preventScroll:true});
      trigger.current = null;
    }
  }, [anchor, inline, pane, place]);
  function cite(item: Evidence, i: number, beat = index) {
    const label = "View source · p. " + item.page + " · words " + (item.range[0] + 1) + "–" + item.range[1];
    return <button className="citation" key={i} title={label} aria-label={label} onClick={e => {
      sample();
      trigger.current = e.currentTarget;
      setAnchor({item, beat});
    }}>[{item.page}{i ? "·" + (i + 1) : ""}]</button>;
  }
  function stage(i: number) {
    const visible = anchor && (!inline || i === anchor.beat);
    const snapshot = i === index ? visual : {...prepared[i], ...reset};
    return <div className="stage-slot">
      <div className="stage-content" inert={!!anchor} aria-hidden={!!visible}>
        <VisualStage critique={() => { jump(i); setSketch(i); }} inline={inline} active={i === index} edition={edition} source={source} snapshot={snapshot}
          inspect={selection => select(i, selection)} hover={selection => hover(i, selection)}
          highlight={preview?.index === i ? preview.selection : snapshot}
          cite={(item, n) => cite(item, n, i)} />
      </div>
      {visible && <Aperture item={anchor.item} source={source} opening={opening} index={index}
        dismiss={() => setAnchor(undefined)} />}
    </div>;
  }
  function toggle(id: string) {
    const ids = latest.current.expandedBeatIds;
    update({expandedBeatIds: ids.includes(id) ? ids.filter(item => item !== id) : [...ids, id]});
  }

  return <ReadingContext.Provider value={current}>
  <main className="publication" data-edition-id={current.edition_id} data-beat-id={current.beat_id}
    aria-busy={!ready}>
    <header className="edition-head" inert={leaving || !!anchor}>
      <button className="glass" autoFocus onClick={() => void requestLeave(close)}>← Desk</button>
      <div className="edition-tools">
        <nav className="glass" aria-label="Beat navigation">
          <button aria-label="Previous beat" disabled={!ready || !index} onClick={() => jump(index - 1)}>←</button>
          <small>{String(index + 1).padStart(2,"0")} / {String(prepared.length).padStart(2,"0")}</small>
          <button aria-label="Next beat" disabled={!ready || index === prepared.length - 1} onClick={() => jump(index + 1)}>→</button>
        </nav>
        <VoiceCapsule edition={summary.id} beat={current.beat_id} prose={visual.beat.prose}
          paused={!ready || leaving || !!anchor || card || sketch !== undefined} track={setSpoken} />
        <button className="glass keep-trigger" disabled={!ready} onClick={() => stageItem(index)}>
          {items.length === 3 ? "Review Keep Card" : items.length ? "Keep · " + items.length : "Keep"}
        </button>
        <ActivityPill />
      </div>
      <button className="glass" disabled={!ready} onClick={() => update({guidanceSnoozed: !state.guidanceSnoozed})}>
        {state.guidanceSnoozed ? "Restore guidance" : "Snooze guidance"}
      </button>
    </header>
    <div className={inline ? "spread inline" : "spread"} inert={!ready || leaving}>
      <div className="narrative" ref={pane} tabIndex={anchor ? -1 : 0} aria-label="Edition text"
        data-reading-source={!!anchor} onScroll={anchor ? undefined : sample}>
        {prepared.map((item, i) => {
          const {beat, edges} = item;
          const claims = [...new Set([...item.claims, ...edges.map(edge => edge.claim)])];
          const expanded = state.expandedBeatIds.includes(beat.id);
          const active = i === index;
          const first = claims[0]?.evidence[0] ?? item.visual?.evidence[0] ?? item.nodes[0]?.evidence;
          const selection = preview?.index === i ? preview.selection : active ? visual : undefined;
          return <section key={beat.id} data-spoken={beat.id === spoken} aria-label={"Beat " + (i + 1)} aria-current={active ? "step" : undefined}>
            <div inert={!!anchor}>
              {!i && <header>
                <small>{source.title} · {scopeLabel(summary.scope, source)} · Edition {summary.version}</small>
                <h1>{blueprint.title}</h1>
                {summary.scope.intention && <p>{summary.scope.intention}</p>}
              </header>}
              <button className="folio" aria-label={"Go to beat " + (i + 1)}
                onClick={() => jump(i)}>{String(i + 1).padStart(2, "0")}</button>
              <Prose item={item} selected={selection} inspect={select} hover={hover} index={i}
                citation={first && cite(first, 0, i)} />
              {claims.map(claim => {
                const caveat = claim.status !== "demonstrated" && claim.status !== "asserted";
                if (!expanded && (!caveat || !item.claims.includes(claim))) return null;
                return <div className="claim" key={claim.id} data-status={claim.status}
                  data-linked={edges.some(edge => edge.index === selection?.selectedEdgeIndex && edge.claimId === claim.id)}>
                  <small>{claim.origin} · {claim.status}</small>
                  <p>{claim.text} {expanded && claim.evidence.map((item, n) => cite(item, n, i))}</p>
                </div>;
              })}
              {expanded && item.visual && <div className="claim">
                <small>Visual evidence</small>
                <p>{item.visual.caption} {item.visual.evidence.map((source, n) => cite(source, n, i))}</p>
              </div>}
              {(!!claims.length || item.visual) && <div className="depth">
                <button aria-expanded={expanded} onClick={() => toggle(beat.id)}>
                  {expanded ? "Hide detail" : "Show detail"}
                </button>
              </div>}
            </div>
            {inline && stage(i)}
          </section>;
        })}
      </div>
      {!inline && <div className="companion">
        {stage(preview?.index ?? index)}
        {!state.guidanceSnoozed && <small aria-hidden={!!anchor}>← → Change beat · Select a term or link to inspect its evidence.</small>}
      </div>}
      <div inert={!!anchor} className="rail-slot">
        <ElevationRail prepared={prepared} index={index} jump={jump} />
      </div>
    </div>
    {sketch !== undefined && <SketchCritique key={sketch} edition={summary.id} beat={prepared[sketch].beat.id}
      close={() => setSketch(undefined)} full={items.length >= 3} send={text => {
        stageItem(sketch, text);
        setSketch(undefined);
      }} />}
    {card && <KeepCard items={items} exiting={!!pendingExit.current}
      cancel={() => { pendingExit.current = undefined; setCard(false); }}
      finish={() => {
        setItems([]);
        setCard(false);
        const done = pendingExit.current;
        pendingExit.current = undefined;
        if (done) void leave(done);
      }} />}
    {error && <div role="alert" className="notice">
      {error}
      <button onClick={async () => { if (await position.retry()) exit.current?.(); }}>Retry</button>
      <button onClick={() => (exit.current ?? close)()}>Leave without saving</button>
    </div>}
  </main>
  </ReadingContext.Provider>;
}
