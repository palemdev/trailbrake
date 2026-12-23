#!/usr/bin/python3 -I
"""Fails if a crate calls the standard library's elementary functions outside its tests.

    own_functions.py FOLDER...

Each compiler links other ones, which differ in the last bit. `elementary` gives the same bits everywhere, and is
called as `elementary::sin(x)`. `sqrt` is fine, since IEEE 754 fixes its result.
"""
import re
import sys
from pathlib import Path

NAMES = (
    "sin cos tan sin_cos asin acos atan atan2 sinh cosh tanh asinh acosh atanh exp exp2 exp_m1 ln ln_1p log log2 log10 "
    "powf powi cbrt hypot gamma ln_gamma erf erfc"
).split()
# x.sin(..), f64::sin and <f64>::sin, but not elementary::sin.
CALL = re.compile(rf"(?:\.\s*(?:{'|'.join(NAMES)})\s*\()|(?:\bf(?:32|64)>?\s*::\s*(?:math\s*::\s*)?(?:{'|'.join(NAMES)})\b)")
TESTS = re.compile(r"^#\[cfg\(test\)\]\nmod \w+ \{\n.*?^\}", re.M | re.S)


def without(pattern, text):
    """Blanks out what matches, and keeps the lines' numbers."""
    return pattern.sub(lambda found: "\n" * found.group().count("\n"), text)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    failed = False
    for folder in sys.argv[1:]:
        files = [f for f in Path(folder).rglob("*") if f.suffix in (".rs", ".rt") and "target" not in f.parts and f.name != "tests.rs"]
        if not files:
            sys.exit(f"own_functions.py: no source in {folder}")
        for file in sorted(files):
            text = without(TESTS, file.read_text())
            text = without(re.compile(r"//.*"), text)
            for found in CALL.finditer(text):
                line = text.count("\n", 0, found.start()) + 1
                print(f"{file}:{line}: `{' '.join(found.group().split())}` is the standard library's, so use `elementary`", file=sys.stderr)
                failed = True
    return failed


if __name__ == "__main__":
    sys.exit(main())
