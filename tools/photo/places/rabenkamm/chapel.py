"""The chapel where rabenkamm.scene has it, its yard with graves, and a wayside cross with a bench by the gate."""
import ast
from pathlib import Path

import numpy as np

from lib.files import Wrong

KITS = ("chapel",)
STANDS_IN = {"chapel/chapel": "chapel"}

# m before the chapel's foot and to its left, which grave, and how many degrees it has sunk aside.
GRAVES = [(front + dx, left, kind, turn) for left, row in (
    (-9.2, [(2.5, 0.1, "round", 3), (-0.2, 0, "gable", -4), (-3.0, -0.1, "cross", 2), (-6.1, 0.1, "iron", 5), (-9.0, 0, "round", -3), (-11.9, 0.1, "gable", 4), (-15.0, 0, "cross", -5), (-20.6, -0.1, "round", 6)]),
    (-12.3, [(0.6, 0, "cross", -6), (-2.2, 0.1, "iron", 3), (-5.0, 0, "round", 4), (-8.1, -0.1, "gable", -2), (-10.8, 0, "cross", 5), (-13.8, 0.1, "round", -7), (-17.0, 0, "iron", 2)]),
    (9.0, [(1.0, 0, "round", 5), (-2.1, 0.1, "gable", -4), (-5.2, 0, "iron", 4), (-8.0, 0, "cross", 3), (-11.2, 0.1, "round", -5)]),
    (12.0, [(3.0, 0, "cross", 4), (-0.4, 0.1, "round", -3), (-3.6, 0, "gable", 6), (-6.8, 0, "iron", -5)]),
) for front, dx, kind, turn in row]


def frame(land):
    """The chapel's foot, the ways before it and to its left, and the turn of a shape whose front looks as its door does."""
    row = land.scene["chapels"][0]
    d, side, q = int(row["at"]), row["side"], np.radians(row["turn"])
    before = np.array([np.cos(q), np.sin(q)])
    return land.middle[d] + land.left[d] * side * row["offset"], before, np.array([-before[1], before[0]]), q + np.pi / 2


def fits(land, foot, before, left):
    """The yard has the heights of this hill in it. After a change of the land they have to be taken anew."""
    code = ast.parse((Path(__file__).resolve().parents[2] / "kits/chapel.py").read_text())
    said = {target.id: node.value.value for node in code.body if isinstance(node, ast.Assign) for target in node.targets if getattr(target, "id", "") == "HEIGHTS"}
    said = np.array([row.split() for row in said["HEIGHTS"].strip().splitlines()], float) / 100
    a, b = np.meshgrid(24.0 - 1.5 * np.arange(said.shape[0]), -21.0 + 1.5 * np.arange(said.shape[1]), indexing="ij")
    real = land.height(foot + a.reshape(-1, 1) * before + b.reshape(-1, 1) * left).reshape(said.shape) - land.height(foot)[0]
    if np.abs(real - said).max() > 0.1:
        raise Wrong(f"the hill below the chapel is up to {np.abs(real - said).max():.2f} m off from HEIGHTS in kits/chapel.py. These are the new ones:\n"
                    + "\n".join(" ".join(str(round(100 * h)) for h in row) for row in real))


def clear(land):
    foot, before, left, _ = frame(land)
    for a in (-16, -11, -6, -1, 4):
        land.keep_free(foot + before * a, 7)


def place(land):
    foot, before, left, turn = frame(land)
    fits(land, foot, before, left)
    here = lambda front, side: foot + before * front + left * side
    one = lambda name, front, side, more=0.0, sunk=0.03, reach=0.0: land.rows(land.kind("chapel/" + name), [here(front, side)], 1.0, sunk, turn + np.radians(more), (0.97, 1.03), reach)
    rows = [one("chapel", 0, 0, sunk=0), one("yard", 0, 0, sunk=0)]
    rows += [one("grave_" + kind, front, side, more, reach=0.35) for front, side, kind, more in GRAVES]
    # Outside of the gate, where the path ends, with the view over the first corner.
    return rows + [one("cross", 18.6, 14.6, -8, reach=0.6), one("bench", 16.4, 15.4, 4, reach=0.5)]
