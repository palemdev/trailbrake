"""The Möwenkai's port, 1862 to 2065 m on the left: containers exactly where the game has them, and what works between them."""
import numpy as np

KITS = ("port",)
STANDS_IN = {"port/front*": "yards", "port/behind*": "yards"}
# The colours of BOXES in game/scenery/src/all/harbour.rs, each with the letter that kits/port.py has for it.
BOXES = {"r": (0.42, 0.10, 0.05), "b": (0.05, 0.16, 0.32), "g": (0.10, 0.27, 0.17), "y": (0.46, 0.30, 0.06), "w": (0.40, 0.41, 0.40), "o": (0.22, 0.07, 0.06)}
DEEP = 2.44


def letter(colour):
    """Whose hue it is. The game makes each a little brighter or darker."""
    hue = lambda one: np.array(one) / np.linalg.norm(one)
    return max(BOXES, key=lambda name: hue(BOXES[name]) @ hue(colour))


def stacks(land):
    """The track's own containers, as the foot of the lowest one, how it is turned, and the colours from below to above."""
    found = []
    for one in sorted(land.old("yards"), key=lambda one: one.foot[2]):
        if one.kind == "container":
            stack = next((stack for stack in found if np.hypot(*(stack[0].foot - one.foot)[:2]) < 1.0), None)
            stack.append(one) if stack else found.append([one])
    return [(stack[0].foot - (*(stack[0].out * DEEP / 2), 0), stack[0].turn, "".join(letter(one.colour) for one in stack)) for stack in found]


def like(there, letters):
    """Of the shapes with as many containers, the one with the most like colours. The upper ones count most, since one sees them over the front row."""
    same = [one for one in there if len(one) == len(letters)]
    return max(same, key=lambda one: sum((2 + i) * (a == b) for i, (a, b) in enumerate(zip(one, letters))))


# The middle of each of the track's own tanks, and how high the floor of its basin is.
TANKS = ((237.25, 576.56, 3.51), (254.76, 579.45, 3.42), (273.25, 578.28, 3.34), (291.56, 579.70, 3.26))
# A shape, where along the track, how far behind the wall, and how it is turned. Between the wall and the containers there are 5.4 m.
THINGS = (("mast", 1885.2, 3.6, 0), ("lift", 1900.5, 3.4, 176), ("pallets", 1925.5, 3.5, 2), ("lift", 1942.0, 6.4, -64), ("pallets", 1945.0, 9.6, 90), ("drums", 1957.0, 3.6, -3),
          ("mast", 1988.6, 4.6, 0), ("stacker", 2010.5, 3.35, 0), ("pipes", 2029.0, 3.0, 1), ("drums", 2039.0, 3.4, 178), ("mast", 2045.6, 3.2, 0))


def place(land):
    front, behind = ({name.split("_")[1]: kind for kind, name in enumerate(land.names) if name.startswith("port/" + beginning)} for beginning in ("front", "behind"))
    out = []
    for foot, turn, letters in stacks(land):
        back, _, _ = land.past_walls(foot[None, :2])
        # The first row has the folds, and its own shape for each place.
        there = front if letters in front and back[0] < 8 else behind if any(len(one) == len(letters) for one in behind) else front
        out.append(np.array([there[like(there, letters)], *foot, turn, 1.0, 1.0, 0.0]))
    out += [land.put("port/" + name, d, 1, back, turn, reach=1.0 if name != "mast" else 0) for name, d, back, turn in THINGS]
    out += [np.array([land.kind(f"port/stairs{i}"), *foot, 0.0, 1.0, 1.0, 0.0]) for i, foot in enumerate(TANKS)]
    return out
