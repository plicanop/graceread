import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { LATEST_RELEASE_FALLBACK_URL, resetWebDemoState, resolveLatestAppImageUrl } from "../webDemo";
import { demoStatus, isDocumentPaste, subscribeDemo } from "./demoState";
import "./demo.css";

export function DemoDownload({versioned = false}: {versioned?: boolean}) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let active = true;
    void resolveLatestAppImageUrl().then(result => { if (active) setUrl(result); });
    return () => { active = false; };
  }, []);
  if (!url) return <span className="demo-download" role="status">Finding Linux release…</span>;
  const version = versioned && url.match(/\/download\/(v[0-9]+\.[0-9]+\.[0-9]+)\//)?.[1];
  return <a className="demo-download" href={url} target="_blank" rel="noreferrer">
    {url === LATEST_RELEASE_FALLBACK_URL ? "View Linux releases ↗" : "Download Linux " + (version ? version + " " : "") + ".AppImage ↓"}
  </a>;
}

export function DemoBoundary() {
  return <div className="demo-boundary">
    <p>Explore the prepared samples here. Open your own documents and compose new Interactive Editions in the Linux app.</p>
    <p>Direct reading uses no AI. The Linux app uses your Sarvam key for AI features and supports 11 narration languages.</p>
    <DemoDownload />
  </div>;
}

export function DemoStorageNotice() {
  const {temporary} = useSyncExternalStore(subscribeDemo, demoStatus);
  return temporary ? <small className="demo-storage" role="status">
    Browser storage is unavailable. Changes may last only until you reload.
  </small> : null;
}

export function DemoSavedNotice() {
  const {temporary, saved, guide} = useSyncExternalStore(subscribeDemo, demoStatus);
  return saved && !(guide?.focus === "kept" && !guide.minimized) ? <div className="demo-receipt glass" role="status">
    <strong>Saved to Kept{temporary && " for this session"}</strong> · Desk → Kept
  </div> : null;
}

export function DemoMenu({showEntry, start}: {showEntry: () => void; start: () => void}) {
  const {guide} = useSyncExternalStore(subscribeDemo, demoStatus);
  const [confirm, setConfirm] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);
  const reset = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (confirm) cancel.current?.focus(); }, [confirm]);
  return <div className="demo-menu">
    <button onClick={showEntry}>About this demo</button>
    <button onClick={start}>{guide ? "Restart Demo" : "Start Interactive Demo →"}</button>
    <DemoDownload />
    <DemoStorageNotice />
    {confirm ? <div className="demo-reset" role="group" aria-label="Confirm reset">
      <strong>Reset this browser demo?</strong>
      <p>Clear demo reading positions, notes, bookmarks, ink, categories and the Kept canvas. Restore the original samples and introduction.</p>
      <div className="row">
        <button ref={cancel} onClick={() => {
          setConfirm(false);
          requestAnimationFrame(() => reset.current?.focus());
        }}>Cancel</button>
        <button className="solid" onClick={resetWebDemoState}>Reset demo data</button>
      </div>
    </div> : <button ref={reset} onClick={() => setConfirm(true)}>Reset demo data…</button>}
  </div>;
}

// Intercept document imports before a reader exits or the browser navigates away.
// Text editing, sketch input and the Excalidraw canvas keep their own paste handling.
export function DemoImportNotice() {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    function explain(event: Event) {
      event.preventDefault();
      event.stopPropagation();
      if (!document.querySelector("dialog[open]")) setVisible(true);
    }
    function key(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") explain(event);
      if (visible && event.key === "Escape" && !document.querySelector("dialog[open]")) {
        event.stopPropagation();
        setVisible(false);
      }
    }
    function drag(event: DragEvent) {
      if (!event.dataTransfer?.types.includes("Files") && !event.dataTransfer?.types.includes("text/uri-list")) return;
      if (event.type === "drop") explain(event);
      else {
        event.preventDefault();
        event.stopPropagation();
      }
    }
    function paste(event: ClipboardEvent) {
      if (isDocumentPaste(event)) explain(event);
    }
    window.addEventListener("keydown", key, true);
    window.addEventListener("dragover", drag, true);
    window.addEventListener("drop", drag, true);
    window.addEventListener("paste", paste, true);
    return () => {
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("dragover", drag, true);
      window.removeEventListener("drop", drag, true);
      window.removeEventListener("paste", paste, true);
    };
  }, [visible]);
  return visible ? <div className="notice demo-import">
    <span role="status">Open your own documents in the Linux app. This demo uses prepared samples.</span>
    <DemoDownload />
    <button onClick={() => setVisible(false)}>Dismiss</button>
  </div> : null;
}
