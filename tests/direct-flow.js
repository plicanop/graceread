// Served only by the isolated desktop test, never bundled into the application.
const { saved, restart, idle, identifier } = window.directTest;
if (window.directTest.preview) previewBridge();
const invoke = window.__TAURI_INTERNALS__.invoke;
const $ = (s) => document.querySelector(s);
const buttons = () => Array.from(document.querySelectorAll("button"));
const button = (name) =>
  buttons().find(
    (b) => b.innerText.trim() === name || b.getAttribute("aria-label") === name,
  );
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function check(value, message) {
  if (!value) throw Error(message);
}
async function until(test, label, attempts = 120) {
  for (let n = 0; n < attempts; n++) {
    if (test()) return;
    await sleep(60);
  }
  throw Error(
    "Timed out at " + label + " " + ($("[role=alert]")?.innerText || ""),
  );
}
async function click(name) {
  await until(() => button(name) && !button(name).disabled, name);
  button(name).click();
  await sleep(70);
}
function type(selector, text) {
  const el = $(selector);
  const type =
    el.localName === "input" ? HTMLInputElement : HTMLTextAreaElement;
  Object.getOwnPropertyDescriptor(type.prototype, "value").set.call(el, text);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}
async function page(n) {
  await until(
    () =>
      $(".pager input")?.value === String(n) &&
      $(".sheet img")?.naturalWidth &&
      $(".sheet").style.visibility === "visible",
    "page " + n,
  );
  await sleep(120);
}
async function upload(path, name, drop = false) {
  const blob = await (await fetch(path)).blob();
  const transfer = new DataTransfer();
  transfer.items.add(new File([blob], name, { type: path === "/sample" ? "application/pdf" : "" }));
  if (drop)
    $(".desk").dispatchEvent(
      new DragEvent("drop", {
        dataTransfer: transfer,
        bubbles: true,
        cancelable: true,
      }),
    );
  else {
    const input = $("input[type=file]");
    input.files = transfer.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }
  await until(() => $(".drawer button.solid:not(:disabled)"), "local import");
  await click("Read Directly (Local)");
  await until(() => $(".reader, .queue [role=alert]") || button("Open locally"), "import result");
  if (button("Open locally")) await click("Open locally");
}

async function headquarters() {
  await until(() => $(".canvas > .empty") || $(".plate"), "headquarters");
  const input = $("input[type=file]");
  check(input.accept === ".pdf,.epub,.md,.markdown,.html,.htm", "chooser filters");
  if (!restart) {
    await click("+ Add");
    type("input[type=url]", "https://example.invalid/article");
    await until(() => $(".drawer").innerText.includes("URL fetching"), "offline guidance");
    check(button("Read Directly (Local)").disabled && button("Compose Edition").disabled, "URL action");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await click("Kept");
    check($(".kept-stage h1").innerText === "Kept", "empty Kept");
    await click("Desk");
    for (const [path, ext] of [["sample","pdf"], ["epub","epub"], ["markdown","md"],
      ["markdown","markdown"], ["html","html"], ["html","htm"]]) {
      for (const drop of [false, true]) {
        await upload("/" + path, "work." + ext, drop);
        await until(() => $(".reader"), "reader handoff " + ext);
        await click("← Desk");
        await until(() => $(".plate") && !$(".notice"), "return to Desk");
      }
    }
  }
  const docs = await invoke("list_documents");
  check(docs.map(d => d.format).sort().join() === "epub,html,markdown,pdf", "deduplicated formats");
  check(docs.every(d => !d.origin && d.eligibility), "private metadata");
  check(document.querySelectorAll(".peek .plate, .archive .plate").length === 3, "archive");
  await click("Library");
  check(document.querySelectorAll(".archive .plate").length === 4, "library");
  $(".plate").focus();
  await sleep(320);
  check(getComputedStyle($(".plate-meta")).opacity === "1", "focus reveal");
  check(!$(".plate-meta").textContent.match(/undefined|null/), "missing metadata");
  await click("Settings");
  $(".drawer input").click();
  await until(() => $(".opaque"), "solid controls");
}

async function returnDesk() {
  await click("← Desk");
  await until(() => $(".plate") && !$(".notice"), "desk refreshed");
  await until(() => document.activeElement.matches(".plate"), "plate focus return");
}

async function protectDraft() {
  const input = $(".reader input[type=file]");
  check(input.disabled && button("← Desk").disabled, "draft controls");
  const key = new KeyboardEvent("keydown", { key:"o", ctrlKey:true, cancelable:true });
  window.dispatchEvent(key);
  check(key.defaultPrevented, "Ctrl+O escaped draft");
  const dataTransfer = new DataTransfer();
  dataTransfer.items.add(new File(["# Lost"], "lost.md"));
  input.files = dataTransfer.files;
  input.dispatchEvent(new Event("change", { bubbles:true }));
  $(".reader").dispatchEvent(new DragEvent("drop", { dataTransfer, bubbles:true, cancelable:true }));
  const paste = new Event("paste", { bubbles:true, cancelable:true });
  const clipboardData = new DataTransfer();
  clipboardData.setData("text/plain", "https://example.invalid");
  Object.defineProperty(paste, "clipboardData", { value:clipboardData });
  $(".reader").dispatchEvent(paste);
  await sleep(80);
  check($("dialog textarea")?.value === "Preserve this draft", "draft lost on import");
}

async function linearSources(pdf) {
  await returnDesk();
  const meta = $(".focal .plate-meta");
  await until(() => $(".focal .work:focus-within") && getComputedStyle(meta).opacity === "1",
    "keyboard metadata");
  // Synthetic mouse events cannot set :hover. Verify both selectors share
  // the same live rule, then exercise the exact declaration via focus.
  const rules = Array.from(document.styleSheets).flatMap(s => Array.from(s.cssRules));
  check(rules.some(r => r.selectorText?.includes(".plate-meta") &&
    r.selectorText.includes(":hover") && r.selectorText.includes(":focus-within") &&
    r.style.opacity === "1"), "metadata pointer/keyboard parity");
  await click("Settings");
  $(".drawer input").click();
  document.querySelectorAll(".drawer input")[1].click();
  await click("Close");
  await sleep(300);
  check($(".reduce") &&
    getComputedStyle(meta).transitionDuration === "0.12s" &&
    getComputedStyle(meta).transform === "none", "reduced motion");
  check(getComputedStyle($(".glass")).backgroundColor === "rgba(245, 242, 235, 0.94)", "solid fallback");
  window.linear = true;
  for (const [path, ext] of [["epub","epub"],["markdown","md"],["html","htm"],["olah","html"],["hostile","html"]]) {
    if (!restart) await upload("/" + path, path + "." + ext);
    else {
      const bytes = await (await fetch("/" + path)).arrayBuffer();
      const digest = new Uint8Array(await crypto.subtle.digest("SHA-256",bytes));
      const id = Array.from(digest, n => n.toString(16).padStart(2,"0")).join("");
      await click("Library");
      $('[data-id="' + id + '"]').click();
    }
    await until(() => $(".flow"), "flow " + path);
    if (restart && path === "olah") {
      const viewport = $(".viewport");
      check(Math.abs(viewport.scrollTop / (viewport.scrollHeight - viewport.clientHeight) - 0.4) < 0.005, "essay scroll restoration");
    }
    check(!$(".scan, .flow img, .sheet, .flow script") && !window.injected, "unsafe flow");
    check($(".linear summary").innerText.includes("flattened"), "layout warning");
    if (path === "olah") check($(".limitation")?.innerText.includes("MathJax"), "asset warning");
    if (path === "hostile") {
      check($(".flow").textContent.trim() === "Safe.", "hostile snapshot");
      await returnDesk();
      continue;
    }
    const doc = (await invoke("list_documents")).find(d => d.title === $(".reader h1").textContent);
    const {words} = await invoke("read_page", {id:doc.id,page:1});
    const spans = Array.from(document.querySelectorAll(".flow span"));
    check(words.map(w => w.text).join(" ") === $(".flow").textContent, "token order");
    const start = words.findIndex((w,i) => i > (path === "olah" ? 900 : 1) && /[.,]$/.test(w.text));
    check(start > 0 && start+3 < words.length, "punctuated range " + path);
    const quote = words.slice(start,start+3).map(w => w.text).join(" ");
    function painted(kind) {
      return Array.from(document.querySelectorAll(".flow ." + kind),s => s.textContent).join(" ") === quote &&
        $(".flow ." + kind)?.dataset.word === String(start);
    }
    if (!restart) {
      const sel = getSelection();
      // Backward selection from the next token boundary through the preceding space.
      sel.setBaseAndExtent(spans[start+3].firstChild,0,spans[start].previousSibling,0);
      check(sel.toString().trim() === quote, "browser range");
      spans[start].dispatchEvent(new MouseEvent("mouseup",{bubbles:true}));
      await click("Annotate");
      type("dialog textarea","Preserve this draft");
      await protectDraft();
      await click("Save");
      await until(() => painted("marked"), "exact highlight");
    } else {
      await until(() => painted("marked"), "restored highlight");
      await click("Notes · 1");
    }
    await until(() => $(".note q")?.textContent === quote, "exact quote");
    const [note] = await invoke("list_notes",{id:doc.id});
    check(note.anchor.range.join() === [start,start+3].join(), "half-open indices");
    $(".note button").click();
    await until(() => painted("match"), "note jump");
    if (restart) {
      await click("Edit");
      type("dialog textarea","Edited");
      await click("Save");
      await until(() => ! $("dialog") && $(".note")?.textContent.includes("Edited"),"edit");
      await click("Edit");
      await click("Delete");
      await click("Confirm delete");
      await until(() => !$("dialog, .note, .marked"), "delete");
    }
    await click("Close panel");
    check(document.activeElement.textContent.includes("Notes"),"panel focus return");
    $(".viewport").scrollTop = 0;
    window.dispatchEvent(new KeyboardEvent("keydown",{key:"f",ctrlKey:true}));
    await until(() => $(".find input"),"find");
    type(".find input",quote);
    await sleep(60);
    $(".find").requestSubmit();
    await until(() => painted("match"),"search range " + path);
    const rect = $(".match").getBoundingClientRect();
    check(rect.top > 0 && rect.bottom < innerHeight,"search scroll");
    if (!restart && path === "olah") {
      await click("Close panel");
      const viewport = $(".viewport");
      viewport.scrollTop = (viewport.scrollHeight - viewport.clientHeight) * 0.4;
      await sleep(150);
    }
    await returnDesk();
  }
  window.linear = false;
  if (!restart) {
    await click("Library");
    const markdown = (await invoke("list_documents")).find(doc => doc.format === "markdown");
    const plate = $('[data-id="' + markdown.id + '"]');
    plate.closest(".work").querySelector(".plate-meta button:last-of-type").click();
    await until(() => $('[aria-label="Reading intention"]'), "full composition");
    type('[aria-label="Reading intention"]', "Trace dependencies");
    await sleep(80);
    await click("Compose Edition");
    await until(() => $(".disclosure"), "full grant");
    check(["Full document", "Trace dependencies", "Sarvam may use credits"].every(
      s => $(".disclosure").innerText.includes(s)), "full disclosure");
    await click("Close");
  }
  check(window.forbidden.length === 0, "unexpected bitmap or OCR");
  await click("Library");
  $('[data-id="' + pdf.id + '"]').click();
  await page(4);
}

