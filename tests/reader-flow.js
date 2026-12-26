// Runs inside the actual Tauri WebView, in the launcher's isolated data directory.
const find = (selector) => document.querySelector(selector);
const button = (label) =>
  [...document.querySelectorAll("button")].find(
    (el) => el.textContent.trim() === label,
  );
const frame = () => find(".reader-viewer iframe")?.contentDocument;
const chapter = () => find(".reader-chapter-title")?.textContent;
const x = () => find(".epub-container")?.scrollLeft;
const progress = () => find(".reader-progress")?.textContent;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function until(check) {
  const start = performance.now();
  while (!check()) {
    if (performance.now() - start > 10000)
      throw new Error("Timed out: " + check);
    await sleep(40);
  }
}

async function turn(direction) {
  const before = progress();
  const previousDoc = frame();
  const control = find(".page-turn-" + direction);
  if (!control || control.disabled) throw new Error("Cannot turn " + direction);
  control.click();
  await until(
    () => frame()?.body && (progress() !== before || frame() !== previousDoc),
  );
  await sleep(100);
}

async function tools() {
  const icon = (name) => find('[aria-label="' + name + '"]');
  const input = (el, value) => {
    Object.getOwnPropertyDescriptor(
      Object.getPrototypeOf(el),
      "value",
    ).set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const select = async (index) => {
    const doc = frame();
    const range = doc.createRange();
    range.selectNodeContents(doc.querySelectorAll("p")[index]);
    const selected = doc.getSelection();
    selected.removeAllRanges();
    selected.addRange(range);
    await until(() => button("Highlight"));
  };
  icon("Add bookmark").click();
  await until(() => icon("Remove bookmark"));
  await select(0);
  button("Highlight").click();
  await until(() => find(".passage-mark rect"));
  await select(1);
  button("Add note").click();
  await until(() => icon("New note"));
  input(icon("New note"), "Remember the rabbit");
  await sleep(100);
  button("Save note").click();
  await until(() => document.querySelectorAll(".passage-mark").length === 2);
  icon("Annotations").click();
  await until(() => button("Edit note"));
  button("Edit note").click();
  await until(() => icon("Edit note"));
  input(icon("Edit note"), "Edited thought");
  await sleep(100);
  button("Save note").click();
  await until(() => find(".annotation-note")?.textContent === "Edited thought");
  button("Export JSON").click();
  await until(() =>
    find(".reader-toast")?.textContent.includes("Saved to Downloads"),
  );
  await sleep(350);
  button("Library").click();
  await until(() => button("Continue"));
  await until(()=>find(".shelf-cover")?.naturalWidth > 0);
  if(!find(".shelf-title").textContent.includes("Alice") || !find(".shelf-author").textContent.includes("Carroll"))throw Error("Missing EPUB metadata on shelf");
  button("Continue").click();
  await until(
    () =>
      progress()?.includes("%") &&
      document.querySelectorAll(".passage-mark rect").length >= 2,
  );
  icon("Search in book").click();
  await until(() => find("input[type=search]"));
  input(find("input[type=search]"), "Cheshire");
  await sleep(300);
  button("Search").click();
  await until(() => find(".search-result"));
  find(".search-result").click();
  await until(
    () => find(".search-hit rect") && chapter()?.includes("Pig and Pepper"),
  );
  await sleep(450);
  const hit = find(".search-hit rect").getBoundingClientRect();
  const viewport = find(".reader-viewer").getBoundingClientRect();
  if (hit.right < viewport.left || hit.left > viewport.right)
    throw Error("Search match outside visible page");
  icon("Annotations").click();
  await until(() => find(".annotation-note")?.textContent === "Edited thought");
  button("Go to").click();
  await until(() => chapter()?.includes("Rabbit-Hole"));
  await sleep(420);
  icon("Annotations").click();
  await sleep(550);
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const win = getCurrentWindow();
  icon("Fullscreen").click();
  await sleep(800);
  if (!(await win.isFullscreen()) || !find(".is-fullscreen"))
    throw Error("Fullscreen entry failed");
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
  await sleep(750);
  if ((await win.isFullscreen()) || find(".is-fullscreen"))
    throw Error("Fullscreen exit failed");
  button("Appearance").click();
  await sleep(500);
  for (const [theme, bg] of [
    ["Dark", "rgb(24, 24, 24)"],
    ["Sepia", "rgb(244, 236, 216)"],
    ["Light", "rgb(255, 255, 255)"],
  ]) {
    button(theme).click();
    await until(() => getComputedStyle(frame().body).backgroundColor === bg);
  }
  const font = find("#reader-font-family");
  const original = font.value;
  font.value = font.options[4].value;
  font.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() =>
    getComputedStyle(frame().body).fontFamily.includes("Courier"),
  );
  font.value = original;
  font.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() =>
    getComputedStyle(frame().body).fontFamily.includes("Georgia"),
  );
  input(find("#reader-line-height"), 2);
  await until(
    () => getComputedStyle(frame().querySelector("p")).lineHeight === "36px",
  );
  input(find("#reader-line-height"), 1.65);
  await sleep(300);
  input(find("#reader-paragraph-spacing"), 1.5);
  await until(
    () => getComputedStyle(frame().querySelector("p")).marginBottom === "27px",
  );
  input(find("#reader-paragraph-spacing"), 0.8);
  await sleep(300);
  const width = find(".reader-viewer").clientWidth;
  input(find("#reader-margins"), 76);
  await until(() => find(".reader-viewer").clientWidth < width);
  await sleep(400);
  input(find("#reader-margins"), 48);
  await sleep(500);
  button("Scroll").click();
  await until(
    () =>
      progress()?.includes("%") &&
      !find(".page-turn-next") &&
      find(".epub-container")?.scrollHeight > 1000,
  );
  await until(() => find(".passage-mark rect"));
  const scroller = find(".epub-container");
  for (let n = 0; n < 30 && !chapter()?.includes("Pool of Tears"); n++) {
    scroller.scrollBy(0, 500);
    await sleep(240);
  }
  await until(() => chapter()?.includes("Pool of Tears"));
  button("Pages").click();
  await until(
    () =>
      find(".page-turn-next") &&
      progress()?.includes("%") &&
      chapter()?.includes("Pool of Tears"),
  );
  button("Prev chapter").click();
  await until(() => chapter()?.includes("Rabbit-Hole"));
  button("Appearance").click();
  await sleep(550);
  icon("Annotations").click();
  await until(() => find(".passage-mark rect"));
  for (let count = 2; count >= 0; count--) {
    button("Delete").click();
    await until(
      () => document.querySelectorAll(".annotation-item").length === count,
    );
  }
  await until(() => !find(".passage-mark"));
  icon("Annotations").click();
  await sleep(500);
}
async function checkSavedKey() {
  // Start with a real entry containing an intentionally invalid marker.
  // A saved key bypasses onboarding. Only explicit actions contact Sarvam.
  await until(() => button("Chat"));
  button("Chat").click();
  await until(() => find("#chat-input")?.disabled === false);
  if (find(".chat-context-bar input").checked)
    throw new Error("Context must be opt-in");
  const input = find("#chat-input");
  const question = "Reply OK";
  Object.getOwnPropertyDescriptor(
    HTMLTextAreaElement.prototype,
    "value",
  ).set.call(input, question);
  input.dispatchEvent(new Event("input", { bubbles: true }));
  await until(() => !button("Send").disabled);
  button("Send").click();
  await until(() =>
    find('[role="alert"]')?.textContent.includes("Sarvam rejected"),
  );
  if (input.value !== question || find(".conversation-item"))
    throw new Error(
      "Rejected chat should preserve the draft and leave history alone",
    );
  button("Settings").click();
  await until(() => button("Update key"));
  button("Remove key").click();
  await until(() => button("Cancel"));
  button("Cancel").click();
  await until(() => button("Test connection"));
  button("Remove key").click();
  await until(() => button("Cancel"));
  button("Remove key").click();
  await until(() => find(".connection-state")?.textContent === "No key saved");
}

