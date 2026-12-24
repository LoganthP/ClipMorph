"""Refreshes the pinned list of Firefox translation models.

    python3 scripts/update-translation-models.py

Downloads every released model once to record its size and SHA-256, so the app can refuse anything
else. Prefers the smallest released model for each direction.
"""
import hashlib, json, sys, urllib.request, zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

BASE = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data"
OUT = Path(__file__).resolve().parent.parent / "crates/clipmorph-core/src/translation_models.json"
NAMES = {"model": "model", "lexicalShortlist": "lex", "vocab": "vocab", "srcVocab": "srcvocab", "trgVocab": "trgvocab"}
SKIP = {"no"}  # the same language as nb


def measure(path):
    sha, size, raw, z = hashlib.sha256(), 0, 0, zlib.decompressobj(31)
    with urllib.request.urlopen(f"{BASE}/{path}", timeout=120) as r:
        while chunk := r.read(1 << 20):
            size += len(chunk)
            sha.update(chunk)
            raw += len(z.decompress(chunk))
    return {"path": path, "size": size, "unpacked": raw + len(z.flush()), "sha256": sha.hexdigest()}


def pair(item):
    name, models = item
    released = [m for m in models if (m.get("releaseStatus") or "") in ("Release", "Release Desktop")]
    if not released or SKIP & set(name.split("-")):
        return None
    m = min(released, key=lambda m: m["files"]["model"].get("uncompressedSize") or 1 << 40)
    files = {NAMES[k]: measure(v["path"]) for k, v in m["files"].items() if v}
    print(name, sum(f["size"] for f in files.values()) // 10**6, "MB", file=sys.stderr)
    return {"from": m["sourceLanguage"], "to": m["targetLanguage"], "files": files}


models = json.load(urllib.request.urlopen(f"{BASE}/db/models.json"))["models"]
with ThreadPoolExecutor(6) as pool:
    pairs = [p for p in pool.map(pair, sorted(models.items())) if p]
OUT.write_text(json.dumps({"base": BASE, "pairs": pairs}, indent=1) + "\n")
print(len(pairs), "directions")
