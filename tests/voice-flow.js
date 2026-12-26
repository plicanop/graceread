const find = (selector) => document.querySelector(selector);
const button = (title) =>
  [...document.querySelectorAll("button")].find(
    (b) =>
      b.getAttribute("aria-label") === title || b.textContent.trim() === title,
  );
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function until(check) {
  const start = performance.now();
  while (!check()) {
    const error = find('[role="alert"] span');
    if (error) throw Error(error.innerText);
    if (performance.now() - start > 22000) throw Error("Timed out at " + check);
    await sleep(40);
  }
}
function input(el, text) {
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value").set.call(
    el,
    text,
  );
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

async function test(send) {
  async function checkOutput(expected, phase) {
    await sleep(450);
    await send("monitor");
    await sleep(700);
    const measured = await (await send("level")).text();
    if (measured !== expected) throw Error("Unexpected audio during " + phase);
  }
  await until(() => button("Settings"));
  button("Settings").click();
  await until(() => button("Test connection"));
  if (
    find("#stt-language").length !== 24 ||
    find("#tts-language").length !== 11
  )
    throw Error("Missing languages");
  const language = find("#tts-language");
  language.value = "gu-IN";
  language.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => find("#tts-speaker").value.includes("_gu_"));
  language.value = "en-IN";
  language.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => find("#tts-speaker").value.includes("_en_"));
  find("#stt-code-mix").click();
  input(find("#tts-pace"), "1.1");
  find("#auto-speak").click();
  button("Chat").click();
  await until(() => button("Dictate with Sarvam"));
  const draft = find("#chat-input");
  input(draft, "Draft");
  button("Dictate with Sarvam").click();
  await until(
    () => find(".dictation-status strong")?.textContent === "Listening",
  );
  if (!button("Send").disabled) throw Error("Sending enabled while recording");
  await send("sample");
  await until(() =>
    find(".dictation-status span")?.textContent.toLowerCase().includes("book"),
  );
  await until(() => draft.value.toLowerCase().includes("book"));
  button("Stop dictation").click();
  await until(() => button("Dictate with Sarvam"));
  if (!draft.value.startsWith("Draft ") || find(".chat-message"))
    throw Error("Draft overwritten or auto-sent");
  input(
    draft,
    "Tell me about reading in the library in three short sentences.",
  );
  draft.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Enter",
      bubbles: true,
      cancelable: true,
    }),
  );
  await sleep(250);
  if (find(".chat-message")) throw Error("Dictation submitted by Enter");
  button("Send").click();
  await until(() => button("Pause playback"));
  await checkOutput("speech", "automatic playback");
  button("Pause playback").click();
  await until(() => button("Resume playback"));
  await checkOutput("quiet", "pause");
  button("Resume playback").click();
  await until(() => button("Pause playback"));
  await checkOutput("speech", "resume");
  button("Stop playback").click();
  await until(() => button("Read aloud"));
  await checkOutput("quiet", "stop");
  button("Read aloud").click();
  await until(() => button("Pause playback"));
  await checkOutput("speech", "manual playback");
  button("Settings").click();
  await checkOutput("quiet", "leaving chat");
  await until(
    () =>
      find("#auto-speak")?.checked &&
      find("#stt-code-mix")?.checked &&
      find("#tts-pace").value === "1.1",
  );
  find("#auto-speak").click();
  button("Chat").click();
  await until(() => button("Read aloud"));
  const replies = () => document.querySelectorAll(".chat-markdown").length;
  const before = replies();
  button("Start voice").click();
  const phase = () => find(".voice-turn strong")?.textContent;
  await until(() => phase() === "Listening");
  await send("sample");
  await until(() =>
    find(".voice-turn p")?.textContent.toLowerCase().includes("book"),
  );
  await until(() => phase() === "Speaking");
  if (replies() !== before + 1)
    throw Error("Voice reply missing or duplicated");
  await checkOutput("speech", "voice response");
  button("Interrupt and speak").click();
  await until(() => phase() === "Listening");
  await checkOutput("quiet", "interruption");
  button("End voice").click();
  await until(() => button("Start voice"));
  if (replies() !== before + 1) throw Error("Stale response");
}

export async function checkVoice(url) {
  const send = (body) => fetch(url, { method: "POST", body });
  try {
    await test(send);
    await send("PASS");
  } catch (error) {
    await send("FAIL: " + error.message);
  }
}
