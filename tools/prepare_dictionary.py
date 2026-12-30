#!/usr/bin/env python3
"""Reproduce the normalized, deduplicated A–Z word shards from verified source files."""
import argparse
import hashlib
import json
import re
from pathlib import Path

SOURCES = {
    "scowl": ("195e2c3bb64d2e6c10e69ec83677aa3a34154d5b", "SCOWL / Hunspell en_US (Debian)"),
    "cmu": ("2c0411740cce3e2026a80b90b650d5f6a7258164", "CMU Pronouncing Dictionary"),
    "enable": ("15995c93b39f88c2b1c5992721efedba90e7394a", "ENABLE1"),
    "letterpress": ("9101a4da2961c1a74153883f6390afe53fdadc09", "Letterpress via an-array-of-english-words"),
}

def git_blob(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()

def normalize(words):
    return {w.upper() for w in words if re.fullmatch(r"[A-Za-z]+", w)}

def read_source(key, path):
    data = path.read_bytes()
    sha = git_blob(data)
    expected, name = SOURCES[key]
    if expected != sha:
        raise ValueError(f"{name}: expected blob {expected}, received {sha}")
    text = data.decode("utf-8-sig")
    if key == "scowl":
        candidates = [line.split("\t")[0].split("/")[0] for line in text.splitlines()[1:]]
    elif key == "cmu":
        candidates = [re.sub(r"\([0-9]+\)$", "", line.split()[0]) for line in text.splitlines() if line.strip() and not line.startswith((";;;", "#"))]
    elif key == "enable":
        candidates = text.splitlines()
    else:
        candidates = json.loads(text)
    words = normalize(candidates)
    return words, {"name": name, "git_blob_sha1": sha, "normalized_unique_words": len(words)}

def main():
    parser = argparse.ArgumentParser()
    for key in SOURCES:
        parser.add_argument("--" + key, type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path("dictionary/words"))
    args = parser.parse_args()
    merged = set()
    provenance = []
    for key in SOURCES:
        words, info = read_source(key, getattr(args, key))
        info["new_unique_words_in_merge_order"] = len(words - merged)
        merged.update(words)
        provenance.append(info)
    args.output.mkdir(parents=True, exist_ok=True)
    for letter in "ABCDEFGHIJKLMNOPQRSTUVWXYZ":
        shard = sorted(w for w in merged if w[0] == letter)
        (args.output / f"{letter}.txt").write_bytes(("\n".join(shard) + "\n").encode("ascii"))
    size = sum(p.stat().st_size for p in args.output.glob("?.txt"))
    stats = {"format": "ASCII uppercase A-Z, one spelling per line, lexicographically sorted by first letter", "sources": provenance, "unique_words": len(merged), "text_bytes": size}
    (args.output.parent / "stats.json").write_text(json.dumps(stats, indent=2)+ "\n")
    print(json.dumps(stats, indent=2))

if __name__ == "__main__":
    main()
