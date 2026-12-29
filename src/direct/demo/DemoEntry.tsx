import { useLayoutEffect, useRef, useState } from "react";
import { getEdition, getEditionState, listEditions } from "../editions";
import type { Source } from "../library";
import { reset } from "../readingState";
import { DemoDownload, DemoStorageNotice } from "./DemoMenu";
import { DEMO_DOCUMENT } from "./demoState";

export async function loadBitcoin(source: Source) {
  const [primary] = await listEditions(source.id);
  const edition = primary && await getEdition(primary.id);
  if (source.id !== DEMO_DOCUMENT || !edition || edition.summary.id !== primary.id ||
      edition.summary.scope.documentId !== source.id || edition.blueprint.schemaVersion !== 1 ||
      !edition.blueprint.beats.length) throw Error();
  const saved = await getEditionState(primary.id);
  const state = {...saved, ...reset, beatId: edition.blueprint.beats[0].id, offset: 0};
  return {edition, state};
}

function PillarIcon({path}: {path: string}) {
  return <svg width="18" height="18" viewBox="0 0 20 20" aria-hidden="true"
    fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
    <path d={path} />
  </svg>;
}

export function DemoEntry({finish}: {finish: (guided: boolean) => void}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [leaving, setLeaving] = useState<boolean | null>(null);

  useLayoutEffect(() => {
    const sheet = dialog.current!;
    sheet.showModal();
    sheet.querySelector<HTMLElement>("h2")?.focus({preventScroll: true});
    return () => sheet.close();
  }, []);

  useLayoutEffect(() => {
    if (leaving === null) return;
    const timer = window.setTimeout(() => finish(leaving), 120);
    return () => window.clearTimeout(timer);
  }, [leaving, finish]);

  return <dialog ref={dialog} className="demo-entry" aria-labelledby="demo-title" data-leaving={leaving !== null}
    onCancel={event => { event.preventDefault(); setLeaving(false); }}>
    <button className="demo-dismiss" aria-label="Dismiss introduction" onClick={() => setLeaving(false)}>×</button>
    <small className="demo-chip">Interactive Product Demo · Browser Preview</small>
    <h2 id="demo-title" tabIndex={-1}>Read dense technical papers like a spatial research studio.</h2>
    <p>GraceRead combines a local-first reader, Sarvam AI Interactive Editions with source-verified diagrams and an Excalidraw knowledge canvas.
      Preview three prepared samples here, or use the Linux AppImage to import PDFs and EPUBs locally and connect to Sarvam for live composition (deepseekv4.1-flash-1214) and 11-language narration (Bulbul v3).</p>
    <dl className="demo-pillars">
      <div>
        <dt><PillarIcon path="M6 3h8v14H6z M3 6H1v8h2 M17 6h2v8h-2" />Desk</dt>
        <dd>Focus on one paper, flip to its neighbors and group active reading by question with custom categories.</dd>
      </div>
      <div>
        <dt><PillarIcon path="M3 3h5v5H3z M12 3h5v5h-5z M3 12h5v5H3z M12 12h5v5h-5z" />Library</dt>
        <dd>Browse PDF, EPUB, Markdown and HTML plates in a private gallery. The desktop app indexes local files in SQLite.</dd>
      </div>
      <div>
        <dt><PillarIcon path="M3 2h10l4 4v12H3z M12 2v5h5 M6 10h8 M6 14h5" />Interactive Editions &amp; Reader</dt>
        <dd>Check a visual beat in Source Aperture with [p. N] or try Sketch Critique. Compare pages with three-column Overview, multi-page pinning and Instant Draw.</dd>
      </div>
      <div>
        <dt><PillarIcon path="M2 3h6v5H2z M12 12h6v5h-6z M8 5h5q2 0 2 2v5 M3 16l4-5 1 3 2-1" />Kept (Excalidraw)</dt>
        <dd>Connect takeaways and sketches on an infinite offline canvas. Use Open source beat ↗ on a saved card to revisit its passage.</dd>
      </div>
    </dl>
    <div className="demo-entry-actions">
      <button className="solid" onClick={() => setLeaving(true)}>Start Interactive Demo →</button>
      <button className="demo-secondary" onClick={() => setLeaving(false)}>Skip to Live Sandbox</button>
      <DemoDownload />
    </div>
    <DemoStorageNotice />
  </dialog>;
}
