"""Makes one kit, in Blender: blender -b --factory-startup --disable-autoexec -P tools/photo/lib/make.py -- KIT SCANS SHARED OUT

KIT is its script. SHARED has the raw shared surfaces. OUT gets kit.npz, raw sheets, and made.json, which says from what it was made.
`tools/photo/build` starts it, and makes a kit anew only if something in made.json has changed.
"""
import importlib.util
import json
import os
import sys
import traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import bpy

from lib import files, kit


def main(script, scans, shared, out):
    out, scans = Path(out), files.Scans(scans)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    k = kit.Kit(scans, out, int(os.environ.get("SIMRUN_THREADS", 2)), shared)
    place = importlib.util.spec_from_file_location("the_kit", script)
    module = importlib.util.module_from_spec(place)
    sys.modules["the_kit"] = module
    place.loader.exec_module(module)
    kinds = module.make(k)
    if not kinds:
        raise files.Wrong("make(k) has to return its shapes by name")
    files.keep_kit(out, kinds)
    # Each of our own scripts that was needed. surfaces.txt gives the numbers and sizes of what is shared.
    paths = {Path(m.__file__).resolve() for m in list(sys.modules.values()) if getattr(m, "__file__", None)}
    code = {str(path.relative_to(HERE)) for path in paths if HERE in path.parents and path.is_file()}
    if files.constants(script).get("SURFACES"):
        code.add("surfaces.txt")
    (out / "made.json").write_text(json.dumps({"sheets": len(k.sheets), "code": {name: files.told(HERE / name) for name in sorted(code)}, "scans": scans.used}))
    (out / "far.exr").unlink(missing_ok=True)
    print("KIT done", flush=True)


try:
    main(*sys.argv[sys.argv.index("--") + 1 :])
except files.Wrong as error:
    print("KIT WRONG", error, flush=True)
except Exception:
    # Only what is in our own scripts helps whoever reads it.
    print("KIT WRONG", traceback.format_exc(), flush=True)
