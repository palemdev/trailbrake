"""The Rabenkamm's own trees and what grows and lies below them: old oaks, birches, young oaks, brambles, ferns, a fallen trunk, a wood pile.

oak_       12 to 17 m, five of them, each of another habit      edge_      7 m of a wood's edge: brambles, ferns, young trees
birch_     14 to 18 m, one of them with three stems             trunk_     fallen ones, and `pile_` cut wood, its front to -y
young_     oaks of 4 to 6 m                                     bramble_, fern_

Its three sheets hold several pictures each: LEAVES has sprays, a frond, bark and a cut end, FAR has all that is seen from afar, on two.
A tree is flat from 4.6 times its height on, so some 60 to 80 m away, and then as many pixels high as its picture.
"""
import time

import bpy
import numpy as np

from lib.files import OWN, SIDE
from lib.shapes import moved, shape, together, unit
from lib.solids import Solids

THREADS = 4

# Where each picture is on its sheet, in pixels: left, top, right, bottom.
LEAVES = {"oak_0": (0, 0, 512, 512), "oak_1": (512, 0, 1024, 512), "birch_0": (0, 512, 256, 1024), "birch_1": (256, 512, 512, 1024),
          "bramble_0": (512, 512, 768, 768), "bramble_1": (768, 512, 1024, 768), "fern": (512, 768, 768, 1024),
          "birch_bark": (768, 768, 896, 1024), "cut": (896, 768, 1024, 896), "bark": (896, 896, 1024, 1024)}
