// Linux desktop regression test. Use the text-only Project Gutenberg EPUB of
// Alice's Adventures in Wonderland (#11). Run from the repository root:
// node tests/reader-desktop.mjs /path/to/pg11.epub
// Optional --saved-key exercises a rejected key against live Sarvam using secret-tool.
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

if (process.platform !== "linux" || !process.argv[2]) {
  throw new Error("On Linux, supply the path to the Gutenberg #11 EPUB.");
}
// --companion uses live Sarvam credits for the supplied public-domain test book.
const scan = process.argv.includes("--scan");
const companion = scan || process.argv.includes("--companion");
if (companion && process.argv.includes("--saved-key"))
  throw Error("Run connection tests separately.");
const epub = readFileSync(process.argv[2]);
const profile = mkdtempSync(join(tmpdir(), "graceread-test-"));
writeFileSync(
  join(profile, "user-dirs.dirs"),
  `XDG_DOWNLOAD_DIR="${profile}"\n`,
);
const root = mkdtempSync("reader-test-");
// The OS keyring is shared across XDG profiles. Use a fresh service for every run.
const identifier = "com.graceread." + root;
const savedKey = process.argv.includes("--saved-key");
const attributes = [
  "service",
  identifier,
  "target",
  "default",
  "username",
  "sarvam",
];
const server = createServer((req, res) => {
  if (req.headers.origin !== "http://localhost:1420") {
    res.writeHead(403).end();
    return;
  }
  res.setHeader("Access-Control-Allow-Origin", req.headers.origin);
  if (req.url === "/" + root && req.method === "GET") {
    res.end(epub);
  } else if (req.url === "/" + root && req.method === "POST") {
    let message = "";
    req.on("data", (chunk) => {
      message += chunk;
    });
    req.on("end", () => {
      res.end();
      console.log(message);
      if (message.startsWith("PASS")) {
        if (companion) return finish(0);
        const file = readdirSync(profile).find((name) =>
          name.startsWith("GraceRead-annotations-"),
        );
        const exported =
          file &&
          JSON.parse(readFileSync(join(profile, file), "utf8")).annotations;
        if (
          exported?.length === 3 &&
          exported.every((item) => item.cfi.startsWith("epubcfi(")) &&
          exported.some((item) => item.note === "Edited thought") &&
          exported.some((item) => item.type === "bookmark") &&
          exported.some((item) => item.type === "highlight")
        ) {
          console.log(
            "PASS: exported 3 annotations to the isolated Downloads folder",
          );
          finish(0);
          return;
        }
        console.error("Missing annotation export");
      }
      finish(1);
    });
  } else {
    res.writeHead(404).end();
  }
});
let child;
let finished = false;
function finish(code) {
  if (finished) return;
  finished = true;
  process.exitCode = code;
  clearTimeout(timeout);
  server.close();
  if (child?.pid && child.exitCode === null) process.kill(-child.pid, "SIGINT");
}
const timeout = setTimeout(() => {
  console.error("Timed out waiting for the desktop reader");
  finish(1);
}, 180000);
process.once("SIGINT", () => finish(130));
process.once("SIGTERM", () => finish(143));

try {
  if (savedKey) {
    const result = spawnSync(
      "secret-tool",
      ["store", "--label=GraceRead connection test", ...attributes],
      {
        input: "invalid-" + root,
      },
    );
    if (result.status !== 0)
      throw new Error("Could not create the isolated keyring entry");
  }
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = `http://127.0.0.1:${server.address().port}/${root}`;
  const page = readFileSync("index.html", "utf8").replace(
    "</body>",
    `<script type="module">import { checkReader } from "/tests/${companion ? "companion" : "reader"}-flow.js";
      checkReader("${url}", ${savedKey}, ${scan})</script></body>`,
  );
  writeFileSync(join(root, "index.html"), page);
  const config = {
    identifier: companion ? undefined : identifier,
    app: {
      windows: [
        { label: "main", url: root + "/index.html", width: 1240, height: 820 },
      ],
    },
  };
  child = spawn(
    "npm",
    ["run", "tauri", "dev", "--", "--config", JSON.stringify(config)],
    {
      stdio: "inherit",
      detached: true,
      env: {
        ...process.env,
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
  if (savedKey) spawnSync("secret-tool", ["clear", ...attributes]);
  // Both paths are unique temporary directories created by this test.
  rmSync(root, { recursive: true, force: true });
  rmSync(profile, { recursive: true, force: true });
}