async function test(url, savedKey) {
  if (!window.__TAURI_INTERNALS__)
    throw new Error("Expected a Tauri desktop window");
  if (savedKey) {
    await checkSavedKey();
  } else {
    await until(
      () => button("Read offline") && button("Connect")?.disabled === false,
    );
    if (find("input[type=password]") || !button("Connect"))
      throw new Error("Expected secure onboarding outside the WebView");
    button("Read offline").click();
  }
  await until(() => button("Chat"));
  button("Chat").click();
  await until(() => button("Connect Sarvam AI"));
  if (!find("#chat-input")?.disabled || !button("Send")?.disabled)
    throw new Error("Chat must be disabled without a saved key");
  button("Connect Sarvam AI").click();
  await until(
    () =>
      button("Connect") &&
      find(".connection-state")?.textContent === "No key saved",
  );
  await until(() => button("Library"));
  button("Library").click();
  await until(() => find("input[type=file]"));
  const picker = find("input[type=file]");
  const files = new DataTransfer();
  const response = await fetch(url);
  files.items.add(
    new File([await response.blob()], "alice.epub", {
      type: "application/epub+zip",
    }),
  );
  picker.files = files.files;
  picker.dispatchEvent(new Event("change", { bubbles: true }));
  await until(
    () =>
      frame()?.body.innerText.includes("Alice was beginning") &&
      progress()?.includes("%"),
  );

  await tools();
  frame().defaultView.focus();
  await until(() => document.activeElement === find(".reader-viewer"));
  for (const key of ["ArrowRight", "ArrowLeft", "PageDown", "PageUp"]) {
    const previous = x();
    document.activeElement.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }),
    );
    await until(() => x() !== previous);
    await sleep(100);
  }

  await turn("next");
  await turn("next");
  const saved = x();
  const { listBooks } = await import("/src/services/library.ts");
  const stored = (await listBooks())[0].location;
  const title = chapter();
  button("Library").click();
  await until(() => button("Continue"));
  button("Continue").click();
  await until(() => chapter() === title && progress()?.includes("%"));
  if (x() !== saved)
    throw Error(
      "restored " +
        x() +
        " expected " +
        saved +
        " saved " +
        stored +
        " now " +
        (await listBooks())[0].location,
    );
  button("Next chapter").click();
  await until(() => chapter()?.includes("Pool of Tears"));
  await turn("prev");
  await until(() => chapter() === title && x() > 0);
  await turn("next");
  await until(() => chapter()?.includes("Pool of Tears"));
  button("Prev chapter").click();
  await until(() => chapter() === title && x() === 0);

  button("Contents").click();
  await until(() => find(".toc-item"));
  await sleep(350);
  button("CHAPTER VI. Pig and Pepper").click();
  await until(() => chapter()?.includes("Pig and Pepper"));
  button("Contents").click();
  await sleep(400);
  button("Appearance").click();
  await until(() => find("#reader-font-size"));
  await sleep(400);
  const size = find("#reader-font-size");
  const setValue = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  ).set;
  const width = find(".epub-container").scrollWidth;
  for (const value of [26, 18]) {
    setValue.call(size, value);
    size.dispatchEvent(new Event("input", { bubbles: true }));
    await until(() =>
      value === 26
        ? find(".epub-container")?.scrollWidth > width
        : find(".epub-container")?.scrollWidth === width,
    );
  }
  button("Appearance").click();
  await sleep(400);
  button("Contents").click();
  await sleep(400);
  find(".toc-item").click();
  await until(() =>
    frame()?.body.innerText.includes("Project Gutenberg eBook"),
  );
  button("Contents").click();
  await sleep(400);
  while (!find(".page-turn-prev").disabled) await turn("prev");
  await until(() => frame()?.querySelector("img")?.naturalWidth > 0);

  const chapters = new Set();
  let turns = 0;
  while (!find(".page-turn-next").disabled) {
    await turn("next");
    if (chapter()?.startsWith("CHAPTER ")) chapters.add(chapter());
    turns++;
  }
  if (chapters.size !== 12 || !progress().endsWith("100%")) {
    throw new Error("Missing chapters or incorrect final progress");
  }
  return `PASS: ${turns} turns, ${chapters.size} chapters, ${progress()}`;
}

export async function checkReader(url, savedKey) {
  let painted = false;
  requestAnimationFrame(() => {
    painted = true;
  });
  const body = await test(url, savedKey).catch((error) => {
    const status = find('[role="alert"], .reader-overlay, .reader-toast');
    const details = [
      chapter(),
      progress(),
      status?.textContent,
      frame()?.readyState ?? "no chapter frame",
      painted ? "" : "no animation frame",
      document.visibilityState,
    ].filter(Boolean);
    return `FAIL: ${error.message} (${details.join(", ")}) ${error.stack}`;
  });
  await fetch(url, { method: "POST", body });
}
