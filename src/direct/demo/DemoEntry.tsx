import { useEffect, useRef } from "react";
import { getEdition, getEditionState, listEditions } from "../editions";
import type { Source } from "../library";
import { reset } from "../readingState";
import { DemoDownload, DemoStorageNotice } from "./DemoMenu";
import { DEMO_DOCUMENT } from "./demoState";

export async function loadBitcoin(source: Source, restart: boolean) {
  const [primary] = await listEditions(source.id);
  const edition = primary && await getEdition(primary.id);
  if (source.id !== DEMO_DOCUMENT || !edition || edition.summary.id !== primary.id ||
      edition.summary.scope.documentId !== source.id || edition.blueprint.schemaVersion !== 1 ||
      !edition.blueprint.beats.length) throw Error();
  const saved = await getEditionState(primary.id);
  const state = restart ? {...saved, ...reset, beatId: edition.blueprint.beats[0].id, offset: 0} : saved;
  if (!edition.blueprint.beats.some(beat => beat.id === state.beatId)) throw Error();
  return {edition, state};
}

export function DemoEntry({launch, dismiss, about}: {
  launch: (guided: boolean) => void;
  dismiss: () => void;
  about: boolean;
}) {
  const start = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (about) start.current?.focus({preventScroll: true});
  }, [about]);

  return <section className="demo-entry" aria-labelledby="demo-title">
    <button className="demo-dismiss" aria-label="Dismiss introduction" onClick={dismiss}>×</button>
    <small className="demo-chip">Interactive Browser Demo · Prepared Samples</small>
    <h2 id="demo-title">Understand a paper. Check the evidence. Keep the insight.</h2>
    <p>Explore three prepared technical samples and a six-beat Bitcoin Interactive Edition, or use the Linux AppImage for your own papers and Sarvam AI.</p>
    <div className="demo-entry-actions">
      <button ref={start} className="solid" onClick={() => launch(true)}>Start Guided Demo →</button>
      <button className="demo-secondary" onClick={() => launch(false)}>Open Bitcoin Edition</button>
      <DemoDownload />
    </div>
    <DemoStorageNotice />
  </section>;
}
