// Served only by the isolated desktop test, never bundled into the application.
const { saved, restart, idle, identifier } = window.directTest;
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

async function verify() {
  check(
    (await invoke("plugin:app|identifier")) === identifier,
    "Incorrect test profile",
  );
  if (window.directTest.headquarters) return headquarters();
  check((await invoke("sarvam_status")) === saved, "Unexpected keyring state");
  await until(() => $(".plate") || $(".empty"), "local desk");
  check(!!$(".plate") === restart, "Unexpected starting library");
  if (!restart) {
    await upload("/sample", "IJS · résumé.pdf");
    await page(1);
    check($(".reader h1").innerText === "IJS · résumé", "UTF-8 filename");
    await click("Next page");
    await page(2);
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
    docs.length === 2 && docs[0].page === 4 && docs[0].offset > 0,
    "Lost progress or duplicate PDF",
  );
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
