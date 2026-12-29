"""Run the local reader in an isolated native Tauri profile on KDE Wayland."""
import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import mmap
import os
from pathlib import Path
import re
import secrets
import signal
import socket
import sqlite3
import subprocess as sp
import sys
import tempfile
import threading
import time

SAMPLE = Path("/usr/share/doc/ijs/ijs_spec.pdf")
HOST = "127.0.0.1"


def check_radii(root):
    failures = []
    for path in sorted(Path(root).rglob("*.css")):
        css = re.sub(r"/\*.*?\*/", "", path.read_text(), flags=re.S)
        for match in re.finditer(r"(?:\bborder(?:-[\w-]+)?-radius|--gr-radius-(?:frame|pill))\s*:\s*([^;}]+)", css, re.I):
            value = match[1].strip()
            if not re.fullmatch(r"0(?:px)?|9999px|var\(--gr-radius-(?:frame|pill)\)", value):
                failures.append(f"{path} line {css.count(chr(10), 0, match.start()) + 1} — {value}")
    if failures:
        raise AssertionError("Intermediate radii found in " + ", ".join(failures))
    print(f"PASS  binary radii throughout {root}")


def visual_flow():
    # Keep the shared driver on the new visual contract when serving either
    # native or preview checks. A completion must still win over a stale event
    # in the journal, but must disappear from the reading tools.
    flow = Path("tests/direct-flow.js").read_text()
    return (flow.replace('opacity="0.25"', 'opacity="0.45"')
            .replace("rgba(245, 242, 235, 0.94)", "rgb(250, 248, 243)")
            .replace('check(!button("Outline"), "outline without chapters");',
                     'check(button("Outline"), "multi-page PDF outline");')
            .replace('check($(".reader-head [role=status]").innerText === "completed", "stale event");',
                     '''check(!$(".reader-head [role=status]"), "idle status");
                        await click("Activity");
                        check($("aside li:first-child[data-state=completed]"), "stale event");
                        await click("Close panel");''')).encode()


def files(cache=Path("tests/evaluation/cache")):
    png = sp.check_output(["pdftoppm", "-f", "1", "-l", "1", "-scale-to", "640",
                           "-png", "-singlefile", SAMPLE])
    return {
        "/sample": SAMPLE.read_bytes(),
        "/olah": (cache / "olah.html").read_bytes(),
        "/hostile": b'<!doctype html><html><body>Safe. <img src="https://example.invalid/a"><script>window.injected=true</script></body></html>',
        "/epub": Path("tests/fixtures/t04/epub/technical-sample.epub").read_bytes(),
        "/markdown": Path("tests/fixtures/t04/markdown/gradient-accumulation.md").read_bytes(),
        "/html": Path("tests/fixtures/t04/web/sparse-attention.html").read_bytes(),
        "/image": sp.check_output(["magick", "png:-", "pdf:-"], input=png),
        "/broken": b"%PDF-1.4\ntruncated",
        "/check.js": visual_flow(),
        **{"/assets/" + asset.name: asset.read_bytes() for asset in Path("dist/assets").iterdir()
           if asset.suffix in (".js", ".css")},
    }


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        data = self.server.files.get(self.path)
        if data is None:
            self.send_error(404)
            return
        self.send_response(200)
        mime = {".js": "text/javascript", ".css": "text/css", "": "text/html"}
        self.send_header("Content-Type", mime[Path(self.path).suffix])
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        if self.path == "/motion" and hasattr(self.server, "motion"):
            point = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            self.server.motion(*point)
            self.send_response(200)
            self.end_headers()
            return
        if self.path in ("/block-write", "/allow-write") and self.server.chapter_db:
            with sqlite3.connect(self.server.chapter_db) as db:
                if self.path == "/block-write":
                    db.execute("""CREATE TRIGGER reject_save BEFORE UPDATE ON edition_reading_state
                                  BEGIN SELECT RAISE(ABORT, 'offline fault'); END""")
                else:
                    db.execute("DROP TRIGGER reject_save")
            self.send_response(200)
            self.end_headers()
            return
        if self.path in ("/desk", "/library", "/gallery", "/staging", "/direct", "/paper", "/edition", "/source", "/returned",
                         "/settings", "/preview", "/activity", "/compose", "/blueprint", "/plate") and self.server.capture:
            folder = self.server.capture
            env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=(folder / "bus").read_text().strip(),
                       XDG_CONFIG_HOME=str(folder / "config"), XDG_DATA_HOME=str(folder / "data"))
            sp.run(["spectacle", "-b", "-n", "-f", "-o", folder / (self.path[1:] + ".png")],
                   env=env, check=True, timeout=15)
            self.send_response(200)
            self.end_headers()
            return
        if self.path != "/result":
            self.send_error(404)
            return
        self.server.result = self.rfile.read(int(self.headers["Content-Length"])).decode()
        self.send_response(200)
        self.end_headers()


