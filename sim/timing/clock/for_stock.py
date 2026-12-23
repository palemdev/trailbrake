#!/usr/bin/python3 -I
"""Writes the clock as stock Rust sees it, which is its source without the contracts.

    for_stock.py          writes sim/timing/src/clock.rs
    for_stock.py --check  fails if that file isn't what this would write

Stock Rust can't read contracts, and `timing` has to compile with it too. So its `stock.rs` uses the written file, and
its `lib.rt` the proved crate. The code is the same, letter by letter.
"""
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "src/lib.rt"
TARGET = HERE.parent / "src/clock.rs"
NOTE = "// Written by sim/timing/clock/for_stock.py from that folder's src/lib.rt. Change that one, and run the script.\n\n"
# What begins something that only proofs see, at the start of a line. It ends with the brace that closes its first one.
GHOST = re.compile(r"^ *(?:(?:ensures|requires)(?: \w+)? |ghost \w+: |prove! )(?=\{)", re.M)


def without_contracts(text):
    while found := GHOST.search(text):
        depth, end = 0, found.end()
        while True:
            depth += {"{": 1, "}": -1}.get(text[end], 0)
            end += 1
            if depth == 0:
                break
        rest = text[end:].lstrip(",;")
        if not rest.startswith("\n"):
            sys.exit(f"for_stock.py: more follows on the line of {found.group().strip()}")
        text = text[: found.start()] + rest[1:]
    text = re.sub(r"^#!\[targets\(.*\)\]\n\n?", "", text, flags=re.M)
    text = re.sub(r"^ *#\[total\]\n", "", text, flags=re.M)
    text = text.replace("#[derive(Drop, ", "#[derive(")
    # The brace of a body stands alone after a contract.
    return re.sub(r"\n *\{\n", " {\n", text)


def main():
    wanted = NOTE + without_contracts(SOURCE.read_text())
    if sys.argv[1:] == ["--check"]:
        if not TARGET.exists() or TARGET.read_text() != wanted:
            sys.exit("sim/timing/src/clock.rs is out of date. Run sim/timing/clock/for_stock.py")
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        TARGET.write_text(wanted)


if __name__ == "__main__":
    main()
