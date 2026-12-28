#!/usr/bin/env python3
"""Generate deterministic offline T07 verification/topology fixtures.

The fixtures are synthetic short excerpts authored for verification tests.
They are intentionally test-only; production code never inspects fixture IDs
or benchmark titles. Run from anywhere:

    python3 tests/evaluation/t07/generate_fixtures.py

The committed fixtures.json is the source of truth for the Rust tests; this
script documents how the explicit word ranges and quotes were derived.
"""
from copy import deepcopy
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "fixtures.json"


def make_source(*pages):
    result = []
    for page, text in pages:
        result.append({"page": page, "words": text.split()})
    return result


def find_range(source, page, phrase):
    words = next(p["words"] for p in source if p["page"] == page)
    wanted = phrase.split()
    for start in range(0, len(words) - len(wanted) + 1):
        if words[start:start + len(wanted)] == wanted:
            return [start, start + len(wanted)]
    raise ValueError(f"phrase not found on page {page}: {phrase!r}")


def evidence(source, page, phrase):
    rng = find_range(source, page, phrase)
    words = next(p["words"] for p in source if p["page"] == page)
    return {"page": page, "range": rng, "quote": " ".join(words[rng[0]:rng[1]])}


def ev(source, span):
    page, start_phrase, end_phrase = span
    first = find_range(source, page, start_phrase)[0]
    last = find_range(source, page, end_phrase)[1]
    words = next(p["words"] for p in source if p["page"] == page)
    return {"page": page, "range": [first, last], "quote": " ".join(words[first:last])}


def blueprint(title, nodes, edges, claims, visuals, beats, schema_version=1):
    return {
        "schemaVersion": schema_version,
        "title": title,
        "nodes": nodes,
        "edges": edges,
        "claims": claims,
        "visuals": visuals,
        "beats": beats,
    }


def node(node_id, label, evidence_obj):
    return {"id": node_id, "label": label, "evidence": evidence_obj}


def edge(source_id, target_id, label, claim_id):
    return {"from": source_id, "to": target_id, "label": label, "claimId": claim_id}


def claim(claim_id, text, origin, status, evidence_list):
    return {
        "id": claim_id,
        "text": text,
        "origin": origin,
        "status": status,
        "evidence": evidence_list,
    }


def visual(visual_id, kind, caption, node_ids, evidence_list):
    return {
        "id": visual_id,
        "kind": kind,
        "caption": caption,
        "nodeIds": node_ids,
        "evidence": evidence_list,
    }


def beat(beat_id, prose, claim_ids, visual_id, node_ids):
    return {
        "id": beat_id,
        "prose": prose,
        "claimIds": claim_ids,
        "visualId": visual_id,
        "nodeIds": node_ids,
    }


def work(fixture_id, title, category, intention, source, pairs, extra=None):
    """pairs: dict with 'baseline' and 'multipass' each containing blueprint."""
    result = {
        "id": fixture_id,
        "title": title,
        "category": category,
        "intention": intention,
        "source": source,
        **pairs,
    }
    if extra:
        result.update(extra)
    return result


works = []

