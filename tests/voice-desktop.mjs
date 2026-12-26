// Opt-in Linux test. Uses the app's saved credential and live Sarvam credits.
// Requires PipeWire/PulseAudio, the ALSA pulse plugin and espeak-ng.
// Run node tests/voice-desktop.mjs with the dev server stopped.
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

if (process.platform !== "linux") throw new Error("Linux is required");
const profile = mkdtempSync(join(tmpdir(), "voice-test-"));
const root = mkdtempSync("voice-test-");
const sink = "graceread_test_" + process.pid;
const pulse = (...args) =>
  execFileSync("pactl", args, { encoding: "utf8" }).trim();
let moduleId, child, monitor;
let checking = false;
let audible = false;
let finished = false;
const server = createServer((req, res) => {
  if (
    req.headers.origin !== "http://localhost:1420" ||
    req.url !== "/" + root ||
    req.method !== "POST"
  ) {
    res.writeHead(403).end();
    return;
  }
  res.setHeader("Access-Control-Allow-Origin", req.headers.origin);
  let data = "";
  req.on("data", (chunk) => {
    data += chunk;
  });
  req.on("end", () => {
    if (data === "sample") {
      const source = spawn("espeak-ng", [
        "--stdout",
        "-s",
        "145",
        "I am reading a wonderful book about a rabbit in a library.",
      ]);
      source.stdout.pipe(spawn("paplay", ["--device=" + sink]).stdin);
    } else if (data === "monitor") {
      checking = true;
      audible = false;
    } else if (data === "level") {
      res.end(audible ? "speech" : "quiet");
      return;
    } else {
      console.log(data);
      finish(data === "PASS" ? 0 : 1);
    }
    res.end();
  });
});
function finish(code) {
  if (finished) return;
  finished = true;
  process.exitCode = code;
  clearTimeout(timer);
  if (child?.pid && child.exitCode === null) process.kill(-child.pid, "SIGINT");
  monitor?.kill();
  server.close();
}
const timer = setTimeout(() => finish(1), 150000);
process.once("SIGINT", () => finish(130));
process.once("SIGTERM", () => finish(143));

try {
  moduleId = pulse(
    "load-module",
    "module-null-sink",
    "sink_name=" + sink,
    "sink_properties=priority.session=1",
  );
  if (!pulse("list", "short", "sources").includes(sink + ".monitor"))
    throw new Error("Virtual input unavailable");
  // Explicit devices in a process-local ALSA config. No hardware input fallback.
  const config = join(profile, "alsa.conf");
  writeFileSync(
    config,
    `pcm.default {
    type asym
    capture.pcm { type pulse device "${sink}.monitor" }
    playback.pcm { type pulse device "${sink}" }
  }\n`,
  );
  monitor = spawn("parec", [
    "--device=" + sink + ".monitor",
    "--format=s16le",
    "--channels=1",
    "--latency-msec=50",
  ]);
  monitor.stdout.on("data", (chunk) => {
    if (!checking || audible) return;
    for (let i = 1; i < chunk.length; i += 2) {
      if (Math.abs(chunk.readInt16LE(i - 1)) > 500) {
        audible = true;
        break;
      }
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = "http://127.0.0.1:" + server.address().port + "/" + root;
  writeFileSync(
    join(root, "index.html"),
    readFileSync("index.html", "utf8").replace(
      "</body>",
      `<script type="module">import { checkVoice } from "/tests/voice-flow.js"; checkVoice("${url}")</script></body>`,
    ),
  );
  const app = {
    windows: [
      { label: "main", url: root + "/index.html", width: 1100, height: 750 },
    ],
  };
  child = spawn(
    "npm",
    ["run", "tauri", "dev", "--", "--config", JSON.stringify({ app })],
    {
      detached: true,
      stdio: "inherit",
      env: {
        ...process.env,
        ALSA_CONFIG_PATH: config,
        PULSE_SINK: sink,
        PULSE_SOURCE: sink + ".monitor",
        XDG_DATA_HOME: profile,
        XDG_CONFIG_HOME: profile,
        XDG_CACHE_HOME: profile,
        WEBKIT_DISABLE_DMABUF_RENDERER: "1",
      },
    },
  );
  await once(child, "exit");
} finally {
  finish(1);
  if (moduleId) pulse("unload-module", moduleId);
  rmSync(root, { recursive: true, force: true });
  rmSync(profile, { recursive: true, force: true });
}
