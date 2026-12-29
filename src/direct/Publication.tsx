import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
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

function ElevationRail({prepared, index, jump}: {
  prepared: PreparedBeat[]; index: number; jump: (index: number) => void;
}) {
  const rail = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const current = rail.current?.children[index] as HTMLElement;
    const list = rail.current;
    if (!list || !current) return;
    if (current.offsetTop < list.scrollTop) list.scrollTop = current.offsetTop;
    else if (current.offsetTop + current.offsetHeight > list.scrollTop + list.clientHeight)
      list.scrollTop = current.offsetTop + current.offsetHeight - list.clientHeight;
  }, [index]);
  return <nav className="elevation" aria-label="Beat Map" onKeyDown={event => {
    const keys: Record<string, number> = {ArrowUp:index - 1, ArrowLeft:index - 1, ArrowDown:index + 1,
      ArrowRight:index + 1, Home:0, End:prepared.length - 1};
    if (!Object.prototype.hasOwnProperty.call(keys, event.key)) return;
    event.preventDefault();
    const next = keys[event.key];
    if (!prepared[next]) return;
    jump(next);
    (rail.current?.children[next] as HTMLElement).focus({preventScroll:true});
  }}>
    <div className="map-heading">Beat Map</div>
    <div className="map-list" ref={rail}>
      {prepared.map(({beat}, i) => <button key={beat.id} tabIndex={i === index ? 0 : -1}
        aria-label={"Beat " + (i + 1) + " · " + beat.prose.slice(0, 100)}
        aria-current={index === i ? "step" : undefined} onClick={() => jump(i)}>
        <span><b>{String(i + 1).padStart(2, "0")}</b>{beat.prose.slice(0, 100)}</span>
      </button>)}
    </div>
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
    <blockquote tabIndex={0}><mark>{item.quote}</mark></blockquote>
    {inScope(opening.edition.summary.scope, source, item.page) ?
      <div className="evidence">
        <SourcePage source={source} page={item.page} notes={[]} evidence={item} offset={0} zoom={760} />
      </div> : <p role="alert">Unresolved evidence. This page is outside the edition’s scope.</p>}
  </section>;
}

