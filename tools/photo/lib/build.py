"""What tools/photo/build does: see there and in README.md."""
import argparse
import contextlib
import fcntl
import hashlib
import importlib.util
import json
import multiprocessing
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import numpy as np

from lib import files
from lib.files import GROUND, OWN, REPLACED, SIDE, Wrong

# What a track's land.py may say, if it says nothing else.
SCANS_OF_GROUND = ("leafy_grass", "forest_floor", "gravel_floor", "asphalt_track")
# Of each kit and each track so many results stay, and none that somebody used in the last hour.
KEPT = 6
# Of what kits may bring in place of the track's own, the group of the same name brings these. Of the others counts what is placed of the
# shapes that STANDS_IN of a places file names.
BY_GROUP = ("people", "stands")
# From tools/photo. It makes the smaller copies of a kit's sheets, so a kit is as old as its packer.
PACKER = "../images/pack.rs"
# In metres, as in game/scenery/src/all/shapes.rs.
FARTHEST = 100
# In metres, as in game/view/src/all/woods.rs. The game ends nothing higher as a lawn.
LAWN = 1
# This build has its threads from simrun already. What it starts must not queue for more: it would hold its own while it waits, and
# enough such builds would wait for each other for ever.
THREADS = max(1, int(os.environ.get("SIMRUN_THREADS", 2)))
KITS_AT_ONCE = threading.Semaphore(max(1, THREADS // 2))
# What stands in for these is judged by the track's own ones alone.
BARRIERS = ("rails", "tyres", "fences")
begun = time.time()


def say(*words):
    print(f"{time.time() - begun:5.1f} s ", *words, flush=True)


def run(words, log=None, **more):
    """Fails with the last lines of what the program said."""
    done = subprocess.run([str(word) for word in words], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", cwd=ROOT, **more)
    if log:
        log.write_text(done.stdout)
    if done.returncode:
        raise Wrong(f"{Path(str(words[0])).name} failed:\n" + "\n".join(done.stdout.splitlines()[-15:]))
    return done.stdout


# ---- What is made once and kept in WORK, which any number of builds may share

@contextlib.contextmanager
def alone(path):
    """Of several builds that want the same, one makes it and the others wait."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield


def old_away(folder):
    """Removes what nobody has used for long."""
    every = sorted((one for one in folder.iterdir() if one.is_dir()), key=lambda one: one.stat().st_mtime, reverse=True)
    for one in every[KEPT:]:
        if time.time() - one.stat().st_mtime > 3600:
            shutil.rmtree(one, ignore_errors=True)


def kept(folder, name, make):
    """The folder of that name, which `make` fills if it isn't there yet."""
    with alone(folder / "lock"):
        found = folder / name
        if not found.exists():
            new = Path(tempfile.mkdtemp(prefix="new-", dir=folder))
            try:
                make(new)
                new.rename(found)
            finally:
                shutil.rmtree(new, ignore_errors=True)
            old_away(folder)
        os.utime(found)
        return found


def tools(work):
    parts = [ROOT / part for part in ("sim/elementary/src", "sim/math/src", "types/src", "text/src", "sim/track/src", "game/scenery/src", "tools/images/pack.rs")]
    return kept(work / "tools", files.told(*parts, HERE / "export.rs", HERE / "join.rs", HERE / "compile"), lambda new: run([HERE / "compile", new]))


def export(work, programs, track):
    paths = [track.with_name(track.name + ending) for ending in (".track", ".scene", ".roadster.line")]
    for path in paths:
        if not path.exists():
            raise Wrong(f"there is no {path}")
    return kept(work / "export" / track.name, files.told(*paths) + programs.name[:8], lambda new: run([programs / "export", track, new]))


def pack(programs, folder, out, word="plants", glazed=()):
    """All raw sheets of a folder as the game wants them, four at a time, since each takes half a second. The raw ones are removed.
    `glazed` are the numbers of those that have panes."""
    raw = sorted(folder.glob("??.raw"))
    if not raw:
        return
    panes = [i for i in range(len(raw)) if i in glazed]
    jobs = [(how, part) for how, all_of in ((word, [i for i in range(len(raw)) if i not in glazed]), ("glazed", panes)) for part in (all_of[j::4] for j in range(4)) if part]
    paths = [folder / f"part{number}.images" for number in range(len(jobs))]
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda one: run(["nice", programs / "pack", one[1][0], SIDE, one[0], *(f"{SIDE}:{raw[i]}" for i in one[1][1])]), zip(paths, jobs)))
    where = {i: f"{path}:{at}" for path, (_, part) in zip(paths, jobs) for at, i in enumerate(part)}
    run([programs / "join", out, *(where[i] for i in range(len(raw)))])
    for path in raw + paths:
        path.unlink()


def glazed_of(name):
    """The sheets of a kit with panes in them, from 0 as it makes them: see README.md."""
    given = files.constants(HERE / "kits" / f"{name}.py").get("GLASS_SHEETS", ())
    if not isinstance(given, tuple) or not all(isinstance(one, int) and 0 <= one < 100 for one in given):
        raise Wrong(f"kits/{name}.py: GLASS_SHEETS is a tuple of the numbers of its own sheets, from 0 on, such as (0, 1)")
    return given


def ground(work, programs, scans, names):
    marks = [files.mark(scans.file(name, part)) for name in names for part in ("Diffuse.jpg", "Displacement.jpg")]
    name = files.told(HERE / "ground.py", HERE / "lib/files.py")[:8] + files.name_of([names, marks, programs.name[:8]])

    def make(new):
        run([sys.executable, "-I", HERE / "ground.py", ":".join(map(str, scans.folders)), new, *names])
        pack(programs, new, new / "ground.images")

    return kept(work / "ground", name, make) / "ground.images"


def raw_surfaces(work, scans, are_needed):
    """The folder with the shared surfaces as pixels, which kits need for pictures from afar. Each state of their script and scans
    has its own, so that builds from an older and a newer commit don't take them away from each other."""
    code = files.told(HERE / "surfaces.py", HERE / "surfaces.txt", HERE / "sources.txt")
    # surfaces.py takes one folder, and fetches into it what is missing there. New scans go to the last one.
    source = scans.folders[-1]
    name = lambda: files.name_of([code, [files.mark(path) if (path := source / row[0]).exists() else None for row in files.table("sources.txt")]])
    folder = work / "raw"
    before = name()
    if not are_needed:
        return folder / before

    def make(new):
        say("making the shared surfaces")
        run([sys.executable, "-I", HERE / "surfaces.py", source, new])
        shutil.copyfile(new / "overview.jpg", new / "overview.new")
        (new / "overview.new").replace(work / "surfaces.jpg")

    found = kept(folder, before, make)
    # It may have fetched scans, and then the next build would look for another name.
    if (after := name()) != before and not (folder / after).exists():
        found = found.rename(folder / after)
    return found


def surfaces(work, programs, raw):
    """The same packed for the game, 12 to 59."""
    paths = [raw / f"{number:02}.raw" for number in range(GROUND, OWN)]

    def make(new):
        for path in paths:
            if path.exists():
                os.symlink(path, new / path.name)
            else:
                grey = np.full((SIDE, SIDE, 4), round(files.GREY * 255), np.uint8)
                grey[..., 3] = 128
                grey.tofile(new / path.name)
        # Their alpha is a height.
        pack(programs, new, new / "surfaces.images", "map")

    return kept(work / "surfaces", raw.name + programs.name[:8], make) / "surfaces.images"


def painted(work, programs, land, plan, modules):
    """The map of the land, or None if the track has none: how many layers, and their file. All groups paint on it, whichever are built."""
    painters = [(name, module) for name, module in modules if hasattr(module, "ground")]
    if "MAP" not in plan:
        if painters:
            raise Wrong(f"{painters[0][0]} has ground(paint), and land.py no MAP of plain values: see README.md")
        return None
    from lib.painted import Paint

    paint = Paint(land, plan["MAP"])
    for name, module in painters:
        try:
            module.ground(paint)
        except Wrong as error:
            raise Wrong(f"places/{land.track}/{name}.py: {error}") from None
    if not paint.is_used:
        return None
    layers = [tile.tobytes() for tile in paint.layers()]

    def make(new):
        for number, one in enumerate(layers):
            (new / f"{number:02}.raw").write_bytes(one)
        pack(programs, new, new / "map.images", "map")

    marks = [hashlib.sha256(one).hexdigest() for one in layers]
    return len(layers), kept(work / "map" / land.track, programs.name[:8] + files.name_of(marks), make) / "map.images"


# ---- Kits

def budgets():
    """How many sheets of its own each kit may have, from the table in README.md, and how many one may that isn't in it."""
    rows = [[cell.strip() for cell in line.strip("| ").split("|")] for line in (HERE / "README.md").read_text().splitlines() if line.startswith("|")]
    begin = rows.index(["Kits", "Sheets"]) if ["Kits", "Sheets"] in rows else len(rows)
    found = {}
    for row in rows[begin + 2 :]:
        if len(row) != 2 or not row[1].isdigit():
            break
        found |= {name.strip("` "): int(row[1]) for name in row[0].split(",")}
    if "any other" not in found:
        raise Wrong("README.md has no table of Kits and Sheets with a row for any other")
    return found, found.pop("any other")


def is_fresh(folder, scans, raw):
    """Whether all that a kit was made from is still the same."""
    try:
        made = json.loads((folder / "made.json").read_text())
    except (OSError, ValueError):
        return False
    # Kits without sheets of their own need no packer.
    if made["sheets"] and PACKER not in made["code"]:
        return False
    here = lambda name: raw / name.split("/")[1] if name.startswith("surfaces/") else scans.find(name)
    return (all((HERE / name).exists() and files.told(HERE / name) == told for name, told in made["code"].items())
            and all((files.mark(path) if (path := here(name)) and path.exists() else None) == mark for name, mark in made["scans"].items()))


def kit(work, programs, scans, raw, name):
    script, folder = HERE / "kits" / f"{name}.py", work / "kits" / name
    with alone(folder / "lock"):
        for one in folder.iterdir():
            if one.is_dir() and is_fresh(one, scans, raw):
                os.utime(one)
                return files.Kit(name, one)
        started = time.time()
        new = Path(tempfile.mkdtemp(prefix="new-", dir=folder))
        try:
            with KITS_AT_ONCE:
                run(["blender", "-b", "--factory-startup", "--disable-autoexec", "-P", HERE / "lib/make.py", "--", script, ":".join(map(str, scans.folders)), raw, new],
                    folder / "log.txt", env=dict(os.environ, SIMRUN_THREADS=str(min(THREADS, 2))))
            log = (folder / "log.txt").read_text()
            if "KIT done" not in log:
                raise Wrong(f"kits/{name}.py: " + (log.split("KIT WRONG", 1)[1].split("\nBlender ")[0].strip() if "KIT WRONG" in log else f"see {folder}/log.txt"))
            pack(programs, new, new / "kit.images", glazed=glazed_of(name))
            told = json.loads((new / "made.json").read_text())
            if told["sheets"]:
                told["code"][PACKER] = files.told(HERE / PACKER)
                (new / "made.json").write_text(json.dumps(told))
            made = folder / files.told(new / "made.json", new / "kit.npz")
            shutil.rmtree(made, ignore_errors=True)
            new.rename(made)
        finally:
            shutil.rmtree(new, ignore_errors=True)
        old_away(folder)
        say(f"made the kit {name} in {time.time() - started:.0f} s")
        return files.Kit(name, made)


def too_large(shapes):
    """The game refuses the whole file for one corner that is farther away, and then shows no Photo. Not in files.keep_kit: a change there makes every kit anew."""
    far = {name: max(np.linalg.norm(one[0]["place"].astype(float), axis=-1).max(initial=0) for one in three if one) for name, three in shapes.items() if any(three)}
    return [f"{name} has a corner {one:.1f} m from its middle, and the game takes less than {FARTHEST}" for name, one in far.items() if one >= FARTHEST]


# ---- Places

def script(path):
    place = importlib.util.spec_from_file_location("places_" + path.stem, path)
    module = importlib.util.module_from_spec(place)
    place.loader.exec_module(module)
    return module


def kinds_like(land, what, name):
    """The numbers of the shapes that a constant of a group names, all that begin alike if it ends in *."""
    kinds = [land.kind(name)] if name[-1] != "*" else [i for i, one in enumerate(land.names) if one.startswith(name[:-1])]
    if not kinds:
        raise Wrong(f"{what}: there is no shape {name}")
    return kinds


def rows_of(land, check, group, module):
    """What a group places, and what of it is wrong in words."""
    land.own_dice(group)
    given = module.place(land) if hasattr(module, "place") else []
    given = [given] if isinstance(given, np.ndarray) else list(given)
    rows = np.concatenate([np.asarray(one, float).reshape(-1, 8) for one in given]) if given else np.zeros((0, 8))
    good = np.isfinite(rows).all(1) & (np.abs(rows[:, 1:5]) < 1e5).all(1) & (rows[:, 5] > 0) & (rows[:, 5] < 10) & (rows[:, 6] >= 0) & (rows[:, 6] < 4)
    if not good.all():
        raise Wrong(f"row {np.flatnonzero(~good)[0]} has an impossible number: {rows[~good][0]}")
    # The game leaves these out behind their wall, and out of the shadows.
    flat = getattr(module, "FLAT_ON_WALLS", ())
    if not isinstance(flat, tuple):
        raise Wrong('FLAT_ON_WALLS is a tuple of shapes, such as ("windows/*",)')
    rows[:, 7] = np.isin(rows[:, 0], [kind for name in flat for kind in kinds_like(land, "FLAT_ON_WALLS", name)])
    # The game ends these as a lawn, although they have a shape for afar.
    thin = getattr(module, "THIN_OUT", ())
    if not isinstance(thin, tuple):
        raise Wrong('THIN_OUT is a tuple of shapes, such as ("grass/thinning_*",)')
    thin = [kind for name in thin for kind in kinds_like(land, "THIN_OUT", name)]
    for kind in thin:
        three = state["shapes"][land.names[kind]]
        if not all(three) or max(one[0]["place"][:, 2].max() for one in three) > LAWN:
            raise Wrong(f"THIN_OUT: {land.names[kind]} needs three shapes that are at most {LAWN} m high")
    thins = np.isin(rows[:, 0], thin)
    if (thins & (rows[:, 7] == 1)).any():
        raise Wrong("no shape can be in both FLAT_ON_WALLS and THIN_OUT")
    rows[thins, 7] = 2
    # What stands in for the track's own may be before a wall, if the own one is right there.
    stands_in, may = {}, [*land.own, *(name for name in state["replaces"] if name not in BY_GROUP)]
    for name, own in getattr(module, "STANDS_IN", {}).items():
        if own not in may:
            raise Wrong(f"STANDS_IN: {name} can't stand in for {own}, only for {', '.join(may) or 'nothing on this track'}")
        stands_in |= dict.fromkeys(kinds_like(land, "STANDS_IN", name), own)
    brings = {own for kind, own in stands_in.items() if own in REPLACED and (rows[:, 0] == kind).any()}
    by_barriers = {kind: own for kind, own in stands_in.items() if own in land.own or own in BARRIERS}
    instead = {kind: own for kind, own in stands_in.items() if kind not in by_barriers}
    return rows, check.wrong(rows, by_barriers, instead), brings | ({group} & set(BY_GROUP) if len(rows) else set())


# A process for each group, which has all of the land and the kits from the one that started it.
state = {}


def in_own_process(group):
    try:
        return rows_of(state["land"], state["check"], group, state["groups"][group]), None
    except Wrong as error:
        return None, str(error)
    except Exception:
        return None, traceback.format_exc()


def told_wrong(land, names, rows, wrong, most=6, of_each=2):
    """The worst few of each shape, so that one mistake doesn't hide another."""
    out, seen = [], {}
    for number, _, why in sorted(wrong, key=lambda one: -one[1]):
        name = names[int(rows[number, 0])]
        seen[name] = seen.get(name, 0) + 1
        if seen[name] <= of_each and len(out) < most:
            out.append(f"    {name} {state['where'](land, rows[number, 1:3])}: {why}")
    if len(wrong) > len(out):
        out.append(f"    and {len(wrong) - len(out)} more")
    return out


# ---- All of it

def main():
    words = argparse.ArgumentParser(prog="tools/photo/build", add_help=False)
    words.add_argument("track", type=Path)
    words.add_argument("scans")
    words.add_argument("work", type=Path)
    words.add_argument("out", type=Path)
    words.add_argument("--only", default="")
    given = words.parse_args()
    os.nice(5)
    track = Path(str(given.track).removesuffix(".track")).resolve()
    work, out, scans = given.work.resolve(), given.out.resolve(), files.Scans(given.scans)
    folder = HERE / "places" / track.name
    if not (folder / "land.py").exists():
        raise Wrong(f"{track.name} has no plan: there is no {folder}/land.py")
    every = {path.stem: path for path in sorted(folder.glob("*.py")) if path.stem != "land"}
    only = [name for name in given.only.split(",") if name]
    for name in only:
        if name not in every:
            raise Wrong(f"{track.name} has no group {name}, only {', '.join(every)}")
    chosen = only or list(every)
    plan = files.constants(folder / "land.py")
    has_surfaces = plan.get("SURFACES", True)
    replaces = plan.get("REPLACES", ())
    if not isinstance(replaces, tuple) or not set(replaces) <= set(REPLACED):
        raise Wrong(f"{track.name}/land.py: REPLACES is a tuple of {', '.join(REPLACED)}, such as (\"people\",)")
    wanted = {}
    for group in chosen:
        for name in files.constants(every[group]).get("KITS", ()):
            if not (HERE / "kits" / f"{name}.py").exists():
                raise Wrong(f"{group}: there is no tools/photo/kits/{name}.py")
            wanted.setdefault(name, []).append(group)

    from lib.check import Check, where
    from lib.land import Land

    programs = tools(work)
    raw = raw_surfaces(work, scans, has_surfaces)
    shared = surfaces(work, programs, raw) if has_surfaces else None
    with ThreadPoolExecutor(12) as pool:
        exported = pool.submit(export, work, programs, track)
        floor = pool.submit(ground, work, programs, scans, plan.get("GROUND", SCANS_OF_GROUND))
        made = {name: pool.submit(kit, work, programs, scans, raw, name) for name in sorted(wanted)}
        land = Land(exported.result(), track.with_name(track.name + ".scene"), track.name, plan.get("EXACT_WALLS", True))
        floor = floor.result()
        kits, bad = {}, []
        for name, one in made.items():
            try:
                kits[name] = one.result()
            except Wrong as error:
                bad.append(str(error))
    if bad:
        raise Wrong("\n".join(bad))
    say("the kits are there")
    shapes = {name: three for one in kits.values() for name, three in one.shapes.items()}
    if bad := too_large(shapes):
        raise Wrong("\n".join(bad))
    land.names = names = list(shapes)
    # The land is that of the whole track, also if only one group is built.
    groups = {name: script(path) for name, path in every.items()}
    for module in groups.values():
        if hasattr(module, "clear"):
            module.clear(land)
    own = script(folder / "land.py")
    own.plan(land)
    ground_map = painted(work, programs, land, plan, [("land", own), *sorted(groups.items())])
    say("the land is planned")
    # Also if their group isn't built now, so that people on the new seats aren't refused.
    land.without(sum(REPLACED[name] for name in replaces))
    if "stands" not in replaces:
        land.own = {}
    land.check = Check(land, shapes.values())
    state.update(shapes=shapes, land=land, check=land.check, groups=groups, where=where, replaces=replaces)
    # Not one process for each group from the start: some have next to nothing to do.
    with multiprocessing.get_context("fork").Pool(min(4, len(chosen))) as pool:
        results = dict(zip(chosen, pool.imap(in_own_process, chosen, chunksize=1)))
    say("all is placed and checked")
    refused = []
    for group, (result, error) in results.items():
        if error:
            bad.append(f"places/{track.name}/{group}.py: {error}")
        elif result[1]:
            bad += [f"{group}: {len(result[1])} of its {len(result[0])} places are refused, all in {out}/refused.txt", *told_wrong(land, names, *result[:2])]
            refused += [f"{group}: {line}" for line in told_wrong(land, names, *result[:2], 10**9, 10**9)]
    out.mkdir(parents=True, exist_ok=True)
    (out / "refused.txt").write_text("".join(line + "\n" for line in refused))
    if bad:
        raise Wrong("\n".join(bad))
    brings = set().union(*(result[2] for result, _ in results.values()))
    write(out, land, kits, shapes, {group: result[0] for group, (result, _) in results.items()}, programs, floor, shared, has_surfaces, [name for name in replaces if name in brings], ground_map)


def write(out, land, kits, shapes, placed, programs, floor, shared, has_surfaces, replaces, ground_map):
    """Numbers what is really used, joins it, and tells what each group has."""
    names, first = land.names, OWN if has_surfaces else GROUND
    every = np.concatenate([np.zeros((0, 8)), *placed.values()])
    used = np.unique(every[:, 0]).astype(int)
    kinds, moved, layers, at = [], {}, [f"{floor}:{','.join(map(str, range(GROUND)))}"], first
    (most, other), over = budgets(), []
    solid, glazed = [], []  # each kit's own sheets that are used
    sheets_of = {i: set(np.unique(np.concatenate([one[1] for one in shapes[names[i]] if one]))) for i in used}
    for name, one in kits.items():
        mine = [i for i in used if names[i].startswith(name + "/")]
        needs = sorted(set().union(*(sheets_of[i] for i in mine)))
        if not has_surfaces and any(GROUND <= sheet < OWN for sheet in needs):
            raise Wrong(f"kits/{name}.py uses shared surfaces, so the track's land.py has to say SURFACES = True")
        own = [sheet for sheet in needs if sheet >= OWN]
        if has_surfaces and len(own) > most.get(name, other):
            users = [group for group, rows in placed.items() if np.isin(rows[:, 0], mine).any()]
            over.append(f"kits/{name}.py: {len(own)} sheets of its own are used by {', '.join(users)}, and its budget is {most.get(name, other)}: see README.md")
        moved[name] = np.arange(256)
        panes = {OWN + number for number in glazed_of(name)}
        solid.append((name, [sheet for sheet in own if sheet not in panes]))
        glazed.append((name, [sheet for sheet in own if sheet in panes]))
        kinds += [(name, i) for i in mine]
    if over:
        raise Wrong("\n".join(over))
    # All with panes come last and together, since the game is told the first of them and how many there are.
    many_glazed = sum(len(own) for _, own in glazed)
    for name, own in solid + glazed:
        moved[name][own] = np.arange(at, at + len(own))
        at += len(own)
        if own:
            layers.append(f"{kits[name].folder / 'kit.images'}:{','.join(str(sheet - OWN) for sheet in own)}")
    first_glazed = at - many_glazed if many_glazed else 0
    if many_glazed and not has_surfaces:
        raise Wrong("GLASS_SHEETS only work on a track with SURFACES = True")
    first_of_map = 0
    if ground_map:
        many, path = ground_map
        first_of_map, at = at, at + many
        layers.append(f"{path}:{','.join(map(str, range(many)))}")
    triangles = {i: [one[2].size // 3 if one else 0 for one in shapes[names[i]]] for i in used}
    lines = [f"{'group':<14}{'places':>8}{'shapes':>8}{'sheets':>8}{'triangles of its shapes, near, middle, far':>46}{'all places, near':>18}"]
    for group, rows in placed.items():
        mine, count = np.unique(rows[:, 0].astype(int), return_counts=True)
        # One that two groups use counts for both.
        sheets = {(names[i].split("/")[0], sheet) for i in mine for sheet in sheets_of[i] if sheet >= OWN}
        three = "".join(f"{sum(triangles[i][far] for i in mine):>10,}" for far in range(3))
        lines.append(f"{group:<14}{len(rows):>8,}{len(mine):>8}{len(sheets):>8}{three:>46}{sum(triangles[i][0] * n for i, n in zip(mine, count)):>18,}")
    lines.append(f"together: {len(every):,} of {files.MOST_PLACES:,} places, {len(kinds)} of {files.MOST_KINDS} shapes, {at} of {files.MOST_SHEETS} sheets" + (f", of which {ground_map[0]} are the map of the land" if ground_map else ""))
    if has_surfaces:
        lines.append("in place of the track's own: " + (", ".join(replaces) or "nothing"))
    if len(every) > files.MOST_PLACES or len(kinds) > files.MOST_KINDS or at > files.MOST_SHEETS:
        raise Wrong("this is more than the game takes:\n" + "\n".join(lines))
    if not len(every):
        raise Wrong("nothing is placed")
    number = np.zeros(len(names), int)
    number[[i for _, i in kinds]] = np.arange(len(kinds))
    every[:, 0] = number[every[:, 0].astype(int)]
    data = files.shapes_file([(name, shapes[names[i]]) for name, i in kinds], moved)
    # Nothing of an earlier build stays, since the game can't tell whether files belong together.
    for name in ("plants.images", "plants.shapes", "plants.places", "surfaces.images"):
        (out / name).unlink(missing_ok=True)
    # The first row: the track's length, that no tree of the other qualities stays, whether 12 to 59 are the shared surfaces,
    # what the kits bring in place of the track's own, the first layer of the map of the land, and the first sheet with panes and
    # how many there are.
    head = [(-1, land.length, 1, int(has_surfaces), sum(REPLACED[name] for name in replaces), first_of_map, first_glazed, many_glazed)]
    run([programs / "join", out / "new.images", *layers])
    (out / "new.shapes").write_bytes(data)
    np.concatenate([head, every]).astype("<f4").tofile(out / "new.places")
    if shared:
        shutil.copyfile(shared, out / "new.surfaces")
        (out / "new.surfaces").replace(out / "surfaces.images")
    for ending in ("images", "shapes", "places"):
        (out / f"new.{ending}").replace(out / f"plants.{ending}")
    (out / "kinds.txt").write_text("".join(names[i] + "\n" for _, i in kinds))
    (out / "report.txt").write_text("\n".join(lines) + "\n")
    seen_from_above(land, placed, out / "map.png")
    print("\n".join(lines))
    say(f"written to {out}: " + ", ".join(f"{(out / f'plants.{ending}').stat().st_size / 1e6:.1f} MB of {ending}" for ending in ("images", "shapes", "places")))


def seen_from_above(land, placed, path):
    """A map to look at: roads, what the scene has, where cameras look, and each group in a colour of its own."""
    import colorsys

    from PIL import Image

    seen = np.full((*land.shape, 3), 235, np.uint8)
    seen[land.depth > 0] = (150, 190, 140)
    seen[land.sight] = (250, 240, 170)
    seen[land.stands_on] = (120, 120, 120)
    seen[land.cell_of(land.middle)] = (40, 40, 40)
    for number, (_, rows) in enumerate(sorted(placed.items(), key=lambda one: -len(one[1]))):
        inside = rows[land.on_grid(rows[:, 1:3])]
        seen[land.cell_of(inside[:, 1:3])] = np.array(colorsys.hsv_to_rgb(number * 0.381966 % 1, 0.85, 0.75)) * 255
    Image.fromarray(seen.transpose(1, 0, 2)[::-1]).save(path)


try:
    main()
except Wrong as error:
    print(f"photo/build: {error}", file=sys.stderr)
    sys.exit(1)