# 1. Bitcoin — chain, transfers and blocks.
source = make_source((1, "A peer to peer electronic cash system records transfers in a chain of hash linked blocks"))
whole = ev(source, (1, "A peer to peer", "blocks"))
claims_part = [
    node("transfers", "Transfers", evidence(source, 1, "records transfers")),
    node("blocks", "Blocks", evidence(source, 1, "hash linked blocks")),
]
v = visual("v1", "topology", "Transfer chain", ["transfers", "blocks"], [evidence(source, 1, "hash linked blocks")])
b = beat("b1", "Transfers are recorded in a chain of blocks.", ["c1"], "v1", ["transfers", "blocks"])
works.append(work(
    "bitcoin",
    "Bitcoin: A Peer-to-Peer Electronic Cash System",
    "benchmark",
    "Explain how transfers are recorded in the chain.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "Bitcoin baseline",
                deepcopy(claims_part),
                [edge("transfers", "blocks", "recorded in", "c1")],
                [claim("c1", "A chain of blocks guarantees trust without proof", "source", "asserted", [whole])],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "Bitcoin: A Peer-to-Peer Electronic Cash System",
                deepcopy(claims_part),
                [edge("transfers", "blocks", "recorded in", "c1")],
                [claim("c1", whole["quote"], "source", "asserted", [whole])],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# 2. LocateAnything v2 — parallel box decoding and dense visual queries.
source = make_source((1, "Parallel box decoding grounds objects with one forward pass and preserves dense visual queries"))
e1 = ev(source, (1, "Parallel box decoding", "forward pass"))
e2 = ev(source, (1, "and preserves", "queries"))
whole = ev(source, (1, "Parallel box decoding", "queries"))
nodes = [
    node("decoder", "Parallel decoder", evidence(source, 1, "Parallel box decoding")),
    node("queries", "Dense queries", evidence(source, 1, "dense visual queries")),
]
v = visual("fig1", "sourceFigure", "Architecture overview", ["decoder", "queries"], [whole])
b = beat("b1", "Parallel box decoding grounds objects in one forward pass.", ["c1", "c2"], "fig1", ["decoder", "queries"])
b_baseline = deepcopy(b)
b_baseline["claimIds"] = ["c1"]
works.append(work(
    "locateanything",
    "LocateAnything v2: Close to Human-Level Grounding",
    "benchmark",
    "Explain the architecture and parallel decoding.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "LocateAnything baseline",
                deepcopy(nodes),
                [edge("decoder", "queries", "grounds", "c1")],
                [claim("c1", "Parallel box decoding requires multiple autoregressive passes", "source", "asserted", [e1])],
                [deepcopy(v)],
                [deepcopy(b_baseline)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "LocateAnything v2",
                deepcopy(nodes),
                [edge("decoder", "queries", "grounds", "c1")],
                [
                    claim("c1", e1["quote"], "source", "asserted", [e1]),
                    claim("c2", "preserves dense visual queries", "source", "asserted", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# 3. LIGO GW150914 — measured strain, chirp and confidence region.
source = make_source((1, "The measured strain shows a chirp signal with a ninety percent confidence region around the final black hole mass"))
e1 = ev(source, (1, "The measured strain", "chirp signal"))
e2 = ev(source, (1, "with a ninety", "black hole mass"))
whole = ev(source, (1, "The measured strain", "black hole mass"))
nodes = [
    node("strain", "Measured strain", evidence(source, 1, "measured strain")),
    node("mass", "Final black hole mass", evidence(source, 1, "final black hole mass")),
]
v = visual("v1", "topology", "Strain and mass", ["strain", "mass"], [whole])
b = beat("b1", "The measured strain shows a chirp signal.", ["c1"], "v1", ["strain"])
works.append(work(
    "ligo",
    "Observation of Gravitational Waves from a Binary Black Hole Merger",
    "benchmark",
    "Show measured evidence and uncertainty.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "status",
            "blueprint": blueprint(
                "LIGO baseline",
                deepcopy(nodes),
                [edge("strain", "mass", "informs", "c1")],
                [claim("c1", e1["quote"], "commentary", "demonstrated", [e1])],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "LIGO GW150914",
                deepcopy(nodes),
                [edge("strain", "mass", "informs", "c2")],
                [
                    claim("c1", e1["quote"], "source", "demonstrated", [e1]),
                    claim("c2", e2["quote"], "source", "asserted", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# 4. Robust Circadian Clocks — cyclic coupled feedback loops.
source = make_source((1, "Coupled protein modification and transcription translation cycles create a feedback loop that enhances robustness"))
e1 = ev(source, (1, "Coupled protein", "feedback loop"))
e2 = ev(source, (1, "feedback loop", "robustness"))
whole = ev(source, (1, "Coupled protein", "robustness"))
nodes = [
    node("modification", "Protein modification", evidence(source, 1, "protein modification")),
    node("translation", "Transcription translation", evidence(source, 1, "transcription translation")),
]
v = visual("v1", "topology", "Coupled feedback loops", ["modification", "translation"], [whole])
b = beat("b1", "Protein modification and translation cycles form a feedback loop.", ["c1", "c2"], "v1", ["modification", "translation"])
works.append(work(
    "circadian",
    "Robust circadian clocks from coupled protein modification and transcription-translation cycles",
    "benchmark",
    "Preserve coupled cycles and direction.",
    source,
    {
        "expectedCycleEdges": 2,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "Circadian baseline",
                deepcopy(nodes),
                [
                    edge("modification", "translation", "drives", "c1"),
                    edge("translation", "modification", "feeds back", "c2"),
                ],
                [
                    claim("c1", e1["quote"], "source", "asserted", [e1]),
                    claim("c2", "feedback loop that removes robustness", "source", "asserted", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "Robust circadian clocks",
                deepcopy(nodes),
                [
                    edge("modification", "translation", "drives", "c1"),
                    edge("translation", "modification", "feeds back", "c2"),
                ],
                [
                    claim("c1", e1["quote"], "source", "asserted", [e1]),
                    claim("c2", "feedback loop that enhances robustness", "source", "inference", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# 5. Navier–Stokes lost in translation — formal vs natural-language proof.
source = make_source((1, "A formal Lean proof verifies the symbolic statement while the natural language proof can differ in meaning"))
e1 = ev(source, (1, "A formal Lean", "symbolic statement"))
e2 = ev(source, (1, "while the natural", "meaning"))
whole = ev(source, (1, "A formal Lean", "meaning"))
nodes = [
    node("formal", "Lean proof", evidence(source, 1, "formal Lean proof")),
    node("natural", "Natural language proof", evidence(source, 1, "natural language proof")),
]
v = visual("v1", "topology", "Formal and natural proofs", ["formal", "natural"], [whole])
b = beat("b1", "A formal Lean proof verifies the symbolic statement.", ["c1"], "v1", ["formal"])
works.append(work(
    "navier-stokes",
    "Navier-Stokes lost in translation",
    "benchmark",
    "Separate formal verification from natural-language meaning.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "Navier-Stokes baseline",
                deepcopy(nodes),
                [edge("formal", "natural", "guarantees", "c1")],
                [claim("c1", "A formal Lean proof guarantees the natural language proof has identical meaning", "source", "asserted", [e1])],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "Navier-Stokes lost in translation",
                deepcopy(nodes),
                [edge("formal", "natural", "can differ from", "c2")],
                [
                    claim("c1", "formal Lean proof verifies the symbolic statement", "source", "demonstrated", [e1]),
                    claim("c2", "the natural language proof can differ in meaning", "commentary", "interpretation", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# 6. Olah — factoring paths through a computational graph.
source = make_source((1, "Backpropagation on a computational graph factors paths and sums derivatives from each path to the output"))
e1 = ev(source, (1, "Backpropagation on", "factors paths"))
e2 = ev(source, (1, "and sums", "output"))
whole = ev(source, (1, "Backpropagation on", "output"))
nodes = [
    node("graph", "Computational graph", evidence(source, 1, "computational graph")),
    node("output", "Output", evidence(source, 1, "the output")),
]
v = visual("v1", "topology", "Factoring paths", ["graph", "output"], [whole])
b = beat("b1", "Backpropagation factors paths to the output.", ["c1", "c2"], "v1", ["graph", "output"])
b_baseline = deepcopy(b)
b_baseline["claimIds"] = ["c1"]
works.append(work(
    "olah",
    "Calculus on Computational Graphs: Backpropagation",
    "benchmark",
    "Explain path factoring and summed derivatives.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "Olah baseline",
                deepcopy(nodes),
                [edge("graph", "output", "factors paths", "c1")],
                [claim("c1", "Backpropagation ignores paths and subtracts derivatives", "source", "asserted", [e1])],
                [deepcopy(v)],
                [deepcopy(b_baseline)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "Calculus on Computational Graphs",
                deepcopy(nodes),
                [edge("graph", "output", "factors paths", "c1")],
                [
                    claim("c1", e1["quote"], "source", "asserted", [e1]),
                    claim("c2", "sums derivatives from each path to the output", "source", "asserted", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
))

# Held-out unfamiliar work: no benchmark identity or special handling.
source = make_source(
    (1, "Fermentation notes"),
    (2, "Lactate accumulation lowers broth pH and the buffer reserve resists that acid shift"),
)
e1 = ev(source, (2, "Lactate accumulation", "broth pH"))
e2 = ev(source, (2, "the buffer reserve", "acid shift"))
nodes = [
    node("lactate", "Lactate", evidence(source, 2, "Lactate accumulation")),
    node("buffer", "Buffer reserve", evidence(source, 2, "buffer reserve")),
]
v = visual("v1", "topology", "Buffer response", ["lactate", "buffer"], [e1, e2])
b = beat("b1", "Lactate lowers pH while buffer reserves resist.", ["c1", "c2"], "v1", ["lactate", "buffer"])
held_out = [work(
    "held-out-fermentation",
    "Holdout: Buffer capacity in fermentation",
    "held-out",
    "Track acid shift and buffer response in an unfamiliar domain.",
    source,
    {
        "expectedCycleEdges": 0,
        "baseline": {
            "expectedError": "unsupported",
            "blueprint": blueprint(
                "Fermentation baseline",
                deepcopy(nodes),
                [edge("lactate", "buffer", "lowers pH", "c1")],
                [
                    claim("c1", "Lactate accumulation raises broth pH", "source", "asserted", [e1]),
                    claim("c2", "the buffer reserve resists the acid shift", "source", "hypothesis", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
        "multipass": {
            "expectedError": None,
            "blueprint": blueprint(
                "Holdout: Buffer capacity in fermentation",
                deepcopy(nodes),
                [edge("lactate", "buffer", "lowers pH", "c1")],
                [
                    claim("c1", e1["quote"], "source", "asserted", [e1]),
                    claim("c2", "the buffer reserve resists the acid shift", "source", "hypothesis", [e2]),
                ],
                [deepcopy(v)],
                [deepcopy(b)],
            ),
        },
    },
)]

# Adversarial base graph and explicit failing candidates.
source = make_source((1, "Alpha regulates Beta and Beta stabilizes Gamma"))
e_alpha = evidence(source, 1, "Alpha")
e_beta = evidence(source, 1, "Beta")
e_gamma = evidence(source, 1, "Gamma")
e_ab = ev(source, (1, "Alpha regulates Beta", "Beta"))
e_bg = ev(source, (1, "Beta stabilizes Gamma", "Gamma"))
base = blueprint(
    "Adversarial base",
    [node("Alpha", "Alpha", e_alpha), node("Beta", "Beta", e_beta), node("Gamma", "Gamma", e_gamma)],
    [edge("Alpha", "Beta", "regulates", "c1"), edge("Beta", "Gamma", "stabilizes", "c2")],
    [
        claim("c1", "Alpha regulates Beta", "source", "asserted", [e_ab]),
        claim("c2", "Beta stabilizes Gamma", "source", "asserted", [e_bg]),
    ],
    [visual("v1", "topology", "Alpha regulates Beta", ["Alpha", "Beta", "Gamma"], [e_ab, e_bg])],
    [beat("b1", "Alpha regulates Beta and Beta stabilizes Gamma.", ["c1", "c2"], "v1", ["Alpha", "Beta"])],
)

cases = []


def add_case(case_id, description, expected, candidate=None, kind="blueprint", raw=None):
    item = {"id": case_id, "description": description, "kind": kind, "expectedError": expected}
    if raw is not None:
        item["raw"] = raw
    else:
        item["candidate"] = candidate
    cases.append(item)


c = deepcopy(base)
c["nodes"].append(deepcopy(c["nodes"][0]))
add_case("duplicate-node", "Duplicate node identifier is rejected.", "duplicate", c)

c = deepcopy(base)
c["edges"].append(deepcopy(c["edges"][0]))
add_case("duplicate-edge", "Duplicate exact edge is rejected.", "duplicate", c)

c = deepcopy(base)
c["edges"][0]["to"] = "Absent"
add_case("dangling-edge", "Edge to an unknown node is rejected.", "dangling", c)

c = deepcopy(base)
c["beats"][0]["claimIds"] = ["missing"]
add_case("dangling-claim", "Beat reference to an unknown claim is rejected.", "dangling", c)

c = deepcopy(base)
c["claims"][0]["evidence"][0]["range"] = [0, 99]
add_case("invalid-range", "Out-of-bounds word range is rejected as an anchor failure.", "anchor", c)

c = deepcopy(base)
c["claims"][0]["evidence"][0]["quote"] = "Alpha inhibits Beta"
add_case("fabricated-quote", "Quote that does not match the immutable IR span is rejected.", "quote", c)

c = deepcopy(base)
c["claims"][0]["text"] = "Alpha inhibits Beta"
add_case("contradiction-exact-quote", "Exact source quote does not excuse contradictory claim text.", "unsupported", c)

c = deepcopy(base)
c["claims"][1]["text"] = "Beta may stabilize Gamma"
c["claims"][1]["status"] = "demonstrated"
add_case("unjustified-certainty-hedge", "Hedged claim labelled demonstrated is rejected.", "status", c)

c = deepcopy(base)
c["claims"][1]["status"] = "demonstrated"
c["claims"][1]["origin"] = "commentary"
add_case("unjustified-certainty-commentary", "Commentary cannot be labelled demonstrated from source evidence.", "status", c)

c = deepcopy(base)
c["beats"][0]["prose"] = "<script>alert(1)</script>"
add_case("executable-prose", "Script markup in prose is rejected.", "executable", c)

c = deepcopy(base)
c["nodes"][0]["label"] = "<img src=x onerror=alert(1)>"
add_case("executable-label", "Markup and event handlers in labels are rejected.", "executable", c)

c = deepcopy(base)
c["visuals"][0]["caption"] = "![plot](https://example.invalid/plot.png)"
add_case("external-resource", "External resource load in caption is rejected.", "executable", c)

c = deepcopy(base)
c["schemaVersion"] = 2
add_case("typed-version", "Unknown schema version on a typed blueprint is rejected.", "version", c)

c = deepcopy(base)
c["title"] = "   "
add_case("empty-title", "Whitespace-only title is rejected.", "schema", c)

raw_base = deepcopy(base)
raw_base["beats"][0]["script"] = True
add_case(
    "unknown-nested-field",
    "Unknown nested field fails strict decode.",
    "schema",
    kind="raw",
    raw=json.dumps(raw_base),
)

raw_version = deepcopy(base)
raw_version["schemaVersion"] = 2
add_case(
    "raw-version",
    "Strictly decoded non-1 schemaVersion fails with Version.",
    "version",
    kind="raw",
    raw=json.dumps(raw_version),
)

fixture = {
    "schemaVersion": 1,
    "revision": "2026-12-29.1",
    "description": "Deterministic offline T07 verification and topology fixtures. Synthetic excerpts only; no production code branches on fixture IDs or titles.",
    "d014Limits": [
        "These fixtures establish deterministic schema, anchor, semantic-support, status and topology behavior only.",
        "They do not establish live model quality, latency, price or routing decisions; O-02 remains open.",
        "Live baseline versus multi-pass model comparisons require separate authorized evals and real provider results.",
    ],
    "works": works,
    "heldOut": held_out,
    "adversarial": {
        "source": source,
        "base": base,
        "cases": cases,
    },
}

OUT.write_text(json.dumps(fixture, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT} ({len(works)} benchmark works, {len(held_out)} held-out, {len(cases)} adversarial cases)")
