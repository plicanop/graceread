import { useEffect, useRef, useState } from "react";
import { getEdition, getEditionState, listEditions } from "../editions";
import type { Source } from "../library";
import { reset, type Opening } from "../readingState";
import { DemoDownload, DemoStorageNotice } from "./DemoMenu";
import { DEMO_DOCUMENT, isGuidedVisit, setGuidedVisit } from "./demoState";

export function DemoStartingPoint() {
  const [guided, setGuided] = useState(isGuidedVisit);
  return <div className="demo-start">
    <span>Each beat connects one idea to a diagram and evidence. Select a page citation to check the source in place.</span>
    {guided && <div>
      <strong>Start with Beat 01.</strong> Inspect the diagram, then open [p. 2]. Try Narrate and use Critique to rebuild the connection. Keep your reconstruction to revisit it from Desk → Kept.
      <button onClick={() => { setGuidedVisit(false); setGuided(false); }}>Dismiss</button>
    </div>}
  </div>;
}

export function DemoEntry({documents, open, dismiss, mode}: {
  documents: Source[];
  open: (source: Source, opening: Opening) => void;
  dismiss: () => void;
  mode: "first" | "about" | "walkthrough";
}) {
  const [guided, setGuided] = useState(mode === "walkthrough");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const start = useRef<HTMLButtonElement>(null);
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    if (mode !== "first") start.current?.focus({preventScroll: true});
    return () => { mounted.current = false; };
  }, [mode]);

  async function enter() {
    setBusy(true);
    setError(false);
    try {
      const source = documents.find(doc => doc.id === DEMO_DOCUMENT);
      if (!source) throw Error();
      const [primary] = await listEditions(source.id);
      const edition = primary && await getEdition(primary.id);
      if (!edition || edition.summary.id !== primary.id || edition.summary.scope.documentId !== source.id ||
          edition.blueprint.schemaVersion !== 1 || !edition.blueprint.beats.length) throw Error();
      const saved = await getEditionState(primary.id);
      const state = guided ? {...saved, ...reset, beatId: edition.blueprint.beats[0].id, offset: 0} : saved;
      if (!edition.blueprint.beats.some(beat => beat.id === state.beatId)) throw Error();
      if (!mounted.current) return;
      setGuidedVisit(guided);
      open(source, {edition, state});
    } catch {
      if (mounted.current) {
        setBusy(false);
        setError(true);
      }
    }
  }

  return <section className="demo-entry" aria-labelledby="demo-title">
    <button className="demo-dismiss" aria-label="Dismiss introduction" onClick={dismiss}>×</button>
    <small>Interactive browser demo</small>
    <h2 id="demo-title">Understand a paper. Check the evidence. Keep the insight.</h2>
    <p>GraceRead connects explanations and diagrams to the passages behind them. Try three reconstructed samples, including a six-part Bitcoin Interactive Edition. Use the Linux app for your own papers and Sarvam AI.</p>
    <div className="demo-entry-actions">
      <button ref={start} className="solid" disabled={busy} onClick={() => void enter()}>
        {busy ? "Opening edition…" : error ? "Retry opening Bitcoin" : "Open Bitcoin Interactive Edition"}
      </button>
      <button onClick={dismiss}>Explore Desk</button>
      <label><input type="checkbox" checked={guided} disabled={busy}
        onChange={event => setGuided(event.target.checked)} /> Guide me through the experience</label>
      <DemoDownload />
    </div>
    {error && <p role="alert">The prepared edition could not open. Retry or read a sample directly from Desk.</p>}
    <DemoStorageNotice />
  </section>;
}
