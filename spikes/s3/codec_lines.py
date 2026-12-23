#!/usr/bin/env python3
"""Counts the codec's lines of code, contract and proof, without blank lines and comments."""

import pathlib
import re

CODEC = pathlib.Path(__file__).resolve().parent / "codec"


def lines(path, comment):
    return [line for line in (CODEC / path).read_text().splitlines()
            if line.strip() and not line.strip().startswith(comment)]


def rattle(path):
    """A line is contract if it starts a clause, a mark or ghost text, or is inside a clause's braces."""
    code = contract = depth = 0
    for line in lines(path, "//"):
        starts = re.match(r"\s*(ensures|ghost|#\[total\]|impl.* Model for)", line)
        if depth or starts:
            contract += 1
            depth += line.count("{") - line.count("}")
        else:
            code += 1
    return code, contract


def antt(path):
    return len(lines(path, "--"))


shipped = [rattle(f"src/{name}.rt") for name in ("lib", "reader", "writer")]
code, contract = (sum(part) for part in zip(*shipped))
specs = antt("specs/Lib.antt") + antt("specs/Allows.antt") + antt("specs/Lemmas.antt")
answers, lemmas = antt("proofs/Lib.antt"), antt("lemmas/Sequences.antt") + antt("lemmas/Malformed.antt")
test_code, test_contract = rattle("src/tests.rt")
print(f"code {code}, contracts in the code {contract}, specs/ {specs}")
print(f"proofs/ {answers}, lemmas/ {lemmas}, so {(answers + lemmas) / code:.2f} proof lines for each code line")
print(f"with contracts and specs/ too: {(answers + lemmas + contract + specs) / code:.2f}")
print(f"tests: code {test_code} and {len(lines('src/tests/fuzz.rs', '//'))}, contracts {test_contract}, specs "
      f"{antt('specs/ForTests.antt')}, proof {antt('proofs/ForTests.antt') + antt('proofs/Invariants/ForTests.antt')}")