// Hold a real scroll write until Desk is clicked. Only the failing writes
// are simulated. Retry and the persisted-position checks use Rust and SQLite.
async function positionRecovery() {
  const original = window.testInvoke;
  let rejectWrite;
  let failedPoint;
  let attempts = 0;
  window.testInvoke = (command, args, options) => {
    if (command !== "save_position" || args.offset === 0)
      return original(command, args, options);
    attempts++;
    failedPoint = args;
    return new Promise((_, reject) => { rejectWrite = reject; });
  };

  const failScroll = async (top, duringExit) => {
    rejectWrite = undefined;
    $(".viewport").scrollTop = top;
    await until(() => rejectWrite, "held position write");
    if (duringExit) {
      await click("← Desk");
      check($(".reader") && !$(".desk"), "closed before position flush");
    }
    rejectWrite("private test detail");
    await until(() => $(".reader [role=alert]") && button("Retry"), "position failure");
    const alert = $(".reader [role=alert]");
    check(alert.getClientRects().length && alert.innerText.includes("Could not save your reading position") &&
      !alert.innerText.includes("private test detail"), "unsafe or invisible position failure");
  };

  await failScroll(80, false);
  await click("← Desk");
  await until(() => button("Leave without saving"), "failed background flush");
  await click("Leave without saving");
  await until(() => $(".plate") && !$(".notice"), "discarded position");
  check((await invoke("list_documents"))[0].offset === 0, "discard wrote position");

  $(".plate").click();
  await page(1);
  await failScroll(155, true);
  await until(() => button("Leave without saving"), "failed exit actions");
  check(button("Retry").getClientRects().length && button("Leave without saving").getClientRects().length,
    "recovery actions hidden");
  window.testInvoke = original;
  await click("Retry");
  await until(() => $(".plate") && !$(".notice"), "retry closes reader");
  const [saved] = await invoke("list_documents");
  check(attempts === 2 && saved.page === failedPoint.page && Math.abs(saved.offset - failedPoint.offset) < 1e-10,
    "retry lost the exact position");
  $(".plate").click();
  await page(1);
  check(Math.abs($(".viewport").scrollTop - 155) < 4, "retried position did not reopen");
}

async function capture(name) {
  if (!window.directTest.capture) return;
  await sleep(400);
  check((await fetch("/" + name, {method: "POST"})).ok, "virtual display capture");
}

async function credentials() {
  const original = window.testInvoke;
  window.testInvoke = (command, ...rest) => command === "sarvam_status"
    ? Promise.reject("private diagnostic") : original(command, ...rest);
  await click("Settings");
  await until(() => button("Check again"), "locked keyring");
  check(!document.body.innerText.includes("private diagnostic"), "raw keyring diagnostic");
  window.testInvoke = original;
  await click("Check again");
  await until(() => button(saved ? "Replace" : "Connect"), "native key state");
  check(!!button("Remove") === saved, "remove availability");
  if (saved && !restart) {
    await capture("settings");
    await click("Test connection · may use credits");
    await until(() => button("Send test"), "test preview");
    check($(".invitation").innerText.includes("No document content"), "synthetic scope");
    await click("Back");
  }
  let prompt = 0;
  window.testInvoke = (command, ...rest) => {
    if (command === "sarvam_connect") {
      prompt++;
      return Promise.resolve(false);
    }
    return original(command, ...rest);
  };
  await click(saved ? "Replace" : "Connect");
  await until(() => $(".credentials").innerText.includes("unchanged"), "cancelled prompt");
  check(prompt === 1 && !!button("Remove") === saved, "prompt changed key");
  window.testInvoke = original;
  await click("Close");
}

async function checkpoints() {
  await until(() => $(".micro summary"), "startup journal");
  $(".micro summary").click();
  await until(() => button("Resume"), "acknowledged checkpoint");
  check(!$('[data-state=uncertain] button') &&
    $('[data-state=uncertain]').innerText.includes("May already have been charged"), "unsafe recovery");
  check($('[data-state=failed]').innerText.includes("replace"), "typed error");
  await capture("activity");
  const original = window.testInvoke;
  let attempts = 0;
  window.testInvoke = (command, args, options) => {
    if (command === "resume_job" && args.jobId === "checkpoint") {
      attempts++;
      return Promise.reject({code: "offline", message: "private diagnostic"});
    }
    return original(command, args, options);
  };
  await click("Resume");
  await until(() => $(".activity [role=alert]")?.innerText.includes("unavailable"), "resume error");
  check(attempts === 1, "automatic resume");
  window.testInvoke = original;
  await click("Cancel");
  await until(() => $('[data-state=cancelled]'), "durable cancel");
  check(!button("Resume"), "cancelled checkpoint resumable");
}

async function scanPreview() {
  const original = window.testInvoke;
  let grant;
  let job;
  let completed = false;
  window.testInvoke = async (command, args, options) => {
    if (command === "preview_action") {
      const preview = await original(command, args, options);
      grant = preview.grantId;
      job = {id: "ui-only", state: "queued", scope: preview.scope, version: 1,
        errorCode: null, externalActive: false};
      return preview;
    }
    if (command === "start_job" && grant && args.grantId === grant) {
      grant = null;
      return job;
    }
    const result = await original(command, args, options);
    if (completed && command === "read_page" && args.id === job.scope.documentId && args.page === 1)
      return {...result, transcription: "Offline refresh control"};
    return result;
  };
  await click("Extract with Sarvam Vision");
  if (saved) {
    await until(() => button("Send page"), "OCR preview");
    check($(".scan").innerText.includes("Only page 1 goes to Sarvam Vision. Uses API credits."), "scope");
    await capture("preview");
    await click("Send page");
    await until(() => $(".reader-head [role=status]")?.innerText.includes("active"), "queued activity");
    $(".reader-head [role=status]").click();
    await until(() => $("aside [data-state=queued]"), "reader journal");
    const emit = (state, version) => window.__TAURI_INTERNALS__.runCallback(window.jobHandler,
      {event: "job_changed", payload: {...job, state, version, externalActive: state !== "completed"}});
    emit("sending", 2);
    await until(() => $("aside [data-state=sending]"), "live send");
    await click("Close panel");
    await click("Find");
    await until(() => $(".find input"), "reading during extraction");
    await click("Close panel");
    emit("fetching", 4);
    emit("submitted", 3);
    completed = true;
    emit("completed", 5);
    emit("sending", 2);
    await until(() => $(".transcription")?.innerText.includes("Offline refresh control"), "completion refresh");
    check($(".reader-head [role=status]").innerText === "completed", "stale event");
  } else {
    await until(() => button("Connect"), "invited local setup");
    check(!grant, "missing key preview");
  }
  window.testInvoke = original;
}

