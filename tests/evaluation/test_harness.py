"""Runner contract tests. No public downloads, keyring access or live API calls."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import corpus
import execution
import run


class Contract(unittest.TestCase):
    def setUp(self):
        self.spec = corpus.load_manifest()
        self.items = {item["id"]: item for item in self.spec["fixtures"]}

    def test_corpus_and_generated_digests(self):
        self.assertEqual(set(self.items), {"bitcoin", "locateanything", "ligo", "circadian",
                                           "navier-stokes", "olah", "epub", "markdown", "web",
                                           "control", "damaged", "scan"})
        for name in ("control", "scan", "damaged"):
            data, reason = corpus.source(self.items[name])
            self.assertIsNone(reason)
            self.assertTrue(data.startswith(b"%PDF-"))
        # The committed T04 adapter fixtures are real pinned bytes in-repo.
        for name in ("epub", "markdown", "web"):
            data, reason = corpus.source(self.items[name])
            self.assertIsNone(reason)
            self.assertGreater(len(data), 100)

    def test_rejects_malformed_manifest(self):
        for change in ({"id": "../escape"}, {"id": "ligo"}, {"sha256": "invalid"},
                       {"url": "https://unrelated.example/"}, {"anchors": []}):
            spec = corpus.load_manifest()
            spec["fixtures"][0].update(change)
            with tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp, "spec.json")
                path.write_text(json.dumps(spec))
                with self.assertRaises(ValueError):
                    corpus.load_manifest(path)

    def test_never_replaces_unexpected_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp)
            item = self.items["bitcoin"]
            self.assertEqual(corpus.source(item, cache), (None, "source_missing"))
            path = corpus.cache_path(item, cache)
            path.write_bytes(b"unrelated")
            self.assertEqual(corpus.fetch(item, cache), "digest_mismatch")
            self.assertEqual(path.read_bytes(), b"unrelated")

    def test_ip_failures_are_attempts_too(self):
        trace = """10 socket(AF_INET, SOCK_STREAM, 0) = -1 EPERM (INJECTED)
            11 connect(3, {sa_family=AF_INET6}, 28) = -1 ENETUNREACH
            12 sendto(2, "", 0, 0, {sa_family=AF_INET}, 16) = -1 EPERM
            13 socket(AF_UNIX, SOCK_STREAM, 0) = -1 EPERM
            14 execve("/usr/bin/pdfinfo", [], []) = 0"""
        self.assertEqual(execution.attempts(trace), 3)

    def test_guard_failure_blocks_evaluation_and_cannot_trigger_live_work(self):
        with patch.object(execution, "verify_guard", return_value="network_guard_unavailable"), \
             patch.object(execution, "build") as build, patch.object(execution, "live") as live, \
             patch.object(corpus, "fetch") as fetch:
            report = run.run(self.spec, "local", "control")
            self.assertEqual(run.exit_code(report), 2)
            self.assertEqual(report["results"][0]["checks"]["zero_network"], "blocked")
            self.assertTrue(all(s["status"] == "pending" for s in report["pending"].values()))
            build.assert_not_called()
            fetch.assert_not_called()
            live.assert_not_called()

    def test_reports_exclude_payloads_paths_and_exception_details(self):
        with patch.object(execution, "verify_guard", return_value=None), \
             patch.object(execution, "build", return_value="dummy"), \
             patch.object(execution, "local", side_effect=OSError("sensitive detail")), \
             patch.object(execution, "live") as live, patch.object(corpus, "fetch") as fetch:
            report = run.run(self.spec, "local", "control")
            self.assertEqual(run.exit_code(report), 1)
            with tempfile.TemporaryDirectory() as tmp:
                run.save(report, Path(tmp))
                self.assertEqual(json.loads(Path(tmp, "local.json").read_bytes()), report)
                for file in Path(tmp).iterdir():
                    data = file.read_text()
                    for secret in ["First observation", "sensitive detail", str(execution.ROOT)]:
                        self.assertNotIn(secret, data)
            live.assert_not_called()
            fetch.assert_not_called()

    def test_digest_is_not_an_adapter_pass(self):
        with patch.object(corpus, "source", return_value=(b"", None)), \
             patch.object(execution, "verify_guard", return_value=None), \
             patch.object(execution, "build", return_value="dummy"), \
             patch.object(execution, "local", return_value={
                 "checks": {"ingestion": "fail"}, "metrics": {}}):
            row = run.evaluate(self.items["olah"], "dummy", None)
            self.assertEqual(row["status"], "fail")
            self.assertEqual(row["checks"]["digest"], "pass")
            self.assertIn("T11", row["overlay"])

    def test_a_passing_olah_row_reports_the_t11_overlay_as_pending(self):
        passing = {"checks": {name: "pass" for name in run.TEXT_CHECKS}, "metrics": {}}
        with patch.object(corpus, "source", return_value=(b"", None)), \
             patch.object(execution, "verify_guard", return_value=None), \
             patch.object(execution, "build", return_value="dummy"), \
             patch.object(execution, "local", return_value=passing):
            row = run.evaluate(self.items["olah"], "dummy", None)
            self.assertEqual(row["status"], "pass")
            self.assertIn("T11", row["overlay"])

    def test_text_report_surfaces_fidelity_limits_on_a_pass(self):
        report = {
            "mode": "local", "manifest": self.spec["revision"], "utc": "2026-12-28",
            "environment": dict(commit="test", os="Linux", arch="x86_64", poppler="26"),
            "provider": {"requests": 0}, "totals": {"pass": 1},
            "results": [dict(id="control", status="pass", ms=1,
                             metrics=dict(replacement_chars=2, unlocated_words=1))],
        }
        text = run.summary(report)
        self.assertIn("Replacement characters 2", text)
        self.assertIn("Words without usable boxes 1", text)

    def test_network_regression_fails_the_fixture(self):
        with patch.object(execution, "local", return_value={
                "checks": {"zero_network": "fail"}, "metrics": {"ip_attempts": 1}}):
            row = run.evaluate(self.items["scan"], None, None)
            self.assertEqual(row["status"], "fail")

    def test_live_requires_explicit_choice_and_cannot_take_a_document(self):
        with patch.object(execution, "live") as live, patch("sys.stderr"):
            for args in (["--live"], ["--li", "sarvam"], ["--live", "sarvam", "--fixture", "ligo"]):
                with patch("sys.argv", ["run.py", *args]), self.assertRaises(SystemExit):
                    run.main()
            live.assert_not_called()


if __name__ == "__main__":
    unittest.main()