def check_trace(trace, port):
    # Count every attempted IP connection/datagram, including failures, across
    # Rust, Poppler and WebKit. Only the exact loopback test server is allowed.
    inet = [line for line in trace.read_text().splitlines()
            if re.search(r"(?:sa_family=AF_INET|sin6?_port=)", line)]
    unexpected = [line for line in inet if f"htons({port})" not in line or HOST not in line]
    if unexpected or not inet:
        raise RuntimeError(f"External socket attempts: {len(unexpected)}. Traced IP calls: {len(inet)}.")
    print(f"  {len(inet)} loopback socket calls, zero external attempts", flush=True)


def launch(server, folder, identifier, saved, restart, idle, build, headquarters=False, phase=None, review_binary=None):
    # Capture only on an explicitly designated virtual display and private KWin bus.
    folder_name = os.getenv("T07_DIR" if phase else "T06_DIR")
    capture = Path(folder_name) if folder_name and saved and (phase or build is False) else None
    if capture:
        assert os.environ["WAYLAND_DISPLAY"] == "wayland-" + capture.name
    server.chapter_db = folder / identifier / "v1/library.sqlite3" if phase == "resume" else None
    server.capture = capture
    params = dict(phase=phase, capture=bool(capture), headquarters=headquarters, saved=saved, restart=restart, idle=idle, identifier=identifier)
    settings = folder / "gtk-3.0"
    settings.mkdir(exist_ok=True)
    (settings / "settings.ini").write_text(f"[Settings]\ngtk-enable-animations={int(phase == 'resume' or bool(review_binary))}\n")
    bootstrap = """
    <script>
    localStorage.setItem("graceread:reader-preferences",'{"adaptive":true}');
    const openDb = indexedDB.open.bind(indexedDB);
    indexedDB.open = (...args) => { window.storageOpened = true; return openDb(...args); };
    window.directTest = %s;
    window.forbidden = [];
    window.testInvoke = (command, args, options) => {
      if (command === "plugin:event|listen" && args.event === "job_changed")
        window.jobHandler = args.handler;
      if (command === "plugin:event|listen" && args.event === "composition_progress")
        window.progressHandler = args.handler;
      if (["start", "resume"].includes(window.directTest.phase) && ["start_job", "resume_job"].includes(command))
        return window.__TAURI_INTERNALS__.invoke(command, args, options);
      if ((command === "save_position" && document.querySelector(".publication")) ||
          (window.linear && command === "render_page") ||
          ["start_job", "resume_job", "extract_page", "sarvam_test", "sarvam_connect", "sarvam_disconnect"].includes(command)) {
        window.forbidden.push(command);
        return Promise.reject("Forbidden reader command");
      }
      return window.__TAURI_INTERNALS__.invoke(command, args, options);
    };
    </script>""" % json.dumps(params)
    # Observe the application call site in the test server only. Tauri's
    # native invoke property is immutable. Never write to the shipped bundle.
    for path in server.files:
        if path.startswith("/assets/") and path.endswith(".js"):
            server.files[path] = server.files[path].replace(b"window.__TAURI_INTERNALS__.invoke(", b"window.testInvoke(")
    assert any(b"window.testInvoke(" in data for data in server.files.values())
    index = Path("dist/index.html").read_text().replace("<head>", "<head>" + bootstrap)
    server.files["/"] = index.replace("</body>", '<script type="module" src="/check.js"></script></body>').encode()
    server.result = None
    trace = folder / "trace"
    port = server.server_port
    runner = folder / "runner"
    runner.write_text('#!/bin/sh\nexec strace -s 0 -f -e trace=connect,sendto,sendmsg,sendmmsg '
                      '-o "$TEST_TRACE" -- "$@"\n')
    runner.chmod(0o700)
    config = {"identifier": identifier, "build": {"devUrl": f"http://{HOST}:{port}", "beforeDevCommand": ""}}
    env = dict(os.environ, XDG_DATA_HOME=str(folder), XDG_CONFIG_HOME=str(folder), XDG_CACHE_HOME=str(folder),
               GDK_BACKEND="wayland", TEST_TRACE=str(trace),
               CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=str(runner))
    if phase and build:
        # Compile the offline transport only into this workspace test binary.
        wrapper = folder / "rustc-workspace"
        wrapper.write_text('#!/bin/sh\nexec "$@" --cfg graceread_desktop_test\n')
        wrapper.chmod(0o700)
        env["RUSTC_WORKSPACE_WRAPPER"] = str(wrapper)
    cmd = (["npm", "run", "tauri", "dev", "--", "--no-watch", "-c", json.dumps(config)]
           if build else [runner, review_binary or "src-tauri/target/debug/graceread"])
    child = sp.Popen(cmd, env=env, start_new_session=True)
    try:
        status = child.wait(timeout=180 + idle/1000)
        if status or server.result != "PASS":
            raise RuntimeError(f"Desktop exit {status}, result {server.result}")
    finally:
        if child.poll() is None:
            os.killpg(child.pid, signal.SIGTERM)
            child.wait(timeout=10)
    check_trace(trace, port)