function previewBridge() {
  const base = {pageCount: 6, page: 1, offset: 0, format: "markdown", origin: null, revision: null};
  const chapters = [{title: "Opening", first_page: 1, page_count: 2},
    {title: "Mechanism", first_page: 3, page_count: 4}];
  const docs = [
    {...base, id: "short", title: "Field notes", eligibility: {triage: "full", chapters: [], observations: []}},
    {...base, id: "long", title: "Collected notes", eligibility: {triage: "chapters", chapters, observations: []}},
    {...base, id: "scan", title: "Scan", eligibility: {triage: "deferred", chapters: [], observations: ["Missing text"]}},
  ];
  window.forbidden = [];
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
  window.testInvoke = async (command, args) => {
    switch (command) {
      case "plugin:event|listen":
        if (args.event === "job_changed") window.jobHandler = args.handler;
        if (args.event === "composition_progress") window.progressHandler = args.handler;
        return 1;
      case "plugin:event|unlisten":
      case "plugin:window|close": return;
      case "list_jobs":
      case "list_editions": return [];
      case "list_documents": return docs;
      case "sarvam_status": return false;
      case "import_pdf": return docs[1];
      case "list_notes": return [];
      case "save_position":
        window.directWrites = (window.directWrites ?? 0) + 1;
        return;
      case "read_page": return {words: [{text: "This"}, {text: "field"},
        ...Array.from({length: 1100}, (_, i) => ({text: "word" + i}))], sparse: false, transcription: null};
      case "preview_action": {
        const scope = {...args.request};
        if (scope.kind === "composeChapter") {
          check(scope.chapterIndex === 1 && scope.documentId === "long", "wrong chapter");
          Object.assign(scope, {firstPage: 3, pageCount: 4});
        }
        return {scope, provider: "Sarvam", mayCost: true, grantId: "review"};
      }
      default: window.forbidden.push(command); throw Error(command);
    }
  };
  window.__TAURI_INTERNALS__ = {metadata: {currentWindow: {label: "main"}}, invoke: (...args) => window.testInvoke(...args),
    transformCallback: fn => fn, runCallback: (fn, event) => fn(event)};
}

async function previewChecks() {
  await until(() => $(".plate"), "preview library");
  check(matchMedia("(prefers-reduced-motion: reduce)").matches === window.directTest.reduced,
    "GTK motion preference did not reach WebKit");
  await galleryChecks();
  const scan = $('[data-id="scan"]').closest(".work");
  check(scan.innerText.includes("Missing text") &&
    scan.querySelector(".plate-meta button:last-of-type").disabled, "deferred scan");
  await click("+ Add");
  type("input[type=url]", "https://example.invalid/article");
  await until(() => $(".drawer").innerText.includes("URL fetching"), "offline guidance");
  check(button("Compose Edition").disabled && button("Read Directly (Local)").disabled, "URL actions");
  const transfer = new DataTransfer();
  transfer.items.add(new File(["# Sample"], "notes.md"));
  const input = $("input[type=file]");
  input.files = transfer.files;
  input.dispatchEvent(new Event("change", {bubbles:true}));
  await sleep(60);
  type('[aria-label="Reading intention"]', "Compare methods");
  await click("Compose Edition");
  await until(() => $(".drawer select"), "chapter chooser");
  $(".drawer select").value = "1";
  $(".drawer select").dispatchEvent(new Event("change", {bubbles:true}));
  await sleep(60);
  await click("Compose Edition");
  await until(() => $(".disclosure"), "chapter grant");
  check(["Mechanism", "Pages 3–6", "Compare methods", "Sarvam may use credits"].every(
    s => $(".disclosure").innerText.includes(s)), "chapter disclosure");
  await click("Back");
  const original = window.testInvoke;
  window.testInvoke = async (command, ...args) => {
    const result = await original(command, ...args);
    if (command === "preview_action") result.scope.firstPage++;
    return result;
  };
  await click("Compose Edition");
  await until(() => $(".drawer [role=alert]"), "scope mismatch");
  check(!button("Start composition") && !button("Read Directly").disabled, "unsafe scope fallback");
  window.testInvoke = original;
  await click("Close");
  await click("Settings");
  document.querySelectorAll(".drawer input")[1].click();
  await click("Close");
  $(".archive .plate").focus();
  await sleep(200);
  check(getComputedStyle($(".archive .work")).transform === "none", "reduced gallery lift");
  await directErgonomics();
  await click("Library");
  await compositionFlow("short");
}

