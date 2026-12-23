#!/usr/bin/python3 -I
"""Writes this crate as stock Rust can compile it.

    stock.py FOLDER     writes FOLDER/stock.rs and what it names

Only the declarations of the C functions differ. Rattle passes a slice to C as two arguments, its address and its
length. Stock Rust makes no such promise, and on Windows it passes the address of the pair, which C would take for the
data. So here each slice becomes two arguments, and a function with the old name and arguments calls that. The script
stops at any declaration that it can't take apart.
"""
import re
import sys
from pathlib import Path

SOURCE = Path(__file__).resolve().parent / "src"
BLOCK = re.compile(r'^unsafe extern "C" \{\n(.*?)^\}\n', re.M | re.S)
FUNCTION = re.compile(r"\s*pub safe fn (\w+)\(([^()]*)\) -> i32;")
SLICE = re.compile(r"&(mut )?\[(\w+)\]")
# What both compilers pass alike: numbers, and references to structs.
PLAIN = re.compile(r"[iuf](?:32|64)|&(?:mut )?[A-Z]\w*")


def taken_apart(name, arguments):
    """The C function's declaration, and the function that takes its place."""
    declared, passed = [], []
    arguments = [each.strip() for each in arguments.split(",") if each.strip()]
    for argument in arguments:
        label, kind = argument.split(": ", 1)
        if found := SLICE.fullmatch(kind):
            pointer, method = ("*mut", "as_mut_ptr") if found[1] else ("*const", "as_ptr")
            declared += [f"{label}: {pointer} {found[2]}", f"{label}_len: usize"]
            passed += [f"{label}.{method}()", f"{label}.len()"]
        elif PLAIN.fullmatch(kind):
            declared.append(argument)
            passed.append(label)
        else:
            sys.exit(f"stock.py: {name} has an argument `{argument}`, and this script doesn't know how C gets it")
    return (
        f"        pub fn {name}({', '.join(declared)}) -> i32;\n",
        f"pub fn {name}({', '.join(arguments)}) -> i32 {{\n"
        f"    // SAFETY: C accepts any arguments, as long as each length belongs to its address.\n"
        f"    unsafe {{ raw::{name}({', '.join(passed)}) }}\n}}\n",
    )


def without_slices(text):
    blocks = BLOCK.findall(text)
    if len(blocks) != 1:
        sys.exit("stock.py: ffi.rs should have one block of C functions")
    if rest := FUNCTION.sub("", re.sub(r"//.*", "", blocks[0])).strip():
        sys.exit(f"stock.py: can't read this declaration: {rest.splitlines()[0]}")
    pairs = [taken_apart(*found) for found in FUNCTION.findall(blocks[0])]
    raw = "".join(declaration for declaration, _ in pairs)
    module = f'mod raw {{\n    use super::*;\n\n    unsafe extern "C" {{\n{raw}    }}\n}}\n\n'
    return BLOCK.sub(lambda _: module + "\n".join(function for _, function in pairs), text)


def others(text):
    """Whether something besides that block is passed as C passes it."""
    return re.search(r"\bextern\b", re.sub(r"//.*", "", BLOCK.sub("", text)))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for file in sorted(SOURCE.rglob("*.r[ts]")):
        text, name = file.read_text(), str(file.relative_to(SOURCE).with_suffix(".rs"))
        if others(text) or (name != "all/ffi.rs" and BLOCK.search(text)):
            sys.exit(f"stock.py: {file.name} has an `extern` besides the one block in ffi.rs")
        if name == "all/ffi.rs":
            text = without_slices(text)
        if name == "lib.rs":
            text, name = re.sub(r"^#!\[targets\(.*\)\]\n", "", text), "stock.rs"
        to = Path(sys.argv[1]) / name
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_text(text)


main()
