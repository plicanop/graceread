import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { DemoDownload } from "./DemoMenu";
import { advance, demoStatus, endGuide, focusStep, following, minimizeGuide, startGuide,
  steps, subscribeDemo, type Navigate, type Stop, type Surface } from "./demoState";

type Props = {
  surface: Surface;
  blocked: boolean;
  drawer?: boolean;
  beat?: number;
  navigate: Navigate;
};

const destinations: Record<Surface, string> = {
  Desk: "Open Desk", Library: "Open Library", Publication: "Open Bitcoin Edition",
  Kept: "Open Kept Canvas", Reader: "Open Direct Reader",
};

function instruction(stop: Stop, surface: Surface, beat?: number) {
  if (surface !== stop.surface) {
    switch (stop.surface) {
      case "Desk": return "Open Desk to bring a neighboring paper into focus.";
      case "Library": return "Open Library to see all three prepared resource types together — Bitcoin Interactive Edition, HarnessKG 10-page PDF and Backpropagation essay — and filter the gallery.";
      case "Publication": return "Open the prepared Bitcoin Interactive Edition to try this on Beat 01.";
      case "Kept": return "Open Kept and select your saved card or the Proof-of-Work example to follow its source link.";
      case "Reader": return "Open Direct Reader below, or open HarnessKG from Library to try the 10-page PDF page tools.";
    }
  }
  if (stop.id === "evidence" && beat !== 1)
    return "Click a [p. N] citation to inspect the supporting passage, or choose Inspect diagram ↗ to explore this beat.";
  if (stop.id === "understanding" && beat === 1)
    return "Click Critique and connect two Beat 01 concepts in Your Sketch. Compare Critique Overlay and Clean Reconstruction, or try Narrate with browser speech.";
  return stop.hint;
}

export function DemoGuide({surface, blocked, drawer, beat, navigate}: Props) {
  const {guide, temporary, saved} = useSyncExternalStore(subscribeDemo, demoStatus);
  const [all, setAll] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (blocked || !guide) setAll(false); }, [blocked, guide]);
  if (!guide) return null;

  const {focus, progress, minimized, announcement} = guide;
  const active = steps.find(step => step.id === focus);
  const next = active && following(guide, active.id);
  const position = active ? steps.indexOf(active) + 1 : steps.length;
  const here = active?.surface === surface;
  const destination = here ? next : active;
  const label = !destination ? "Finish demo" : destination.surface === surface
    ? "Next stop" : destinations[destination.surface];

  function move(target: Surface, arrived: () => void) {
    setAll(false);
    if (target === surface) {
      arrived();
      list.current?.focus({preventScroll: true});
    } else navigate(target, arrived);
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
        onClick={() => collapse(false)}>Demo · {position}/{steps.length} ▴</button> : <>
        <div className="guide-head">
          <span className="demo-chip">0{position} / 0{steps.length} · {active?.badge ?? "Done"}</span>
          <button ref={list} aria-expanded={all} onClick={() => setAll(!all)}>All 7 stops {all ? "▴" : "▾"}</button>
          <button ref={toggle} aria-label="Minimize demo" onClick={() => collapse(true)}>–</button>
          <button aria-label="Close demo" onClick={endGuide}>×</button>
        </div>
        <div className="guide-track" aria-hidden="true"><span style={{width: position / steps.length * 100 + "%"}} /></div>
        {all ? <ol aria-label="Demo stops">
          {steps.map(({id, title, surface: target}, i) => <li key={id}>
            <button aria-current={focus === id ? "step" : undefined}
              onClick={() => move(target, () => focusStep(id))}>
              <span aria-hidden="true">{progress[id] === "done" ? "✓" : progress[id] === "skipped" ? "–" : i + 1}</span>
              <span className="sr-only">{progress[id] ?? "Pending"} · </span>{title}
            </button>
          </li>)}
        </ol> : active ? <>
          <h2>{active.title}</h2>
          <p>{active.why}</p>
          <div className="guide-try">
            <strong>{saved && active.id === "kept" ? "Saved to Kept" + (temporary ? " for this session" : "") : "Try it right now"}</strong>
            <p>{instruction(active, surface, beat)}</p>
          </div>
          <div className="guide-actions">
            {!here && <button onClick={() => advance(active.id, true)}>Skip stop</button>}
            <button className="solid" onClick={() => move(destination?.surface ?? surface, () => {
              if (!here) return;
              // Opening a paper from the gallery is itself a Library action.
              if (active.id === "library" && destination?.surface === "Publication") advance("library");
              else advance(active.id, true);
            })}>{label} →</button>
          </div>
        </> : <>
          <h2>From paper to workspace</h2>
          <p>The seven stops connect your reading queue and archive to source-linked editions, critique, Kept and Direct Reader. Bring your own papers and Sarvam key to the Linux app.</p>
          <div className="guide-finish">
            <DemoDownload versioned />
            <button onClick={() => move("Desk", startGuide)}>Restart Demo</button>
            <button onClick={endGuide}>Continue Exploring</button>
          </div>
        </>}
      </>}
    </aside>
  </>;
}