// Standalone mock preview only. The native matrix uses nativeChapter.
async function compositionFlow(id) {
  const original = window.testInvoke;
  const plate = () => document.querySelector('[data-id="' + id + '"]');
  let preview, job, edition, starts = 0, snapshot;
  const evidence = {page: 1, range: [0, 2], quote: "This field"};
  const initial = {beatId:"Opening", offset:0, selectedNodeId:null, selectedEdgeIndex:null,
    expandedBeatIds:[], guidanceSnoozed:false, revision:0};
  const states = new Map();
  let earlier, failing = false, writes = 0, pending = false;
  const nodes = ["Input", "Output"].map(label => ({id:label, label, evidence}));
  const edges = [{from:"Input", to:"Output", label:"supports", claimId:"c"}];
  const emit = (event, payload) => window.__TAURI_INTERNALS__.runCallback(
    event === "job_changed" ? window.jobHandler : window.progressHandler, {event, payload});
  window.testInvoke = async (command, args, options) => {
    if (command === "preview_action") {
      preview = await original(command, args, options);
      return preview;
    }
    if (command === "start_job") {
      check(preview && args.grantId === preview.grantId && Object.keys(args).length === 1, "grant only");
      job = {id: "composition-" + ++starts, state:"queued", scope:preview.scope,
        version:1, externalActive:false, errorCode:null};
      preview = null;
      return job;
    }
    if (command === "cancel_job" && args.jobId === job?.id)
      return {...job, version:4, state:"cancelled"};
    if (command === "get_composition_progress") {
      check(window.progressHandler && args.jobId === job.id, "snapshot before subscription");
      return new Promise(resolve => { snapshot = resolve; });
    }
    if (edition && command === "list_editions" && args.documentId === id)
      return [edition.summary, earlier.summary];
    if (earlier && command === "get_edition" && args.editionId === earlier.summary.id) return earlier;
    if (command === "get_edition_state") return states.get(args.editionId) ?? initial;
    if (command === "save_edition_state") {
      check(!pending, "overlapping saves");
      writes++;
      pending = true;
      await sleep(75);
      pending = false;
      if (failing) throw "storage";
      const revision = (states.get(args.editionId) ?? initial).revision;
      if (args.state.revision !== revision) throw "conflict";
      states.set(args.editionId, {...args.state, revision: revision + 1});
      return states.get(args.editionId);
    }
    if (edition && command === "get_edition" && args.editionId === edition.summary.id) return edition;
    return original(command, args, options);
  };
  try {
    for (let i = 0; i < 2; i++) {
      snapshot = null;
      plate().focus();
      plate().closest(".work").querySelector(".plate-meta button:last-of-type").click();
      await until(() => $('[aria-label="Reading intention"]'), "plate composition");
      type('[aria-label="Reading intention"]', "Trace dependencies");
      await click("Compose Edition");
      await until(() => $(".disclosure"), "full grant");
      check(starts === i && ["Full document", "Trace dependencies", "Sarvam may use credits"].every(
        text => $(".disclosure").innerText.includes(text)), "full disclosure");
      await click("Start composition");
      await until(() => snapshot, "subscribed");
      emit("job_changed", {...job, state:"sending", externalActive:true, version:2});
      check(!$(".relationship"), "invented discovery");
      const progress = {jobId:job.id, version:2, nodes, edges, pass:"dependencies", verified:false};
      emit("composition_progress", progress);
      snapshot({...progress, version:1, edges:[]});
      emit("composition_progress", {...progress, jobId:"other", version:9, edges:[]});
      await until(() => $('[data-verified=false] .relationship path'), "provisional link");
      if (!i) {
        $(".activity summary").click();
        const path = $(".relationship path");
        if ($(".reduce")) check(getComputedStyle(path).animationDuration === "0.12s" &&
          getComputedStyle(path).animationName === "appear", "motion fallback");
        emit("job_changed", {...job, state:"fetching", version:3, externalActive:false});
        await until(() => !$(".micro"), "paused job stays in Settings");
        await click("Settings");
        $(".drawer .activity summary").click();
        await until(() => button("Resume") && $(".activity").innerText.includes("Sarvam may use credits"),
          "explicit checkpoint recovery");
        await click("Cancel");
        await until(() => $('[data-state=cancelled]') && !$(".blueprint"), "cancelled");
        await click("Close");
        continue;
      }
      emit("composition_progress", {...progress, verified:true, version:3, pass:"verification"});
      await until(() => $('[data-verified=true] .relationship'), "verified link");
      edition = {summary:{id:"local", version:2, title:"Notes", scope:job.scope},
        topologySvg:'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 120">' +
          nodes.map(({id}, i) => `<g class="gr-node" data-kind="node" data-node-id="${id}" data-label="${id}"><rect x="${i*200+10}" y="40" width="100" height="40" stroke="black" fill="none"/><text x="${i*200+30}" y="65">${id}</text></g>`).join("") +
          '<g class="gr-edge" data-edge-index="0" data-kind="edge" data-edge-from="Input" data-edge-to="Output" data-claim-id="c"><path stroke="black" d="M110 60H210"/><rect class="gr-edge-label-bg gr-stage-only" x="130" y="40" width="60" height="15" fill="#faf8f3"/><text class="gr-edge-label gr-stage-only" x="160" y="54" text-anchor="middle">supports</text></g></svg>',
        blueprint:{schemaVersion:1, title:"Notes", nodes, edges, visuals:[],
          claims:[{id:"c", origin:"commentary", status:"hypothesis", text:"A hypothesis", evidence:[evidence]}],
          beats:["Opening", "Reasoning", "Conclusion"].map((name, i) => ({id:name,
            prose:name + ". Input supports Output. " + "Follow the relationship through the system. ".repeat(15),
            claimIds:["c"], nodeIds:i ? ["Input","Output"] : ["Input"], visualId:null}))}};
      earlier = {...edition, summary:{...edition.summary, id:"earlier", version:1}};
      emit("job_changed", {...job, version:4, state:"completed"});
      emit("job_changed", {...job, version:3, state:"sending", externalActive:true});
    }
    await until(() => plate().querySelector("img.drawing")?.naturalWidth, "published SVG");
    check(!$(".micro") && !document.body.innerText.includes("External activity completed"), "completed desk chrome");
    const plateSvg = decodeURIComponent(plate().querySelector("img").src.split(",")[1]);
    check(plateSvg.includes("gr-svg-plate") && !/gr-edge-label|gr-stage-only/.test(plateSvg), "plate detail");
    const direct = window.directWrites;
    const open = async () => {
      await until(() => plate()?.getAttribute("aria-busy") === "false", "loaded plate");
      plate().click();
      await until(() => $('.publication[aria-busy=false]'), "edition ready");
    };
    await open();
    check($(".publication").innerText.includes("Conclusion") &&
      $(".claim small").innerText.includes("commentary · hypothesis"), "continuous reading");
    check(getComputedStyle($(".spread")).animationDuration === "0.12s", "reduced transition");
    check(!writes, "wrote during restore");
    check(!$(".companion") && document.querySelectorAll(".inline .visual-stage").length === 3,
      "reduced motion must unpin and interleave");
    check(getComputedStyle(activeStage()).animationDuration === "0.12s", "inline crossfade");
    await beatChecks();
    check(writes < 50, "scroll writes not coalesced");
    const selected = () => $('[data-edge="0"][aria-pressed=true]');
    const place = $(".narrative").scrollTop;
    await returnDesk();
    const saved = states.get("local");
    check(saved.selectedEdgeIndex === 0 && saved.offset > 0 && saved.expandedBeatIds.includes("Reasoning") &&
      saved.guidanceSnoozed, "flush lost state");
    await until(() => $(".versions summary"), "version choice");
    $(".versions summary").click();
    $(".versions button").click();
    await until(() => $('.publication[data-edition-id=earlier][aria-busy=false]'), "earlier edition");
    check(!selected() && button("Snooze guidance") && !button("Hide detail"), "shared history");
    await click("Next beat");
    await click("Next beat");
    await returnDesk();
    check(states.get("earlier").beatId === "Conclusion", "earlier save");
    const count = writes;
    await open();
    await sleep(510);
    check(writes === count && selected() && button("Restore guidance") && button("Hide detail") &&
      Math.abs($(".narrative").scrollTop - place) < 2, "lost resume");
    failing = true;
    activeStage().querySelector(".figure-head button").click();
    await click("← Desk");
    await until(() => button("Leave without saving") && button("Retry"), "failed exit");
    check($(".publication") && !$(".desk"), "closed on failure");
    failing = false;
    await click("Retry");
    await until(() => $(".desk"), "retry exit");
    check(states.get("local").selectedEdgeIndex === null, "retry did not save");
    await open();
    failing = true;
    await click("Next beat");
    await until(() => button("Leave without saving"), "failed background write");
    await click("Leave without saving");
    failing = false;
    await until(() => button("Compose again"), "recompose");
    check(states.get("local").beatId === "Reasoning", "discard changed state");
    await click("Compose again");
    await click("Compose Edition");
    await until(() => $(".disclosure"), "fresh disclosure");
    check(starts === 2, "recomposition without consent");
    await click("Close");
    await click("Settings");
    document.querySelectorAll(".drawer input")[1].click();
    await click("Close");
    await open();
    if (window.directTest.reduced) {
      check(!$(".reduce") && !$(".companion") && $(".inline .visual-stage") &&
        getComputedStyle($(".spread")).animationDuration === "0.12s", "system reduced motion");
    } else {
      check(getComputedStyle($(".spread")).animationDuration === "0.325s", "plate continuity");
    }
    visualChecks();
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      check(getComputedStyle($(".companion")).position === "sticky", "stage not pinned");
      const pin = $(".narrative [aria-current=step] .prose .citation");
      const rect = $(".visual-stage").getBoundingClientRect();
      pin.click();
      await until(() => $(".aperture .match"), "inline citation");
      const slot = $(".aperture").getBoundingClientRect();
      check(!$(".publication dialog") && slot.left === rect.left && slot.top === rect.top &&
        slot.width === rect.width && slot.height === rect.height, "aperture moved the stage");
      window.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
      await until(() => document.activeElement === pin, "citation return");
    }
    const other = {...states.get("local"), revision:states.get("local").revision + 1};
    states.set("local", other);
    await click("Next beat");
    await click("← Desk");
    await until(() => $(".publication [role=alert]")?.innerText.includes("newer position"), "stale writer");
    check(states.get("local") === other, "stale write committed");
    await click("Leave without saving");
    await open();
    const safe = edition.topologySvg;
    for (const unsafe of ['<script/>', '<foreignObject/>', '<style/>', '<path style="fill:red"/>',
      '<path onclick="alert(1)"/>', '<path fill="var(--ink-primary, url(https://example.invalid))"/>',
      '<path marker-end="url(https://example.invalid)"/>', '<image href="https://example.invalid"/>']) {
      edition.topologySvg = safe.replace("</svg>", unsafe + "</svg>");
      await returnDesk();
      await until(() => plate().closest(".work").innerText.includes("Edition 2"), "local replay");
      check(!plate().querySelector("img") && starts === 2 && !window.forbidden.length, "unsafe replay " + unsafe);
      await open();
      check(!$(".diagram") && $(".publication .citation") && window.directWrites === direct, "unsafe fallback");
    }
    await figureChecks(edition, states, direct);
    check(!window.forbidden.length && starts === 2, "unexpected external command");
  } finally {
    window.testInvoke = original;
  }
}

