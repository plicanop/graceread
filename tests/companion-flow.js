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

async function test(url) {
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
  btn("Close companion").click();
  await sleep(600);
}
export async function checkReader(url) {
  const result = await test(url).then(
    () => "PASS: live translation, summary and explanation",
    (e) => "FAIL: " + e.message + " " + e.stack,
  );
  await fetch(url, { method: "POST", body: result });
}
