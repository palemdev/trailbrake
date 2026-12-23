#!/usr/bin/python3 -I
"""Shows whether a program comes out of an unconditional verdict at full optimisation.

    verdict.py [//PACKAGE:NAME]     the default is //spikes/s2/s2_simlab

A green build doesn't show it: a target with `proved = False` builds green too. So this builds the target, asks
Bazel which step writes the program, and fails unless that step only copies what `rattle verdict -O3` wrote, with
no assumption.
"""
import json, os, subprocess, sys
from pathlib import Path

top = Path(__file__).resolve().parents[2]
target = sys.argv[1] if len(sys.argv) > 1 else "//spikes/s2/s2_simlab"
rbuild = str(top / "tools/rbuild")
package, _, name = target.removeprefix("//").partition(":")
name = name or package.rsplit("/", 1)[-1]
failed = False


def check(what, ok, note=""):
    global failed
    failed |= not ok
    print(f"  {'ok  ' if ok else 'FAIL'}  {what}{'  ' + note if note else ''}")


print(target)
build = subprocess.run([rbuild, "build", target], cwd=top, text=True, capture_output=True)
check("builds", build.returncode == 0, f"exit {build.returncode}")
check("names no assumption", "this verdict is conditional" not in build.stderr + build.stdout)

query = f'mnemonic("Rattle.*", deps({target}))'
out = subprocess.run([rbuild, "aquery", "--output=jsonproto", query], cwd=top, text=True, capture_output=True)
graph = json.loads(out.stdout)
paths = {p["id"]: p for p in graph["pathFragments"]}


def path(artifact):
    parts, at = [], next(a for a in graph["artifacts"] if a["id"] == artifact)["pathFragmentId"]
    while at:
        parts.append(paths[at]["label"])
        at = paths[at].get("parentId")
    return "/".join(reversed(parts))


def writer(suffix):
    for action in graph["actions"]:
        if any(path(o).endswith(suffix) for o in action["outputIds"]):
            return action
    return None


program = f"/{package}/{name}"
publish, verdict = writer(program), writer(program + ".verdict")
words = publish["arguments"] if publish else []
check("the program is a copy of the verdict's output",
      words[2:3] == ['cp "$1" "$2"'] and words[4].endswith(program + ".verdict"), publish["mnemonic"] if publish else "nothing writes it")
words = verdict["arguments"] if verdict else []
check("`rattle verdict` wrote that", words[1:2] == ["verdict"])
check("at full optimisation", "-O3" in words)
for flag in ("--unproved", "--axiom", "--image"):
    check(f"without {flag}", bool(words) and not any(w.split("=")[0] == flag for w in words))
sys.exit(failed)
