#!/usr/bin/python3 -I
"""Makes the tables of the scans that the quality "photo" lays on walls, from tools/photo/surfaces.txt
and tones.txt:

    backend/shaders/scans.py            write scans.glsl beside this, and game/scenery/src/all/scans.rs with their names
    backend/shaders/scans.py --check    fail if one of them isn't what the list gives
"""
import sys
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
SOURCE, TONES, COLOURS = (TOP / "tools/photo" / name for name in ("surfaces.txt", "tones.txt", "colours.txt"))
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


def tones(sheets):
    """For each sheet of tones.txt whether it keeps its colour, and the colour that is mixed in with its share."""
    lines = lambda path: [(number, line.split()) for number, line in enumerate(path.read_text().splitlines(), 1) if line.strip() and line[0] != "#"]
    colours = {row[0]: tuple(map(float, row[1:4])) for _, row in lines(COLOURS)}
    found = {}
    for number, (sheet, name, what, *tone) in lines(TONES):
        good = sheets.get(int(sheet)) == name and int(sheet) not in found and what in ("own", "paint")
        if not good or tone and not (len(tone) == 2 and tone[0] in colours and 0 < float(tone[1]) <= 1):
            sys.exit(f"{TONES}:{number}: this row isn't a surface of surfaces.txt with own or paint, and maybe a colour of colours.txt and its share")
        found[int(sheet)] = (what == "own", (*colours[tone[0]], float(tone[1])) if tone else (0, 0, 0, 0))
    return found


def tables():
    of_sheet = tones({sheet: name for sheet, (name, *_) in rows()})
    tone = lambda sheet: (lambda is_own, mixed: f"{str(is_own).lower()}, vec4({', '.join(f'{part:.3f}' for part in mixed)})")(*of_sheet.get(sheet, (False, (0, 0, 0, 0))))
    cases = "".join(f"        case {sheet}u: return Scan({size:.3f}, {relief:.4f}, {rough:.3f}, {tone(sheet)}); // {name}\n"
                    for sheet, (name, size, relief, rough) in rows())
    glass = next(sheet for sheet, (name, *_) in rows() if name == "glass")
    names = "".join(f"pub const {name.upper()}: u8 = {sheet};\n" for sheet, (name, *_) in rows())
    return {
        TOP / "backend/shaders/scans.glsl": f"""// Made by scans.py from tools/photo/surfaces.txt and tones.txt: change those, and run it.

#define TB_SCAN_GLASS {glass}u

struct Scan {{
    float size;   // how many m of a wall a sheet covers
    float relief; // from its lowest place to its highest, in m
    float rough;
    bool is_own;  // its colour goes all through, so the sun doesn't bleach it
    vec4 tone;    // a colour that is mixed in, and how much of it
}};

Scan scan_of(uint sheet) {{ // a `switch`, see look_of
    switch (sheet) {{
{cases}        default: return Scan(2.0, 0.01, 0.9, false, vec4(0.0));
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
        sys.exit(f"{path.relative_to(TOP)} isn't what tools/photo/surfaces.txt and tones.txt give: run backend/shaders/scans.py")