def run(folder, identifier, port, saved, quick, build):
    with ThreadingHTTPServer((HOST, port), Handler) as server:
        server.files = files()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            launch(server, folder, identifier, saved, False, 3200 if quick else 93000, build)
            # Real SQLite checkpoints, no key, grant, prompt or page image in the journal.
            with sqlite3.connect(folder / identifier / "v1/library.sqlite3") as db:
                assert db.execute("PRAGMA user_version").fetchone() == (5,)
                assert db.execute("SELECT count(*) FROM jobs").fetchone() == (0,)
                scan, = db.execute("SELECT id FROM documents WHERE format='pdf' AND page_count=1").fetchone()
                db.executemany("""INSERT INTO jobs
                    (id, kind, document, page, state, version, provider_job_id, error_code, created_at, updated_at)
                    VALUES (?,?,?,?,?,3,?,?,1,1)""", [
                    ("checkpoint", "ocr", scan, 1, "submitted", "offline-checkpoint", None),
                    ("interrupted", "test", None, None, "sending", None, None),
                    ("rejected", "test", None, None, "failed", None, "invalidKey"),
                ])
            launch(server, folder, identifier, saved, True, 3200, False)
        finally:
            server.shutdown()
    root = folder / identifier / "v1"
    with sqlite3.connect(root / "library.sqlite3") as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert db.execute("PRAGMA user_version").fetchone() == (5,)
        assert dict(db.execute("SELECT id,state FROM jobs")) == {
            "checkpoint": "cancelled", "interrupted": "uncertain", "rejected": "failed"}
        assert db.execute("SELECT count(*) FROM documents").fetchone() == (7,)
        assert db.execute("SELECT count(transcription) FROM pages").fetchone() == (0,)
        assert db.execute("SELECT page,quote,body FROM notes").fetchone() == (
            2, "IJS Protocol Specification", "Updated locally")
    original = SAMPLE.read_bytes()
    name = hashlib.sha256(original).hexdigest() + ".pdf"
    assert (root / "sources" / name).read_bytes() == original
    print("PASS  import, search, annotation, backtracking, idle, scan, damage, restart and storage", flush=True)


