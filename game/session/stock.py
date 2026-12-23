#!/usr/bin/python3 -I
"""Writes a `.rt` crate of the game as stock Rust can compile it: the same code, without Rattle's marks.

    stock.py FOLDER     writes FOLDER/stock.rs and what it names

The crate is the one in whose folder the script or a link to it is. It is a `.rt` crate only because `#[unconfined]` needs
one. The script stops if anything else is left that only Rattle
knows.
"""
import re
import sys
from pathlib import Path

SOURCE = Path(__file__).absolute().parent / "src"
MARKS = re.compile(r"^[ \t]*(?:#\[unconfined\]|#!\[dialect\(Rust\)\]|#!\[targets\(.*\)\])[ \t]*\n", re.M)
ONLY_RATTLE = re.compile(
    r"\b(?:ghost|requires|ensures|Model|prove!|specs|unconfined|dialect|targets)\b|#\[total\]|derive\(Drop\)"
)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for file in sorted(SOURCE.rglob("*.r[ts]")):
        text = MARKS.sub("", file.read_text())
        # Words in a string or a comment mean nothing to the compiler, and in a `.rs` file they are names like any other.
        if file.suffix == ".rt" and (left := ONLY_RATTLE.search(re.sub(r'"(?:[^"\\\n]|\\.)*"|//.*', "", text))):
            sys.exit(f"stock.py: {file.name} has `{left.group()}`, which stock Rust doesn't know")
        name = file.relative_to(SOURCE).with_suffix(".rs")
        to = Path(sys.argv[1]) / ("stock.rs" if str(name) == "lib.rs" else name)
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(text)


main()
