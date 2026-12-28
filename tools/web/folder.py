#!/usr/bin/python3 -I
"""The last step of tools/web/build: packs the program and its files, and says in demo.json what there is.

    folder.py OUT MOST_BYTES

Each name has a part of the file's hash in it, so a browser can keep the file for good and still gets every new version.
"""
import hashlib
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def files_of(out):
    """All files in one: a line of JSON with their places and lengths, and then what is in them."""
    found = []
    for folder in ("content", "player"):
        found += [(path, f"/{path.relative_to(out)}") for path in sorted((out / folder).rglob("*")) if path.is_file()]
    if not any(name.endswith(".lap") for _, name in found):
        sys.exit("folder.py: there is no lap for the ghost")
    parts = [path.read_bytes() for path, _ in found]
    names = [[name, len(part)] for (_, name), part in zip(found, parts)]
    return json.dumps(names).encode() + b"\n" + b"".join(parts)


def main():
    out, most = Path(sys.argv[1]), int(sys.argv[2])
    to = out / "demo.new"
    wanted = {"js": (out / "work/game.js").read_bytes(), "wasm": (out / "work/game.wasm").read_bytes(), "files": files_of(out)}

    def pack(kind):
        packed = subprocess.run(["brotli", "-q", "11", "--lgwin=24", "-c"], input=wanted[kind], stdout=subprocess.PIPE, check=True).stdout
        name = f"drive-{hashlib.sha256(packed).hexdigest()[:12]}.{'data' if kind == 'files' else kind}"
        (to / name).write_bytes(packed)
        return kind, {"name": name, "bytes": len(wanted[kind]), "packed": len(packed)}

    with ThreadPoolExecutor() as pool:
        told = dict(pool.map(pack, wanted))
    whole = sum(file["packed"] for file in told.values())
    commit = subprocess.run(["git", "describe", "--always", "--abbrev=40", "--match=", "--dirty"], capture_output=True, text=True, check=True).stdout.strip()
    (to / "demo.json").write_text(json.dumps({"commit": commit, "files": told}, indent=1) + "\n")
    print("build: target/web/demo, " + ", ".join(f"{kind} {file['packed'] / 1e6:.2f} MB" for kind, file in told.items())
          + f", together {whole / 1e6:.2f} MB")
    if whole > most:
        sys.exit(f"folder.py: that is more than {most / 1e6} MB")


main()