def chapter_case(folder, identifier, port, saved):
    with ThreadingHTTPServer((HOST, port), Handler) as server:
        server.files = files()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for phase in (("start", "resume") if saved else ("reopen",)):
                launch(server, folder, identifier, saved, phase != "start", 0,
                       phase == "start", phase=phase)
                with sqlite3.connect(folder / identifier / "v1/library.sqlite3") as db:
                    assert db.execute("PRAGMA user_version").fetchone() == (5,)
                    assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                    expected = ["cancelled"] + (["fetching"] if phase == "start" else ["completed"] * 2)
                    assert db.execute("SELECT state,chapter_index,first_page,page_count FROM jobs "
                                      "ORDER BY created_at").fetchall() == [(state, 1, 2, 1) for state in expected]
                    assert db.execute("SELECT count(*) FROM editions").fetchone() == (expected.count("completed"),)
                    if phase != "start":
                        assert db.execute("SELECT selected_edge_index,selected_node_id,guidance_snoozed "
                                          "FROM edition_reading_state s JOIN editions e ON s.edition=e.id "
                                          "ORDER BY e.version").fetchall() == [(0, None, 1), (None, "Streams", 0)]
                        assert db.execute("SELECT page,offset FROM documents WHERE id IN (SELECT document FROM jobs)").fetchall() == [(3, 0)]
                        assert db.execute("SELECT body FROM notes").fetchall() == [("Direct only",)]
        finally:
            server.shutdown()
    print("PASS  native chapter and checkpoint resume" if saved else "PASS  offline edition replay without key")


def matrix(quick, chapter_only=False):
    identifier = "com.graceread.test" + secrets.token_hex(10)
    attrs = ["service", identifier, "target", "default", "username", "sarvam"]
    with socket.socket() as sock:
        sock.bind((HOST, 0))
        port = sock.getsockname()[1]
    for saved in ([True] if chapter_only else [False, True]):
        if saved:
            sp.run(["secret-tool", "store", "--label=GraceRead isolated test", *attrs],
                   input=secrets.token_hex(24).encode(), check=True)
        try:
            for offline in ([] if chapter_only else [False, True]):
                print(f"Keyring entry {saved}, offline {offline}", flush=True)
                with tempfile.TemporaryDirectory(prefix="graceread-direct-") as name:
                    if offline:
                        sp.run(["unshare", "-cn", "--keep-caps", sys.executable, __file__, "--isolated",
                                name, identifier, str(port), str(int(saved)), str(int(quick))], check=True)
                    else:
                        run(Path(name), identifier, port, saved, quick, not saved)
            if saved:
                with tempfile.TemporaryDirectory(prefix="graceread-chapter-") as name:
                    isolated = ["unshare", "-cn", "--keep-caps", sys.executable, __file__, "--isolated",
                                name, identifier, str(port)]
                    sp.run([*isolated, "1", "chapter"], check=True)
                    # Remove only this disposable profile's test entry before restart.
                    sp.run(["secret-tool", "clear", *attrs], check=True)
                    saved = False
                    sp.run([*isolated, "0", "chapter"], check=True)
        finally:
            if saved:
                sp.run(["secret-tool", "clear", *attrs], check=True)


def composition_preview(port, reduced):
    """Exercise the built frontend in ephemeral WebKit with no native command bridge."""
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    gi.require_version("WebKit2", "4.1")
    from gi.repository import Gdk, Gtk, GLib, WebKit2

    with ThreadingHTTPServer((HOST, port), Handler) as server:
        server.capture = None
        server.result = None
        server.files = {"/assets/" + path.name: path.read_bytes()
                        for path in Path("dist/assets").iterdir() if path.suffix in (".js", ".css")}
        server.files["/check.js"] = visual_flow()
        params = json.dumps(dict(preview=True, reduced=reduced))
        bootstrap = f'<script>window.directTest={params}</script><script src="/check.js"></script>'
        server.files["/"] = Path("dist/index.html").read_text().replace("<head>", "<head>" + bootstrap).encode()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        # Override the preference only in this disposable GTK process.
        Gtk.Settings.get_default().set_property("gtk-enable-animations", not reduced)
        view = WebKit2.WebView.new_with_context(WebKit2.WebContext.new_ephemeral())
        window = Gtk.Window(title="GraceRead · Offline composition preview")
        # Drive only the scripted input in this mock profile. In particular,
        # desktop wheel events must not race the restore and zoom measurements.
        window.set_accept_focus(False)
        window.set_default_size(*((920, 600) if reduced else (1100, 820)))
        view.connect("scroll-event", lambda *_: True)
        window.add(view)
        window.show_all()
        def motion(x, y):
            event = Gdk.Event.new(Gdk.EventType.MOTION_NOTIFY)
            event.motion.window = view.get_window()
            event.motion.x, event.motion.y = x, y
            event.set_device(view.get_display().get_default_seat().get_pointer())
            view.event(event)
            return False

        server.motion = lambda x, y: GLib.idle_add(motion, x, y)
        view.load_uri(f"http://{HOST}:{server.server_port}/")

        def done():
            if server.result is None:
                return True
            Gtk.main_quit()
            return False

        GLib.timeout_add(100, done)
        GLib.timeout_add_seconds(100, Gtk.main_quit)
        Gtk.main()
        window.destroy()
        server.shutdown()
        if server.result != "PASS":
            raise RuntimeError(f"Composition preview result {server.result}")
        print("PASS  offline WebKit composition preview with mock IPC, reduced motion", reduced)


