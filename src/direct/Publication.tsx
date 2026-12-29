import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ActivityPill } from "./Activity";
import { useBeatScroll } from "./beatScroll";
import type { Beat, Evidence, Status } from "./editions";
import type { Source } from "./library";
import { ReadingContext, reset, useEditionPosition, usePublicationSnapshot, type Opening,
  type PreparedBeat, type Selection } from "./readingState";
import { scopeLabel } from "./scope";
import { Reader } from "./Reader";
import { Aperture, FigurePlate, VisualStage, firstReference, type DrawerMode, type Reference } from "./VisualStage";
import { KeepCard } from "./KeepCard";
import type { KeptCandidate } from "./kept";
import { VoiceCapsule } from "./VoiceCapsule";
import { SketchCritique } from "./SketchCritique";
import { isWebDemoMode } from "./webDemo";
import { DemoDownload, DemoImportNotice, DemoSavedNotice } from "./demo/DemoMenu";
import { DemoGuide } from "./demo/DemoGuide";
import { completeStep, demoStatus, focusStep, reportKept, setNextDeskView } from "./demo/demoState";
import "./publication.css";

// Preserve the published string. Only exact, unambiguous mentions within the
// beat become controls. No generated HTML, math interpreter or inferred links.
const Prose = memo(function Prose({item, selected, inspect, index, hover, references, cite}: {
  hover: (index: number, selection?: Selection) => void;
  references: Map<number, Reference>; cite: (ref: Reference, key: number) => ReactNode;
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
  function termsIn(value: string) {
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
  // Convert only page numbers backed by this beat. Other bracketed text
  // (including formulae and unrelated bibliography entries) stays intact.
  const remaining = new Map(references);
  function text(value: string) {
    let start = 0;
    for (const match of value.matchAll(/\[(?:p\.\s*)?(\d+)\]/g)) {
      const page = Number(match[1]);
      const ref = references.get(page);
      if (!ref) continue;
      termsIn(value.slice(start, match.index));
      parts.push(cite(ref, parts.length));
      remaining.delete(page);
      start = match.index! + match[0].length;
    }
    termsIn(value.slice(start));
  }
  let at = 0;
  for (const match of beat.prose.matchAll(math)) {
    text(beat.prose.slice(at, match.index));
    parts.push(<span className="notation" key={parts.length}>{match[0]}</span>);
    at = match.index! + match[0].length;
  }
  text(beat.prose.slice(at));
  for (const ref of remaining.values()) parts.push(cite(ref, parts.length));
  return <p className="prose">{parts}</p>;
});

const padded = (value: number) => String(value).padStart(2, "0");

function heading(beat: Beat) {
  for (const key of ["heading", "title"] as const) {
    const value = (beat as Beat & {heading?: string; title?: string})[key];
    if (typeof value === "string" && value.trim()) return value.trim();
  }
}

const splitKey = "graceread.publication.split.v1";
const clampSplit = (value: number) => Math.max(32, Math.min(68, value));

function SplitHandle() {
  const handle = useRef<HTMLDivElement>(null);
  const drag = useRef<{id: number; x: number; start: number; width: number} | null>(null);
  const [percent, setPercent] = useState(() => {
    try {
      const value = Number(sessionStorage.getItem(splitKey) ?? 50);
      return Number.isFinite(value) ? clampSplit(value) : 50;
    } catch { return 50; }
  });

  // Resize only the grid during a drag, without rendering the edition on every move.
  useLayoutEffect(() => {
    const grid = handle.current!.parentElement!;
    grid.style.setProperty("--pub-split-left", "calc((100% - 10px) * " + percent / 100 + ")");
  }, [percent]);

  function commit(value: number) {
    const next = clampSplit(value);
    setPercent(next);
    try { sessionStorage.setItem(splitKey, String(next)); }
    catch { /* The separator still works when session storage is unavailable. */ }
  }

  return <div ref={handle} className="split-handle" role="separator" tabIndex={0}
    aria-label="Resize split panes" aria-orientation="vertical" aria-controls="publication-pane inspection-pane"
    aria-valuemin={32} aria-valuemax={68} aria-valuenow={Math.round(percent)}
    aria-valuetext={Math.round(percent) + "% publication"}
    title="Drag or use arrow keys to resize · Double-click or Enter to reset"
    onKeyDown={event => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight" && event.key !== "Enter") return;
      event.preventDefault();
      event.stopPropagation();
      commit(event.key === "Enter" ? 50 : percent + (event.key === "ArrowLeft" ? -3 : 3));
    }}
    onDoubleClick={() => commit(50)}
    onPointerDown={event => {
      if (event.button !== 0 || drag.current) return;
      const bar = event.currentTarget;
      bar.setPointerCapture(event.pointerId);
      const grid = bar.parentElement!;
      const style = getComputedStyle(grid);
      const width = grid.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - bar.offsetWidth;
      drag.current = {id: event.pointerId, x: event.clientX, start: percent, width};
    }}
    onPointerMove={event => {
      const active = drag.current;
      if (active?.id === event.pointerId)
        setPercent(clampSplit(active.start + (event.clientX - active.x) * 100 / active.width));
    }}
    onPointerUp={event => {
      const active = drag.current;
      if (active?.id !== event.pointerId) return;
      drag.current = null;
      commit(active.start + (event.clientX - active.x) * 100 / active.width);
      event.currentTarget.releasePointerCapture(event.pointerId);
    }}
    onLostPointerCapture={event => {
      if (drag.current?.id !== event.pointerId) return;
      drag.current = null;
      commit(percent);
    }} />;
}

function Contents({prepared, index, jump, open}: {
  open: boolean;
  prepared: PreparedBeat[]; index: number; jump: (index: number) => void;
}) {
  const rail = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const current = rail.current?.children[index + 1] as HTMLElement;
    const list = rail.current;
    if (!list || !current) return;
    if (current.offsetTop < list.scrollTop) list.scrollTop = current.offsetTop;
    else if (current.offsetTop + current.offsetHeight > list.scrollTop + list.clientHeight)
      list.scrollTop = current.offsetTop + current.offsetHeight - list.clientHeight;
    if (open) current.focus({preventScroll:true});
  }, [index, open]);
  return <nav className="contents" id="edition-contents" data-open={open} ref={rail} aria-label="Contents" onKeyDown={event => {
    const focused = Array.from(event.currentTarget.children).indexOf(event.target as Element) - 1;
    const keys: Record<string, number> = {ArrowUp:focused - 1, ArrowLeft:focused - 1, ArrowDown:focused + 1,
      ArrowRight:focused + 1, Home:0, End:prepared.length - 1};
    if (!Object.prototype.hasOwnProperty.call(keys, event.key)) return;
    event.preventDefault();
    const next = keys[event.key];
    if (!prepared[next]) return;
    const button = rail.current?.children[next + 1] as HTMLElement;
    button.focus({preventScroll:true});
    if (open) button.scrollIntoView({block:"nearest"});
    else jump(next);
  }}>
    <div className="eyebrow">Contents</div>
    {prepared.map(({beat}, i) => {
      const label = heading(beat) ?? beat.prose.trim().split(/\s+/, 6).join(" ");
      return <button key={beat.id} tabIndex={i === index ? 0 : -1} title={label}
        aria-current={index === i ? "step" : undefined} onClick={() => jump(i)}>
        <b>{padded(i + 1)}</b><span>{label}</span>
      </button>;
    })}
  </nav>;
}

