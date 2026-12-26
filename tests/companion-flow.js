const find = (s) => document.querySelector(s);
const btn = (t, scope = "body") =>
  [...document.querySelectorAll(scope + " button")].find(
    (b) =>
      b.textContent.trim() === t ||
      b.ariaLabel === t ||
      b.getAttribute("aria-label") === t,
  );
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(check) {
  const start = Date.now();
  while (!check()) {
    const error = find("[role=alert], .reader-toast");
    if (error || Date.now() - start > 40000)
      throw Error((error?.textContent ?? "Timeout") + " at " + check);
    await sleep(65);
  }
}
function change(el, value) {
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value").set.call(
    el,
    value,
  );
  el.dispatchEvent(
    new Event(el.tagName === "SELECT" ? "change" : "input", { bubbles: true }),
  );
}

async function test(url, scan) {
  await until(() => btn("Library"));
  btn("Library").click();
  await until(() => find("input[type=file]"));
  const picker = find("input[type=file]");
  const data = new DataTransfer();
  data.items.add(
    new File([await (await fetch(url)).blob()], "alice.epub", {
      type: "application/epub+zip",
    }),
  );
  picker.files = data.files;
  picker.dispatchEvent(new Event("change", { bubbles: true }));
  const frame = () => find(".reader-viewer iframe")?.contentDocument;
  await until(
    () =>
      frame()?.body?.innerText.includes("Alice was beginning") &&
      find(".reader-progress")?.textContent.includes("%"),
  );
  const doc = frame();
  if (scan) {
    await until(() => btn("Ask Grace") && !btn("Ask Grace").disabled);
    btn("Ask Grace").click();
    await until(() => btn("Recall"));
    btn("Recall").click();
    await until(() => find(".page-scan"));
    find(".page-scan summary").click();
    const canvas = document.createElement("canvas");
    canvas.width = 1350;
    canvas.height = 480;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, 1350, 480);
    ctx.fillStyle = "black";
    ctx.font = "38px Georgia";
    const paragraph = [...doc.querySelectorAll("p")]
      .find((p) => p.textContent.includes("Alice was beginning"))
      .textContent.trim()
      .replace(/\s+/g, " ");
    paragraph
      .match(/.{1,55}(?:\s|$)/g)
      .slice(0, 7)
      .forEach((line, i) => ctx.fillText(line, 50, 70 + 54 * i));
    const upload = new DataTransfer();
    upload.items.add(
      new File(
        [await new Promise((resolve) => canvas.toBlob(resolve))],
        "alice.png",
        { type: "image/png" },
      ),
    );
    const photo = find("[aria-label='Page photo']");
    photo.files = upload.files;
    photo.dispatchEvent(new Event("change", { bubbles: true }));
    await until(() => !btn("Scan with Sarvam").disabled);
    btn("Scan with Sarvam").click();
    await until(() =>
      find("[aria-label='Scanned text']")?.value.includes("Alice"),
    );
    btn("Save as note").click();
    await sleep(300);
    if (find(".reader-toast")?.textContent !== "Note saved")
      throw Error("Scan was not saved");
    btn("Library").click();
    await sleep(300);
    await until(() => btn("Continue"));
    btn("Continue").click();
    await until(() => btn("Annotations") && find(".time-progress small"));
    btn("Annotations").click();
    await until(() => find(".annotation-item")?.textContent.includes("Alice"));
    return;
  }
  const range = doc.createRange();
  range.selectNodeContents(
    [...doc.querySelectorAll("p")].find((p) =>
      p.textContent.includes("Alice was beginning"),
    ),
  );
  doc.getSelection().removeAllRanges();
  doc.getSelection().addRange(range);
  await until(() => btn("Translate", ".reader-selection-bar"));
  btn("Translate", ".reader-selection-bar").click();
  await until(() => find(".translation-result")?.textContent.includes("Alice"));
  btn("Code-mix").click();
  await until(() => btn("Copy translation"));
  btn("Native").click();
  await until(() =>
    /[\u0900-\u097f]/.test(find(".translation-result")?.textContent),
  );
  change(find(".companion select"), "sarvam-translate:v1");
  await until(() => !btn("Code-mix"));
  btn("Native").click();
  await until(() =>
    /[\u0900-\u097f]/.test(find(".translation-result")?.textContent),
  );
  btn("Summary", ".companion").click();
  await until(() => btn("Generate summary"));
  const scope = find(".companion select:last-child");
  const choices = [...find(".companion").querySelectorAll("select")].at(-1);
  if (!scope || choices.value !== "Selection" || choices.options[2].disabled)
    throw Error("Missing summary scopes");
  change(choices, "Chapter");
  await sleep(100);
  btn("Generate summary").click();
  await until(() => find(".companion-result")?.textContent.includes("Alice"));
  btn("Ask", ".companion").click();
  await until(() => btn("Explain like a friend"));
  btn("Explain like a friend").click();
  await until(
    () => document.querySelectorAll(".companion-result").length === 2,
  );
  btn("Recall", ".companion").click();
  const recalled =
    "Alice is bored and wants to know what good a book is without pictures or conversations.";
  await until(() => find("[aria-label='Your explanation']"));
  change(find("[aria-label='Your explanation']"), recalled);
  await until(() => !btn("Save memory card").disabled);
  btn("Save memory card").click();
  await until(() => find(".memory-card p")?.textContent.length > 10);
  btn("Close companion").click();
  await until(() => find(".time-progress small"));
  btn("Appearance").click();
  await until(() => find(".appearance-controls input[type=checkbox]"));
  const toggles = document.querySelectorAll(
    ".appearance-controls input[type=checkbox]",
  );
  toggles[0].click();
  await until(() => find(".focus-window"));
  toggles[0].click();
  toggles[1].click();
  await until(() => toggles[1].checked);
  toggles[1].click();
  await until(() => !toggles[1].checked);
  btn("Close appearance settings").click();
  await sleep(700);
  btn("Read first paragraph aloud").click();
  await until(() => frame()?.querySelector("[data-grace-reading]"));
  btn("Stop reading").click();
  await until(() => !frame()?.querySelector("[data-grace-reading]"));
  btn("Library").click();
  await until(() => btn("Reveal card"));
  btn("Reveal card").click();
  await until(() =>
    find(".memory-strip section")?.textContent.includes(recalled),
  );
  btn("Dismiss for today").click();
  btn("Unread").click();
  await until(() => find(".shelf-item[data-dim=true]"));
  btn("In progress").click();
  await until(() => find(".shelf-item[data-dim=false]"));
  find(".book-face").focus();
  await until(() => getComputedStyle(find(".audio-hook")).opacity === "1");
  btn("10s audio hook").click();
  await until(() => btn("Stop preview"));
  await until(() => btn("10s audio hook"));
  btn("Brain view").click();
  await until(() => find(".memory-detail")?.textContent.includes(recalled));
  btn("Shelf view").click();
  await until(() => btn("Continue"));
  btn("Continue").click();
  await until(() => btn("Ask Grace") && !btn("Ask Grace").disabled);
  btn("Ask Grace").click();
  await until(() => btn("Recall"));
  btn("Recall").click();
  await until(() => find(".memory-card")?.textContent.includes(recalled));
  btn("Close companion").click();
  await sleep(600);
}
export async function checkReader(url, _savedKey, scan) {
  const result = await test(url, scan).then(
    () =>
      scan
        ? "PASS: live page scan and note restoration"
        : "PASS: live translation, summary, explanation, recall, focus, playback and shelf",
    (e) => "FAIL: " + e.message + " " + e.stack,
  );
  await fetch(url, { method: "POST", body: result });
}