async function nativeChapter(phase) {
  if (phase === "start") {
    await until(() => $(".canvas > .empty"), "isolated desk");
    const batch = new DataTransfer();
    for (const [path, name] of [["markdown","Gradient accumulation.md"], ["html","Sparse attention.html"],
      ["epub","Technical sample.epub"], ["markdown","Copy.md"], ["broken","Incomplete.pdf"]])
      batch.items.add(new File([await (await fetch("/" + path)).blob()], name));
    $(".desk").dispatchEvent(new DragEvent("drop", {dataTransfer:batch, bubbles:true, cancelable:true}));
    await until(() => document.querySelectorAll(".queue li").length === 5, "native staging");
    await capture("staging");
    await click("Read Directly (Local)");
    await until(() => $(".queue [role=alert]") && button("Retry"), "native partial import");
    check($(".queue").innerText.includes("Duplicate") && (await invoke("list_documents")).length === 3,
      "native duplicate handling");
    await click("Close");
    await click("+ Add");
    const source = "# River systems\n" + "UPSTREAM ".repeat(15000) +
      "\n# Catchments\nRain feeds streams and streams supply reservoirs.\n# Appendix\n" +
      "DOWNSTREAM ".repeat(15000);
    const transfer = new DataTransfer();
    transfer.items.add(new File([source], "River systems.md"));
    const input = $("input[type=file]");
    input.files = transfer.files;
    input.dispatchEvent(new Event("change", {bubbles:true}));
    await click("Compose Edition");
    for (const cancel of [true, false]) {
      if (!cancel) $(".plate-meta button:last-of-type").click();
      await until(() => $(".drawer select"), "chapter choice");
      const select = $(".drawer select");
      select.value = "1";
      select.dispatchEvent(new Event("change", {bubbles:true}));
      type('[aria-label="Reading intention"]', "Trace the flow");
      await sleep(80);
      await click("Compose Edition");
      await until(() => $(".disclosure"), "native grant");
      check(["Catchments", "Page 2", "Trace the flow", "Sarvam may use credits"].every(
        s => $(".disclosure").innerText.includes(s)), "chapter disclosure");
      if (!cancel) await capture("compose");
      await click("Start composition");
      await until(() => $('[data-state=sending]') && $(".activity").textContent.includes("Sarvam active"),
        "sending event");
      await until(() => $(".blueprint")?.innerText.includes("structure"), "first pass");
      check(!$(".relationship"), "premature edges");
      await until(() => document.querySelectorAll('[data-verified=false] [data-restored=false] path').length === 4,
        "new provisional strokes");
      if (cancel) {
        $(".activity summary").click();
        await click("Cancel");
        await until(() => !$(".micro") && !$(".blueprint"), "cancel committed");
        await click("Settings");
        check($('[data-state=cancelled]'), "cancellation absent from journal");
        await click("Close");
      } else {
        await capture("blueprint");
      }
    }
    return;
  }
  if (phase === "resume") {
    await until(() => $('[data-restored=true] path'), "restored checkpoint");
    await click("Settings");
    $(".drawer .activity summary").click();
    await until(() => button("Resume"), "explicit resume");
    check($(".activity").innerText.includes("Sarvam may use credits"), "resume disclosure");
    await click("Resume");
    await click("Close");
    await until(() => $(".blueprint")?.innerText.includes("evidence"), "next pass");
  }
  await until(() => $(".plate img.drawing")?.naturalWidth, "Rust topology plate");
  if (phase === "resume") {
    check($(".turns .index").innerText === "01 / 04", "desk index");
    await nativeGallery();
  }
  $(".plate").focus();
  if (phase === "resume") {
    await capture("plate");
    await click("Read Directly");
    await until(() => $(".flow"), "chapter reader");
    await click("Outline");
    $(".outline button:nth-child(2)").click();
    await until(() => $(".pager input").value === "2" && $(".flow"), "catchments");
    await click("Outline");
    check($(".outline [aria-current]").innerText.includes("Catchments"), "chapter marker");
    await capture("direct");
    $(".outline button:last-child").click();
    await until(() => $(".pager input").value === "3" && $(".flow"), "appendix");
    await zoomCheck();
    $(".viewport").scrollTop = 0;
    await sleep(500);
    await click("Add note");
    type("dialog textarea", "Direct only");
    await click("Save");
    await until(() => $(".note"), "direct note");
    await returnDesk();
    await until(() => $(".plate img.drawing")?.naturalWidth, "finished artwork");
  } else {
    check(!(await invoke("sarvam_status")), "expected no key");
    await click("Settings");
    document.querySelectorAll(".drawer input")[1].click();
    await click("Close");
    $(".plate").click();
    await until(() => $('.publication[aria-busy=false]'), "primary edition restart");
    check(activeStage().querySelector(".diagram") && document.querySelectorAll(".inline .visual-stage").length === 3, "inline restart");
    check(getComputedStyle($(".spread")).animationDuration === "0.12s", "reduced edition motion");
    check($('[data-node=Streams][aria-pressed=true]') && !button("Hide detail"), "primary history");
    await returnDesk();
    await until(() => $(".versions summary"), "earlier versions");
    $(".versions summary").click();
    $(".versions button").click();
  }
  if (phase === "resume") $(".plate").click();
  await until(() => $('.publication[aria-busy=false]'), "saved edition");
  if (phase === "resume") {
    await nativeBeats();
    await click("Show detail");
    await click("Snooze guidance");
    $('[data-edge="0"]').click();
  } else {
    check(button("Hide detail") && button("Restore guidance") && $('[data-edge="0"][aria-pressed=true]'),
      "earlier history after restart");
  }
  await until(() => $(".publication .claim button"), "prepared claims");
  check($(".publication").innerText.includes("source · asserted"), "provenance");
  const citation = $(".claim button");
  const y = $(".narrative").scrollTop;
  for (const escape of [true, false]) {
    citation.focus({preventScroll:true});
    const before = activeStage().getBoundingClientRect();
    citation.click();
    await until(() => $(".aperture .match"), "chapter evidence");
    const after = $(".aperture").getBoundingClientRect();
    check(before.width === after.width && before.height === after.height &&
      (phase !== "resume" || (before.left === after.left && before.top === after.top)), "native aperture slot");
    check($(".aperture button").innerText === "← Return to Beat 1" && !$(".publication dialog"), "native return");
    check(Array.from(document.querySelectorAll(".aperture .match"), word => word.dataset.word).join() ===
      "1,2,3,4,5,6,7", "native half-open range");
    if (escape) {
      await capture("source");
      $(".aperture").dispatchEvent(new KeyboardEvent("keydown", {key:"Escape", bubbles:true}));
    } else await click($(".aperture button").innerText);
    await until(() => !$(".aperture") && document.activeElement === citation, "source focus");
    check($(".publication").dataset.beatId === "route" && $(".narrative").scrollTop === y &&
      $('[data-edge="0"][aria-pressed=true]') && button("Hide detail"), "native source return");
  }
  await capture("returned");
  await returnDesk();
  if (phase === "resume") {
    await click("Compose again");
    await until(() => $(".drawer select"), "new chapter choice");
    $(".drawer select").value = "1";
    $(".drawer select").dispatchEvent(new Event("change", {bubbles:true}));
    type('[aria-label="Reading intention"]', "Trace the flow");
    await sleep(80);
    await click("Compose Edition");
    await until(() => $(".disclosure")?.innerText.includes("Page 2"), "fresh scope");
    await click("Start composition");
    // The debug transport holds pass two for ten seconds on every fresh job.
    await until(() => $(".versions summary") && $(".plate img.drawing")?.naturalWidth, "new publication", 400);
    $(".plate").click();
    await until(() => $('.publication[aria-busy=false]'), "replacement opened");
    check(!button("Hide detail") && button("Snooze guidance"), "replacement inherited old state");
    $('[data-node=Streams]').click();
    await until(() => $('[data-node=Streams][aria-pressed=true]'), "new selection");
    await returnDesk();
    await nativeSaveFailures();
  }
  check(!window.forbidden.length, "unexpected paid action on reopen");
}

async function verify() {
  if (window.directTest.preview) return previewChecks();
  check(
    (await invoke("plugin:app|identifier")) === identifier,
    "Incorrect test profile",
  );
  if (window.directTest.phase) return nativeChapter(window.directTest.phase);
  if (window.directTest.headquarters) return headquarters();
  check((await invoke("sarvam_status")) === saved, "Unexpected keyring state");
  await until(() => $(".plate") || $(".canvas > .empty"), "local desk");
  check(!!$(".plate") === restart, "Unexpected starting library");
  await credentials();
  if (restart) await checkpoints();
  if (!restart) {
    await upload("/sample", "IJS · résumé.pdf");
    await page(1);
    check($(".reader h1").innerText === "IJS · résumé", "UTF-8 filename");
    await positionRecovery();
    await click("Next page");
    await page(2);
    check(!$(".scan"), "scan on readable PDF");
    const start = $('[data-word="0"]');
    const end = $('[data-word="2"]');
    const selected = new Range();
    selected.setStart(start.firstChild, 0);
    selected.setEnd(end.firstChild, end.firstChild.length);
    window.getSelection().removeAllRanges();
    window.getSelection().addRange(selected);
    end.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    await click("Annotate");
    type("dialog textarea", "A technical note");
    await click("Save");
    await until(() => $(".note q") && $(".marked"), "anchored annotation");
    check(
      $(".note q").innerText === "IJS Protocol Specification",
      "Wrong quote",
    );
    await click("Close panel");
    await click("← Desk");
    await until(() => $(".plate"), "desk after annotation");
    await upload("/broken", "broken.pdf");
    await until(
      () => $(".queue [role=alert]")?.innerText.includes("PDF"),
      "invalid PDF error",
    );
    check(
      document.querySelectorAll(".plate").length === 1,
      "Corrupt file was added",
    );
    check(button("Retry"), "failed row lost recovery");
    await click("Close");
    await until(() => $(".plate"), "preserved library");
    await upload("/image", "scan.pdf", true);
    await page(1);
    check(
      button("Extract with Sarvam Vision") && !$(".words span"),
      "scan requires explicit extraction",
    );
    await scanPreview();
    await click("← Desk");
    await until(() => $(".plate"), "desk after scan");
    await upload("/sample", "duplicate.pdf", true);
    await page(2);
  } else {
    $(".plate").click();
    await page(4);
    check(
      Math.abs($(".viewport").scrollTop - 155) < 4,
      "Lost vertical position",
    );
    await click("Notes · 1");
    await until(() => $(".note q"), "restored note");
    check($(".note").innerText.includes("A technical note"), "Lost note body");
    $(".note button").click();
    await page(2);
    check(
      document.querySelectorAll(".match").length === 3,
      "Broken saved anchor",
    );
    await click("Edit");
    type("dialog textarea", "Updated locally");
    await click("Save");
    await until(
      () => !$("dialog") && $(".note")?.innerText.includes("Updated locally"),
      "edit",
    );
    // The note can refresh before the modal releases the keyboard. Let the
    // reader paint with its shortcuts enabled before dispatching Ctrl+F.
    await new Promise((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(resolve)),
    );
  }
  window.dispatchEvent(
    new KeyboardEvent("keydown", { key: "f", ctrlKey: true }),
  );
  await until(() => $(".find input"), "keyboard search");
  type(".find input", "wire encoding");
  await sleep(60);
  $(".find").requestSubmit();
  await until(() => $(".match") && $(".results button"), "search result");
  check(
    $(".results button small").innerText.includes("1"),
    "Unexpected search page",
  );
  check(
    document.querySelectorAll(".match").length === 2,
    "Search has no word locations",
  );
  check(
    getComputedStyle($(".results button:nth-child(2)")).textAlign === "left",
    "Search results lost their reading alignment",
  );
  // Word spans mount while the PDF is still hidden. Wait for image decode
  // and the search anchor scroll before sampling the visible reading point.
  await page(1);
  const width = $(".sheet").clientWidth;
  const point = () => {
    const sheet = $(".sheet").getBoundingClientRect();
    const view = $(".viewport");
    return (view.getBoundingClientRect().top + view.clientHeight / 2 - sheet.top) / sheet.height;
  };
  const beforeZoom = point();
  await click("Zoom in");
  check(Math.abs(point() - beforeZoom) < .003, "PDF centre moved on zoom " + [beforeZoom, point()]);
  check($(".sheet").clientWidth > width, "Zoom did not enlarge the source");
  await click("Reset zoom");
  check($(".sheet").clientWidth === width, "Zoom did not reset");
  await click("Next");
  await page(2);
  await click("Previous");
  await page(1);
  await click("Close panel");
  type(".pager input", "6");
  $(".pager form").requestSubmit();
  await page(6);
  for (const n of [5, 4]) {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft" }));
    await page(n);
  }
  $(".viewport").scrollTop = 155;
  await sleep(idle);
  check(!$(".notice"), "Unexpected error");
  check(
    localStorage.length === 1 &&
      localStorage.getItem("graceread:reader-preferences") ===
        '{"adaptive":true}',
    "Legacy preference changed or browser state written",
  );
  check(sessionStorage.length === 0, "Session storage written");
  check(!window.storageOpened, "IndexedDB opened");
  const docs = await invoke("list_documents");
  check(
    docs.length === (restart ? 7 : 2) && docs[0].page === 4 && docs[0].offset > 0,
    "Lost progress or duplicate PDF",
  );
  await linearSources(docs[0]);
}
verify()
  .then(
    () => "PASS",
    (error) => "FAIL " + String(error) + (window.directTest.preview ?
      " " + JSON.stringify({beat:$(".publication")?.dataset.beatId,
        y:$(".narrative")?.scrollTop, forbidden:window.forbidden}) : ""),
  )
  .then(async (message) => {
    await fetch("/result", { method: "POST", body: message });
    await invoke("plugin:window|close", { label: "main" });
  });