export function Publication({source, opening, reduce, close}: {
  source: Source; opening: Opening; reduce: boolean; close: () => void;
}) {
  const {edition} = opening;
  const {summary, blueprint} = edition;
  const position = useEditionPosition(opening);
  const {state, latest, update, error} = position;
  const current = usePublicationSnapshot(edition, state);
  const {index, visual, prepared} = current;
  const {ready, pane, jump, sample} = useBeatScroll(opening, position);
  const [tucked, setTucked] = useState(false);
  const [preferences, setPreferences] = useState(false);
  const [voiceActive, setVoiceActive] = useState(false);
  const [showSource, setShowSource] = useState(false);
  const [anchor, setAnchor] = useState<Evidence>();
  const [sketch, setSketch] = useState<number>();
  const inCritique = sketch === index;
  // Persist the one-time hint through the existing edition preference. Only
  // an explicit Restore guidance should show it again.
  const dismissGuidance = useCallback(() => {
    if (!latest.current.guidanceSnoozed) update({guidanceSnoozed: true});
  }, [latest, update]);
  const previousBeat = useRef(index);
  const preferenceButton = useRef<HTMLButtonElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (index !== previousBeat.current) {
      dismissGuidance();
      setShowSource(false);
      previousBeat.current = index;
    }
  }, [index, dismissGuidance]);
  const select = useCallback((i: number, selection: Selection) => {
    if (latest.current.beatId !== prepared[i].beat.id) jump(i);
    setShowSource(false);
    setSketch(undefined);
    update(selection);
  }, [prepared, latest, jump, update]);
  const [preview, setPreview] = useState<{index: number; selection: Selection}>();
  const hover = useCallback((index: number, selection?: Selection) => {
    setPreview(selection ? {index, selection} : undefined);
  }, []);
  useLayoutEffect(() => setPreview(undefined), [index, anchor]);
  useLayoutEffect(() => {
    if (ready) pane.current?.focus({preventScroll: true});
  }, [ready, pane]);
  const origin = useRef<{button: HTMLButtonElement; top: number; range?: Range} | null>(null);
  const [leaving, setLeaving] = useState(false);
  const exit = useRef<(() => void) | undefined>(undefined);

  const [spoken, setSpoken] = useState<string | null>(null);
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
      if (preferences && event.key === "Escape") {
        setPreferences(false);
        preferenceButton.current?.focus();
        return;
      }
      if (!anchor && inCritique && event.key === "Escape") {
        closeSketch();
        return;
      }
      if (anchor && event.key === "Escape") {
        event.preventDefault();
        setAnchor(undefined);
      }
      if (anchor || leaving || event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey ||
          event.target instanceof HTMLSelectElement || event.target instanceof HTMLInputElement ||
          event.target instanceof HTMLTextAreaElement) return;
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        setTucked(false);
        jump(prepared.findIndex(item => item.beat.id === latest.current.beatId) +
          (event.key === "ArrowRight" ? 1 : -1));
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [anchor, leaving, jump, latest, prepared, card, inCritique, preferences]);

  function closeSketch() {
    setSketch(undefined);
    requestAnimationFrame(() => stage.current?.querySelector<HTMLButtonElement>(".figure-head nav button:last-child")
      ?.focus({preventScroll: true}));
  }

  // Keep both the prose and the original stage mounted and inert during
  // verification. Returning must not round-trip through a fractional cursor.
  useLayoutEffect(() => {
    const saved = origin.current;
    if (anchor || !saved || !pane.current) return;
    pane.current.scrollTop = saved.top;
    saved.button.focus({preventScroll:true});
    const selection = window.getSelection();
    if (saved.range && selection && saved.range.startContainer.isConnected) {
      selection.removeAllRanges();
      selection.addRange(saved.range);
    }
    origin.current = null;
  }, [anchor, pane]);

  function cite(item: Evidence, i: number) {
    const label = "View source · p. " + item.page + " · words " + (item.range[0] + 1) + "–" + item.range[1];
    return <button className="citation" key={i} title={label} aria-label={label}
      onMouseDown={event => event.preventDefault()} onClick={event => {
        sample();
        const selection = window.getSelection();
        origin.current = {button: event.currentTarget, top: pane.current!.scrollTop,
          range: selection?.rangeCount ? selection.getRangeAt(0).cloneRange() : undefined};
        setAnchor(item);
      }}>[{item.page}{i ? "·" + (i + 1) : ""}]</button>;
  }
  function toggle(id: string) {
    const ids = latest.current.expandedBeatIds;
    update({expandedBeatIds: ids.includes(id) ? ids.filter(item => item !== id) : [...ids, id]});
  }

  return <ReadingContext.Provider value={current}>
  <main className="publication" data-edition-id={current.edition_id} data-beat-id={current.beat_id}
    aria-busy={!ready} data-reduce={reduce}
    onPointerMove={event => { if (event.clientY <= 52) setTucked(false); }}
    onPointerDownCapture={event => {
      if (!(event.target as Element).closest(".edition-preferences")) setPreferences(false);
    }}
    onClickCapture={event => {
      if (!(event.target as Element).closest(".edition-preferences")) dismissGuidance();
    }}
    onKeyDownCapture={event => {
      if (!(event.target as Element).closest(".edition-preferences") && event.key !== "Tab") dismissGuidance();
    }}>
    <header className="edition-head" inert={leaving || !!anchor} data-tucked={tucked && !voiceActive && !preferences}>
      <button className="glass" autoFocus onClick={() => void requestLeave(close)}>← Desk</button>
      <div className="edition-tools glass">
        <nav aria-label="Beat navigation">
          <button aria-label="Previous beat" disabled={!ready || !index} onClick={() => jump(index - 1)}>←</button>
          <small>{String(index + 1).padStart(2,"0")} / {String(prepared.length).padStart(2,"0")}</small>
          <button aria-label="Next beat" disabled={!ready || index === prepared.length - 1} onClick={() => jump(index + 1)}>→</button>
        </nav>
        <VoiceCapsule edition={summary.id} beat={current.beat_id} prose={visual.beat.prose}
          paused={!ready || leaving || !!anchor || card || inCritique} track={setSpoken} onActive={setVoiceActive} />
        <button className="keep-trigger" disabled={!ready} onClick={() => stageItem(index)}>
          {items.length === 3 ? "Review Keep Card" : items.length ? "Keep · " + items.length : "Keep"}
        </button>
        <div className="edition-preferences" onBlur={event => {
          if (!event.currentTarget.contains(event.relatedTarget)) setPreferences(false);
        }}>
          <button ref={preferenceButton} aria-label="Preferences" aria-expanded={preferences}
            onClick={() => setPreferences(!preferences)}>···</button>
          {preferences && <div className="glass-frame">
            <button disabled={!ready} onClick={() => {
              update({guidanceSnoozed: !state.guidanceSnoozed});
              setPreferences(false);
              preferenceButton.current?.focus();
            }}>{state.guidanceSnoozed ? "Restore guidance" : "Snooze guidance"}</button>
          </div>}
        </div>
      </div>
    </header>
    <div className="edition-activity" inert={!!anchor || leaving}><ActivityPill externalOnly /></div>
    <div className="spread" inert={!ready || leaving}>
      <div className="narrative" ref={pane} tabIndex={anchor ? -1 : 0} aria-label="Edition text"
        inert={!!anchor} data-reading-source={!!anchor} onScroll={() => {
          if (anchor) return;
          const down = sample();
          if (down !== undefined) {
            setTucked(down);
            dismissGuidance();
          }
        }}>
        {prepared.map((item, i) => {
          const {beat, edges} = item;
          const claims = [...new Set([...item.claims, ...edges.map(edge => edge.claim)])];
          const expanded = state.expandedBeatIds.includes(beat.id);
          const active = i === index;
          const first = claims[0]?.evidence[0] ?? item.visual?.evidence[0] ?? item.nodes[0]?.evidence;
          const selection = preview?.index === i ? preview.selection : active ? visual : undefined;
          return <section key={beat.id} data-spoken={beat.id === spoken} aria-label={"Beat " + (i + 1)} aria-current={active ? "step" : undefined}>
            {!i && <header>
              <small>{source.title} · {scopeLabel(summary.scope, source)} · Edition {summary.version}</small>
              <h1>{blueprint.title}</h1>
              {summary.scope.intention && <p>{summary.scope.intention}</p>}
            </header>}
            <div className="beat-body">
              <button className="folio" aria-label={"Go to beat " + (i + 1)}
                onClick={() => jump(i)}>{String(i + 1).padStart(2, "0")}</button>
              <Prose item={item} selected={selection} inspect={select} hover={hover} index={i}
                citation={first && cite(first, 0)} />
              {claims.map(claim => {
                const caveat = claim.status !== "demonstrated" && claim.status !== "asserted";
                if (!expanded && (!caveat || !item.claims.includes(claim))) return null;
                return <div className="claim" key={claim.id} data-status={claim.status}
                  data-linked={edges.some(edge => edge.index === selection?.selectedEdgeIndex && edge.claimId === claim.id)}>
                  <small>{claim.origin} · {claim.status}</small>
                  <p>{claim.text} {expanded && claim.evidence.map((item, n) => cite(item, n))}</p>
                </div>;
              })}
              {expanded && item.visual && <div className="claim">
                <small>Visual evidence</small>
                <p>{item.visual.caption} {item.visual.evidence.map((source, n) => cite(source, n))}</p>
              </div>}
              {(!!claims.length || item.visual) && <div className="depth">
                <button aria-expanded={expanded} onClick={() => toggle(beat.id)}>
                  {expanded ? "Hide detail" : "Show detail"}
                </button>
              </div>}
            </div>
          </section>;
        })}
      </div>
      <div className="companion">
        <div className="stage-content" ref={stage} inert={!!anchor || inCritique} aria-hidden={!!anchor || inCritique}>
          <VisualStage key={current.beat_id} critique={() => setSketch(index)}
            showSource={showSource} changeView={setShowSource} edition={edition} source={source} snapshot={visual}
            inspect={selection => select(index, selection)} hover={selection => hover(index, selection)}
            highlight={preview?.index === index ? preview.selection : visual} cite={cite} />
          {!state.guidanceSnoozed && <small>← → Change beat · Select a term or link to inspect its evidence.</small>}
        </div>
        {sketch !== undefined && <div className="critique-plane" hidden={!inCritique || !!anchor}>
          <SketchCritique key={sketch} edition={summary.id} beat={prepared[sketch].beat.id}
            hasConcepts={!!prepared[sketch].nodes.length} close={closeSketch} full={items.length >= 3} send={text => {
              stageItem(sketch, text);
              setSketch(undefined);
            }} />
        </div>}
        {anchor && <Aperture item={anchor} source={source} opening={opening} index={index}
          dismiss={() => setAnchor(undefined)} />}
      </div>
      <div inert={!!anchor} className="rail-slot">
        <ElevationRail prepared={prepared} index={index} jump={jump} />
      </div>
    </div>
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