# Single launch. Reuse the native chapter fixture and the built webview,
# without the idle, recovery, fault injection or restart matrix.
REVIEW = r"""
async function review() {
  check(await invoke("plugin:app|identifier") === identifier, "offline test binary");
  // Only staging is part of the visual review during composition.
  const snapshot = capture;
  capture = name => name === "staging" ? snapshot(name) : undefined;
  await nativeChapter("start");
  capture = snapshot;
  await until(() => $(".focal img.drawing")?.naturalWidth, "verified plate", 450);
  $(".focal .plate").click();
  await until(() => $('.publication[aria-busy=false]'), "open edition");
  await click("Next beat");
  await returnDesk();
  await until(() => $(".focal .progress") && $(".focal img")?.naturalWidth, "saved beat");
  document.activeElement.blur();
  await until(() => getComputedStyle($(".focal .plate-meta")).opacity === "0", "quiet desk");
  await capture("desk");
  $(".focal .plate").focus();
  await until(() => getComputedStyle($(".focal .plate-meta")).opacity === "1", "desk focus");
  await capture("plate");
  await click("Read Directly");
  await until(() => $(".flow"), "direct");
  await click("Outline");
  $(".outline button:nth-child(2)").click();
  await until(() => $(".pager input").value === "2" && $(".flow"), "chapter");
  await click("Outline");
  check(!$(".reader-head [role=status]") && $(".outline [aria-current]"), "outline status");
  await capture("direct");
  await escapeOutline();
  await returnDesk();
  await until(() => $(".focal .drawing")?.naturalWidth, "edition plate");
  $(".focal .plate").click();
  await until(() => $('.publication[aria-busy=false]'), "resume");
  await click("Previous beat");
  await until(() => $('[data-edge="0"]'), "first relationship");
  $('[data-edge="0"]').click();
  await until(() => $(".mention[aria-pressed=true]")?.innerText === "feeds", "linked edge");
  await nativeInk('.gr-edge[data-edge-index="0"] .gr-edge-path');
  visualChecks();
  await capture("edition");
  await click("Show detail");
  await click("Snooze guidance");
  const citation = $(".claim .citation");
  citation.click();
  await until(() => $(".aperture .match"), "evidence");
  check(Array.from(document.querySelectorAll(".aperture .match"), el => el.dataset.word).join() ===
    "1,2,3,4,5,6,7", "word range");
  await capture("source");
  window.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
  await until(() => document.activeElement === citation, "citation focus");
  await capture("returned");
  await returnDesk();

  const batch = new DataTransfer();
  for (const [path, name] of Object.entries(window.corpus))
    batch.items.add(new File([await (await fetch("/" + path)).blob()], name));
  $(".desk").dispatchEvent(new DragEvent("drop", {dataTransfer:batch, bubbles:true, cancelable:true}));
  await click("Read Directly (Local)");
  await until(() => document.querySelectorAll(".queue li button:not([aria-label])").length === batch.files.length
    && !button("Close").disabled, "cached library", 800);
  await click("Close");
  await click("Library");
  await until(() => $(".archive img.drawing")?.naturalWidth, "library");
  const plate = $(".archive img.drawing").closest(".plate");
  document.activeElement.blur();
  const meta = plate.closest(".work").querySelector(".plate-meta");
  await until(() => getComputedStyle(meta).opacity === "0", "quiet library");
  await capture("library");
  plate.focus();
  await until(() => getComputedStyle(meta).opacity === "1", "library focus");
  await capture("gallery");
  for (const size of [170, 212, 390]) {
    type(".filters input[type=range]", String(size));
    await sleep(200);
    const art = plate.querySelector("img").getBoundingClientRect();
    const footer = meta.getBoundingClientRect();
    check(art.height > 0 && art.bottom <= footer.top + 1, "overlapping footer " + size);
  }
  const paper = (await invoke("list_documents")).find(doc => doc.id === window.paperId);
  check(paper?.format === "pdf", "corpus digest");
  $('[data-id="' + paper.id + '"]').click();
  await page(1);
  await click("Next page");
  await page(2);
  await click("Zoom in");
  const width = $(".viewport").clientWidth;
  await click("Outline");
  check($(".page-index [aria-current]")?.textContent === "2" &&
    $(".viewport").clientWidth === width, "page outline moved the sheet");
  check($(".viewport").getBoundingClientRect().bottom <= $(".pager").getBoundingClientRect().top,
    "pager covers document");
  await capture("paper");
  await escapeOutline();
  check(!window.forbidden.length, "unexpected command");
}
async function escapeOutline() {
  window.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape"}));
  await until(() => !$("#reader-outline") && document.activeElement === button("Outline"), "outline focus");
}
"""


