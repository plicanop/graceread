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
    <small className="demo-chip">Interactive Browser Demo</small>
    <h2 id="demo-title" tabIndex={-1}>Read technical papers like a research studio.</h2>
    <p>Explore 3 prepared samples right here—bring your own PDFs and live Sarvam AI in the Linux AppImage.</p>
    <ul className="demo-features" aria-label="Included in the preview">
      <li>Interactive Editions</li>
      <li>Direct PDF Reader</li>
      <li>Excalidraw Kept</li>
    </ul>
    <div className="demo-entry-actions">
      <button className="solid" onClick={() => setLeaving(true)}>Start Interactive Demo →</button>
      <button className="demo-secondary" onClick={() => setLeaving(false)}>Explore Sandbox</button>
    </div>
    <DemoDownload />
    <DemoStorageNotice />
  </dialog>;
}