async function directErgonomics() {
  $('[data-id="long"]').click();
  await until(() => $(".flow"), "local direct reader");
  await click("Outline");
  check($(".outline [aria-current]")?.innerText.includes("Opening"), "active chapter");
  $(".outline button:nth-child(2)").click();
  await until(() => $(".pager input").value === "3" && $(".flow"), "chapter jump");
  await click("Next page");
  await until(() => $(".pager input").value === "4" && $(".flow"), "within chapter");
  await click("Outline");
  check($(".outline [aria-current]")?.innerText.includes("Mechanism"), "chapter extent");
  window.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
  await until(() => !$(".outline") && document.activeElement === button("Outline"), "outline focus");
  await zoomCheck();
  await returnDesk();
}

async function zoomCheck() {
  const view = $(".viewport");
  view.scrollTop = 1234;
  await sleep(80);
  const centre = view.getBoundingClientRect().top + view.clientHeight / 2;
  const line = Array.from(document.querySelectorAll(".flow span")).find(el => el.getBoundingClientRect().bottom >= centre);
  const before = line.getBoundingClientRect().top;
  await click("Zoom in");
  await until(() => button("Reset zoom").innerText !== "100%" &&
    Math.abs(line.getBoundingClientRect().top - before) < 2, "zoom line moved " +
      [line.dataset.word, before, line.getBoundingClientRect().top, view.scrollTop]);
  await click("Reset zoom");
  check(button("Reset zoom").innerText === "100%" &&
    Math.abs(line.getBoundingClientRect().top - before) < 36, "zoom reset");
}

async function beatChecks() {
  const view = $(".narrative");
  const sections = Array.from(view.children);
  const snapshot = () => JSON.stringify([$(".publication").dataset.beatId, activeStage().querySelector(".diagram img")?.src,
    activeStage().innerText, activeStage().querySelector("[aria-pressed=true]")?.title]);
  const at = id => $(".publication").dataset.beatId === id;
  const key = key => window.dispatchEvent(new KeyboardEvent("keydown", {key}));
  await until(() => activeStage().querySelector(".diagram img")?.naturalWidth, "interactive drawing");
  key("ArrowRight");
  await until(() => at("Reasoning"), "keyboard beat");
  await until(() => activeStage().querySelector(".diagram img")?.naturalWidth, "linked diagram");
  visualChecks();
  const expected = snapshot();
  const rail = $(".elevation");
  const tick = rail.children[1];
  tick.focus();
  tick.dispatchEvent(new KeyboardEvent("keydown", {key:"Home", bubbles:true, cancelable:true}));
  await until(() => at("Opening") && document.activeElement === rail.children[0], "rail home");
  rail.children[0].dispatchEvent(new KeyboardEvent("keydown", {key:"ArrowDown", bubbles:true, cancelable:true}));
  await until(() => at("Reasoning") && document.activeElement === tick, "rail down");
  check(tick.matches('[aria-current="step"]') && tick.querySelector(".glass"), "active tick");
  key("ArrowRight");
  await until(() => at("Conclusion"), "last beat");
  await click("Previous beat");
  check(snapshot() === expected, "previous beat mismatch");
  const jump = i => $(".elevation").children[i].click();
  jump(0);
  await until(() => at("Opening"), "jump back");
  jump(1);
  await until(() => at("Reasoning"), "jump ahead");
  check(snapshot() === expected, "jump mismatch");
  for (const i of [2,1,0,1]) {
    view.scrollTop = sections[i].offsetTop + 12;
    await until(() => at(["Opening","Reasoning","Conclusion"][i]), "bidirectional scroll");
    if (i === 1) check(snapshot() === expected, "scroll mismatch");
  }
  for (let n = 0; n < 180; n++) {
    view.scrollTop = sections[n % 3].offsetTop + (n * 13 % 120);
    await new Promise(requestAnimationFrame);
  }
  await until(() => at("Conclusion"), "final scroll frame");
  view.scrollTop = sections[1].offsetTop + 75;
  await until(() => at("Reasoning"), "soak recovery");
  const beat = sections[1];
  const term = beat.querySelector(".mention");
  const before = snapshot();
  term.dispatchEvent(new PointerEvent("pointerover", {bubbles:true}));
  await until(() => activeStage().querySelector('[data-node="Output"][data-ghost=true]'), "preview from prose");
  check(!activeStage().querySelector('[aria-pressed=true]'), "hover persisted selection");
  term.dispatchEvent(new PointerEvent("pointerout", {bubbles:true}));
  await until(() => snapshot() === before, "hover release");
  term.click();
  await until(() => $('[data-node="Input"][aria-pressed=true]'), "prose to visual");
  check(activeStage().querySelector('[data-node="Output"][data-ghost=true]'), "ghost cue");
  const svg = () => decodeURIComponent(activeStage().querySelector("img").src.split(",")[1]);
  check(svg().includes('opacity="0.25"') && svg().toUpperCase().includes("#B83B24"), "ghost ink");
  activeStage().querySelector(".diagram button:last-of-type").click();
  await until(() => beat.querySelector('.mention[aria-pressed=true]')?.innerText === "supports", "visual to prose");
  check(!/gr-edge-label-bg[^>]*stroke=/.test(svg()), "boxed edge label");
  beat.querySelector(".depth button").click();
  await click("Snooze guidance");
  await until(() => button("Hide detail") && button("Restore guidance"), "depth and guidance");
  // Let expansion reflow the current beat before recording its resized baseline.
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const place = view.scrollTop;
  const spread = $(".spread");
  spread.style.width = "86%";
  await sleep(180);
  check(at("Reasoning") && $('[data-edge="0"][aria-pressed=true]'), "selection lost on resize");
  const resized = view.scrollTop;
  spread.style.width = "";
  await until(() => Math.abs(view.scrollTop - place) < 2, "resize anchor " + place + " via " + resized);
  visualChecks();
  const source = $(".selected-item .citation");
  for (const escape of [true, false]) {
    source.focus({preventScroll:true});
    source.click();
    await until(() => $(".aperture .match"), "exact source jump");
    check($(".aperture button").innerText === "← Return to Beat 2" && !$(".publication dialog"), "return label");
    check(Array.from(document.querySelectorAll(".aperture .match"), el => el.dataset.word).join() === "0,1" &&
      !$(".aperture .scan"), "wrong source span");
    if (escape) $(".aperture").dispatchEvent(new KeyboardEvent("keydown", {key:"Escape", bubbles:true}));
    else await click($(".aperture button").innerText);
    await until(() => !$(".aperture") && document.activeElement === source, "exact focus");
    check(at("Reasoning") && view.scrollTop === place && $('[data-edge="0"][aria-pressed=true]') &&
      button("Hide detail"), "source return lost state");
  }
}

