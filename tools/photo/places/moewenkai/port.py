"""The Möwenkai's port, 1862 to 2065 m on the left: containers exactly where the game has them, and what works between them."""
import numpy as np

KITS = ("port",)
STANDS_IN = {"port/front*": "yards", "port/behind*": "yards", "port/hidden*": "yards"}
# The colours of BOXES in game/scenery/src/all/harbour.rs, each with the letter that kits/port.py has for it.
BOXES = {"r": (0.42, 0.10, 0.05), "b": (0.05, 0.16, 0.32), "g": (0.10, 0.27, 0.17), "y": (0.46, 0.30, 0.06), "w": (0.40, 0.41, 0.40), "o": (0.22, 0.07, 0.06)}
DEEP = 2.44


def letter(colour):
    """Whose hue it is. The game makes each a little brighter or darker."""
    hue = lambda one: np.array(one) / np.linalg.norm(one)
    return max(BOXES, key=lambda name: hue(BOXES[name]) @ hue(colour))


def stacks(land):
    """The track's own containers, as the feet of a stack's from below to above, how it is turned, and their colours."""
    found = []
    for one in sorted(land.old("yards"), key=lambda one: one.foot[2]):
        if one.kind == "container":
            stack = next((stack for stack in found if np.hypot(*(stack[0].foot - one.foot)[:2]) < 1.0), None)
            stack.append(one) if stack else found.append([one])
    middle = lambda one: one.foot - (*(one.out * DEEP / 2), 0)
    return [([middle(one) for one in stack], stack[0].turn, "".join(letter(one.colour) for one in stack)) for stack in found]


def like(there, letters):
    """Of the shapes with as many containers, the one with the most like colours."""
    return max((one for one in there if len(one) == len(letters)), key=lambda one: sum(a == b for a, b in zip(one, letters)))


def hides(all_of_them, foot, turn):
    """How many containers stand close before this stack, which is 2.6 m to the next one's middle."""
    before = foot[:2] + 2.6 * np.array((np.sin(turn), -np.cos(turn)))
    return max((len(feet) for feet, _, _ in all_of_them if np.hypot(*(feet[0][:2] - before)) < 0.5 and abs(feet[0][2] - foot[2]) < 0.3), default=0)


# The middle of each of the track's own tanks, how high the floor of its basin is, and which stairs fit it, how large.
TANKS = ((237.25, 576.56, 3.51, 0, 1.0), (254.76, 579.45, 3.42, 1, 1.0), (273.25, 578.28, 3.34, 2, 1.0), (291.56, 579.70, 3.26, 1, 0.979))
# A shape, where along the track, how far behind the wall, and how it is turned. Between the wall and the containers there are 5.4 m.
THINGS = (("mast", 1885.2, 3.6, 0), ("lift", 1900.5, 3.4, 176), ("pallets", 1925.5, 3.5, 2), ("lift", 1942.0, 6.4, -64), ("pallets", 1945.0, 9.6, 90), ("drums", 1957.0, 3.6, -3),
          ("mast", 1988.6, 4.6, 0), ("stacker", 2010.5, 3.35, 0), ("pipes", 2029.0, 3.0, 1), ("drums", 2039.0, 3.4, 178), ("mast", 2045.6, 3.2, 0))


def place(land):
    front, single, hidden = ({name.split("_")[1]: kind for kind, name in enumerate(land.names) if name.startswith("port/" + beginning)} for beginning in ("front", "behind", "hidden"))
    out, there, count = [], stacks(land), dict.fromkeys(BOXES, 0)
    for feet, turn, letters in there:
        def add(kind, foot):
            out.append(np.array([kind, *foot, turn, 1.0, 1.0, 0.0]))
        # The first row has the folds, and its own shape for each place.
        if letters in front and land.past_walls(feet[0][None, :2])[0][0] < 8:
            add(front[letters], feet[0])
            continue
        # Below, so many without a front as have others before them, by three and by two.
        i, behind = 0, min(hides(there, feet[0], turn), len(letters))
        while behind - i > 1:
            many = 3 if (behind - i) % 2 else 2
            add(hidden[like(hidden, letters[i:i + many])], feet[i])
            i += many
        for one, foot in zip(letters[i:], feet[i:]):
            count[one] += 1
            add(single[one + "2" if count[one] % 2 and one + "2" in single else one], foot)
    out += [land.put("port/" + name, d, 1, back, turn, reach=1.0 if name != "mast" else 0) for name, d, back, turn in THINGS]
    out += [np.array([land.kind(f"port/stairs{i}"), x, y, z, 0.0, size, 1.0, 0.0]) for x, y, z, i, size in TANKS]
    return out