def review(binary, cache):
    sp.run(["ip", "link", "set", "lo", "up"], check=True)
    if [name for _, name in socket.if_nameindex()] != ["lo"] or sp.check_output(["ip", "route"]):
        raise RuntimeError("Review requires a loopback-only network namespace")
    # The chapter build embeds its disposable service ID and random dev port.
    with binary.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as image:
        if image.find(b"Water pathways") < 0 or image.find(b"chapter: 1\npages: 2-2") < 0:
            raise RuntimeError("Expected the desktop test build with scripted transport")
        identifier, = set(re.findall(rb"com\.graceread\.test[0-9a-f]{20}", image))
        port, = set(re.findall(rb"http://127\.0\.0\.1:([0-9]{4,5})", image))
    identifier = identifier.decode()
    attrs = ["service", identifier, "target", "default", "username", "sarvam"]
    if sp.run(["secret-tool", "lookup", *attrs], stdout=sp.DEVNULL).returncode == 0:
        raise RuntimeError("Test service already in use")
    with tempfile.TemporaryDirectory(prefix="gr-review-") as name, ThreadingHTTPServer((HOST, int(port)), Handler) as server:
        folder = Path(name)
        server.files = files(cache)
        corpus = {}
        for item in json.loads(Path("tests/evaluation/manifest.json").read_text())["fixtures"]:
            key = item["id"]
            if item["kind"] != "paper" and key != "olah":
                continue
            ext = ".html" if key == "olah" else ".pdf"
            data = (cache / (key + ext)).read_bytes()
            assert hashlib.sha256(data).hexdigest() == item["sha256"]
            server.files["/" + key] = data
            corpus[key] = item["title"] + ext
        paper = hashlib.sha256(server.files["/bitcoin"]).hexdigest()
        script = f"window.corpus={json.dumps(corpus)};window.paperId='{paper}';\n" + REVIEW
        driver = server.files["/check.js"]
        if driver.count(b"\nverify()\n") != 1:
            raise RuntimeError("Desktop capture entry point changed")
        server.files["/check.js"] = script.encode() + driver.replace(b"\nverify()\n", b"\nreview()\n")
        threading.Thread(target=server.serve_forever, daemon=True).start()
        display = "wayland-" + folder.name
        env = dict(os.environ, XDG_CONFIG_HOME=str(folder / "config"), XDG_DATA_HOME=str(folder / "data"))
        command = ["dbus-run-session", "--", "sh", "-c",
                   'echo "$DBUS_SESSION_BUS_ADDRESS" > "$1/bus"; exec kwin_wayland --virtual --width 1360 '
                   '--height 940 --no-lockscreen --no-global-shortcuts --socket "$2"', "review", name, display]
        with (folder / "kwin.log").open("w") as log:
            desktop = sp.Popen(command, env=env, stdout=log, stderr=log, start_new_session=True)
            try:
                for _ in range(100):
                    if (Path(os.environ["XDG_RUNTIME_DIR"]) / display).is_socket():
                        break
                    time.sleep(.1)
                else:
                    raise RuntimeError((folder / "kwin.log").read_text()[-1200:])
                os.environ.update(T07_DIR=name, WAYLAND_DISPLAY=display)
                sp.run(["secret-tool", "store", "--label=GraceRead offline review", *attrs],
                       input=secrets.token_hex(24).encode(), check=True)
                try:
                    launch(server, folder, identifier, True, False, 0, False, phase="start", review_binary=binary)
                finally:
                    sp.run(["secret-tool", "clear", *attrs], check=True)
                for shot in "desk plate library gallery staging direct paper edition source returned".split():
                    target = Path("docs/t08-review") / (shot + ".png")
                    target.write_bytes((folder / target.name).read_bytes())
                print("PASS  ten native review captures")
            finally:
                if desktop.poll() is None:
                    os.killpg(desktop.pid, signal.SIGTERM)
                    desktop.wait(timeout=10)
                server.shutdown()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--review", type=Path, help="capture using an existing offline chapter test executable")
    parser.add_argument("--cache", type=Path, default=Path("tests/evaluation/cache"))
    parser.add_argument("--review-isolated", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--radii", action="store_true", help="audit every stylesheet under src, including retired surfaces")
    parser.add_argument("--headquarters", action="store_true", help="exercise the local import capsule and plates")
    parser.add_argument("--composition-preview", action="store_true", help="run built UI with mock IPC only")
    parser.add_argument("--chapter", action="store_true", help="only run isolated native composition")
    parser.add_argument("--quick", action="store_true", help="omit the 90 second idle regression")
    parser.add_argument("--isolated", nargs=5, help=argparse.SUPPRESS)
    parser.add_argument("--webkit-port", type=int, help=argparse.SUPPRESS)
    parser.add_argument("--webkit-reduced", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.radii:
        check_radii("src")
    elif args.review:
        if args.review_isolated:
            review(args.review, args.cache)
        else:
            sp.run(["unshare", "-cn", "--keep-caps", sys.executable, __file__, "--review-isolated",
                    "--review", args.review, "--cache", args.cache], check=True)
    elif args.composition_preview:
        check_radii("dist/assets")
        with tempfile.TemporaryDirectory(prefix="graceread-preview-") as folder:
            trace = Path(folder) / "trace"
            with socket.socket() as sock:
                sock.bind((HOST, 0))
                port = sock.getsockname()[1]
            for flags in ([], ["--webkit-reduced"]):
                sp.run(["strace", "-s", "0", "-f", "-e", "trace=connect,sendto,sendmsg,sendmmsg",
                        "-o", trace, sys.executable, __file__, "--webkit-port", str(port), *flags], check=True)
                check_trace(trace, port)
    elif args.webkit_port:
        composition_preview(args.webkit_port, args.webkit_reduced)
    elif args.headquarters:
        with tempfile.TemporaryDirectory(prefix="graceread-desk-") as folder, ThreadingHTTPServer((HOST, 0), Handler) as server:
            server.files = files()
            threading.Thread(target=server.serve_forever, daemon=True).start()
            identifier = "com.graceread.test" + secrets.token_hex(10)
            try:
                for restart in (False, True):
                    launch(server, Path(folder), identifier, False, restart, 0, not restart, True)
            finally:
                server.shutdown()
        print("PASS  headquarters, import and restart")
    elif args.isolated:
        name, ident, port, saved, quick = args.isolated
        sp.run(["ip", "link", "set", "lo", "up"], check=True)
        assert [name for _, name in socket.if_nameindex()] == ["lo"]
        assert not sp.check_output(["ip", "route"])
        if quick == "chapter":
            chapter_case(Path(name), ident, int(port), bool(int(saved)))
        else:
            run(Path(name), ident, int(port), bool(int(saved)), bool(int(quick)), False)
    else:
        matrix(args.quick, args.chapter)