async function figureChecks(edition, states, direct) {
  const original = window.testInvoke;
  const docId = edition.summary.scope.documentId;
  const anchor = {page: 2, range: [1,3], quote:"the result"};
  const visual = {id:"fig", kind:"sourceFigure", caption:"The recorded result. ".repeat(23), nodeIds:[],
    evidence:[anchor, {...anchor, quote:"different"}, {...anchor, page:1}, {...anchor, range:[1,9]}]};
  const pdf = {...edition, summary:{...edition.summary, scope:{kind:"composeChapter",
    documentId:docId, chapterIndex:0, firstPage:2, pageCount:1, intention:null}},
    blueprint:{...edition.blueprint, visuals:[visual], beats:edition.blueprint.beats.map(beat =>
      ({...beat, visualId:"fig"}))}};
  const canvas = document.createElement("canvas");
  canvas.width = 380;
  canvas.height = 560;
  const png = await new Promise(resolve => canvas.toBlob(resolve));
  let missing = false, wrongPage = false;
  const before = states.get("local");
  window.testInvoke = async (command, args, options) => {
    if (command === "list_documents") return (await original(command, args, options)).map(doc =>
      doc.id === docId ? {...doc, format:"pdf"} : doc);
    if (command === "get_edition") return pdf;
    if (command === "read_page" || command === "render_page") {
      if (args.id !== docId || args.page !== 2) wrongPage = true;
      if (command === "render_page") {
        await sleep(270);
        return png.arrayBuffer();
      }
      return {sparse:true, transcription:null, words:["See","the","result","here"].map((text,i) =>
        ({text, rect:i === 2 && missing ? [0,0,0,0] : [.1*i,.45,.09,.02]}))};
    }
    return original(command, args, options);
  };
  await returnDesk();
  await until(() => $('.plate[aria-busy=false]'), "PDF plate");
  $(".plate").click();
  await until(() => $('.publication[aria-busy=false]'), "figure ready");
  const y = $(".narrative").scrollTop;
  const height = activeStage().querySelector(".artwork").clientHeight;
  await until(() => activeStage().querySelector(".artwork img")?.naturalWidth, "delayed figure");
  check($(".figure-head").innerText.includes("Original figure") &&
    $(".narrative").scrollTop === y && activeStage().querySelector(".artwork").clientHeight === height, "figure layout shifted");
  visualChecks();
  for (const i of [0, 0, 1, 2, 3]) {
    activeStage().querySelectorAll("figcaption .citation")[i].click();
    if (missing) {
      await until(() => $(".aperture [role=alert]")?.innerText.includes("Unresolved"), "unresolved evidence");
      check(!$(".aperture .match") && $(".aperture blockquote").textContent === visual.evidence[i].quote,
        "invalid highlight or lost quote");
    } else {
      await until(() => $(".aperture .sheet img")?.naturalWidth, "PDF source");
      check(Array.from(document.querySelectorAll(".aperture .match"), el => el.dataset.word).join() === "1,2" &&
        !$(".aperture .scan"), "read-only PDF span");
    }
    await click($(".aperture button").innerText);
    await until(() => !$(".aperture"), "aperture closed");
    missing = true;
  }
  await returnDesk();
  check(!wrongPage && window.directWrites === direct && before === states.get("local"), "evidence isolation");
  await click("Read Directly");
  await page(1);
  check(!button("Outline"), "outline without chapters");
  $(".reader").style.width = "540px";
  for (const name of ["Find", "Notes", "Activity"]) {
    const control = buttons().find(el => el.innerText.startsWith(name));
    check(control && control.getBoundingClientRect().right <= 540, "narrow " + name);
    control.click();
    await until(() => $(".reading aside"), "narrow panel");
    await click("Close panel");
  }
  const viewport = $(".viewport");
  viewport.scrollTop = 200;
  const point = () => {
    const sheet = $(".sheet").getBoundingClientRect();
    const bounds = viewport.getBoundingClientRect();
    return [(bounds.left + viewport.clientWidth/2 - sheet.left) / sheet.width,
      (bounds.top + viewport.clientHeight/2 - sheet.top) / sheet.height];
  };
  const start = point();
  for (const name of ["Zoom in", "Reset zoom"]) {
    await click(name);
    check(point().every((value, i) => Math.abs(value - start[i]) < .003), "PDF zoom point");
  }
  await returnDesk();
  window.testInvoke = original;
}

async function nativeBeats() {
  const view = $(".narrative");
  const at = id => $(".publication").dataset.beatId === id;
  const snapshot = () => JSON.stringify([activeStage().querySelector(".diagram img").src, activeStage().innerText]);
  await until(() => activeStage().querySelector(".diagram img")?.naturalWidth, "verified diagram");
  window.dispatchEvent(new KeyboardEvent("keydown", {key:"ArrowRight"}));
  await until(() => at("inflow"), "keyboard inflow");
  visualChecks();
  const expected = snapshot();
  check(!activeStage().querySelector('[data-node=Reservoirs], [data-edge="1"]'), "inactive endpoints");
  await click("Next beat");
  check(at("outflow") && !activeStage().querySelector('[data-edge="0"]') && activeStage().querySelector("[data-node=Reservoirs]"), "visual union");
  $('[data-edge="1"]').click();
  await until(() => $(".mention[aria-pressed=true]")?.innerText === "supply", "original edge index");
  const editionId = $(".publication").dataset.editionId;
  await sleep(650);
  const state = await invoke("get_edition_state", {editionId});
  check(state.beatId === "outflow" && state.selectedEdgeIndex === 1 && state.selectedNodeId === null,
    "visual-only endpoint persistence");
  for (const patch of [{offset:-0.01}, {offset:1.01}, {selectedNodeId:"Streams"},
    {beatId:"inflow"}, {expandedBeatIds:["x".repeat(16384)]}]) {
    const result = await invoke("save_edition_state", {editionId, state:{...state, ...patch}}).catch(e => e);
    check(result === "invalid", "invalid IPC state accepted");
  }
  check((await invoke("get_edition_state", {editionId})).revision === state.revision, "invalid write advanced");
  await click("Previous beat");
  check(snapshot() === expected, "reverse drift");
  const jump = i => $(".elevation").children[i].click();
  jump(0);
  await until(() => at("route"), "first beat");
  jump(1);
  await until(() => at("inflow"), "direct jump");
  check(snapshot() === expected, "jump drift");
  for (let n = 0; n < 360; n++) {
    view.scrollTop = view.children[n % 3].offsetTop + n % 90;
    await new Promise(requestAnimationFrame);
  }
  await until(() => at("outflow"), "scroll end");
  view.scrollTop = view.children[1].offsetTop;
  await until(() => at("inflow"), "scroll back");
  check(snapshot() === expected, "scroll drift");
  jump(0);
  await until(() => at("route"), "reset beat");
  $(".mention").click();
  await until(() => $('[data-node=Rain][aria-pressed=true]'), "linked node");
  await nativeInk(".gr-node[data-node-id=Rain] .gr-node-box");
  $('[data-edge="0"]').click();
  await until(() => $(".mention[aria-pressed=true]")?.innerText === "feeds", "linked edge");
  await nativeInk('.gr-edge[data-edge-index="0"] .gr-edge-path');
  visualChecks();
  await capture("edition");
  await click("Reset view");
  check(!$(".publication [aria-pressed=true]") && !$(".selected-item"), "reset selection");
}

async function nativeSaveFailures() {
  const original = window.testInvoke;
  const fault = async name => check((await fetch("/" + name, {method:"POST"})).ok, name);
  for (const [code, message] of [["storage","free space"], ["invalid","closing some details"],
    ["missing","no longer"], ["conflict","newer position"]]) {
    await until(() => $(".plate img.drawing")?.naturalWidth, "retry plate");
    $(".plate").click();
    await until(() => $('.publication[aria-busy=false]'), "failure reader");
    const editionId = $(".publication").dataset.editionId;
    const state = await invoke("get_edition_state", {editionId});
    if (code === "storage") await fault("block-write");
    if (code === "conflict") await invoke("save_edition_state", {editionId, state});
    // Exercise Rust's actual error serialization with a missing ID or ambiguous selection.
    window.testInvoke = (cmd, args, options) => {
      if (cmd === "save_edition_state") {
        if (code === "missing") args = {...args, editionId:"absent"};
        if (code === "invalid") args = {...args, state:{...args.state, selectedEdgeIndex:0}};
      }
      return original(cmd, args, options);
    };
    await click("Snooze guidance");
    await click("← Desk");
    await until(() => $(".publication [role=alert]")?.innerText.includes(message) &&
      button("Retry") && button("Leave without saving"), code);
    window.testInvoke = original;
    if (code === "storage") {
      await fault("allow-write");
      await click("Retry");
      await until(() => $(".plate img.drawing"), "retry exit");
      check((await invoke("get_edition_state", {editionId})).guidanceSnoozed, "retry lost");
      $(".plate").click();
      await until(() => $('.publication[aria-busy=false]'), "retry reopen");
      await click("Restore guidance");
      await returnDesk();
    } else {
      await click("Leave without saving");
      await until(() => $(".plate"), "discard exit");
      check(!(await invoke("get_edition_state", {editionId})).guidanceSnoozed, "discard wrote");
    }
  }
}

