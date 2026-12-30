import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { isWebDemoMode } from "./webDemo";
import { commitKeepCard, keptSavedNotice, previewKnownGroundDiff, reportKeptSaved,
  subscribeKeptSaved, type KeptCandidate, type KnownGroundDiff } from "./kept";

export function KeptSavedNotice() {
  const saved = useSyncExternalStore(subscribeKeptSaved, keptSavedNotice);
  return saved ? <div className="kept-receipt glass" role="status">
    <strong>Saved to Kept</strong> · Desk → Kept
  </div> : null;
}

export function KeepCard({items, exiting, cancel, finish}: {
  items: KeptCandidate[]; exiting: boolean; cancel: () => void; finish: (saved: boolean) => void;
}) {
  const card = useRef<HTMLDialogElement>(null);
  const [diff, setDiff] = useState<KnownGroundDiff>();
  const [selected, setSelected] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    const dialog = card.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  useEffect(() => {
    let closed = false;
    setError("");
    setDiff(undefined);
    void previewKnownGroundDiff(items).then(result => {
      if (closed) return;
      setDiff(result);
      setSelected(result.entries.filter(({classification: c}) => c === "Added" || "Refined" in c)
        .map(entry => entry.proposed.id));
    }, () => { if (!closed) setError(isWebDemoMode() ? "Could not preview these items." : "Could not preview changes to Known Ground."); });
    return () => { closed = true; };
  }, [items, attempt]);

  async function keep() {
    setBusy(true);
    setError("");
    try {
      await commitKeepCard(items, selected);
      if (!isWebDemoMode()) reportKeptSaved();
      finish(true);
    } catch {
      setError("Could not keep this selection. Review the changes and retry.");
      setBusy(false);
    }
  }

  return <dialog className="glass-frame keep-card" ref={card} aria-label="Keep Card"
    onCancel={e => { e.preventDefault(); if (!busy) cancel(); }}>
    <div className="raised-paper">
      <div className="row">
        <h2>{exiting ? "Keep before leaving?" : "Keep Card"}</h2>
        <button disabled={busy} onClick={cancel} aria-label="Return to publication">×</button>
      </div>
      <p>{isWebDemoMode()
        ? "Selected items are saved to Kept (Desk → Kept) in this browser and recorded in Known Ground. Closing keeps the list for review. Discard clears it."
        : "Selected items are saved to Kept (Desk → Kept) and recorded in Known Ground. Closing keeps the list for review. Discard leaves nothing behind."}</p>
      <small>Known Ground · {items.length} / 3</small>
      {items.length >= 3 && <p role="status">Card full. Save or discard these items before adding another.</p>}
      {!diff && !error && <p role="status">Checking changes…</p>}
      {diff?.entries.map(({proposed, classification}) => {
        const conflict = classification !== "Added" && "ContradictsExisting" in classification
          ? classification.ContradictsExisting : null;
        return <label key={proposed.id}>
          <input type="checkbox" disabled={busy} checked={selected.includes(proposed.id)}
            onChange={e => setSelected(e.target.checked ? [...selected, proposed.id] : selected.filter(id => id !== proposed.id))} />
          <strong>{proposed.title}</strong>
          <span className="badge">{classification === "Added" ? "Added" : conflict ? "Conflict" : "Refined"}</span>
          <small>{proposed.epistemic_status} · {proposed.kind}</small>
          <p>{proposed.body}</p>
          {conflict && <small>Existing {conflict.existing.epistemic_status} · {conflict.existing.body}</small>}
        </label>;
      })}
      {error && <p role="alert">{error} <button onClick={() => setAttempt(a => a + 1)}>Refresh</button></p>}
      <div className="row">
        <button disabled={busy} onClick={() => finish(false)}>Discard</button>
        <button className="solid" disabled={busy || !diff || !selected.length} onClick={keep}>
          {busy ? "Keeping…" : "Keep Selected"}
        </button>
      </div>
    </div>
  </dialog>;
}
