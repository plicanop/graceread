#!/usr/bin/env python3
"""GraceRead evaluation. Offline unless --live fetch or --live sarvam is supplied."""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import platform
import re
import resource
import statistics
import subprocess
import sys
import tempfile
from time import perf_counter

import corpus
import execution

REPORTS = corpus.BASE / "reports"
PENDING = {
    "blueprint": "T07", "edition": "T08",
    "narration": "T09", "sketch_critique": "T10", "overlay": "T11", "keep": "T12",
}
PROBE_ERRORS = (OSError, subprocess.SubprocessError, ValueError, RuntimeError)
PDF_CHECKS = ("ingestion", "ir_coverage", "reading_order", "scan_detection",
              "render", "anchor_roundtrip", "zero_network")
# Text-format adapters have no page renderer; layout boxes and scan detection
# are PDF-only contracts. Everything else (import, index, anchors, notes,
# position, zero network) is checked identically.
TEXT_CHECKS = ("ingestion", "ir_coverage", "reading_order", "anchor_roundtrip",
               "zero_network")
TEXT_KINDS = ("epub", "markdown", "html", "web")


def metadata():
    def version(args, pattern=r"\d+\.\d+(?:\.\d+)?"):
        try:
            p = subprocess.run(args, cwd=execution.ROOT, capture_output=True, text=True,
                               timeout=15, check=True)
            match = re.search(pattern, p.stdout + p.stderr)
            return match[0] if match else None
        except PROBE_ERRORS:
            return None

    return {
        "commit": version(["git", "rev-parse", "HEAD"], r"[a-f0-9]{40}"),
        "dirty": version(["git", "describe", "--always", "--dirty"], r"(-dirty|\n)") == "-dirty",
        "cargo_lock_sha256": corpus.digest((execution.ROOT / "src-tauri/Cargo.lock").read_bytes()),
        "os": platform.system(), "kernel": platform.release().split("-")[0],
        "arch": platform.machine(), "python": platform.python_version(),
        "rustc": version(["rustc", "--version"]), "poppler": version(["pdftotext", "-v"]),
        "strace": version(["strace", "--version"]),
    }


def new_row(item):
    return {"id": item["id"], "sha256": item["sha256"], "kind": item["kind"],
            "status": "blocked", "checks": {}, "metrics": {}}


def blocked_checks(item):
    """Every check this fixture owns, pre-marked blocked until the probe runs."""
    if item["kind"] == "damaged":
        required = ("damage_safety", "zero_network")
    elif item["kind"] in TEXT_KINDS:
        required = TEXT_CHECKS
    else:
        required = PDF_CHECKS
    return {name: "blocked" for name in required
            if name != "reading_order" or item["kind"] != "scan"}


def evaluate(item, executable, blocker):
    row = new_row(item)
    data, error = corpus.source(item)
    row["checks"]["digest"] = "pass" if not error else (
        "blocked" if error == "source_missing" else "fail")
    if item["kind"] == "html":
        # The browser-capture half of the Olah contract is T11's overlay work.
        # It is recorded, not hidden, and never masks an adapter failure.
        row["overlay"] = "blocked · browser capture and overlay await T11"
    if error or blocker:
        row["checks"].update(blocked_checks(item))
        row["reason"] = error or blocker
    else:
        row["checks"].update(blocked_checks(item))
        outcome = execution.local(executable, item, data)
        row["checks"].update(outcome["checks"])
        row["metrics"] = outcome["metrics"]
        if outcome.get("error"):
            row["reason"] = outcome["error"]
            row["status"] = "fail"
    statuses = set(row["checks"].values())
    if "fail" in statuses:
        row["status"] = "fail"
        row.setdefault("reason", "expectation_failed")
    elif statuses == {"pass"} and "reason" not in row:
        row["status"] = "pass"
    return row


def fetch_row(item):
    row = new_row(item)
    reason = corpus.fetch(item)
    row["status"] = "fail" if reason else "pass"
    row["checks"]["source_digest"] = row["status"]
    if reason:
        row["reason"] = reason
    return row