function activeStage() {
  return $(".companion .visual-stage, .narrative > [aria-current=step] .visual-stage");
}

function visualChecks() {
  check(!$(".edition-head select") && $(".elevation [aria-current=step]"), "missing rail");
  check(!$(".micro") && !document.body.innerText.includes("External activity completed"), "completed edition chrome");
  check(!$(".relationships, .concepts, .link-row") &&
    !/→.+→|View source · p\./.test($(".narrative").innerText), "IR or locator leakage");
  for (const el of document.querySelectorAll(".visual-stage, .artwork, .diagram, .inspection")) {
    check(el.clientWidth && el.clientHeight && el.scrollWidth <= el.clientWidth &&
      el.scrollHeight <= el.clientHeight, "stage overflow " + el.className + " " +
      [el.clientWidth, el.clientHeight, el.scrollWidth, el.scrollHeight]);
    check(!["scroll", "auto"].includes(getComputedStyle(el).overflowY), "scrolling diagram");
  }
}

async function galleryChecks() {
  check($("input[type=file]").multiple, "single file picker");
  check(!$(".drop") && !$(".micro"), "desk at rest");
  const first = $(".focal .plate").dataset.id;
  for (const key of ["ArrowRight", "ArrowLeft"]) {
    window.dispatchEvent(new KeyboardEvent("keydown", {key}));
    await until(() => ($(".focal .plate").dataset.id === first) === (key === "ArrowLeft"), "desk keys");
  }
  await click("Kept");
  check($(".kept-stage").clientWidth === innerWidth && $(".kept-stage").getBoundingClientRect().bottom === innerHeight,
    "Kept viewport");
  await click("Desk");
  for (const tab of ["Desk", "Library"]) {
    await click(tab);
    await sleep(240);
    const work = Array.from(document.querySelectorAll(".work:not(:hover)")).find(el => el.querySelector(".plate-meta"));
    check(work && getComputedStyle(work.querySelector(".plate-meta")).opacity === "0", tab + " metadata visible");
    const move = (x, y) => fetch("/motion", {method:"POST", body:JSON.stringify([x,y])});
    const rect = work.getBoundingClientRect();
    await move(rect.left + rect.width/2, rect.top + rect.height/2);
    await until(() => work.matches(":hover") && getComputedStyle(work.querySelector(".plate-meta")).opacity === "1",
      tab + " pointer reveal");
    if (tab === "Library" && !window.directTest.reduced)
      check(Math.abs(work.getBoundingClientRect().width / work.offsetWidth - 1.03) < .005, "pointer lift");
    await move(1, 1);
    await until(() => getComputedStyle(work.querySelector(".plate-meta")).opacity === "0", tab + " pointer leave");
    const height = work.offsetHeight;
    work.querySelector(".plate").focus();
    await sleep(260);
    if (tab === "Library" && !matchMedia("(prefers-reduced-motion: reduce)").matches)
      check(Math.abs(work.getBoundingClientRect().width / work.offsetWidth - 1.03) < .005, "gallery scale");
    check(getComputedStyle(work.querySelector(".plate-meta")).opacity === "1" && work.offsetHeight === height,
      tab + " focus reveal");
  }
  const filter = $(".filters select");
  filter.value = "pdf";
  filter.dispatchEvent(new Event("change", {bubbles:true}));
  await until(() => !$(".archive .work"), "format filter");
  filter.value = "";
  filter.dispatchEvent(new Event("change", {bubbles:true}));
  type(".filters input[type=search]", "Collected");
  await until(() => document.querySelectorAll(".archive .work").length === 1, "title search");
  type(".filters input[type=search]", "");
  type(".filters input[type=range]", "390");
  await until(() => $(".archive").style.gridTemplateColumns.includes("390px"), "plate density");
  const transfer = new DataTransfer();
  for (const name of ["one.md", "two.md", "bad.md", "remove.md"])
    transfer.items.add(new File(["# Sample"], name));
  const drop = type => $(".desk").dispatchEvent(new DragEvent(type, {dataTransfer:transfer,bubbles:true,cancelable:true}));
  drop("dragover");
  await until(() => $(".drop")?.innerText.includes("DROP TO OPEN OR COMPOSE"), "drop frame");
  drop("drop");
  await until(() => document.querySelectorAll(".queue li").length === 4 && !$(".drop"), "staged batch");
  await click("Remove remove.md");
  const original = window.testInvoke;
  let count = 0, running = 0, max = 0;
  window.testInvoke = async (command, ...args) => {
    if (command === "import_pdf") {
      max = Math.max(max, ++running);
      await sleep(40);
      running--;
      if (++count === 3) throw Error("Damaged file");
    }
    return original(command, ...args);
  };
  await click("Read Directly (Local)");
  await until(() => $(".queue [role=alert]") && button("Retry"), "partial failure");
  check(max === 1 && count === 3 && $(".queue").innerText.includes("Duplicate"), "duplicate or parallel import");
  await click("Retry");
  await until(() => !$(".queue [role=alert]") && count === 4, "retry only failed row");
  window.testInvoke = original;
  await click("Close");
}

function imageSvg(img) {
  return new DOMParser().parseFromString(decodeURIComponent(img.src.split(",")[1]), "image/svg+xml");
}

async function nativeGallery() {
  for (const tab of ["Desk", "Library"]) {
    await click(tab);
    await until(() => $(".plate img.drawing")?.naturalWidth, tab + " artwork");
    const img = $(".plate img.drawing");
    const svg = imageSvg(img);
    check(img.closest(".gr-plate") && svg.querySelector('.gr-mode-plate[data-render-mode=plate] .gr-port') &&
      !svg.querySelector(".gr-stage-only,.gr-edge-label"), tab + " plate mode");
    const work = img.closest(".work");
    const meta = work.querySelector(".plate-meta");
    await sleep(350);
    check(getComputedStyle(meta).opacity === "0", tab + " rest");
    await capture(tab.toLowerCase());
    img.closest(".plate").focus();
    await sleep(320);
    check(getComputedStyle(meta).opacity === "1", tab + " focus");
    if (tab === "Library") {
      check(Math.abs(work.getBoundingClientRect().width / work.offsetWidth - 1.03) < .005, "native lift");
      await capture("gallery");
      type(".filters input[type=range]", "390");
      await until(() => $(".archive").style.gridTemplateColumns.includes("390px"), "native density");
    }
  }
  await click("Desk");
  await until(() => $(".focal .drawing")?.naturalWidth, "back to focal plate");
}

async function nativeInk(selector) {
  const img = activeStage().querySelector(".diagram img");
  await img.decode();
  const svg = imageSvg(img);
  check(svg.querySelector(".gr-mode-stage[data-render-mode=stage]") &&
    svg.querySelector(selector)?.getAttribute("stroke").toUpperCase() === "#B83B24" &&
    svg.querySelector('[data-node-id=Reservoirs][opacity="0.25"]') &&
    svg.querySelector('.gr-edge[data-edge-index="1"][opacity="0.25"]') &&
    !svg.querySelector(".gr-edge-label-bg[stroke]"), "native selection " + selector);
  // Measure the fixture labels with WebKit's shaping engine, without mounting SVG markup.
  const context = document.createElement("canvas").getContext("2d");
  const boxes = [];
  check(svg.querySelectorAll(".gr-edge-label").length === 2 && svg.querySelectorAll(".gr-node-label").length === 3,
    "missing stage labels");
  for (const label of svg.querySelectorAll("text")) {
    const x = Number(label.getAttribute("x")), y = Number(label.getAttribute("y"));
    const size = Number(label.getAttribute("font-size"));
    context.font = size + "px " + label.getAttribute("font-family");
    const width = context.measureText(label.textContent).width;
    const left = x - width * ({middle:.5,end:1}[label.getAttribute("text-anchor")] || 0);
    const top = y - size * (label.hasAttribute("dominant-baseline") ? .5 : .8);
    for (const b of boxes)
      check(left >= b.right || left + width <= b.left || top >= b.bottom || top + size <= b.top,
        "label overlap " + label.textContent + " / " + b.label + " " + [left, left+width, b.left, b.right]);
    boxes.push({left, top, right:left+width, bottom:top+size, label:label.textContent});
  }
}
