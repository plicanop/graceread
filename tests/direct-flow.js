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
async function until(test, label) {
  for (let n = 0; n < 120; n++) {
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
  await click("Read Directly");
}

async function headquarters() {
  await until(() => $(".empty") || $(".plate"), "headquarters");
  const input = $("input[type=file]");
  check(input.accept === ".pdf,.epub,.md,.markdown,.html,.htm", "chooser filters");
  if (!restart) {
    await click("+ Add");
    type("input[type=url]", "https://example.invalid/article");
    await until(() => $(".drawer").innerText.includes("URL fetching"), "offline guidance");
    check(button("Read Directly").disabled && button("Compose Edition").disabled, "URL action");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    await click("Kept");
    check($(".empty h1").innerText === "Kept", "empty Kept");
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
  check(document.querySelectorAll(".archive .plate").length === 3, "archive");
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
  const meta = $(".plate-meta");
  await sleep(300);
  check(getComputedStyle(meta).opacity === "1", "keyboard metadata");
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
  check(getComputedStyle($(".glass")).backgroundColor === "rgb(253, 251, 246)", "solid fallback");
  window.linear = true;
  for (const [path, ext] of [["epub","epub"],["markdown","md"],["html","htm"],["olah","html"],["hostile","html"]]) {
    if (!restart) await upload("/" + path, path + "." + ext);
    else {
      const bytes = await (await fetch("/" + path)).arrayBuffer();
      const digest = new Uint8Array(await crypto.subtle.digest("SHA-256",bytes));
      const id = Array.from(digest, n => n.toString(16).padStart(2,"0")).join("");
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
  await until(() => $(".canvas .activity summary"), "startup journal");
  $(".canvas .activity summary").click();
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
      case "read_page": return {words: [{text: "This"}, {text: "field"}], sparse: false, transcription: null};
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
  window.__TAURI_INTERNALS__ = {invoke: (...args) => window.testInvoke(...args),
    transformCallback: fn => fn, runCallback: (fn, event) => fn(event)};
}

async function previewChecks() {
  await until(() => $(".plate"), "preview library");
  const scan = $('[data-id="scan"]').closest(".work");
  check(scan.innerText.includes("Missing text") &&
    scan.querySelector(".plate-meta button:last-of-type").disabled, "deferred scan");
  await click("+ Add");
  type("input[type=url]", "https://example.invalid/article");
  await until(() => $(".drawer").innerText.includes("URL fetching"), "offline guidance");
  check(button("Compose Edition").disabled && button("Read Directly").disabled, "URL actions");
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
  await compositionFlow("short");
}

// Standalone mock preview only. The native matrix uses nativeChapter.
async function compositionFlow(id) {
  const original = window.testInvoke;
  const plate = () => document.querySelector('[data-id="' + id + '"]');
  let preview, job, edition, starts = 0, snapshot;
  const evidence = {page: 1, range: [0, 2], quote: "This field"};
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
    if (edition && command === "list_editions" && args.documentId === id) return [edition.summary];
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
        await until(() => button("Resume") && $(".activity").innerText.includes("Sarvam may use credits"),
          "explicit checkpoint recovery");
        await click("Cancel");
        await until(() => $('[data-state=cancelled]') && !$(".blueprint"), "cancelled");
        continue;
      }
      emit("composition_progress", {...progress, verified:true, version:3, pass:"verification"});
      await until(() => $('[data-verified=true] .relationship'), "verified link");
      edition = {summary:{id:"local", version:1, title:"Notes", scope:job.scope},
        topologySvg:'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 80 20"><g data-kind="edge" data-edge-from="Input"><path stroke="black" d="M1 4H79"/></g></svg>',
        blueprint:{schemaVersion:1, title:"Notes", nodes, edges, visuals:[],
          claims:[{id:"c", origin:"commentary", status:"hypothesis", text:"A hypothesis", evidence:[evidence]}],
          beats:["Opening", "Conclusion"].map(prose => ({id:prose, prose, claimIds:["c"],
            nodeIds:["Input","Output"], visualId:null}))}};
      emit("job_changed", {...job, version:4, state:"completed"});
      emit("job_changed", {...job, version:3, state:"sending", externalActive:true});
    }
    await until(() => plate().querySelector("img.drawing")?.naturalWidth, "published SVG");
    plate().click();
    await until(() => $(".publication section"), "edition");
    check($(".publication").innerText.includes("Conclusion") &&
      $(".claim small").innerText.includes("commentary · hypothesis"), "continuous reading");
    $(".claim button").click();
    await until(() => $("dialog .match"), "evidence anchor");
    await click("Back to edition");
    edition.topologySvg = '<svg xmlns="http://www.w3.org/2000/svg"><image href="https://example.invalid"/></svg>';
    await returnDesk();
    await until(() => plate().closest(".work").innerText.includes("Edition 1"), "local replay");
    check(!plate().querySelector("img") && starts === 2 && !window.forbidden.length, "unsafe replay");
  } finally {
    window.testInvoke = original;
  }
}

async function nativeChapter(phase) {
  if (phase === "start") {
    await until(() => $(".empty"), "isolated desk");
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
        await until(() => $('[data-state=cancelled]') && !$(".blueprint"), "cancel committed");
        $(".activity summary").click();
      } else {
        await capture("blueprint");
      }
    }
    return;
  }
  if (phase === "resume") {
    await until(() => $('[data-restored=true] path'), "restored checkpoint");
    $(".activity summary").click();
    await until(() => button("Resume"), "explicit resume");
    check($(".activity").innerText.includes("Sarvam may use credits"), "resume disclosure");
    await click("Resume");
    $(".activity summary").click();
    await until(() => $(".blueprint")?.innerText.includes("evidence"), "next pass");
  }
  await until(() => $(".plate img.drawing")?.naturalWidth, "Rust topology plate");
  $(".plate").focus();
  if (phase === "resume") await capture("plate");
  $(".plate").click();
  await until(() => $(".publication .claim button"), "saved edition");
  check($(".publication").innerText.includes("source · asserted"), "provenance");
  $(".claim button").click();
  await until(() => $("dialog .match"), "chapter evidence");
  await click("Back to edition");
  await returnDesk();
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
  await until(() => $(".plate") || $(".empty"), "local desk");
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
      () => $(".notice")?.innerText.includes("PDF"),
      "invalid PDF error",
    );
    check(
      document.querySelectorAll(".plate").length === 1,
      "Corrupt file was added",
    );
    await click("Refresh desk");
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
  const width = $(".sheet").clientWidth;
  await click("Zoom in");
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
    (error) => "FAIL " + String(error),
  )
  .then(async (message) => {
    await fetch("/result", { method: "POST", body: message });
    await invoke("plugin:window|close", { label: "main" });
  });
