"""Run the two exact ignored Rust tests with separate environments and output files."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from corpus import BASE

ROOT = BASE.parents[1]
LOCAL = "library::tests::evaluation::local"
LIVE = "sarvam::evaluation::synthetic_evidence"
# The import filename carries the format for detection (Markdown needs .md).
INPUT_NAME = {"epub": "input.epub", "markdown": "input.md",
              "html": "input.html", "web": "input.html"}


def input_name(kind):
    return INPUT_NAME.get(kind, "input.pdf")


def build():
    completed = subprocess.run([
        "cargo", "test", "--offline", "--locked", "--lib", "--no-run",
        "--manifest-path", "src-tauri/Cargo.toml", "--message-format=json",
    ], cwd=ROOT, capture_output=True, check=True, timeout=900)
    for line in completed.stdout.splitlines():
        artifact = json.loads(line)
        if (artifact.get("reason") == "compiler-artifact"
                and artifact["target"]["name"] == "graceread_lib" and artifact.get("executable")):
            return artifact["executable"]
    raise ValueError("Test executable unavailable")


def trace_command(log):
    # Follow Poppler too. Block socket creation before a request can leave, even on
    # an online host. execve proves the trace covered a launched child. Only
    # the count survives the disposable directory.
    return ["strace", "-f", "--seccomp-bpf", "-qq", "-s", "0", "-o", str(log),
            "-e", "trace=execve,socket,connect,sendto,sendmsg,sendmmsg",
            "-e", "inject=socket:error=EPERM", "--"]


def attempts(trace):
    calls = (line for line in trace.splitlines()
             if re.search(r"\b(socket|connect|sendto|sendmsg|sendmmsg)\(", line))
    return sum(bool(re.search(r"\bAF_INET6?\b", line)) for line in calls)


def verify_guard():
    if not shutil.which("strace"):
        return "strace_missing"
    if any(not Path("/usr/bin", name).is_file() for name in ("pdfinfo", "pdftotext", "pdftoppm")):
        return "poppler_missing"
    with tempfile.TemporaryDirectory() as temp:
        log = Path(temp, "trace")
        # Positive control creates a socket only. There is no destination or send.
        proc = subprocess.run(trace_command(log) + [
            sys.executable, "-I", "-S", "-c",
            "import socket\ntry: socket.socket(socket.AF_INET6, socket.SOCK_STREAM)\n"
            "except PermissionError: exit_code=0\nelse: exit_code=1\nraise SystemExit(exit_code)",
        ], capture_output=True, timeout=15)
        if proc.returncode or not log.exists():
            return "network_guard_unavailable"
        trace = log.read_text()
        if attempts(trace) != 1 or "INJECTED" not in trace:
            return "network_guard_unverified"
    return None


def local(executable, item, data):
    with tempfile.TemporaryDirectory(prefix="graceread-local-") as tmp:
        job = Path(tmp)
        (job / "job.json").write_text(json.dumps(item))
        (job / input_name(item["kind"])).write_bytes(data)
        log = job / "trace"
        env = dict(PATH=os.defpath, HOME=tmp, TMPDIR=tmp, LANG="C.UTF-8",
                   XDG_CACHE_HOME=tmp, XDG_DATA_HOME=tmp, XDG_CONFIG_HOME=tmp,
                   GRACEREAD_LOCAL_JOB=tmp)
        # Resolve the tracer with the caller's PATH before clearing the child's environment.
        cmd = trace_command(log)
        cmd[0] = shutil.which("strace")
        proc = subprocess.run(cmd + [executable, "--ignored", "--exact", LOCAL],
                              cwd=job, env=env, capture_output=True, timeout=150)
        trace = log.read_text(errors="replace")
        if "execve(" not in trace:
            raise RuntimeError("trace_missing")
        count = attempts(trace)
        output = job / "result.json"
        if proc.returncode or not output.is_file():
            result = {"error": "probe_failed", "checks": {}, "metrics": {}}
        else:
            result = json.loads(output.read_bytes())
        result["checks"]["zero_network"] = "pass" if count == 0 else "fail"
        result["metrics"]["ip_attempts"] = count
        return result


def live(executable):
    with tempfile.TemporaryDirectory(prefix="graceread-live-") as tmp:
        # One synthetic request. No manifest, document, reader state or local probe input.
        env = dict(os.environ, GRACEREAD_LIVE="sarvam")
        env.pop("GRACEREAD_LOCAL_JOB", None)
        subprocess.run([executable, "--ignored", "--exact", LIVE], cwd=tmp,
                       env=env, capture_output=True, check=True, timeout=100)
        return json.loads(Path(tmp, "result.json").read_bytes())