type PublicationProps = {
  source: Source; opening: Opening; reduce: boolean; close: (input?: File[] | string) => void;
};

export function Publication(props: PublicationProps) {
  const [direct, setDirect] = useState(false);
  return direct ? <Reader source={props.source} close={props.close} /> :
    <EditionReader {...props} openDirect={() => setDirect(true)} />;
}

type Drawer = {mode: DrawerMode; at: number; reference?: Reference};

function EditionReader({source, opening, reduce, close, openDirect}: PublicationProps & {openDirect: () => void}) {
  const demo = isWebDemoMode();
  const {edition} = opening;
  const {summary, blueprint} = edition;
  const position = useEditionPosition(opening);
  const {state, latest, update, error} = position;
  const current = usePublicationSnapshot(edition, state);
  const {index, visual, prepared} = current;
  const {ready, pane, jump, sample} = useBeatScroll(opening, position, reduce);
  const [tucked, setTucked] = useState(false);
  const [preferences, setPreferences] = useState(false);
  const [voiceActive, setVoiceActive] = useState(false);
  const [language, setLanguage] = useState("en-IN");
  const narrate = useRef<HTMLButtonElement>(null);
  const instruments = useRef<HTMLDivElement>(null);
  const [outline, setOutline] = useState(false);
  const [railVisible, setRailVisible] = useState(true);
  const [compact, setCompact] = useState(() => matchMedia("(max-width: 1023px)").matches);
  useEffect(() => {
    const query = matchMedia("(max-width: 1023px)");
    function resize() {
      setCompact(query.matches);
      setOutline(false);
    }
    query.addEventListener("change", resize);
    return () => query.removeEventListener("change", resize);
  }, []);
  const [drawer, setDrawer] = useState<Drawer>();
  const [sketch, setSketch] = useState<number>();
  const panel = useRef<HTMLElement>(null);
  const outlineButton = useRef<HTMLButtonElement>(null);
  const preferenceButton = useRef<HTMLButtonElement>(null);
  const origin = useRef<{button: HTMLButtonElement; top?: number; y: number; range?: Range} | null>(null);
  const [picked, setPicked] = useState<{index: number; selection: Selection}>();
  const [preview, setPreview] = useState<{index: number; selection: Selection}>();
  const dismissGuidance = useCallback(() => {
    if (!latest.current.guidanceSnoozed) update({guidanceSnoozed: true});
  }, [latest, update]);
  const select = useCallback((i: number, selection: Selection) => {
    if (latest.current.beatId === prepared[i].beat.id) update(selection);
    else setPicked({index: i, selection});
    dismissGuidance();
  }, [prepared, latest, update, dismissGuidance]);
  const hover = useCallback((index: number, selection?: Selection) => {
    setPreview(selection ? {index, selection} : undefined);
  }, []);
  function selected(i: number) {
    return index === i ? visual : picked?.index === i ? picked.selection : reset;
  }
  function highlight(i: number) {
    return preview?.index === i ? preview.selection : selected(i);
  }

  useLayoutEffect(() => {
    if (ready) pane.current?.focus({preventScroll: true});
  }, [ready, pane]);
  useLayoutEffect(() => {
    setPreview(undefined);
    setPicked(undefined);
    // Keep a work-in-progress critique attached to its own beat.
    setDrawer(old => old && old.mode !== "critique" ? {mode:old.mode, at:index} : old);
  }, [index]);

  useLayoutEffect(() => {
    if (drawer) {
      panel.current!.scrollTop = 0;
      return;
    }
    const saved = origin.current;
    const view = pane.current;
    if (!saved || !view) return;
    origin.current = null;
    if (saved.top !== undefined) {
      view.scrollTop = saved.top;
      sample(true);
    } else if (saved.button.isConnected && view.contains(saved.button)) {
      view.scrollTop += saved.button.getBoundingClientRect().top - saved.y;
      sample(true);
    }
    (saved.button.isConnected ? saved.button : view).focus({preventScroll:true});
    const selection = window.getSelection();
    if (saved.range && selection && saved.range.startContainer.isConnected) {
      selection.removeAllRanges();
      selection.addRange(saved.range);
    }
  }, [drawer, pane, sample]);

  function inspect(mode: DrawerMode, at: number, button: HTMLButtonElement, reference?: Reference) {
    sample(true);
    if (!panel.current?.contains(button)) {
      const selection = window.getSelection();
      origin.current = {button, top: drawer ? undefined : pane.current?.scrollTop,
        y:button.getBoundingClientRect().top,
        range: selection?.rangeCount ? selection.getRangeAt(0).cloneRange() : undefined};
    }
    if (mode === "critique") setSketch(at);
    setOutline(false);
    setTucked(false);
    setPreview(undefined);
    setDrawer({mode, at, reference: reference ?? (drawer?.at === at ? drawer.reference : undefined)});
    requestAnimationFrame(() => panel.current?.querySelector<HTMLButtonElement>("[aria-pressed=true]")
      ?.focus({preventScroll:true}));
  }

  function dismiss() {
    if (!origin.current) pane.current?.focus({preventScroll:true});
    setDrawer(undefined);
    setSketch(undefined);
    setPreview(undefined);
  }

  function citation(at: number, item: Evidence, status?: Status, key?: number) {
    const label = (demo ? "Open Source Aperture · sample" : "View source") +
      " · p. " + item.page + " · words " + (item.range[0] + 1) + "–" + item.range[1];
    return <button className="citation" key={key ?? label} title={label} aria-label={label}
      onMouseDown={event => event.preventDefault()}
      onClick={event => {
        inspect("source", at, event.currentTarget, {item, status});
        if (demo) completeStep("evidence");
      }}>[p. {item.page}]</button>;
  }
  function toggle(id: string) {
    const ids = latest.current.expandedBeatIds;
    update({expandedBeatIds: ids.includes(id) ? ids.filter(item => item !== id) : [...ids, id]});
  }

  const [leaving, setLeaving] = useState(false);
  const exit = useRef<(() => void) | undefined>(undefined);

  const [spoken, setSpoken] = useState<string | null>(null);
  const [items, setItems] = useState<KeptCandidate[]>([]);
  const [card, setCard] = useState(false);
  const pendingExit = useRef<(() => void) | undefined>(undefined);

  function stageItem(i: number, reconstruction?: string) {
    const {beat} = prepared[i];
    const evidence = firstReference(prepared[i])?.item;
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

  function readDirectly() {
    if (demo && demoStatus().guide?.focus) focusStep("reader");
    openDirect();
  }

  function requestLeave(done: () => void) {
    if (!items.length) return leave(done);
    pendingExit.current = done;
    setCard(true);
  }

  async function leave(done: () => void) {
    if (exit.current) return;
    sample(true);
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
      if (outline && event.key === "Escape") {
        setOutline(false);
        outlineButton.current?.focus();
        return;
      }
      if (drawer && event.key === "Escape") {
        event.preventDefault();
        dismiss();
        return;
      }
      if (leaving || event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey ||
          event.target instanceof HTMLSelectElement || event.target instanceof HTMLInputElement ||
          event.target instanceof HTMLTextAreaElement || panel.current?.contains(event.target as Node)) return;
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        setTucked(false);
        jump(prepared.findIndex(item => item.beat.id === latest.current.beatId) +
          (event.key === "ArrowRight" ? 1 : -1));
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [drawer, leaving, jump, latest, prepared, card, outline, preferences]);

  const sourceLabel = demo ? "Source Aperture" : source.format === "pdf" ? "Source PDF" : "Source";
  const reference = drawer && (drawer.reference ?? firstReference(prepared[drawer.at]));
  const sourceOpen = drawer?.mode === "source";
  function splitSource(button: HTMLButtonElement) {
    if (sourceOpen) dismiss();
    else inspect("source", index, button);
  }
  const popover = !!drawer || compact;
  const showRail = !popover && railVisible;
  return <ReadingContext.Provider value={current}>
  <main className="publication" data-web-demo={demo || undefined} data-edition-id={current.edition_id} data-beat-id={current.beat_id}
    aria-busy={!ready} data-reduce={reduce} data-split={!!drawer} data-rail={showRail}
    onPointerMove={event => { if (event.clientY <= 52) setTucked(false); }}
    onPointerDownCapture={event => {
      const target = event.target as Element;
      if (!target.closest(".edition-preferences")) setPreferences(false);
      if (!target.closest(".contents, .outline-toggle")) setOutline(false);
    }}>
    {demo && <><DemoImportNotice /><DemoSavedNotice /></>}
    {demo && !ready && <div className="waiting" role="status">Opening Interactive Edition…</div>}
    <div className="spread" inert={!ready || leaving}>
      <div className="publication-pane" id="publication-pane">
        <header className="edition-head" data-tucked={!drawer && tucked && !voiceActive && !preferences && !outline}>
          <div className="edition-access">
            <button className="glass" onClick={() => void requestLeave(close)}>← Desk</button>
            <button className="glass outline-toggle" ref={outlineButton}
              aria-controls={showRail || outline ? "edition-contents" : undefined}
              aria-expanded={showRail || outline}
              onClick={() => popover ? setOutline(!outline) : setRailVisible(!railVisible)}>Contents</button>
            {popover && outline && <Contents prepared={prepared} index={index} open jump={i => {
              setOutline(false);
              pane.current?.focus({preventScroll: true});
              jump(i);
            }} />}
          </div>
          <div ref={instruments} className="edition-tools glass">
            <nav aria-label="Beat navigation">
              <button aria-label="Previous beat" disabled={!ready || !index} onClick={() => jump(index - 1)}>←</button>
              <small>{demo && "Beat "}{padded(index + 1)} / {padded(prepared.length)}</small>
              <button aria-label="Next beat" disabled={!ready || index === prepared.length - 1}
                onClick={() => jump(index + 1)}>→</button>
            </nav>
            <VoiceCapsule edition={summary.id} beat={current.beat_id} prose={visual.beat.prose}
              paused={!ready || leaving || card} track={setSpoken} onActive={setVoiceActive}
              trigger={narrate} language={language} changeLanguage={setLanguage} />
            <button disabled={!ready} aria-pressed={sourceOpen} onClick={e => splitSource(e.currentTarget)}>Split Source</button>
            <button disabled={!ready} aria-pressed={drawer?.mode === "critique"}
              onClick={e => inspect("critique", index, e.currentTarget)}>Critique</button>
            <button disabled={!ready} onClick={() => stageItem(index)}>
              {items.length ? "Keep · " + items.length : "Keep"}
            </button>
            <div className="edition-preferences" onBlur={event => {
              if (!event.currentTarget.contains(event.relatedTarget)) setPreferences(false);
            }}>
              <button ref={preferenceButton} aria-label="More options" aria-expanded={preferences}
                onClick={() => setPreferences(!preferences)}>···</button>
              {preferences && <div className="glass-frame">
                <button disabled={!ready} onClick={() => {
                  update({guidanceSnoozed: !state.guidanceSnoozed});
                  setPreferences(false);
                  preferenceButton.current?.focus();
                }}>{state.guidanceSnoozed ? "Restore" : "Snooze"}{demo ? " diagram guidance" : " guidance"}</button>
                <button disabled={!ready} onClick={() => {
                  setPreferences(false);
                  void requestLeave(readDirectly);
                }}>Open in Direct Reader</button>
                {demo && <DemoDownload />}
              </div>}
            </div>
          </div>
          <div className="edition-activity"><ActivityPill onlyActive /></div>
        </header>
        <div className="narrative" ref={pane} tabIndex={0} aria-label="Edition text" onScroll={() => {
          const down = sample();
          if (down === undefined) return;
          setTucked(down);
          // Once the reader moves on, closing the split preserves the new place.
          if (drawer) origin.current = null;
        }}>
          <div className="reading-grid">
            {showRail && <Contents prepared={prepared} index={index} open={false} jump={jump} />}
            <article className="edition-article">
              <header className="paper-hero">
                <div className="eyebrow">{demo ? <>Sample Interactive Edition · {prepared.length} prepared beats</> :
                  <>Edition {summary.version} · {prepared.length} verified beats · {source.format} · {scopeLabel(summary.scope, source)}</>}</div>
                <h1>{blueprint.title || source.title}</h1>
                {summary.scope.intention && <p>{summary.scope.intention}</p>}
                {demo && <div className="demo-start">Each beat connects one idea to a diagram and evidence. Select a page citation to check the source in place.</div>}
                <div className="quick-actions">
                  <button onClick={() => {
                    setTucked(false);
                    if (narrate.current) narrate.current.click();
                    else instruments.current?.querySelector<HTMLButtonElement>(".voice button")?.focus();
                  }}>{demo ? "Narrate this beat" : "Listen (" + language.slice(0,2).toUpperCase() + ")"}</button>
                  <button aria-pressed={sourceOpen} onClick={e => splitSource(e.currentTarget)}>{demo ? "Split Source" : "Split " + sourceLabel}</button>
                  <button onClick={e => inspect("critique", index, e.currentTarget)}>{demo ? "Critique · Test your understanding" : "Test Understanding (Critique)"}</button>
                  <button onClick={() => stageItem(index)}>{demo ? "Keep this beat" : "Keep Takeaways"}</button>
                  {demo && <button onClick={() => void requestLeave(readDirectly)}>Open in Direct Reader</button>}
                </div>
                {demo && <small className="demo-voice-note">Browser voices read one beat in its original text. Voice availability varies. The Linux app offers 11 Sarvam language options.</small>}
              </header>
              {prepared.map((item, i) => {
                const {beat, edges} = item;
                const title = heading(beat);
                const claims = [...new Set([...item.claims, ...edges.map(edge => edge.claim)])];
                const expanded = state.expandedBeatIds.includes(beat.id);
                const quotes = claims.flatMap(claim => claim.evidence.map(evidence => ({claim, evidence})));
                const sources = (item.visual?.evidence ?? []).filter(source => !quotes.some(({evidence}) =>
                  evidence.page === source.page && evidence.range[0] === source.range[0] &&
                  evidence.range[1] === source.range[1]));
                const cited = new Map<number, Reference>();
                for (const {claim, evidence} of quotes) {
                  if (!cited.has(evidence.page)) cited.set(evidence.page, {item:evidence, status:claim.status});
                }
                for (const source of sources) {
                  if (!cited.has(source.page)) cited.set(source.page, {item:source});
                }
                const first = firstReference(item);
                if (!cited.size && first) cited.set(first.item.page, first);
                const count = quotes.length + sources.length;
                return <section className="edition-beat" key={beat.id} data-beat-index={i}
                  data-spoken={beat.id === spoken} aria-label={"Beat " + (i + 1)}
                  aria-current={i === index ? "step" : undefined}>
                  <div className="beat-heading">
                    <button className="folio" aria-label={"Go to beat " + (i + 1)}
                      onClick={() => jump(i)}>{padded(i + 1)}</button>
                    {title && <h2>{title}</h2>}
                  </div>
                  <Prose item={item} selected={selected(i)} inspect={select} hover={hover} index={i}
                    references={cited} cite={(ref,key) => citation(i, ref.item, ref.status, key)} />
                  {!expanded && item.claims.map(claim => claim.status !== "asserted" && claim.status !== "demonstrated" &&
                    <div className="claim" key={claim.id} data-status={claim.status}>
                      <small>{claim.origin} · {claim.status}</small>
                      {claim.text !== beat.prose && <p>{claim.text}</p>}
                    </div>)}
                  <FigurePlate edition={edition} source={source} snapshot={item} highlight={highlight(i)}
                    open={(mode, button, ref) => {
                      inspect(mode, i, button, ref);
                      if (demo && mode === "diagram") completeStep("evidence");
                    }} />
                  {count > 0 && <div className="depth">
                    <button aria-expanded={expanded} onClick={() => toggle(beat.id)}>
                      {expanded ? "−" : "+"} Evidence &amp; source quotes ({count})
                    </button>
                    {expanded && <>
                      {claims.map(claim => <div className="claim" key={claim.id} data-status={claim.status}
                        data-linked={edges.some(edge => edge.index === selected(i).selectedEdgeIndex && edge.claimId === claim.id)}>
                        <small>{claim.origin} · {claim.status}</small>
                        {claim.text !== beat.prose && <p>{claim.text}</p>}
                        {claim.evidence.map((e,n) => <blockquote key={n}>{e.quote} {citation(i, e, claim.status)}</blockquote>)}
                      </div>)}
                      {!!sources.length && <div className="claim">
                        <small>Visual evidence</small>
                        {sources.map((e,n) => <blockquote key={n}>{e.quote} {citation(i, e)}</blockquote>)}
                      </div>}
                    </>}
                  </div>}
                </section>;
              })}
            </article>
          </div>
        </div>
        {demo && <DemoGuide surface="Publication" beat={index + 1} blocked={!ready || leaving || card}
          drawer={!!drawer || preferences || outline}
          navigate={(target, arrived) => void requestLeave(() => {
            arrived();
            if (target === "Reader") openDirect();
            else {
              setNextDeskView(target);
              close();
            }
          })} />}
      </div>
      {drawer && <SplitHandle />}
      {drawer && <aside id="inspection-pane" className="context-panel" ref={panel} aria-label={"Inspect beat " + (drawer.at + 1)}>
        <header className="panel-head">
          <nav aria-label="Inspection mode">
            {(["source", "diagram", "critique"] as const).map(mode => <button key={mode}
              aria-pressed={drawer.mode === mode} onClick={e => inspect(mode, drawer.at, e.currentTarget)}>
              {{source:sourceLabel, diagram:"Diagram", critique:"Critique"}[mode]}
            </button>)}
          </nav>
          <button onClick={dismiss} title="Close (Esc)" aria-keyshortcuts="Escape">× Close</button>
        </header>
        {drawer.mode === "source" && <Aperture key={[drawer.at, reference?.item.page, reference?.item.range].join("-")}
          reference={reference} source={source} edition={edition} index={drawer.at} dismiss={dismiss} />}
        {drawer.mode === "diagram" && <VisualStage key={drawer.at} edition={edition} snapshot={prepared[drawer.at]}
          selection={selected(drawer.at)} highlight={highlight(drawer.at)}
          inspect={selection => {
            select(drawer.at, selection);
            if (demo && (selection.selectedNodeId !== null || selection.selectedEdgeIndex !== null))
              completeStep("evidence");
          }} hover={selection => hover(drawer.at, selection)}
          guidance={!state.guidanceSnoozed} dismissGuidance={dismissGuidance}
          cite={(item, status) => citation(drawer.at, item, status)} />}
        {sketch !== undefined && <div hidden={drawer.mode !== "critique"}>
          <div className="eyebrow">Beat {padded(sketch + 1)}</div>
          <SketchCritique key={sketch} edition={summary.id} snapshot={prepared[sketch]}
            cite={(item,status) => {
              // A critique may carry a shortened quote. Prefer the edition's
              // complete text for the same page and exact half-open range.
              const beat = prepared[sketch];
              const anchors = [...beat.nodes.map(node => node.evidence),
                ...beat.edges.flatMap(edge => edge.claim.evidence)];
              const exact = anchors.find(e => e.page === item.page && e.range[0] === item.range[0] &&
                e.range[1] === item.range[1]);
              return citation(sketch, exact ?? item, status);
            }} full={items.length >= 3}
            send={text => stageItem(sketch, text)} />
        </div>}
      </aside>}
    </div>
    {card && <KeepCard items={items} exiting={!!pendingExit.current}
      cancel={() => { pendingExit.current = undefined; setCard(false); }}
      finish={saved => {
        if (demo && saved) reportKept();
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
