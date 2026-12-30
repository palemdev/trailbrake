#!/usr/bin/python3 -I
"""Makes the tables of the scans that the quality "photo" lays on walls, from tools/photo/surfaces.txt:

    backend/shaders/scans.py            write scans.glsl beside this, and game/scenery/src/all/scans.rs with their names
    backend/shaders/scans.py --check    fail if one of them isn't what the list gives
"""
import sys
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
SOURCE = TOP / "tools/photo/surfaces.txt"
FIRST, LAST = 12, 59  # as in backend/include/tb_material.h


def rows():
    seen = {}
    for number, line in enumerate(SOURCE.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        sheet, name, *values = line.split()
        size, relief, rough = map(float, values)
        good = FIRST <= int(sheet) <= LAST and int(sheet) not in seen and name not in {row[0] for row in seen.values()}
        if not (good and name.isidentifier() and 0.1 <= size <= 50 and 0 <= relief <= 0.5 and 0 <= rough <= 1):
            sys.exit(f"{SOURCE}:{number}: this row has an impossible or a second number, name or value")
        seen[int(sheet)] = (name, size, relief, rough)
    return sorted(seen.items())


def tables():
    cases = "".join(f"        case {sheet}u: return Scan({size:.3f}, {relief:.4f}, {rough:.3f}); // {name}\n"
                    for sheet, (name, size, relief, rough) in rows())
    glass = next(sheet for sheet, (name, *_) in rows() if name == "glass")
    names = "".join(f"pub const {name.upper()}: u8 = {sheet};\n" for sheet, (name, *_) in rows())
    return {
        TOP / "backend/shaders/scans.glsl": f"""// Made by scans.py from tools/photo/surfaces.txt: change that, and run it.

#define TB_SCAN_GLASS {glass}u

struct Scan {{
    float size;   // how many m of a wall a sheet covers
    float relief; // from its lowest place to its highest, in m
    float rough;
}};

Scan scan_of(uint sheet) {{ // a `switch`, see look_of
    switch (sheet) {{
{cases}        default: return Scan(2.0, 0.01, 0.9);
    }}
}}
""",
        TOP / "game/scenery/src/all/scans.rs": f"""//! The scans that the quality "photo" lays on walls and roofs, for `Finish::scanned`.
//!
//! Made by `backend/shaders/scans.py` from `tools/photo/surfaces.txt`: change that, and run it.
#![allow(dead_code)]

{names}""",
    }


for path, text in tables().items():
    if "--check" not in sys.argv:
        path.write_text(text)
    elif not path.exists() or path.read_text() != text:
        sys.exit(f"{path.relative_to(TOP)} isn't what tools/photo/surfaces.txt gives: run backend/shaders/scans.py")