# The same with the sheet's number first. A tree has one picture, which both of its crossed cards show: nobody sees that, but a coarse one.
FAR = {**{f"oak_{one}": [(0, 512 * (i % 2), 512 * (i // 2), 512 * (i % 2) + 512, 512 * (i // 2) + 512)] for i, one in enumerate("abcd")},
       "oak_e": [(1, 0, 0, 512, 512)], "birch_a": [(1, 512, 0, 768, 512)], "birch_b": [(1, 768, 0, 1024, 512)], "birch_c": [(1, 0, 512, 256, 1024)], "birch_d": [(1, 256, 512, 512, 1024)],
       **{f"bramble_{one}": [(1, 512 + 256 * v, 512 + 128 * i, 768 + 256 * v, 640 + 128 * i) for v in (0, 1)] for i, one in enumerate("ab")},
       "pile": [(1, 512, 768, 1024, 1024)]}
# In pixels, as empty as that is each picture with holes all round. What is solid up to its edge needs none.
EDGE = 10
SOLID = ("birch_bark", "cut", "bark")
# On the scans of ambientCG: the middle of each leaf, and half its length and width, as shares of the sheet.
OAK = [(0.165, 0.235), (0.50, 0.235), (0.835, 0.235), (0.165, 0.755), (0.51, 0.755), (0.80, 0.755)]
BEECH = [(u, v) for u in (0.165, 0.50, 0.84) for v in (0.17, 0.50, 0.82)]


def say(*words):
    print("KIT", round(time.process_time()), *words, flush=True)


def without_edge(rect):
    """What a picture fills of its place. Round it `EDGE` pixels stay empty, or the smaller copies of the sheet would mix it with its neighbour."""
    left, top, right, bottom = rect
    return left + EDGE, top + EDGE, right - EDGE, bottom - EDGE


def inside(rect, uv, spare=2.0):
    """From 0 to 1 within a picture to the whole sheet. `spare` pixels at its edge stay out, so that nothing of its neighbour shows."""
    left, top, right, bottom = rect
    uv = np.asarray(uv, float)
    return np.column_stack([left + spare + uv[:, 0] * (right - left - 2 * spare), top + spare + uv[:, 1] * (bottom - top - 2 * spare)]) / SIDE


def soft(what, wide):
    across, down = np.fft.fftfreq(what.shape[1]), np.fft.fftfreq(what.shape[0])[:, None]
    return np.fft.ifft2(np.fft.fft2(what) * np.exp(-2 * (np.pi * wide) ** 2 * (across**2 + down**2))).real


class Tree:
    """Branches that grow towards points in the crown, until each has been reached."""

    def __init__(self, rng, stems, points, step, reach, near, wander=0.35, rise=0.15):
        nodes, parent = [np.array(p, float) for p in stems[0]], [-1, *range(len(stems[0]) - 1)]
        for more in stems[1:]:
            parent += [0, *range(len(nodes), len(nodes) + len(more) - 1)]
            nodes += [np.array(p, float) for p in more]
        self.stem = len(nodes)
        left = np.array(points)
        for turn in range(160):
            if not len(left):
                break
            d = np.linalg.norm(left[:, None] - np.array(nodes)[None], axis=2)
            who, far = d.argmin(1), d.min(1)
            use = far < (reach if turn > 14 else 1e9)
            if not use.any():
                break
            first = len(nodes)
            for one in np.unique(who[use]):
                way = unit(left[use & (who == one)] - nodes[one]).sum(0)
                way = unit(unit(way) + rng.normal(0, wander, 3) + (0, 0, rise))
                nodes.append(nodes[one] + step * way)
                parent.append(one)
            left = left[np.linalg.norm(left[:, None] - np.array(nodes[first:])[None], axis=2).min(1) > near]
        self.nodes, self.parent = np.array(nodes), parent
        self.kids = [[] for _ in nodes]
        for i, p in enumerate(parent):
            if p >= 0:
                self.kids[p].append(i)

    def thicken(self, tip, power, foot):
        """As thick as what they carry, and `foot` m in radius at the ground."""
        load = np.zeros(len(self.nodes))
        for i in range(len(self.nodes) - 1, -1, -1):
            load[i] = max(load[i], tip**power)
            if self.parent[i] >= 0:
                load[self.parent[i]] += load[i]
        self.r = load ** (1 / power)
        self.r = np.maximum(tip, self.r * (foot / self.r[0]) ** np.clip(np.log(self.r / tip) / np.log(self.r[0] / tip), 0, 1))
        return self

    def lines(self):
        """Each branch from where it leaves another to its tip, the thickest first."""
        out, todo = [], [(None, 0)]
        while todo:
            first, i = todo.pop()
            line = [i] if first is None else [first, i]
            while self.kids[line[-1]]:
                order = sorted(self.kids[line[-1]], key=lambda j: -self.r[j])
                todo += [(line[-1], j) for j in order[1:]]
                line.append(order[0])
            if len(line) > 1:
                out.append((first is not None, line))
        return sorted(out, key=lambda one: -self.r[one[1][1]])


class Slopes(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.bark = k.surface("bark")
        self.far = np.zeros((2, SIDE, SIDE, 4), np.float32)
        # Is at first there for the number alone.
        self.leaf = k.add_sheet(np.zeros((SIDE, SIDE, 3), np.float32), np.zeros((SIDE, SIDE, 1), np.float32))
        self.afar = [k.add_sheet(np.zeros((SIDE, SIDE, 3), np.float32), np.zeros((SIDE, SIDE, 1), np.float32)) for _ in range(2)]
        self.draw_leaves()

    def photograph(self, whole, name):
        """As `set_up`, with fewer rays: each picture here is taken twice as large and then averaged."""
        thing, camera = self.k.set_up(whole, name)
        bpy.context.scene.cycles.samples = 5
        return thing, camera

    # ---- The sheet with the leaves

    def leaf_cards(self, places, ways, ups, sizes, sheet, spots, half, tint=(1, 1, 1), narrow=1.0, sees=None):
        """Single leaves, each a card, to be photographed. `half` is half a leaf's length and width on the scan."""
        rng, out = self.k.rng, []
        for i, (at, way, up, size) in enumerate(zip(places, ways, ups, sizes)):
            way = unit(np.asarray(way, float))
            across = unit(np.cross(up, way)) * narrow
            u, v = spots[rng.integers(len(spots))]
            c = np.array([at + size * (a * way + b * across * half[1] / half[0]) for a, b in ((0, -1), (0, 1), (2, 1), (2, -1))])
            uv = [(u + b * half[1], v - a * half[0]) for a, b in ((-1, -1), (-1, 1), (1, 1), (1, -1))]
            colour = np.array(tint) * rng.uniform(0.78, 1.18) * (rng.uniform(0.9, 1.15), 1, 1)
            out.append(shape(c, uv, (0.2, -0.3, 0.9), rng.uniform(0.72, 1.0) if sees is None else sees[i], colour, sheet, 0, [[0, 1, 2], [0, 2, 3]]))
        return out

    def twig(self, a, b, thick):
        """Flat, as seen from above."""
        a, b = np.array(a, float), np.array(b, float)
        side = unit(np.cross(b - a, (0, 0, 1))) * thick / 2
        return shape([a - side, a + side, b + side, b - side], np.zeros((4, 2)), (0, 0, 1), 0.7, (0.55, 0.45, 0.35), self.bark, 1, [[0, 1, 2], [0, 2, 3]])

    def shoot(self, parts, foot, tip, sheet, spots, half, leaves, size, wide, side_twigs=0, narrow=1.0):
        """A twig with leaves at both sides."""
        rng = self.k.rng
        foot, tip = np.array(foot, float), np.array(tip, float)
        way = tip - foot
        across = np.array([-way[1], way[0], 0])
        bend = rng.normal(0, 0.10)
        at = lambda t: foot + way * t + across * bend * 4 * t * (1 - t)
        line = [at(t) for t in np.linspace(0, 1, 5)]
        parts += [self.twig(a, b, wide) for a, b in zip(line, line[1:])]
        t = np.sort(np.r_[rng.uniform(0.12, 1.0, leaves - 3), 0.95, 0.98, 1.0])
        side = np.where(np.arange(leaves) % 2, 1, -1)
        ways = [unit(way) * rng.uniform(0.3, 1.1) + unit(across) * s * rng.uniform(0.5, 1.1) * (1.1 - 0.6 * q) + (0, 0, rng.normal(0, 0.3)) for s, q in zip(side, t)]
        ups = [(rng.normal(0, 0.45), rng.normal(0, 0.45), 1) for _ in t]
        places = [at(q) + (0, 0, rng.uniform(0.01, 0.12)) for q in t]
        parts += self.leaf_cards(places, ways, ups, size * rng.uniform(0.7, 1.2, leaves), sheet, spots, half, narrow=narrow)
        for q in rng.uniform(0.15, 0.75, side_twigs):
            s = rng.choice((-1, 1))
            self.shoot(parts, at(q), at(q) + 0.5 * (1 - 0.5 * q) * (way * 0.75 + across * s * rng.uniform(0.5, 1.0)), sheet, spots, half, max(4, int(leaves * 0.6)), size, wide * 0.7, 0, narrow)

    def draw_leaves(self):
        k, both = self.k, np.zeros((SIDE, SIDE, 4), np.float32)
        scan = lambda name: k.add_sheet(k.squared(name, f"{name}_2K-JPG_Color.jpg"), k.squared(name, f"{name}_2K-JPG_Opacity.jpg"))
        oak, beech = scan("LeafSet016"), scan("LeafSet024")

        def take(name, parts, wide, tall):
            """`wide` by `tall` m seen from above, whose foot is at the picture's bottom."""
            left, top, right, bottom = without_edge(LEAVES[name])
            thing, camera = self.photograph(together(parts), name)
            seen = k.shot(camera, (0, tall / 2, 50), (0, 0, 0), max(wide, tall), 2 * (right - left), 2 * (bottom - top))
            k.remove(thing)
            both[top:bottom, left:right] = seen.reshape(bottom - top, 2, right - left, 2, 4).mean((1, 3))

        k.dice(51)
        for i in range(2):
            parts = []
            # Leaves larger than real ones, since a card shows a whole bough's end.
            for x, y in ((0, 1.12), (-0.42, 0.95), (0.44, 0.90), (-0.30, 0.55), (0.34, 0.50)):
                self.shoot(parts, (0, 0.02, 0), (x + k.rng.normal(0, 0.05), y + k.rng.normal(0, 0.05), 0), oak, OAK, (0.21, 0.145), 24, 0.046, 0.010, 4)
            take(f"oak_{i}", parts, 1.2, 1.2)
        for i in range(2):
            parts = []
            for x, y in ((0.0, 1.12), (-0.13, 0.95), (0.14, 1.0), (-0.17, 0.62), (0.17, 0.66)):
                self.shoot(parts, (x * 0.2, 0.0, 0), (x + k.rng.normal(0, 0.02), y, 0), beech, BEECH, (0.16, 0.125), 26, 0.021, 0.005, 3, narrow=0.85)
            take(f"birch_{i}", parts, 0.6, 1.2)
        for i in range(2):
            parts = []
            # Three leaflets together, on canes.
            for x, y in ((0.0, 0.66), (-0.24, 0.5), (0.25, 0.46), (-0.2, 0.22), (0.2, 0.2)):
                foot, tip = np.array((0, 0.02, 0)), np.array((x, y, 0))
                parts.append(self.twig(foot, tip, 0.008))
                for t in np.linspace(0.3, 1, 4):
                    s = k.rng.choice((-1, 1))
                    way = unit(tip - foot) + np.array((-(tip - foot)[1], (tip - foot)[0], 0)) * s * 1.4 * (t < 1)
                    at = foot + (tip - foot) * t + unit(way) * 0.02 + (0, 0, k.rng.uniform(0.01, 0.1))
                    turned = [way, way + 1.3 * np.array((-way[1], way[0], 0)), way - 1.3 * np.array((-way[1], way[0], 0))]
                    parts += self.leaf_cards([at] * 3, turned, [(k.rng.normal(0, 0.4), k.rng.normal(0, 0.4), 1)] * 3, [0.044, 0.036, 0.036], beech, BEECH, (0.16, 0.125))
            take(f"bramble_{i}", parts, 0.80, 0.80)
        # A frond: narrow leaflets, shorter towards its tip.
        parts = [self.twig((0, 0, 0), (0, 0.98, 0), 0.012)]
        for t in np.linspace(0.12, 0.985, 44):
            long = 0.225 * min(((1 - t) / 0.66) ** 0.85, 0.45 + 0.55 * t / 0.34) + 0.010
            for s in (-1, 1):
                parts += self.leaf_cards([(0, t, 0.02)], [(s, 0.38, 0)], [(0, 0, 1)], [long], beech, BEECH, (0.16, 0.125), narrow=0.021 / max(long, 0.02) / 0.78)
        take("fern", parts, 1.0, 1.0)
        # What repeats up a birch: white, with dark scars across it, and what is solid has no holes.
        left, top, right, bottom = LEAVES["birch_bark"]
        high, across = bottom - top, right - left
        y, x = np.mgrid[0:high, 0:across] / np.array([high, across]).reshape(2, 1, 1)
        bark = np.full((high, across), 0.40)
        for _ in range(60):
            cy, cx, w, h = k.rng.random(), k.rng.random(), k.rng.uniform(0.04, 0.30), k.rng.uniform(0.003, 0.011)
            dy, dx = np.abs(y - cy), np.abs(x - cx)
            dy, dx = np.minimum(dy, 1 - dy), np.minimum(dx, 1 - dx)
            bark *= 1 - 0.8 * np.exp(-((dy / h) ** 2) - (dx / w) ** 4)
        for _ in range(5):
            cy, cx = k.rng.random(2)
            dy, dx = np.abs(y - cy), np.abs(x - cx)
            dy, dx = np.minimum(dy, 1 - dy), np.minimum(dx, 1 - dx)
            bark *= 1 - 0.9 * np.exp(-((dy / 0.025 + 0.5 * dx / 0.13) ** 2) - (dx / 0.13) ** 2)
        for size in (1, 6, 20):
            grain = np.repeat(np.repeat(k.rng.normal(0, 0.06, (high // size + 1, across // size + 1)), size, 0), size, 1)[:high, :across]
            bark *= 1 + grain
        both[top:bottom, left:right, :3] = np.clip(bark, 0.02, 1)[..., None] * (1.0, 0.95, 0.86)
        both[top:bottom, left:right, 3] = 1
        light = lambda seen: np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)
        left, top, right, bottom = LEAVES["cut"]
        end = k.pixels("TreeEnd003", "TreeEnd003_1K-JPG_Color.jpg")[..., :3]
        step = len(end) // 128
        both[top:bottom, left:right, :3] = light(end[: 128 * step, : 128 * step].reshape(128, step, 128, step, 3).mean((1, 3)))
        solid = k.pixels("TreeEnd003", "TreeEnd003_1K-JPG_Opacity.jpg")[: 128 * step, : 128 * step, 0].reshape(128, step, 128, step).mean((1, 3))
        both[top:bottom, left:right, 3] = solid
        both[top:bottom, left:right, :3] *= solid[..., None]
        left, top, right, bottom = LEAVES["bark"]
        both[top:bottom, left:right] = (*np.array(k.colour("bark")) * 0.2, 1)
        self.put_sheet(self.leaf, both, 1.0)
        # So that the average of what isn't cut away has the colour that all keep to.
        self.tint = {}
        for word, colour in (("oak", "oak"), ("birch", "birch"), ("bramble", "shrub"), ("fern", "fern")):
            some = np.concatenate([both[t:b, l:r].reshape(-1, 4) for name, (l, t, r, b) in LEAVES.items() if name.startswith(word) and name not in SOLID])
            some = some[some[:, 3] > 0.5]
            self.tint[word] = np.array(k.colour(colour)) * 0.2 / (some[:, :3] / some[:, 3:]).mean(0)
        self.tint["bramble"] = self.tint["bramble"] * 0.62
        self.tint["oak"] = self.tint["oak"] * (0.86, 0.79, 1.0)
        say("tints", {word: np.round(tint, 2).tolist() for word, tint in self.tint.items()})

    def put_sheet(self, number, both, fuller):
        """A sheet in the place of the empty one with that number."""
        k = self.k
        last = k.as_sheet(both, fuller) - OWN
        k.sheets[number - OWN] = k.sheets.pop(last)
        (k.work / f"{last:02}.raw").replace(k.work / f"{number - OWN:02}.raw")

    # ---- Wood

    def tube(self, line, radius, sides, sheet, colour, sees, wide=2.15, rect=None):
        """Round, along a line. With `rect` its bark is that picture, once for each piece, upside down every other time."""
        line, radius = np.asarray(line, float), np.asarray(radius, float)
        along = unit(np.gradient(line, axis=0))
        side = unit(np.cross(along, (0.31, 0.95, 0.05)))
        up = np.cross(side, along)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        ring = np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * up[:, None]
        place = (line[:, None] + radius[:, None, None] * ring).reshape(-1, 3)
        length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        n, rows = sides + 1, len(line)
        if rect is None:
            turns = max(1, round(2 * np.pi * radius.max() / wide * 2)) / 2
            uv = np.column_stack([np.tile(np.linspace(0, turns, n), rows), np.repeat((length[-1] - length) / wide, n)])
        else:
            uv = inside(rect, np.column_stack([np.tile(np.linspace(0, 1, n), rows), np.repeat(np.arange(rows) % 2, n)]))
        t = [q for r in range(rows - 1) for c in range(sides) for q in ([r * n + c, r * n + c + 1, (r + 1) * n + c + 1], [r * n + c, (r + 1) * n + c + 1, (r + 1) * n + c])]
        # Outwards, whichever way it turned out.
        t = np.array(t)
        flat = np.cross(place[t[0, 1]] - place[t[0, 0]], place[t[0, 2]] - place[t[0, 0]])
        t = t if flat @ ring.reshape(-1, 3)[t[0, 0]] > 0 else t[:, ::-1]
        return shape(place, np.clip(uv, 0, 15.9), ring.reshape(-1, 3), np.repeat(np.broadcast_to(sees, rows), n)[:, None], colour, sheet, 1, t)

    def wood(self, tree, count, least, sides, sees, white=False):
        """The `count` thickest branches of a tree that are at least so thick, with every other corner left out if there are few sides."""
        out, colour = [], np.array(self.k.colour("bark"))
        for has_parent, line in tree.lines()[:count]:
            r = tree.r[line].copy()
            if has_parent:
                r[0] = min(r[1] * 1.15, r[0])
            stay = max(2, int((r > least).sum()))
            line, r = line[:stay], r[:stay]
            if sides < 6 and len(line) > 3:
                pick = np.unique(np.r_[0, np.arange(1, len(line), 2), len(line) - 1])
                line, r = np.array(line)[pick], r[pick]
            many = int(np.clip(round(sides * (0.45 + r.max() * 2.2)), 3, sides + 2))
            is_white = white and r.max() > 0.035
            if is_white:
                out.append(self.tube(tree.nodes[line], r, many, self.leaf, (1.25, 1.25, 1.22), sees(tree.nodes[line]), rect=LEAVES["birch_bark"]))
            else:
                out.append(self.tube(tree.nodes[line], r, many, self.bark, colour * (0.55 if white else 0.92), sees(tree.nodes[line])))
        return out

    # ---- Cards with leaves

    def card(self, at, way, up, size, name, sees, normal, colour, bow=0.0):
        """From its foot along `way`, `size` m long. With `bow` it hangs, in two pieces."""
        left, top, right, bottom = rect = without_edge(LEAVES[name])
        way, across = unit(way), None
        across = unit(np.cross(way, up)) * size * (right - left) / (bottom - top) / 2
        steps = (0, 0.5, 1) if bow else (0, 1)
        p, uv = [], []
        for v in steps:
            mid = at + way * size * v - np.array((0, 0, bow * size * v * v))
            p += [mid - across, mid + across]
            uv += [(0, 1 - v), (1, 1 - v)]
        t = [q for r in range(len(steps) - 1) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
        return shape(p, inside(rect, uv, 0.0), normal, sees, colour, self.leaf, 0, t)

    def light_in(self, clouds):
        """How much of the sky a leaf sees and its normal: from the cloud of leaves that it is in, and from the whole crown."""
        middle = np.average(clouds[:, :3], axis=0, weights=clouds[:, 3] ** 2)
        low, high = (clouds[:, 2] - clouds[:, 4]).min(), (clouds[:, 2] + clouds[:, 4]).max()

        def light(p):
            p = np.atleast_2d(p)
            d = (p[:, None] - clouds[None, :, :3]) / clouds[None, :, [3, 3, 4]]
            away = np.linalg.norm(d, axis=2)
            near = away.argmin(1)
            own = d[np.arange(len(p)), near]
            deep = np.clip(away.min(1), 0, 1.15)
            tall = np.clip((p[:, 2] - low) / (high - low), 0, 1)
            # Below another cloud it is darker.
            above = ((np.hypot(d[..., 0], d[..., 1]) < 0.9) & (clouds[None, :, 2] > p[:, None, 2] + 0.4 * clouds[None, :, 4])).sum(1)
            sees = np.clip(0.30 + 0.40 * deep**1.6 + 0.16 * np.clip(own[:, 2], -1, 1) + 0.18 * tall, 0.08, 1) * 0.87 ** np.minimum(above, 4)
            return sees, unit(0.65 * own + 0.55 * unit(p - middle) + (0, 0, 0.35))
        return light

    def clouds(self, tall, wide, trunk, count, flat, lean, one_sided, gaps):
        """Heaps of leaves at the ends of the boughs: x, y, z, how wide and how high. Between them one sees the sky."""
        rng, out = self.k.rng, []
        turn = rng.uniform(0, 2 * np.pi)
        for i in range(count):
            t = (i + 0.5) / count
            a = turn + i * 2.39996 + rng.normal(0, 0.35)
            z = trunk + (tall - trunk) * (0.06 + 0.86 * t ** 0.95) + rng.normal(0, 0.05) * tall
            # Widest somewhat below the middle.
            r = wide / 2 * np.sqrt(np.clip(1 - ((t - 0.36) / 0.70) ** 2, 0.03, 1)) * rng.uniform(1 - gaps, 1.06)
            r *= 1 + one_sided * np.cos(a - turn)
            size = wide * rng.uniform(0.095, 0.185) * (1 - 0.25 * t)
            out.append(((r - 0.55 * size) * np.cos(a) + lean * z * np.cos(turn), (r - 0.55 * size) * np.sin(a) + lean * z * np.sin(turn), min(z, tall - size * flat), size, size * flat))
        return np.array(out)

    def points_in(self, clouds, count):
        rng, out = self.k.rng, []
        share = clouds[:, 3] ** 2 / (clouds[:, 3] ** 2).sum()
        for c, s in zip(clouds, share):
            n = max(4, int(count * s))
            out.append(unit(rng.normal(0, 1, (n, 3))) * rng.uniform(0.15, 1, n)[:, None] ** 0.45 * c[[3, 3, 4]] + c[:3])
        return np.concatenate(out)

    def crown(self, tree, clouds, word, count, size, light, bow=0.0, stray=1.0):
        """Cards on the thin branches. Fewer ones are larger. With less `stray` they keep closer to the twigs."""
        rng, out = self.k.rng, []
        thin = [i for i in range(tree.stem, len(tree.nodes)) if len(tree.kids[i]) < 2 and tree.r[i] < 0.05]
        ends = [i for i in thin if not tree.kids[i]]
        picked = [*rng.permutation(ends), *rng.permutation(thin)]
        picked = [picked[i % len(picked)] for i in range(count)]
        at = tree.nodes[picked]
        ways = unit(at - tree.nodes[[tree.parent[i] for i in picked]])
        # Small ones sit further from the twigs' ends, or else they'd make knots.
        at = at + rng.normal(0, stray * (0.42 if word == "oak" else 0.22), at.shape) - ways * 0.35 * max(size, 0.6)
        hangs = word == "birch"
        for p, way in zip(at, ways):
            way = unit(way + rng.normal(0, 0.55, 3) + ((0, 0, -1.7) if hangs else (0, 0, -0.10)))
            one = size * rng.uniform(0.72, 1.28)
            sees, normal = light(p + way * one * 0.6)
            up = unit((0, 0, 1) + rng.normal(0, 0.55, 3)) if not hangs else unit(rng.normal(0, 1, 3))
            colour = self.tint[word] * rng.uniform(0.82, 1.16) * (rng.uniform(0.92, 1.12), 1, 1)
            out.append(self.card(p, way, up, one, f"{word}_{rng.integers(2)}", sees[0], normal[0], colour, 0.0 if hangs else bow))
        return out

    # ---- From afar

    @staticmethod
    def livelier(light, solid, scale):
        """What to multiply a crown's picture by, so that its heaps of leaves stay lit and dark when it is drawn at half its size, where
        single leaves become an even green. As bright as before in all."""
        weight = solid + 1e-3
        fine, middle = (soft(light * weight, wide * scale) / np.maximum(soft(weight, wide * scale), 1e-3) for wide in (2.0, 14.0))
        mean = (light * weight).sum() / weight.sum()
        more = np.clip((np.maximum(fine, 1e-4) / np.maximum(middle, 1e-4)) ** 1.1 * (np.maximum(middle, 1e-4) / mean) ** 0.3, 0.3, 2.6)
        return more * mean / max((light * more * weight).sum() / weight.sum(), 1e-6)

    def from_afar(self, name, whole, bright=1.0, lively=1.0):
        """Two pictures of a thing on the sheet for all, on two cards that cross."""
        corners = whole[0]
        rects = FAR[name]
        l, t, r, b = without_edge(rects[0][1:])
        aspect = (r - l) / (b - t)
        tall = corners[:, 2].max() * 1.02
        half = max(np.abs(corners[:, :2]).max() * 1.02, tall * aspect / 2)
        tall = 2 * half / aspect
        thing, camera = self.photograph(whole, name)
        out = []
        for view in (0, 1):
            sheet, (l, t, r, b) = rects[view % len(rects)][0], without_edge(rects[view % len(rects)][1:])
            if view < len(rects):
                turn, far = view * np.pi / 2, self.far[sheet]
                seen = self.k.shot(camera, (100 * np.sin(turn), -100 * np.cos(turn), tall / 2), (np.pi / 2, 0, turn), max(tall, 2 * half), 2 * (r - l), 2 * (b - t))
                seen = seen.reshape(b - t, 2, r - l, 2, 4).mean((1, 3))
                # A little crisper, or else what is half covered makes round heaps of leaves.
                solid = np.clip((seen[..., 3:] - 0.5) * 1.5 + 0.41, 0, 1)
                # Leaves with next to nothing round them would float in the sky.
                solid = solid * (soft(solid[..., 0], (b - t) / 80) > 0.10)[..., None]
                bare = np.where(seen[..., 3:] > 0.02, seen / np.maximum(seen[..., 3:], 0.02), 0)
                bare[..., :3] *= self.livelier(bare[..., :3].mean(-1), solid[..., 0], (b - t) / 512)[..., None] ** lively
                far[t:b, l:r] = bare * solid
                # The foot goes on a little below the ground, so that the smaller copies don't end above it.
                far[b : b + 4, l:r] = far[b - 1, l:r]
            across = np.array([[1.0, 0, 0], [0, 1.0, 0]][view])
            p, uv, n = [], [], []
            for v in (0, 0.5, 1):
                for u in (0, 0.5, 1):
                    p.append(across * half * (2 * u - 1) + (0, 0, tall * v))
                    uv.append((u, 1 - v))
                    n.append(across * (2 * u - 1) * 0.22 + (0, 0, 0.75 + 0.25 * v))
            tri = [q for r in range(2) for c in range(2) for q in ([r * 3 + c, r * 3 + c + 1, r * 3 + c + 4], [r * 3 + c, r * 3 + c + 4, r * 3 + c + 3])]
            out.append(shape(p, inside((l, t, r, b), uv, 0.0), unit(np.array(n)), 0.9, (bright,) * 3, self.afar[sheet], 0, tri))
        self.k.remove(thing)
        return together(out)

    # ---- What the kit has

    def broadleaf(self, name, seed, word, tall, wide, trunk, foot, count, flat=0.62, lean=0.0, one_sided=0.0, gaps=0.35, cards=(1000, 270), size=1.15, dead=0):
        k = self.k
        k.dice(seed)
        rng = k.rng
        clouds = self.clouds(tall, wide, trunk, count, flat, lean, one_sided, gaps)
        steps = np.arange(-0.3, trunk + 0.01, 0.45)
        bend = rng.normal(0, 0.10, 2)
        stem = [(bend[0] * np.sin(1.4 * z) + lean * max(z, 0), bend[1] * np.sin(1.1 * z), z) for z in steps]
        points = self.points_in(clouds, 420)
        # Dead boughs stick out of the crown, without leaves.
        bare = [unit(np.array([rng.normal(), rng.normal(), rng.uniform(0.4, 1.4)])) * wide * rng.uniform(0.42, 0.55) + (0, 0, trunk + 0.35 * (tall - trunk)) for _ in range(dead)]
        tree = Tree(rng, [stem], points, max(0.5, tall * 0.042), tall * 0.3, tall * 0.052, 0.42, 0.10).thicken(0.012, 2.2, foot)
        light = self.light_in(clouds)
        sees = lambda p: np.clip(light(p)[0] * 0.85 + 0.12, 0.2, 0.85)
        spare = []
        for end in bare:
            start = tree.nodes[np.linalg.norm(tree.nodes - end * (0.35, 0.35, 0.8), axis=1).argmin()]
            t = np.linspace(0, 1, 6)[:, None]
            line = start * (1 - t) + end * t + rng.normal(0, 0.16, (6, 3)) * np.sin(np.pi * t)
            spare.append(self.tube(line, np.linspace(0.07, 0.015, 6), 4, self.bark, np.array(k.colour("bark")) * 1.25, 0.85))
        near = self.wood(tree, 46, 0.016, 8, sees) + spare + self.crown(tree, clouds, word, cards[0], size, light, 0.12 * (cards[0] > 700))
        middle = self.wood(tree, 12, 0.05, 4, sees) + spare + self.crown(tree, clouds, word, int(cards[1] * 4.4), size * 0.72, light, stray=min(1, tall / 12))
        full = self.wood(tree, 80, 0.013, 6, sees) + spare + self.crown(tree, clouds, word, int(cards[0] * 3.6), size * 0.42, light)
        shapes = self.done(name, near, middle, full)
        if tall < 8:
            # So small a tree is seen like this from 28 m on, and there two crossed pictures would show that they are.
            shapes[2] = together(self.wood(tree, 3, 0.02, 3, sees) + self.crown(tree, clouds, word, int(cards[1] * 0.85), size * 1.2, light, stray=0.4))
        return shapes

    def birch(self, name, seed, stems, tall, wide, foot, cards):
        """Slender, with a white stem to the top, thin boughs that rise and twigs that hang."""
        k = self.k
        k.dice(seed)
        rng, lines, clouds, points, many = k.rng, [], [], [], 30 if stems == 1 else 18
        for i in range(stems):
            top = tall * (1 if i == 0 else rng.uniform(0.72, 0.92))
            a, out = rng.uniform(0, 6.28) + i * 2.1, 0.0 if stems == 1 else 0.11
            z = np.linspace(-0.3 if i == 0 else 0.1, top * 0.93, 17)
            sway = rng.normal(0, 0.16, 2)
            line = np.column_stack([out * z * np.cos(a) + sway[0] * np.sin(z / top * 5), out * z * np.sin(a) + sway[1] * np.sin(z / top * 4), z])
            lines.append(line)
            for j in range(many):
                t = 0.30 + 0.68 * (j + 0.5) / many
                at = np.array([np.interp(t * top, z, line[:, m]) for m in range(3)])
                q, r = j * 2.4 + rng.normal(0, 0.4), wide / 2 * (np.sin(np.pi * np.clip(1.12 - t, 0, 1)) ** 0.75) * rng.uniform(0.35, 1.05)
                size = wide * rng.uniform(0.10, 0.19) * (1.2 - 0.6 * t)
                c = (at[0] + r * 0.75 * np.cos(q), at[1] + r * 0.75 * np.sin(q), at[2] + 0.25 * r, size, size * 1.5)
                clouds.append(c)
                points.append(unit(rng.normal(0, 1, (7, 3))) * rng.uniform(0.2, 1.1, 7)[:, None] * (size, size, size * 1.2) + c[:3])
        clouds = np.array(clouds)
        tree = Tree(rng, lines, np.concatenate(points), 0.62, 5.0, 0.62, 0.26, 0.30).thicken(0.008, 2.1, foot)
        # The stems get thinner evenly.
        at = 0
        for i, line in enumerate(lines):
            share = np.clip(1 - line[:, 2] / line[-1, 2], 0, 1)
            tree.r[at : at + len(line)] = foot * (1 if i == 0 else 0.75) * (0.10 + 0.90 * share**0.9)
            at += len(line)
        light = self.light_in(clouds)
        sees = lambda p: np.clip(light(p)[0] * 0.45 + 0.52, 0.5, 0.95)
        near = self.wood(tree, 40, 0.010, 7, sees, True) + self.crown(tree, clouds, "birch", cards[0], 0.92, light)
        middle = self.wood(tree, 9, 0.03, 4, sees, True) + self.crown(tree, clouds, "birch", int(cards[1] * 3.2), 0.80, light)
        # Spread more evenly than the others: made smaller, a thin crown would fall apart into its heaps.
        full = self.wood(tree, 70, 0.009, 6, sees, True) + self.crown(tree, clouds, "birch", int(cards[0] * 5), 0.58, light, stray=1.6)
        return self.done(name, near, middle, full, lively=0.5)

    def done(self, name, near, middle, full, bright=1.0, lively=1.0):
        shapes = [together(near), together(middle), self.from_afar(name, together(full), bright, lively) if name in FAR else None]
        say(name, "triangles", [len(one[1]) for one in shapes if one], "tall", round(shapes[0][0][:, 2].max(), 1), "wide", round(2 * np.abs(shapes[0][0][:, :2]).max(), 1))
        return shapes

    def bramble(self, name, seed, long, deep, tall, cards):
        """A heap that has crept together, with canes that arch out of it and root again."""
        k = self.k
        k.dice(seed)
        rng = k.rng
        heaps = np.array([(rng.uniform(-0.5, 0.5) * long * 0.7, rng.uniform(-0.5, 0.5) * deep * 0.5, 0.1, long * rng.uniform(0.2, 0.3), tall * rng.uniform(0.6, 1.0)) for _ in range(5)])
        light = self.light_in(heaps)

        def leaves(count, size):
            out = []
            for _ in range(count):
                h = heaps[rng.integers(len(heaps))]
                way = unit(rng.normal(0, 1, 3) * (1, 1, 0.8) + (0, 0, 0.45))
                p = h[:3] + way * h[[3, 3, 4]] * rng.uniform(0.72, 1.0)
                p[2] = max(p[2], 0.05)
                sees, normal = light(p)
                along = unit(rng.normal(0, 1, 3) + 0.6 * way - (0, 0, 0.35))
                colour = self.tint["bramble"] * rng.uniform(0.75, 1.2) * ((1.35, 1.0, 0.9) if rng.random() < 0.07 else (1, 1, 1))
                out.append(self.card(p - along * size * 0.5, along, unit(way + rng.normal(0, 0.3, 3)), size * rng.uniform(0.75, 1.25), f"bramble_{rng.integers(2)}", np.clip(sees[0] * np.clip(0.45 + 0.6 * p[2] / tall, 0, 1), 0.1, 1), normal[0], colour))
            return out

        canes = []
        for _ in range(7):
            h, a = heaps[rng.integers(len(heaps))], rng.uniform(0, 6.28)
            t = np.linspace(0, 1, 6)
            reach = rng.uniform(0.7, 1.3)
            line = np.column_stack([h[0] + np.cos(a) * reach * (0.3 + t), h[1] + np.sin(a) * reach * (0.3 + t), tall * (0.75 + 0.75 * t - 1.15 * t * t)])
            canes.append(self.tube(line, np.linspace(0.009, 0.004, 6), 3, self.bark, (0.7, 0.42, 0.3), 0.8))
            for p, q in zip(line[1:], line[2:]):
                colour = self.tint["bramble"] * rng.uniform(0.95, 1.3)
                canes.append(self.card(p, q - p + rng.normal(0, 0.1, 3), (0, 0, 1), rng.uniform(0.22, 0.34), f"bramble_{rng.integers(2)}", 0.85, (0, 0, 1), colour))
        near, middle = leaves(cards, 0.42) + canes, leaves(cards // 2, 0.56)
        return self.done(name, near, middle, leaves(cards * 3, 0.30) + canes, 0.72)

    def fern(self, seed, plants, spread, tall):
        """Some that stand together."""
        k = self.k
        k.dice(seed)
        rng = k.rng
        feet = [(np.array([*rng.normal(0, spread, 2), -0.03]), tall * rng.uniform(0.7, 1.2), rng.uniform(0, 6)) for _ in range(plants)]

        def make(fronds, pieces, wide):
            out = []
            for foot, h, turn in feet:
                for i in range(fronds):
                    a = turn + i * 2 * np.pi / fronds + rng.normal(0, 0.2)
                    way, long = np.array([np.cos(a), np.sin(a), 0]), h * rng.uniform(1.0, 1.35)
                    across = np.array([-way[1], way[0], 0]) * long * 0.26 * wide
                    p, uv, sees, n = [], [], [], []
                    for v in np.linspace(0, 1, pieces + 1):
                        mid = foot + way * long * (0.18 * v + 0.62 * v * v) + (0, 0, long * (1.18 * v - 0.62 * v * v))
                        p += [mid - across, mid + across]
                        uv += [(0, 1 - v), (1, 1 - v)]
                        sees += [0.25 + 0.65 * v] * 2
                        n += [(0, 0, 1) + 0.5 * way * v] * 2
                    t = [q for r in range(pieces) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
                    colour = self.tint["fern"] * rng.uniform(0.85, 1.2) * ((1.9, 1.15, 0.9) if rng.random() < 0.06 else (1.1, 1, 1))
                    out.append(shape(p, inside(without_edge(LEAVES["fern"]), uv, 0.0), unit(np.array(n)), np.array(sees)[:, None], colour, self.leaf, 0, t))
            return together(out)

        return [make(9, 3, 1.0), make(5, 1, 1.5), None]

    def cut_end(self, at, way, radius, sees=0.8):
        """A round cut of a log. It has the picture of one."""
        way = unit(np.asarray(way, float))
        side = unit(np.cross(way, (0, 0, 1.0) if abs(way[2]) < 0.9 else (1.0, 0, 0)))
        up, spin = np.cross(side, way), self.k.rng.uniform(0, 6)
        q = np.arange(6) * np.pi / 3
        ring = np.cos(q)[:, None] * side + np.sin(q)[:, None] * up
        uv = 0.5 + 0.44 * np.column_stack([np.cos(q + spin), np.sin(q + spin)])
        t = np.array([[0, i, i + 1] for i in range(1, 5)])
        flat = np.cross(ring[1] - ring[0], ring[2] - ring[0])
        return shape(at + radius * ring + way * 0.004, inside(LEAVES["cut"], uv), way, sees, np.array((0.42, 0.46, 0.50)) * self.k.rng.uniform(0.6, 1.1), self.leaf, 1, t if flat @ way > 0 else t[:, ::-1])

    def fallen(self, seed, long, thick):
        """A trunk that a storm has thrown: thicker at its root, with stubs of boughs, and moss on top."""
        k = self.k
        k.dice(seed)
        rng = k.rng
        x = np.linspace(-long / 2, long / 2, 9)
        line = np.column_stack([x, 0.25 * np.sin(x * 0.6 + rng.uniform(0, 3)) + rng.normal(0, 0.03, 9), thick * 0.72 + 0.05 * np.sin(x)])
        radius = thick * np.linspace(1.0, 0.55, 9) * (1 + rng.normal(0, 0.05, 9))
        stubs = []
        for _ in range(6):
            i, a = rng.integers(3, 9), rng.uniform(-1.2, 1.2)
            way = unit(np.array([0.7, np.sin(a), abs(np.cos(a)) + 0.1]))
            stubs.append((line[i], way, radius[i] * rng.uniform(0.22, 0.42), rng.uniform(0.35, 1.7)))
        colour = np.array(k.colour("bark")) * 0.95

        def make(sides, step):
            pick = np.unique(np.r_[np.arange(0, 9, step), 8])
            c, t = self.tube(line[pick], radius[pick], sides, self.bark, colour, 0.7)
            # Moss where the rain falls, and dark below.
            up = np.clip(c[:, 7], 0, 1)[:, None] ** 1.5 * (0.5 + 0.5 * np.sin(c[:, :1] * 2.1 + seed))
            c[:, 9:12] = c[:, 9:12] * (1 - 0.75 * up) + np.array(k.colour("moss")) * 0.2 * 0.75 * up
            c[:, 8] = np.clip(0.55 + 0.35 * c[:, 7], 0.15, 0.9)
            out = [(c, t), self.cut_end(line[-1], (1, 0, 0), radius[-1] * 0.97), self.cut_end(line[0], (-1, 0, 0), radius[0] * 0.97, 0.5)]
            for at, way, r, far in stubs:
                out.append(self.tube([at, at + way * far * 0.5, at + way * far + (0, 0, 0.06)], [r, r * 0.8, r * 0.45], max(3, sides - 4), self.bark, colour, 0.8))
            return together(out)

        return [make(10, 1), make(6, 2), make(5, 4)]

    def pile(self, seed, long=3.2, high=1.25, deep=1.0):
        """Cut wood, a metre long, between two posts. Its cut ends look to the track."""
        k = self.k
        k.dice(seed)
        rng, logs, z, row = k.rng, [], 0.0, 0
        while z < high:
            x = -long / 2 + 0.08 * (row % 2)
            while x < long / 2 - 0.05:
                r = rng.uniform(0.065, 0.11)
                logs.append((x + r, z + r * rng.uniform(0.85, 1.1), r, rng.uniform(-0.05, 0.05)))
                x += 2 * r * 0.93
            z, row = z + 0.138, row + 1
        colour = np.array(k.colour("bark"))
        posts = [part for x in (-long / 2 - 0.07, long / 2 + 0.07) for part in self.beam((x, 0, -0.3), (x + 0.02, 0.0, high + 0.25), 0.09, self.bark, colour * 1.1)]
        top = max(z + 2 * r for _, z, r, _ in logs)
        near = list(posts)
        for x, z, r, out in logs:
            line = [(x, -deep / 2 + out, z), (x, deep / 2 + out, z)]
            near.append(self.tube(line, [r, r], 6, self.bark, colour * rng.uniform(0.8, 1.15), 0.62 if z < high - 0.2 else 0.85))
            near += [self.cut_end(line[0], (0, -1, 0), r * 0.98), self.cut_end(line[1], (0, 1, 0), r * 0.98)]
        near = together(near)
        # From further away a box with the picture of all these ends.
        rect, = FAR["pile"]
        sheet, (l, t, r, b) = rect[0], without_edge(rect[1:])
        thing, camera = self.photograph(near, "pile")
        wide = long + 0.3
        seen = k.shot(camera, (0, -100, wide / 4), (np.pi / 2, 0, 0), wide, 2 * (r - l), 2 * (b - t))
        k.remove(thing)
        seen = seen.reshape(b - t, 2, r - l, 2, 4).mean((1, 3))
        # Between the ends it is dark.
        inner = (np.arange(b - t)[::-1] + 0.5) / (b - t) * wide / 2 < top
        seen[inner] += (1 - seen[inner, :, 3:]) * (0.012, 0.009, 0.006, 1.0)
        self.far[sheet][t:b, l:r] = seen
        self.far[sheet][b : b + 4, l:r] = seen[-1]
        out, half = [], long / 2 - 0.02
        for sign in (-1, 1):
            corners = [(-half * -sign, sign * deep / 2, 0), (half * -sign, sign * deep / 2, 0), (half * -sign, sign * deep / 2, top - 0.06), (-half * -sign, sign * deep / 2, top - 0.06)]
            uv = [(0.5 + x / wide, 1 - z / (wide / 2)) for x, _, z in corners]
            out.append(shape(corners, inside((l, t, r, b), uv, 0.0), (0, sign, 0.1), 0.85, (1.0, 1.0, 1.0), self.afar[sheet], 1, [[0, 1, 2], [0, 2, 3]]))
        for sign in (-1, 1):
            out.append(self.face([(sign * half, -sign * deep / 2, 0), (sign * half, sign * deep / 2, 0), (sign * half, sign * deep / 2, top - 0.06), (sign * half, -sign * deep / 2, top - 0.06)], self.bark, colour * 0.8))
        out.append(self.face([(-half, -deep / 2, top - 0.06), (half, -deep / 2, top - 0.06), (half, deep / 2, top - 0.06), (-half, deep / 2, top - 0.06)], self.bark, colour))
        far = together(out + posts)
        return [near, far, far]


def make(k):
    s, kinds = Slopes(k), {}
    # Each of another habit: an old one, wide and low, one that the wind has bent, a tall one from a wood, one with a dead top, and one in between.
    oaks = (("a", 101, dict(tall=13.5, wide=16.0, trunk=2.6, foot=0.62, count=25, flat=0.70, gaps=0.42, dead=2, cards=(1150, 300))),
            ("b", 102, dict(tall=12.0, wide=13.0, trunk=2.9, foot=0.45, count=18, flat=0.70, lean=0.045, one_sided=0.30, gaps=0.48, cards=(900, 240))),
            ("c", 103, dict(tall=17.0, wide=11.0, trunk=4.6, foot=0.40, count=19, flat=0.95, gaps=0.45, dead=1, cards=(950, 260))),
            ("d", 104, dict(tall=14.5, wide=12.5, trunk=3.4, foot=0.48, count=15, flat=0.75, one_sided=0.2, gaps=0.55, dead=5, cards=(760, 210))),
            ("e", 105, dict(tall=15.0, wide=13.5, trunk=3.6, foot=0.44, count=21, flat=0.80, lean=0.03, one_sided=0.15, gaps=0.40, cards=(1050, 280))))
    for letter, seed, how in oaks:
        kinds["oak_" + letter] = s.broadleaf("oak_" + letter, seed, "oak", **how)
    for letter, seed, stems, tall, wide, foot, cards in (("a", 201, 1, 17.0, 6.6, 0.17, (480, 170)), ("b", 202, 1, 14.5, 5.8, 0.14, (400, 140)), ("c", 203, 1, 18.0, 5.6, 0.18, (420, 150)), ("d", 204, 3, 14.0, 7.0, 0.15, (620, 210))):
        kinds["birch_" + letter] = s.birch("birch_" + letter, seed, stems, tall, wide, foot, cards)
    for letter, seed, tall, wide in (("a", 301, 5.6, 4.0), ("b", 302, 4.2, 3.4)):
        kinds["young_" + letter] = s.broadleaf("young_" + letter, seed, "oak", tall, wide, 0.7, 0.07, 11, flat=1.0, gaps=0.5, cards=(260, 70), size=0.80)
    for letter, seed, long, deep, tall, cards in (("a", 401, 3.4, 2.2, 1.35, 230), ("b", 402, 2.4, 2.0, 1.0, 170)):
        kinds["bramble_" + letter] = s.bramble("bramble_" + letter, seed, long, deep, tall, cards)
    for letter, seed, plants, spread, tall in (("a", 501, 6, 0.75, 0.62), ("b", 502, 4, 0.5, 0.75)):
        kinds["fern_" + letter] = s.fern(seed, plants, spread, tall)
    kinds["trunk_a"], kinds["trunk_b"] = s.fallen(601, 6.5, 0.34), s.fallen(602, 4.2, 0.26)
    kinds["pile_a"], kinds["pile_b"] = s.pile(701), s.pile(702, 2.2, 0.95)
    # A wood's edge in one piece, so that the game has few things to list. Its front, with what is low, looks to -y.
    for letter, parts in (("a", (("bramble_a", -1.9, -0.2, 0.3, 1.0), ("bramble_b", 1.2, -0.7, 2.0, 1.1), ("young_a", 0.3, 1.3, 1.0, 0.85), ("fern_a", 2.9, -0.6, 0, 1.0), ("bramble_b", 3.0, 0.9, 4.0, 1.3))),
                          ("b", (("young_b", -2.4, 0.8, 2.0, 1.0), ("bramble_a", 1.0, 0.2, 3.4, 1.1), ("fern_b", -1.2, -0.8, 0, 1.1), ("young_b", 2.9, 1.0, 4.4, 0.75), ("fern_a", -2.9, -0.9, 1.0, 0.9))),
                          ("c", (("bramble_b", -2.5, 0.0, 1.0, 1.35), ("bramble_a", 0.4, 0.4, 0.2, 1.25), ("bramble_b", 2.8, -0.2, 5.0, 1.0), ("fern_b", -0.6, -1.1, 0, 1.0)))):
        three = []
        for j in range(3):
            there = [moved(kinds[name][j], (x, y, 0), turn, size) for name, x, y, turn, size in parts if kinds[name][j] is not None]
            three.append(together(there))
        kinds["edge_" + letter] = three
        say("edge_" + letter, "triangles", [len(t) for _, t in three])
    for sheet, pixels in zip(s.afar, s.far):
        s.put_sheet(sheet, pixels, 1.0)
    return kinds
