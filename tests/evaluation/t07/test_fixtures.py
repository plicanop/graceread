"""Deterministic offline checks for the T07 verification/topology fixtures."""
import json
from pathlib import Path
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = HERE / "fixtures.json"
PRODUCTION = [
    ROOT / "src-tauri/src/composition/verification/mod.rs",
    ROOT / "src-tauri/src/composition/verification/anchor.rs",
    ROOT / "src-tauri/src/composition/verification/support.rs",
    ROOT / "src-tauri/src/composition/verification/fallback.rs",
    ROOT / "src-tauri/src/composition/topology/mod.rs",
    ROOT / "src-tauri/src/composition/topology/accuracy.rs",
    ROOT / "src-tauri/src/composition/topology/legibility.rs",
]
EXPECTED_ERRORS = {
    "schema", "version", "dangling", "duplicate", "anchor", "quote",
    "unsupported", "status", "executable", "budget",
}
NAMED = [
    "bitcoin", "locateanything", "ligo", "circadian",
    "navier-stokes", "olah",
]


def load():
    return json.loads(FIXTURES.read_text(encoding="utf-8"))


def page_map(source):
    return {page["page"]: page["words"] for page in source}


def evidence_errors(blueprint, source):
    errors = []
    pages = page_map(source)
    evidence_items = []
    for node in blueprint["nodes"]:
        evidence_items.append(("node:" + node["id"], node["evidence"]))
    for claim in blueprint["claims"]:
        for index, evidence in enumerate(claim["evidence"]):
            evidence_items.append((f"claim:{claim['id']}:{index}", evidence))
    for visual in blueprint["visuals"]:
        for index, evidence in enumerate(visual["evidence"]):
            evidence_items.append((f"visual:{visual['id']}:{index}", evidence))
    for label, evidence in evidence_items:
        words = pages.get(evidence["page"])
        if words is None:
            errors.append(label + ":missing-page")
            continue
        start, end = evidence["range"]
        if not (0 <= start < end <= len(words)):
            errors.append(label + ":range")
            continue
        if " ".join(words[start:end]) != evidence["quote"]:
            errors.append(label + ":quote")
    return errors


def cycle_edges(blueprint):
    node_ids = {node["id"] for node in blueprint["nodes"]}
    edges = blueprint["edges"]
    cyclic = set()
    for index, edge in enumerate(edges):
        if edge["from"] == edge["to"]:
            cyclic.add(index)
            continue
        stack = [edge["to"]]
        seen = set()
        while stack:
            current = stack.pop()
            if current in seen:
                continue
            seen.add(current)
            if current == edge["from"]:
                cyclic.add(index)
                break
            stack.extend(
                next_edge["to"] for next_edge in edges
                if next_edge["from"] == current and next_edge["to"] in node_ids
            )
    return cyclic


class Fixtures(unittest.TestCase):
    def test_schema_coverage_and_named_works(self):
        data = load()
        self.assertEqual(data["schemaVersion"], 1)
        self.assertTrue(data["revision"])
        self.assertGreaterEqual(len(data["d014Limits"]), 3)
        ids = [work["id"] for work in data["works"]]
        self.assertEqual(ids, NAMED)
        self.assertTrue(all(work["category"] == "benchmark" for work in data["works"]))
        self.assertTrue(data["heldOut"])
        self.assertTrue(all(work["category"] == "held-out" for work in data["heldOut"]))
        self.assertTrue(set(ids).isdisjoint(work["id"] for work in data["heldOut"]))
        self.assertGreaterEqual(len(data["adversarial"]["cases"]), 12)

    def test_work_blueprints_are_structurally_valid_and_comparable(self):
        data = load()
        for work in data["works"] + data["heldOut"]:
            source = work["source"]
            baseline = work["baseline"]
            multipass = work["multipass"]
            self.assertIn(baseline["expectedError"], EXPECTED_ERRORS, work["id"])
            self.assertIsNone(multipass["expectedError"], work["id"])
            for name in ("baseline", "multipass"):
                blueprint = work[name]["blueprint"]
                self.assertEqual(blueprint["schemaVersion"], 1)
                self.assertEqual(evidence_errors(blueprint, source), [], f"{work['id']}:{name}")
                node_ids = {node["id"] for node in blueprint["nodes"]}
                claim_ids = {claim["id"] for claim in blueprint["claims"]}
                visual_ids = {visual["id"] for visual in blueprint["visuals"]}
                for edge in blueprint["edges"]:
                    self.assertIn(edge["from"], node_ids)
                    self.assertIn(edge["to"], node_ids)
                    self.assertIn(edge["claimId"], claim_ids)
                for visual in blueprint["visuals"]:
                    for node_id in visual["nodeIds"]:
                        self.assertIn(node_id, node_ids)
                for beat in blueprint["beats"]:
                    for claim_id in beat["claimIds"]:
                        self.assertIn(claim_id, claim_ids)
                    for node_id in beat["nodeIds"]:
                        self.assertIn(node_id, node_ids)
                    if beat["visualId"] is not None:
                        self.assertIn(beat["visualId"], visual_ids)
            self.assertGreater(
                len(multipass["blueprint"]["claims"]),
                0,
                work["id"],
            )
            self.assertEqual(
                len(cycle_edges(multipass["blueprint"])),
                work["expectedCycleEdges"],
                work["id"],
            )

    def test_adversarial_cases_and_base_are_well_formed(self):
        data = load()
        adversarial = data["adversarial"]
        source = adversarial["source"]
        base = adversarial["base"]
        self.assertEqual(evidence_errors(base, source), [])
        seen = set()
        for case in adversarial["cases"]:
            self.assertNotIn(case["id"], seen)
            seen.add(case["id"])
            self.assertIn(case["expectedError"], EXPECTED_ERRORS)
            self.assertIn(case["kind"], {"raw", "blueprint"})
            if case["kind"] == "raw":
                payload = json.loads(case["raw"])
                self.assertIsInstance(payload, dict)
            else:
                candidate = case["candidate"]
                if case["id"] == "typed-version":
                    self.assertEqual(candidate["schemaVersion"], 2)
                else:
                    self.assertEqual(candidate["schemaVersion"], 1)
        # Adversarial coverage includes executable markup, quotes, support,
        # status, dangling references, duplicates and version checks.
        self.assertTrue(
            {"executable", "quote", "unsupported", "status", "dangling",
             "duplicate", "version", "schema", "anchor"}
            <= {case["expectedError"] for case in adversarial["cases"]}
        )

    def test_no_benchmark_recognition_in_production_modules(self):
        data = load()
        markers = [
            marker.lower()
            for marker in [
                *NAMED,
                "LocateAnything", "GW150914", "Navier-Stokes",
                "Robust circadian", "Olah", "Bitcoin",
            ]
        ]
        for path in PRODUCTION:
            text = path.read_text(encoding="utf-8").lower()
            for marker in markers:
                self.assertNotIn(marker, text, f"{marker} in {path.name}")
        # The only fixture identifier references live in test-only files.
        for work in data["works"] + data["heldOut"]:
            self.assertTrue(work["id"])
            self.assertTrue(work["title"])


if __name__ == "__main__":
    unittest.main()
