"""Run the local reader in an isolated native Tauri profile on KDE Wayland."""
import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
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


def files():
    png = sp.check_output(["pdftoppm", "-f", "1", "-l", "1", "-scale-to", "640",
                           "-png", "-singlefile", SAMPLE])
    return {
        "/sample": SAMPLE.read_bytes(),
        "/olah": Path("tests/evaluation/cache/olah.html").read_bytes(),
        "/hostile": b'<!doctype html><html><body>Safe. <img src="https://example.invalid/a"><script>window.injected=true</script></body></html>',
        "/epub": Path("tests/fixtures/t04/epub/technical-sample.epub").read_bytes(),
        "/markdown": Path("tests/fixtures/t04/markdown/gradient-accumulation.md").read_bytes(),
        "/html": Path("tests/fixtures/t04/web/sparse-attention.html").read_bytes(),
        "/image": sp.check_output(["magick", "png:-", "pdf:-"], input=png),
        "/broken": b"%PDF-1.4\ntruncated",
        "/check.js": Path("tests/direct-flow.js").read_bytes(),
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
        if self.path in ("/desk", "/library", "/gallery", "/staging", "/direct", "/edition", "/source", "/returned",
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


def launch(server, folder, identifier, saved, restart, idle, build, headquarters=False, phase=None):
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
    (settings / "settings.ini").write_text(f"[Settings]\ngtk-enable-animations={int(phase == 'resume')}\n")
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
           if build else [runner, "src-tauri/target/debug/graceread"])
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
        server.files["/check.js"] = Path("tests/direct-flow.js").read_bytes()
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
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
