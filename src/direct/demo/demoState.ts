import type { Source } from "../library";

export const DEMO_DOCUMENT = "doc-bitcoin";
export const DEMO_EXAMPLE = "kept-bitcoin-pow-1";
export const DEMO_ENTRY_KEY = "graceread.webdemo.entry.v1";

export function carouselCaption(source: Source) {
  if (source.id === DEMO_DOCUMENT) return {
    badge: "Interactive Edition · Composed Paper",
    text: "Beat-by-beat visual edition with concept diagrams, clickable [p. N] Source Aperture citations, Narration & Sketch Critique.",
  };
  if (source.format === "pdf" && source.pageCount > 1) return {
    badge: "Multi-Page Research Paper · PDF",
    text: source.pageCount + "-page technical PDF built to test 3-column Overview, side-by-side Page Pinning & full-screen Instant Draw.",
  };
  if (source.id === "doc-backprop") return {
    badge: "Reflowable Technical Essay",
    text: "Single-flow long-form technical article showing GraceRead handles web essays alongside multi-page PDFs.",
  };
}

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
  {
    id: "desk", surface: "Desk", badge: "Desk", title: "Desk — Spatial Focus & Research Triage",
    why: "Bring one paper into focus while keeping its neighbors within reach. The demo includes 3 prepared resource types: an Interactive Edition (Bitcoin), a 10-page Research Paper PDF (HarnessKG), and a Reflowable Technical Essay (Backpropagation). Create a category for each research question so you can pick up a thread without reopening a dozen PDF tabs.",
    hint: "Click a neighboring plate to move between the Interactive Edition, the HarnessKG PDF and the Backpropagation essay, or use Customize to group papers and ↑ / ↓ to switch categories. Then open Library.",
  },
  {
    id: "library", surface: "Library", badge: "Library", title: "Library — A Local-First Visual Archive",
    why: "On Linux, your PDFs, EPUBs, Markdown and HTML stay on disk with a private SQLite index and Poppler previews for PDFs. The demo Library holds the same 3 prepared resource types: Bitcoin (Interactive Edition), HarnessKG (10-page PDF), and Backpropagation (reflowable essay). Search and read offline without uploading your library or paying a subscription.",
    hint: "Scan the plates, search for “HarnessKG” or “Bitcoin”, filter by PDF, then open the HarnessKG 10-page PDF or the Bitcoin Interactive Edition.",
  },
  {
    id: "evidence", surface: "Publication", badge: "Edition", title: "Interactive Edition & Source Aperture",
    why: "With your permission, the Linux app uses Sarvam Token Factory (deepseekv4.1-flash-1214) to turn a paper into visual beats. Rust checks the evidence against the source and prunes unsupported claims before publication.",
    hint: "In Beat 01, click [p. 2] to check the passage without losing your place, or choose Inspect diagram ↗ to explore the links.",
  },
  {
    id: "understanding", surface: "Publication", badge: "Recall", title: "Multilingual Narration & 3-Step Sketch Critique",
    why: "On Linux, Sarvam Bulbul v3 narrates in 11 languages, including Indian English, Hindi and Tamil, with Alt+V to interrupt and speak. Sketch Critique compares the links you recall with the edition’s diagram while keeping the original intact.",
    hint: "Click Critique to connect two concepts in Your Sketch, then compare Critique Overlay and Clean Reconstruction. Or click Narrate for browser speech.",
  },
  {
    id: "keep", surface: "Publication", badge: "Keep", title: "Keep Card — Choose Up to 3 Takeaways",
    why: "A Keep Card holds at most three ideas so you pause to decide what deserves a second look. Only the takeaways you select join your long-term notes on the canvas.",
    hint: "Click Keep, review the staged takeaway and check the ideas you want. Choose Keep Selected to save them to Kept.",
  },
  {
    id: "kept", surface: "Kept", badge: "Kept", title: "Kept — An Excalidraw Canvas with Sources",
    why: "Arrange diagrams, freehand thoughts and takeaways from different papers on one offline, infinite canvas. Each projected card retains its source beat and page so you can revisit the evidence months later.",
    hint: "Select your card or the Proof-of-Work example, then click Open source beat ↗ to return to Bitcoin. Linked items also lists each card.",
  },
  {
    id: "reader", surface: "Reader", badge: "Reader", title: "Direct Reader — Compare Pages Side by Side",
    why: "Read directly without AI calls or credits, even before composing an edition. Open HarnessKG or Bitcoin from Library, keep a figure in view while checking an equation several pages away, or sketch a derivation on the page.",
    hint: "Open HarnessKG from Library to try its 10-page PDF: use Overview for a three-column map on wide screens, Pin Page on two different pages, or draw with Instant Draw and click Done.",
  },
] as const;

export type Stop = typeof steps[number];
export type Surface = Stop["surface"];
export type Navigate = (surface: Surface, arrived: () => void) => void;
type Step = Stop["id"];
type Guide = {
  focus: Step | null;
  progress: Partial<Record<Step, "done" | "skipped">>;
  minimized: boolean;
  announcement: string;
};

export function startGuide() {
  update({guide: {focus: "desk", progress: {}, minimized: false, announcement: "Demo started. Desk."}});
}

export function endGuide() {
  update({guide: null});
}

export function minimizeGuide(minimized: boolean) {
  if (status.guide) update({guide: {...status.guide, minimized}});
}

export function focusStep(focus: Step) {
  if (status.guide) update({guide: {...status.guide, focus}});
}

// Follow the visitor forward, wrapping around to unfinished stops after a jump.
export function following(guide: Guide, id: Step) {
  const i = steps.findIndex(step => step.id === id);
  return [...steps.slice(i + 1), ...steps.slice(0, i)].find(step => !guide.progress[step.id]);
}

export function advance(id: Step, skipped = false) {
  const guide = status.guide;
  if (!guide || (guide.progress[id] === "done" && guide.focus !== id)) return;
  const progress = {...guide.progress};
  if (!skipped || !progress[id]) progress[id] = skipped ? "skipped" : "done";
  const focus = following(guide, id)?.id ?? null;
  const title = steps.find(step => step.id === id)?.title;
  const announcement = !focus ? "Demo complete." : title + (skipped ? " skipped." : " complete.");
  update({guide: {...guide, progress, focus, announcement}});
}

export function completeStep(id: Step) { advance(id); }

// A surface change is only queued after the current workspace releases its save guard.
let nextView: Exclude<Surface, "Reader"> = "Desk";
export function nextDeskView() { return nextView; }
export function setNextDeskView(view: typeof nextView) { nextView = view; }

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
  completeStep("keep");
  update({saved: true});
  receiptTimer = window.setTimeout(() => update({saved: false}), 6500);
}
