#!/usr/bin/python3 -I
"""Writes the codec as stock Rust can compile it: the same code, without contracts, marks and models.

    stock.py FOLDER     writes FOLDER/stock.rs and what it names

So the build with stock Rust runs the code that was proved, not a second codec that might drift from it. It stops if
anything is left that only Rattle knows.
"""
import re
import sys
from pathlib import Path

SOURCE = Path(__file__).resolve().parent / "src"
# What has a body in braces and goes away with it.
GHOSTS = re.compile(r"^[ \t]*(?:impl\b[^{\n]*\bModel for\b[^{]*|(?:requires|ensures)\b[^{\n]*)\{", re.M)
LINES = re.compile(r"^[ \t]*(?:#\[total\]|#\[derive\(Drop\)\]|#!\[targets\(.*\)\]|use std::marker::Model;)[ \t]*\n", re.M)
ONLY_RATTLE = re.compile(r"\b(?:ghost|requires|ensures|Model|prove!|specs)\b|#\[total\]|derive\(Drop\)")


def without_ghosts(text):
    while found := GHOSTS.search(text):
        depth, at = 1, found.end()
        while depth:
            depth += {"{": 1, "}": -1}.get(text[at], 0)
            at += 1
        text = text[:found.start()] + text[at:].removeprefix("\n")
    return LINES.sub("", text)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for file in sorted(SOURCE.rglob("*.r[ts]")):
        text = without_ghosts(file.read_text())
        if left := ONLY_RATTLE.search(re.sub(r"//.*", "", text)):
            sys.exit(f"stock.py: {file.name} has `{left.group()}`, which stock Rust doesn't know")
        name = file.relative_to(SOURCE).with_suffix(".rs")
        if str(name) == "lib.rs":
            # The proofs name loops by their labels.
            text = text.replace("\nmod ", "\n#![allow(unused_labels)]\n\nmod ", 1)
        to = Path(sys.argv[1]) / ("stock.rs" if str(name) == "lib.rs" else name)
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(text)


main()
