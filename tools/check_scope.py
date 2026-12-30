#!/usr/bin/python3 -I
"""Determines the minimum sound check scope for `tools/full-checks` from changed files vs `main`.

    tools/check_scope.py              print JSON scope plan for this checkout
    tools/check_scope.py --base REF   compare against REF instead of auto-detected `main`
    tools/check_scope.py --test       run built-in unit tests

Any path outside the explicitly proven-isolated buckets falls back to `full` (all `ci.sh` steps + all `game/check.sh`
parts). A clean `main` checkout or `--all`/`--release` also runs `full`.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

DOC_FILES = {".gitignore"}
# Files under docs/ that are read by build scripts (`tools/server/pack`).
READ_DOC_FILES = {"docs/SERVER.md"}
# Anything else under docs/ could be built, such as a package, and all of content/ goes out with the game.
DOC_ENDINGS = (".md", ".svg", ".png", ".jpg")
NON_CI_TOOL_FILES = {
    # Step `files`, which always runs, runs or tests these.
    "tools/check_packages.py",
    "tools/cleanup-merged",
    "tools/install-test",
    "tools/merge",
    "tools/play",
    "tools/publish",
    "tools/simrun",
    "tools/empty-workspace",
}
NON_CI_TOOL_PREFIXES = (
    "tools/macos/",
    "tools/release/",
    "tools/web/",
    "tools/website/",
    "website/",
)
# Pure game-side and leaf agent packages that no sim/, simlab/, net/, server/, or backend/ crate depends on (enforced
# by tools/check_packages.py, except game/wheel/desk/ which is currently only depended on by game/BUILD.bazel).
# Explicitly excludes game/wheel/ (used by simlab/wheel), game/input/ (ci.sh `input` & `conditions`),
# game/store/ (ci.sh `store`), and game/model/ (ci.sh `model`).
GAME_UI_FILES = {
    "game/BUILD.bazel",
    "game/hands.c",
    "game/ring.sh",
    "game/online.py",
    "game/stock-crates.txt",
    "tools/windows/README.txt",
}
GAME_UI_PREFIXES = (
    "agent/",
    "game/src/",
    "game/hud/",
    "game/menu/",
    "game/canvas/",
    "game/caption/",
    "game/curtain/",
    "game/day/",
    "game/roadline/",
    "game/firstdrive/",
    "game/pages/",
    "game/recording/",
    "game/settings/",
    "game/setups/",
    "game/spectator/",
    "game/starting/",
    "game/telling/",
    "game/training/",
    "game/weekend/",
    "game/wheel/desk/",
    "game/moment/",
    "game/view/",
    "game/scenery/",
    "game/coach/",
    "game/effects/",
    "game/laps/",
    "game/content/",
    "game/session/",
    "game/audio/",
    "game/check/",
    "game/looks/",
)


def is_doc(path):
    if path in READ_DOC_FILES or path.startswith("content/"):
        return False
    return path in DOC_FILES or path.endswith(".md") or (path.startswith("docs/") and path.endswith(DOC_ENDINGS))


def is_non_ci_tool(path):
    return (
        path in NON_CI_TOOL_FILES
        or path.startswith(NON_CI_TOOL_PREFIXES)
        or (path.startswith("assets/trailbrake") and path.endswith(".svg"))
    )


def is_game_ui(path):
    return (
        path in GAME_UI_FILES
        or path.startswith(GAME_UI_PREFIXES)
        or (path.startswith("content/tracks/") and path.endswith(".scene"))
    )


def is_backend(path):
    return path.startswith("backend/")


def classify(files):
    """Returns a scope dict: mode, reason, ci_steps, run_game, needs_lock, check_scripts."""
    files = sorted(set(files))
    if not files:
        return {
            "mode": "full",
            "reason": "no branch diff against main",
            "ci_steps": ["ALL"],
            "run_game": True,
            "needs_lock": True,
            "check_scripts": [],
        }

    if all(is_doc(p) for p in files):
        return {
            "mode": "docs",
            "reason": f"only documentation changed ({len(files)} file(s))",
            "ci_steps": [],
            "run_game": False,
            "needs_lock": False,
            "check_scripts": [],
        }

    if all(is_doc(p) or is_non_ci_tool(p) for p in files):
        tool_files = [p for p in files if is_non_ci_tool(p)]
        return {
            "mode": "tools-only",
            "reason": f"only non-CI tool/website files changed ({len(tool_files)} file(s))",
            "ci_steps": ["files"],
            "run_game": False,
            "needs_lock": False,
            "check_scripts": tool_files,
        }

    if all(is_doc(p) or is_non_ci_tool(p) or is_game_ui(p) for p in files):
        ci_steps = ["files", "build", "tests", "windows"]
        if any(p.startswith(("game/coach/", "game/laps/head/", "agent/")) for p in files):
            ci_steps.append("wine")
        if "game/setups/src/all/words.rs" in files:
            ci_steps.append("setups")
        tool_files = [p for p in files if is_non_ci_tool(p)]
        return {
            "mode": "game-only",
            "reason": f"only game UI/screen/check files changed ({len(files)} file(s)); sim, backend and content untouched",
            "ci_steps": ci_steps,
            "run_game": True,
            "needs_lock": True,
            "check_scripts": tool_files,
        }

    if all(is_doc(p) or is_non_ci_tool(p) or is_game_ui(p) or is_backend(p) for p in files):
        ci_steps = [
            "files", "platform", "platform-asan", "platform-tsan", "wheels",
            "build", "tests", "windows", "wine",
        ]
        if "game/setups/src/all/words.rs" in files:
            ci_steps.append("setups")
        tool_files = [p for p in files if is_non_ci_tool(p)]
        return {
            "mode": "backend-game",
            "reason": f"only backend and game UI/check files changed ({len(files)} file(s)); sim and content untouched",
            "ci_steps": ci_steps,
            "run_game": True,
            "needs_lock": True,
            "check_scripts": tool_files,
        }

    core = [p for p in files if not (is_doc(p) or is_non_ci_tool(p) or is_game_ui(p) or is_backend(p))]
    sample = ", ".join(core[:3]) + (f" (+{len(core) - 3} more)" if len(core) > 3 else "")
    return {
        "mode": "full",
        "reason": f"core/shared files changed: {sample}",
        "ci_steps": ["ALL"],
        "run_game": True,
        "needs_lock": True,
        "check_scripts": [],
    }


def changed_files(top, base_ref=None):
    refs = [base_ref] if base_ref else ["main", "origin/main"]
    base = None
    for ref in refs:
        res = subprocess.run(
            ["git", "-C", str(top), "merge-base", "HEAD", ref],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        )
        if res.returncode == 0 and res.stdout.strip():
            base = res.stdout.strip()
            break
    if not base:
        return None
    diff = subprocess.run(
        ["git", "-C", str(top), "diff", "--name-only", "--no-renames", "-z", base],
        check=True, stdout=subprocess.PIPE,
    ).stdout
    untracked = subprocess.run(
        ["git", "-C", str(top), "ls-files", "-z", "--others", "--exclude-standard"],
        check=True, stdout=subprocess.PIPE,
    ).stdout
    return [os.fsdecode(p) for p in (diff + untracked).split(b"\0") if p]


def self_test():
    assert classify([])["mode"] == "full"
    assert classify(["AGENTS.md", "docs/PLAN.md"])["mode"] == "docs"
    r = classify(["AGENTS.md", "README.md", "docs/AGENT.md", "tools/install-test"])
    assert r["mode"] == "tools-only" and r["ci_steps"] == ["files"] and not r["run_game"] and not r["needs_lock"]
    r = classify(["game/hud/src/all.rs", "game/settings/src/all/table.rs", "game/src/game.rs", "docs/DISPLAY.md"])
    assert r["mode"] == "game-only" and r["ci_steps"] == ["files", "build", "tests", "windows"] and r["run_game"]
    r = classify(["game/stock-crates.txt", "tools/check_packages.py", "game/day/src/all.rs", "game/training/src/all.rs"])
    assert r["mode"] == "game-only" and r["ci_steps"] == ["files", "build", "tests", "windows"] and r["run_game"]
    r = classify(["content/tracks/moewenkai.scene", "game/scenery/src/all.rs", "docs/NEWS.md"])
    assert r["mode"] == "game-only" and r["ci_steps"] == ["files", "build", "tests", "windows"] and r["run_game"]
    r = classify(["game/wheel/desk/src/all/page.rs", "tools/windows/README.txt", "README.md"])
    assert r["mode"] == "game-only" and r["ci_steps"] == ["files", "build", "tests", "windows"] and r["run_game"]
    r = classify(["tools/cleanup-merged"])
    assert r["mode"] == "tools-only" and r["ci_steps"] == ["files"] and not r["run_game"]
    r = classify(["backend/shaders/light.glsl", "backend/src/gfx_render.c", "game/view/src/all.rs"])
    assert (
        r["mode"] == "backend-game"
        and r["ci_steps"] == ["files", "platform", "platform-asan", "platform-tsan", "wheels", "build", "tests", "windows", "wine"]
        and r["run_game"]
    )
    r = classify(["backend/src/gfx_render.c", "game/setups/src/all/words.rs"])
    assert r["mode"] == "backend-game" and "setups" in r["ci_steps"]
    r = classify(["game/coach/src/all.rs", "game/src/game.rs"])
    assert r["mode"] == "game-only" and "wine" in r["ci_steps"]
    r = classify(["agent/src/tools.rs", "agent/mcp/src/all.rs"])
    assert r["mode"] == "game-only" and "wine" in r["ci_steps"] and r["run_game"]
    r = classify(["game/setups/src/all/words.rs", "game/src/game.rs"])
    assert r["mode"] == "game-only" and "setups" in r["ci_steps"]
    # Everything that touches core/sim/content/ci/special game crates must stay full.
    for path in (
        "sim/sim/src/all.rs",
        "content/cars/roadster.car",
        "content/tracks/moewenkai.track",
        "content/tracks/moewenkai.roadster.line",
        "types/src/all.rs",
        "game/wheel/src/all.rs",
        "game/input/src/all.rs",
        "game/store/src/all.rs",
        "game/model/src/all.rs",
        "tools/windows/build",
        "tools/windows/check",
        "tools/check_scope.py",
        "tools/openxr",
        "tools/server/pack",
        "LICENSE",
        ".gitattributes",
        "docs/SERVER.md",
        "docs/lab/BUILD.bazel",
        "content/README.md",
        "ci.sh",
        ".bazelrc",
        "game/new_unknown_crate/src/lib.rt",
    ):
        assert classify([path])["mode"] == "full", path
    print("check_scope: all assertions passed")


def main():
    args = sys.argv[1:]
    if args == ["--test"]:
        self_test()
        return 0
    base_ref = None
    if len(args) == 2 and args[0] == "--base":
        base_ref = args[1]
    elif args:
        sys.exit(__doc__)
    top = Path(__file__).resolve().parent.parent
    files = changed_files(top, base_ref)
    plan = classify([]) if files is None else classify(files)
    if files is None:
        plan["reason"] = "cannot determine merge-base with main"
    print(json.dumps(plan))
    return 0


if __name__ == "__main__":
    sys.exit(main())
