export const DEMO_DOCUMENT = "doc-bitcoin";
export const DEMO_EXAMPLE = "kept-bitcoin-pow-1";
export const DEMO_ENTRY_KEY = "graceread.webdemo.entry.v1";

let dismissed = false;
let guided = false;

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

// Walkthrough intent lasts only for this visit. It never changes edition guidance.
export function setGuidedVisit(value: boolean) {
  guided = value;
}

export function isGuidedVisit() {
  return guided;
}

// A commit can also close the publication. Keep its receipt across the surface change.
const listeners = new Set<() => void>();
let status = {temporary: false, saved: false};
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
  update({saved: true});
  receiptTimer = window.setTimeout(() => update({saved: false}), 6500);
}
