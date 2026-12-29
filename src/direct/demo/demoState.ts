export const DEMO_DOCUMENT = "doc-bitcoin";
export const DEMO_EXAMPLE = "kept-bitcoin-pow-1";
export const DEMO_ENTRY_KEY = "graceread.webdemo.entry.v1";

let dismissed = false;

export function isDocumentPaste(event: ClipboardEvent) {
  if (event.defaultPrevented || (event.target instanceof Element &&
      event.target.closest("input, textarea, [contenteditable]"))) return false;
  const data = event.clipboardData;
  return !!data && (data.files.length > 0 || /^https?:\/\//i.test(data.getData("text/plain").trim()));
}

export function showEntryOnVisit() {
  if (dismissed) return false;
  try { return localStorage.getItem(DEMO_ENTRY_KEY) !== "dismissed"; }
  catch { return true; }
}

export function dismissEntry() {
  dismissed = true;
  try { localStorage.setItem(DEMO_ENTRY_KEY, "dismissed"); }
  catch { reportTemporaryStorage(); }
}

export const steps = [
  {id: "edition", title: "Explore an Interactive Edition",
    hint: "Open the prepared Bitcoin Interactive Edition to read a paper broken into grounded visual beats."},
  {id: "evidence", title: "Inspect Diagram & Verify Source Aperture",
    hint: "Click [p. 2] to inspect the supporting passage in Source Aperture, or open Inspect diagram ↗ and select a concept or arrow."},
  {id: "understanding", title: "Test Understanding (Critique or Narrate)",
    hint: "Click Critique to test your mental model against Beat 01’s concepts, or click Narrate to listen."},
  {id: "keep", title: "Keep an Insight & Return to Source",
    hint: "Click Keep to stage a takeaway for your Excalidraw canvas."},
  {id: "reader", title: "Try the Technical Direct Reader",
    hint: "Choose Open in Direct Reader in the paper header or ··· to try 3-column Overview, multi-page pinning or Instant Draw."},
] as const;

type Step = typeof steps[number]["id"];
type Guide = {
  focus: Step | null;
  progress: Partial<Record<Step, "done" | "skipped">>;
  minimized: boolean;
  revisit: boolean;
  announcement: string;
};

// The guide follows the visitor between surfaces without writing to reading state.
export function startGuide() {
  update({guide: {focus: "edition", progress: {}, minimized: false, revisit: false, announcement: ""}});
}

export function endGuide() {
  update({guide: null});
}

export function minimizeGuide(minimized: boolean) {
  if (status.guide) update({guide: {...status.guide, minimized}});
}

export function focusStep(focus: Step) {
  if (status.guide) update({guide: {...status.guide, focus, revisit: false}});
}

function advance(id: Step, skip: boolean, revisit = false) {
  const guide = status.guide;
  if (!guide) return;
  const done = guide.progress[id] === "done";
  // Repeated events leave a manually chosen step alone. Following a kept link clears the save cue.
  if (done && id !== guide.focus && !revisit && !(id === "keep" && guide.revisit)) return;
  const progress = {...guide.progress};
  if (!done) progress[id] = skip ? "skipped" : "done";
  const focus = steps.find(step => !progress[step.id])?.id ?? null;
  const title = steps.find(step => step.id === id)?.title;
  const announcement = !focus ? "Core workflow complete." :
    done ? guide.announcement : title + (skip ? " skipped." : " complete.");
  update({guide: {...guide, progress, focus, revisit, announcement}});
}

export function completeStep(id: Step) {
  advance(id, false);
}

export function skipStep() {
  if (status.guide?.focus) advance(status.guide.focus, true);
}

// Only set this after Publication has flushed its position and approved leaving.
let nextView: "Desk" | "Kept" = "Desk";
export function nextDeskView() { return nextView; }
export function setNextDeskView(view: "Desk" | "Kept") { nextView = view; }

// A commit can also close the publication. Keep its receipt across the surface change.
const listeners = new Set<() => void>();
let status = {temporary: false, saved: false, guide: null as Guide | null};
let receiptTimer: number | undefined;

export function subscribeDemo(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

export function demoStatus() {
  return status;
}

function update(patch: Partial<typeof status>) {
  status = {...status, ...patch};
  listeners.forEach(listener => listener());
}

export function reportTemporaryStorage() {
  if (!status.temporary) update({temporary: true});
}

export function reportKept() {
  window.clearTimeout(receiptTimer);
  advance("keep", false, true);
  update({saved: true});
  receiptTimer = window.setTimeout(() => update({saved: false}), 6500);
}