def run(spec, mode, fixture=None):
    started = perf_counter()
    report = {
        "schema": 1, "mode": mode, "utc": datetime.now(timezone.utc).isoformat(),
        "manifest": spec["revision"], "manifest_sha256": corpus.digest(corpus.MANIFEST.read_bytes()),
        "environment": metadata(), "results": [],
        "provider": {"requests": 0, "model": None, "prompt_version": None, "cost": 0},
    }
    executable = blocker = None
    if mode == "local":
        report["pending"] = {stage: {"status": "pending", "task": task}
                             for stage, task in PENDING.items()}
        report["journey"] = {f"J{i:02}": "pending" for i in range(1, 11)}
        try:
            blocker = execution.verify_guard()
        except PROBE_ERRORS:
            blocker = "network_guard_unavailable"
        report["guard"] = {"name": "strace-deny-socket", "positive_control":
                           "blocked" if blocker else "pass"}
    if mode != "fetch" and not blocker:
        try:
            executable = execution.build()
        except PROBE_ERRORS:
            blocker = "offline_build_failed"

    if mode == "sarvam":
        result = {"id": "synthetic-evidence", "status": "blocked", "reason": blocker}
        if not blocker:
            try:
                result.update(execution.live(executable))
            except PROBE_ERRORS:
                result.update(status="fail", reason="live_probe_interrupted", requests=None)
        report["provider"] = {
            "requests": result.get("requests", 0), "model": result.get("model"),
            "prompt_version": result.get("prompt_version"), "cost": None,
            "scope": "fixed synthetic evidence prompt only",
        }
        result["ms"] = round(1000 * (perf_counter() - started))
        report["results"].append(result)
    else:
        for item in spec["fixtures"]:
            if fixture and fixture != item["id"] or mode == "fetch" and not item["url"]:
                continue
            begin = perf_counter()
            try:
                row = fetch_row(item) if mode == "fetch" else evaluate(item, executable, blocker)
            except PROBE_ERRORS:
                row = new_row(item)
                row.update(status="fail", reason="execution_error")
            row["ms"] = round(1000 * (perf_counter() - begin))
            report["results"].append(row)
    rows = report["results"]
    report["totals"] = {s: sum(row["status"] == s for row in rows)
                        for s in ("pass", "fail", "blocked")}
    report["elapsed_ms"] = round(1000 * (perf_counter() - started))
    report["peak_child_rss_kib"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    times = [r["ms"] for r in rows if r["status"] != "blocked"]
    if times:
        report["fixture_ms"] = {"min": min(times), "median": statistics.median(times), "max": max(times)}
    return report


def summary(report):
    env = report["environment"]
    lines = [f"GraceRead {report['mode']} · manifest {report['manifest']} · {report['utc']}",
             f"{env['commit']} · {env['os']} {env['arch']} · Poppler {env['poppler']}",
             "Fixture               Status         ms    Pages    Words    Anchors    IP attempts"]
    for row in report["results"]:
        m = row.get("metrics", {})
        counts = ["pages", "words", "restored_anchors", "ip_attempts"]
        pages, words, anchors, ip = [str(m.get(k, "—")) for k in counts]
        if "expected_anchors" in m:
            anchors += "/" + str(m["expected_anchors"])
        lines.append(f"{row['id']:21} {row['status']:8} {row['ms']:8} {pages:>8} {words:>8} {anchors:>10} {ip:>14}")
        if m.get("replacement_chars") or m.get("unlocated_words"):
            lines.append(f"  Replacement characters {m['replacement_chars']} · "
                         f"Words without usable boxes {m['unlocated_words']}")
        if row.get("overlay"):
            lines.append(f"  {row['overlay']}")
        if row.get("reason"):
            failed = [k for k, v in row.get("checks", {}).items() if v == "fail"]
            lines.append("  " + " · ".join([row["reason"], *failed]))
    lines.append(" · ".join(f"{n} {s}" for s, n in report["totals"].items()))
    if "pending" in report:
        lines.append("Pending · " + ", ".join(report["pending"]))
    lines.append(f"Provider requests · {report['provider']['requests']}")
    return "\n".join(lines) + "\n"


def exit_code(report):
    if report["totals"]["fail"]:
        return 1
    # Missing inputs or unavailable prerequisites fail loudly; every fixture
    # that exists must be fully checked, including the HTML adapter.
    if not report["totals"]["pass"] or report["totals"]["blocked"]:
        return 2
    return 0


def save(report, directory):
    directory.mkdir(parents=True, exist_ok=True)
    for ext, content in (("json", json.dumps(report, indent=2) + "\n"), ("txt", summary(report))):
        path = directory / (report["mode"] + "." + ext)
        with tempfile.NamedTemporaryFile("w", dir=directory, delete=False, encoding="utf-8") as tmp:
            tmp.write(content)
        Path(tmp.name).replace(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--live", choices=["fetch", "sarvam"],
                        help="fetch downloads public sources, sarvam sends one paid synthetic prompt")
    parser.add_argument("--fixture", help="one manifest ID for local checks or fetch")
    parser.add_argument("--output", type=Path, default=REPORTS)
    args = parser.parse_args()
    try:
        spec = corpus.load_manifest()
    except (KeyError, TypeError, ValueError, OSError):
        parser.error("invalid or unavailable fixture manifest")
    if args.fixture is not None and (args.live == "sarvam" or not any(
            f["id"] == args.fixture and (args.live != "fetch" or f["url"]) for f in spec["fixtures"])):
        parser.error("invalid fixture for this mode")
    report = run(spec, args.live or "local", args.fixture)
    save(report, args.output)
    print(summary(report), end="")
    return exit_code(report)


if __name__ == "__main__":
    sys.exit(main())
