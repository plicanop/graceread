"""Pinned sources. Only fetch() has permission to download, never the local evaluator."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import urlsplit

from synthetic import fixtures

BASE = Path(__file__).resolve().parent
MANIFEST = BASE / "manifest.json"
CACHE = BASE / "cache"
MAX_BYTES = 128 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load_manifest(path=MANIFEST):
    spec = json.loads(path.read_bytes())
    if spec["schema"] != 1 or not re.fullmatch(r"[\d.-]+", spec["revision"]):
        raise ValueError("Unsupported manifest version")
    seen = set()
    for item in spec["fixtures"]:
        ident, kind = item["id"], item["kind"]
        if not re.fullmatch(r"[a-z][a-z0-9-]*", ident) or ident in seen:
            raise ValueError("Invalid or duplicate fixture ID")
        seen.add(ident)
        if not re.fullmatch(r"[a-f0-9]{64}", item["sha256"]):
            raise ValueError("Expected a pinned SHA-256")
        if kind in ("paper", "html"):
            url = urlsplit(item["url"])
            if url.scheme != "https" or url.netloc not in ("arxiv.org", "bitcoin.org", "colah.github.io"):
                raise ValueError("Unsupported download origin")
        elif kind not in fixtures() or item["url"] is not None or ident != kind:
            raise ValueError("Unknown synthetic input")
        if kind == "html":
            continue
        counts = item["words_per_page"]
        if kind == "damaged" and (counts or item["anchors"]):
            raise ValueError("A damaged input should have no readable pages")
        if kind == "scan" and (counts != [0] or item["anchors"]):
            raise ValueError("Expected an image-only page")
        if kind in ("paper", "control"):
            if not counts or not all(type(n) is int and n > 0 for n in counts):
                raise ValueError("Missing reference word counts")
            anchors = item["anchors"]
            if len(anchors) < 2 or not any(a[0] == b[0] for a, b in zip(anchors, anchors[1:])):
                raise ValueError("Expected a same-page order check")
            for page, text in anchors:
                if not 1 <= page <= len(counts) or not text.strip():
                    raise ValueError("Invalid landmark")
    if not seen:
        raise ValueError("Empty manifest")
    return spec


def cache_path(item, cache):
    return cache / (item["id"] + (".html" if item["kind"] == "html" else ".pdf"))


def source(item, cache=CACHE):
    if item["url"] is None:
        data = fixtures()[item["kind"]]
    else:
        path = cache_path(item, cache)
        if not path.is_file():
            return None, "source_missing"
        if path.stat().st_size > MAX_BYTES:
            return None, "source_too_large"
        data = path.read_bytes()
    if digest(data) != item["sha256"]:
        return None, "digest_mismatch"
    return data, None


def fetch(item, cache=CACHE):
    """Download a single public resource with no credentials or implicit redirects."""
    if not item["url"]:
        raise ValueError("Only remote sources can be downloaded")
    cache.mkdir(parents=True, exist_ok=True)
    path = cache_path(item, cache)
    if path.exists():
        return source(item, cache)[1]  # Never overwrite an unexpected local file.
    with tempfile.NamedTemporaryFile(dir=cache) as tmp:
        proc = subprocess.run([
            "curl", "--disable", "--fail", "--silent", "--proto", "=https",
            "--connect-timeout", "15", "--max-time", "120", "--max-filesize", str(MAX_BYTES),
            "--output", tmp.name, item["url"],
        ], capture_output=True, timeout=130)
        if proc.returncode:
            return "download_failed"
        if digest(Path(tmp.name).read_bytes()) != item["sha256"]:
            return "digest_mismatch"
        # Publish only complete, verified bytes. NamedTemporaryFile removes the staging link.
        path.hardlink_to(tmp.name)
    return None
