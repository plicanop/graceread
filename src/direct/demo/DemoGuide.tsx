import { useRef, useState, useSyncExternalStore } from "react";
import { DemoDownload } from "./DemoMenu";
import { demoStatus, endGuide, focusStep, minimizeGuide, skipStep, steps, subscribeDemo } from "./demoState";

type Props = {
  surface: "Desk" | "Kept" | "Publication" | "Reader";
  blocked: boolean;
  drawer?: boolean;
  beat?: number;
  openEdition?: () => void;
  openKept?: () => void;
  openReader?: () => void;
  backToDesk?: () => void;
};

export function DemoGuide({surface, blocked, drawer, beat, openEdition, openKept, openReader, backToDesk}: Props) {
  const {guide, temporary} = useSyncExternalStore(subscribeDemo, demoStatus);
  const [all, setAll] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLButtonElement>(null);
  if (!guide) return null;

  const {focus, progress, minimized, revisit, announcement} = guide;
  const index = steps.findIndex(step => step.id === focus);
  const active = steps[index];
  const position = active ? index + 1 : steps.length;
  const completed = steps.filter(step => progress[step.id]).length;
  const label = "Guide · " + position + " / " + steps.length;
  const inCanvas = surface === "Kept";
  const inEdition = surface === "Publication";
  const inReader = surface === "Reader";
  let hint: string = active?.hint ?? "";
  let helper: {label: string; go: () => void} | undefined;

  if (focus === "reader" && inReader) {
    hint = "Choose Overview below, or move to the top for Pin Page and Instant Draw. Try one to explore the paper.";
  } else if (focus === "reader" && openReader) {
    if (!inEdition) hint = "Open the Bitcoin paper in Direct Reader to try Overview, multi-page pinning or Instant Draw.";
    helper = {label: "Open Direct Reader →", go: openReader};
  } else if (focus === "keep" && inCanvas) {
    hint = "Select a linked card and choose Open source beat ↗ to return to the idea behind it.";
  } else if (!inEdition && openEdition) {
    helper = {label: "Open Bitcoin Edition →", go: openEdition};
  } else if (!inEdition && backToDesk) {
    helper = {label: "Back to Desk →", go: backToDesk};
  } else if (focus === "edition" && inEdition) {
    hint = "Scroll through the numbered beats to follow the argument alongside its diagrams and evidence.";
  } else if (focus === "evidence" && beat !== 1) {
    hint = "Open a [p. N] citation to check its passage, or choose Inspect diagram ↗ and select a concept or arrow.";
  } else if (focus === "understanding" && beat !== 1) {
    hint = "Click Critique to test your understanding of this beat, or click Narrate to listen.";
  }

  function collapse(value: boolean) {
    setAll(false);
    minimizeGuide(value);
    requestAnimationFrame(() => toggle.current?.focus({preventScroll: true}));
  }

  return <>
    <span className="sr-only" aria-live="polite" aria-atomic="true">{!blocked && announcement}</span>
    <aside className="demo-guide" aria-label="Interactive demo guide" inert={blocked}
      data-tucked={blocked} data-mini={minimized} data-surface={surface}
      onKeyDown={event => {
        if (event.key.startsWith("Arrow")) event.stopPropagation();
        if (event.key !== "Escape" || drawer || minimized) return;
        event.stopPropagation();
        if (all) {
          setAll(false);
          list.current?.focus();
        } else collapse(true);
      }}>
      {minimized ? <button ref={toggle} className="demo-chip" aria-expanded="false"
        onClick={() => collapse(false)}>{label} ▴</button> : <>
        <div className="guide-head">
          <span className="demo-chip">{label}</span>
          <button ref={list} aria-expanded={all} onClick={() => setAll(!all)}>All steps {all ? "▴" : "▾"}</button>
          <button ref={toggle} aria-label="Minimize guide" onClick={() => collapse(true)}>–</button>
          <button aria-label="End guide" onClick={() => { setAll(false); endGuide(); }}>×</button>
        </div>
        <div className="guide-track" aria-hidden="true"><span style={{width: completed / steps.length * 100 + "%"}} /></div>
        {all && <ol aria-label="Guide steps">
          {steps.map(({id, title}, i) => <li key={id}>
            <button aria-current={focus === id ? "step" : undefined} onClick={() => {
              focusStep(id);
              setAll(false);
              list.current?.focus();
            }}>
              <span aria-hidden="true">{progress[id] === "done" ? "✓" : progress[id] === "skipped" ? "–" : i + 1}</span>
              <span className="sr-only">{progress[id] ?? "Pending"} · </span>{title}
            </button>
          </li>)}
        </ol>}
        {active ? <>
          <h2>{active.title}</h2>
          <p>{hint}</p>
          {revisit && <p className="guide-saved">
            <strong>Saved to Kept{temporary && " for this session"}.</strong>{" "}
            {inCanvas ? "Select a card and click Open source beat ↗." : "Open Desk → Kept, select a card, and click Open source beat ↗."}
          </p>}
          <div className="guide-actions">
            <button onClick={() => {
              skipStep();
              if (!demoStatus().guide?.focus) list.current?.focus();
            }}>{progress[active.id] ? "Next step" : "Skip step"}</button>
            {revisit && openKept ? <button onClick={openKept}>Open Kept canvas →</button> :
              helper && <button onClick={helper.go}>{helper.label}</button>}
          </div>
        </> : <>
          <h2>Core workflow complete</h2>
          <p>Bring your own PDFs and 11-language Sarvam AI to the Linux desktop app.</p>
          <div className="guide-finish">
            <DemoDownload />
            <button onClick={() => { setAll(false); endGuide(); }}>Continue exploring</button>
          </div>
        </>}
      </>}
    </aside>
  </>;
}
