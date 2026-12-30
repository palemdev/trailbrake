"""The land beside a track, for whoever says where things stand. README.md has the few calls that a group needs.

All is in m. `side` is 1 for the left of the track and -1 for the right. `back` is how far behind the wall there something is.
"""
import zlib
from pathlib import Path

import numpy as np
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

from lib.files import REPLACED, Wrong
from lib.shapes import dice

CELL = 2.0  # of the grid on which the land is judged
MARGIN = 190  # how far the grid goes on around the track
CLEAR = 8  # from forest to buildings and all else that the track's own scene has behind its walls
DEEPEST = 130  # forest isn't planted further behind the walls than this, since nobody sees there
KINDS = ("asphalt", "line", "kerb", "gravel", "grass", "dirt", "paving", "water")  # what the land's mesh is made of
VERGE = 14  # without a wall, land for things begins so far from the asphalt
SIGHT = 5  # from forest to where a camera beside the track looks along


class Land:
    def __init__(self, export, scene, track, is_exact=True):
        read = lambda name, kind, wide: np.fromfile(Path(export) / name, kind).reshape(-1, wide)
        self.track, self.names, self.scene = track, [], scene_of(scene)
        self.length = float((Path(export) / "groove.txt").read_text().split()[0])
        self.road = np.loadtxt(Path(export) / "road.txt")
        self.ground = read("ground.bin", "<f4", 4).reshape(len(self.road), 241, 4).astype(float)
        self.corners = read("land.bin", "<f4", 3).astype(float)
        self.triangles = read("land_triangles.bin", "<u4", 3)
        self.kinds_of_land = read("land_kinds.bin", "u1", 1)[:, 0]
        self.things = read("things.bin", "<f4", 3).astype(float)
        self.upright = read("upright.bin", "<f4", 8).astype(float)
        self.upright_parts = read("upright_parts.bin", "<u2", 1)[:, 0]
        self.olds = [line.split("\t") for line in (Path(export) / "old.txt").read_text().splitlines()]
        # By name, the feet of things that a kit's may stand in for.
        self.own = {name: np.array(at, float).reshape(-1, 3) for name, *at in (line.split() for line in (Path(export) / "own.txt").read_text().splitlines())}
        self.trees = np.loadtxt(Path(export) / "trees.txt", ndmin=2).reshape(-1, 6)
        self.posts = np.loadtxt(Path(export) / "posts.txt", ndmin=2)
        self.marshals = [(row["at"], row["side"]) for row in self.scene.get("marshals", [])]
        self.middle, self.left = self.road[:, 1:3], self.road[:, 6:8]
        self.line, self.surface, self.below = cKDTree(self.middle), None, None
        # The same each 10 cm: the middle, the way left, and how far away and how high the walls on the left and on the right are.
        self.fine, self.is_exact = read("walls.bin", "<f4", 8).astype(float), is_exact
        # Their ways follow the road's surface, so seen from above a wall beside a banked bend is a little nearer.
        level = np.hypot(*self.fine[:, 2:4].T)[:, None]
        self.fine[:, 2:4] /= level
        self.fine[:, 4:6] = np.where(self.fine[:, 4:6] < 90, self.fine[:, 4:6] * level, 99.0)
        self.fine_line = cKDTree(self.fine[:, :2])
        self.faces = read("faces.bin", "<f4", 13).astype(float)
        self.rng, self.check = dice(1), None

        self.low, high = self.middle.min(0) - MARGIN, self.middle.max(0) + MARGIN
        self.high = high
        self.shape = tuple(np.ceil((high - self.low) / CELL).astype(int))
        self.grid = np.stack(np.meshgrid(*(np.arange(n) for n in self.shape), indexing="ij"), -1) * CELL + self.low + CELL / 2
        behind, at, side = self.past_walls(self.grid.reshape(-1, 2))
        self.behind, self.at, self.side = behind.reshape(self.shape), at.reshape(self.shape), np.where(side, 1, -1).reshape(self.shape)
        # What the track's own scene has behind the walls, and what the groups want to have kept free of plants.
        self.stands_on = np.zeros(self.shape, bool)
        inside = self.things[self.on_grid(self.things)]
        self.stands_on[self.cell_of(inside[self.past_walls(inside[:, :2])[0] > 3.0][:, :2])] = True
        self.built = np.zeros(self.shape, bool)
        self.sight = np.zeros(self.shape, bool)
        for eye, to, *_ in self.looks():
            steps = np.linspace(0, 1, int(np.hypot(*(to - eye)[:2])) + 2)[:, None]
            self.sight[self.cell_of(eye[:2] * (1 - steps) + to[:2] * steps)] = True
        # How deep in the forest a place is, from its edge on. Below 0 there is none. `plan` of land.py says it.
        self.depth = np.full(self.shape, -99.0)

    def looks(self, step=4, more=40):
        """From each camera beside the track to where cars are for it: the two ends of each line, and there
        the way to the left and how wide the asphalt is on both sides."""
        for number, (start, *eye) in enumerate(self.posts):
            end = self.posts[number + 1, 0] if number + 1 < len(self.posts) else self.length
            for d in np.arange(start, end + more, step):
                there = self.road[int(d) % len(self.road)]
                yield np.array(eye), there[1:4], there[6:8], there[8:10]

    # ---- Chance

    def dice(self, seed, thrown=0, half=None):
        self.rng = dice(seed, thrown, half)

    def own_dice(self, group):
        """Each group has dice of its own, so that none moves what another one has planted."""
        self.dice(zlib.crc32(f"{self.track}/{group}".encode()))

    def noise(self, size, seed):
        """From 0 to 1 for each cell, with bumps of about this size in m."""
        raw = gaussian_filter(np.random.default_rng(seed).standard_normal(self.shape), size / CELL / 2.5, mode="wrap")
        return np.clip(0.5 + raw / raw.std() * 0.22, 0, 1)

    def scattered(self, step):
        """A place in each square of this size, all over the land."""
        n = np.ceil((self.high - self.low) / step).astype(int)
        all_of = np.stack(np.meshgrid(*(np.arange(k) for k in n), indexing="ij"), -1).reshape(-1, 2) + 0.5
        return self.low + (all_of + self.rng.uniform(-0.44, 0.44, all_of.shape)) * step

    # ---- Places

    def on_grid(self, xy):
        return np.all((xy[:, :2] > self.low) & (xy[:, :2] < self.high), 1)

    def cell_of(self, xy):
        """Where places are in the grids, such as `land.depth[land.cell_of(xy)]`."""
        return tuple(np.clip(((np.asarray(xy) - self.low) / CELL).astype(int), 0, np.array(self.shape) - 1).T)

    def away_from(self, mask):
        """For each cell how far it is from what a grid marks."""
        return distance_transform_edt(~mask) * CELL if mask.any() else np.full(self.shape, 1e3)

    def past_walls(self, xy, is_exact=None):
        """How far behind the nearest stretch's wall, the metre of the lap there, and whether it is on the left."""
        if self.is_exact if is_exact is None else is_exact:
            return self.exactly_past_walls(xy)
        away, at = self.line.query(xy)
        side = ((xy - self.middle[at]) * self.left[at]).sum(-1) > 0
        wall = np.where(side, self.road[at, 10], self.road[at, 11])
        beside = np.where(side, self.road[at, 8], self.road[at, 9]) + VERGE
        return away - np.where(wall > 90, beside, wall), at, side

    def without(self, parts):
        """What the kits bring anew no longer counts as a building: a sum as in plants.places. `upright` still has it for the kits."""
        self.buildings = self.upright[self.upright_parts & parts == 0]

    def old(self, name):
        """The track's own things of a sort that kits may replace, or its "houses": a record array with

        kind    such as "window", "door" or "street lamp", and for houses their style, such as "town" or "timbered"
        foot    x, y, z of the middle of its lower edge at its front, and for a window on the wall's face. For boats their middle, at the water
        out     x, y of the way that it looks
        turn    in rad for `rows`, so that a shape's front looks that way. A boat's bow is along its x
        size    how wide, high and deep it is
        colour  of a window's shutters, or of the thing itself, or nan
        house   the number of its house, which is `house` of land.old("houses") too, or -1
        side    which side of that house: 0 the front, 1 the right as seen from the street, 2 the back, 3 the left
        building  what that house is: its kind in land.old("houses"), or for a large one, which isn't there, "hotel", "town hall",
                "customs house", "castle", "silos", "pier", "tower", "lighthouse" or "church". Their numbers begin at 10000, a church's at 20000
        """
        part = 0 if name == "houses" else REPLACED[name]
        mine = [row for row in self.olds if int(row[0]) == part]
        found = np.zeros(len(mine), [("kind", "U24"), ("foot", float, 3), ("out", float, 2), ("turn", float), ("size", float, 3), ("colour", float, 3), ("house", int), ("side", int), ("building", "U24")])
        if mine:
            numbers = np.array([row[2:15] for row in mine], float)
            found["kind"], found["building"] = [row[1] for row in mine], [row[15] for row in mine]
            found["foot"], found["out"], found["size"], found["colour"] = numbers[:, :3], numbers[:, 3:5], numbers[:, 5:8], numbers[:, 8:11]
            found["house"], found["side"] = numbers[:, 11], numbers[:, 12]
            x, y = found["out"].T
            found["turn"] = np.arctan2(y, x) if name == "boats" else np.arctan2(x, -y)
        return found.view(np.recarray)

    def exactly_past_walls(self, xy):
        """Between the places each 10 cm, the wall goes straight from one to the next."""
        xy, fine = np.asarray(xy, float).reshape(-1, 2), self.fine
        _, i = self.fine_line.query(xy)
        way = xy - fine[i, :2]
        # So far along the lap from there, towards the next place or the one before it.
        along = way[:, 0] * fine[i, 3] - way[:, 1] * fine[i, 2]
        across = (way * fine[i, 2:4]).sum(-1)
        side = across > 0
        there = (i + np.where(along > 0, 1, -1)) % len(fine)
        wall, other = (fine[j, np.where(side, 4, 5)] for j in (i, there))
        share = np.clip(np.abs(along) / 0.1, 0, 0.5)
        wall = np.where((wall < 90) & (other < 90), wall + (other - wall) * share, wall)
        at = np.round(i / 10).astype(int) % len(self.road)
        beside = np.where(side, self.road[at, 8], self.road[at, 9]) + VERGE
        # Beyond what the share of the way covers, as on the outside of a sharp bend, it is as far as to the place itself.
        away = np.hypot(across, np.maximum(np.abs(along) - 0.05, 0))
        return away - np.where(wall > 90, beside, wall), at, side

    def beside(self, d, side, back):
        """A place so far behind the wall, and the ways along the wall and away from it."""
        d = int(d) % len(self.road)
        wall = self.road[d, 10 if side > 0 else 11]
        away = side * self.left[d]
        return self.middle[d] + away * ((wall if wall < 90 else self.road[d, 8 if side > 0 else 9] + VERGE) + back), np.array([away[1], -away[0]]), away

    # ---- Heights

    def height(self, xy):
        """How high the land is, exactly on its triangles, banks and slopes too. Where there is none, as near to it as there is some."""
        xy = np.asarray(xy, float).reshape(-1, 2)
        z = self.on_mesh(xy)[0]
        gone = np.isnan(z)
        if gone.any():
            z[gone] = self.rough_height(xy[gone])
        return z

    def on_mesh(self, xy):
        if self.surface is None:
            self.surface = Surface(self.corners, self.triangles)
        return self.surface.find(np.asarray(xy, float).reshape(-1, 2))

    def is_made_of(self, xy, *kinds):
        """Whether the land there is of one of KINDS, such as "grass"."""
        triangle = self.on_mesh(xy)[1]
        return (triangle >= 0) & np.isin(self.kinds_of_land[self.triangles[triangle]], [KINDS.index(kind) for kind in kinds]).all(1)

    def rough_height(self, xy):
        """Between the three nearest corners of the land's mesh. On a slope it is off by some 10 cm."""
        if self.below is None:
            self.below = cKDTree(self.corners[:, :2])
        away, near = self.below.query(xy, k=3)
        weight = 1 / (away + 0.05)
        return (self.corners[near, 2] * weight).sum(1) / weight.sum(1)

    def lowest(self, xy, reach):
        """The lowest land below a round thing, so that it hangs over no slope."""
        xy = np.asarray(xy, float).reshape(-1, 2)
        round_it = [(0, 0)] + [(reach * np.cos(q), reach * np.sin(q)) for q in np.arange(8) * np.pi / 4]
        return np.min([self.height(xy + by) for by in round_it], 0)

    def slope(self, xy):
        """How much the land rises for each m, to x and to y."""
        xy = np.asarray(xy, float).reshape(-1, 2)
        return np.column_stack([self.height(xy + by) - self.height(xy - by) for by in ((0.5, 0), (0, 0.5))])

    # ---- Rows of plants.places: kind, x, y, z, turn, size, brightness, 0

    def kind(self, name):
        """The number of a shape, such as "trees/fir_a"."""
        if name not in self.names:
            kit = name.split("/")[0]
            there = [one.split("/")[1] for one in self.names if one.startswith(kit + "/")]
            raise Wrong(f"there is no shape {name}. " + (f"The kit has {', '.join(there)}" if there else f"KITS at the top has to have \"{kit}\""))
        return self.names.index(name)

    def kinds(self, beginning):
        """Those of all shapes whose names begin like this, such as "trees/fir_"."""
        found = [i for i, name in enumerate(self.names) if name.startswith(beginning)]
        return found or self.kind(beginning)

    def rows(self, kind, xy, size=1.0, sunk=0.08, turn=None, bright=(0.85, 1.12), reach=0.0):
        """Many at once. Each argument is one number or one for each. `turn` is in rad and by chance if None, `sunk` is how far the foot
        is below the land. With `reach` the foot is on the lowest land that near."""
        n, xy = len(xy), np.asarray(xy, float).reshape(-1, 2)
        turn = self.rng.uniform(0, 2 * np.pi, n) if turn is None else turn
        z = self.lowest(xy, reach) if reach else self.height(xy)
        return np.column_stack([np.broadcast_to(kind, n), xy, z - sunk, np.broadcast_to(turn, n), np.broadcast_to(size, n), self.rng.uniform(*bright, n), np.zeros(n)])

    def put(self, name, d, side, back, turn=0.0, size=1.0, along=0.0, sunk=0.02, reach=0.0, bright=(0.97, 1.03)):
        """One thing `back` m behind the wall at `d` m along the track, and `along` m further beside the wall. At `turn` 0, in degrees,
        its front looks to the track."""
        foot, way, _ = self.beside(d, side, back)
        return self.rows(self.kind(name), [foot + way * along], size, sunk, np.arctan2(way[1], way[0]) + np.radians(turn), bright, reach)

    def fitting(self, rows):
        """Only those rows that the build wouldn't refuse. For what is scattered by chance: a thing that was put somewhere on purpose
        should be put right."""
        return np.delete(rows, [number for number, *_ in self.check.wrong(rows)], 0)

    # ---- A place with several things: where along the track, on which side, how far behind its wall, how far to both sides no
    # plant stands, and the things: a shape, m along the wall and away from it, how it is turned in degrees, and its size.

    def site(self, kit, site):
        d, side, back, _, parts = site
        centre, along, away = self.beside(d, side, back)
        turned = np.arctan2(along[1], along[0])
        return np.array([(self.kind(f"{name if '/' in name else kit + '/' + name}"), *(centre + along * x + away * y), turned + np.radians(turn), size[0] if size else 1.0)
                         for name, x, y, turn, *size in parts])

    def keep_free(self, xy, reach):
        """No plant of the land's plan stands so near to there. For `clear` of a group."""
        self.built |= np.hypot(*np.moveaxis(self.grid - xy, -1, 0)) < reach

    def keep_site_free(self, site, reach):
        """Around its things, `reach` m by how their names begin or 3, and between them and the track, from where one looks at them."""
        d, side, back, wide, parts = site
        centre, along, away = self.beside(d, side, back)
        for name, x, y, *_ in parts:
            self.keep_free(centre + along * x + away * y, next((far for word, far in reach.items() if name.startswith(word)), 3))
        x, y = (self.grid - centre) @ along, (self.grid - centre) @ away
        self.built |= (np.abs(x) < wide * np.clip(1 + 0.012 * y, 0.8, 1.1)) & (y > -back - 4) & (y < 0)

    # ---- What land.py says

    def forest_from(self, begin):
        """Forest `begin` m behind the walls and further, but not near buildings, before a camera, or where a group wants none."""
        depth = np.minimum(self.behind - begin, self.away_from(self.stands_on) - CLEAR)
        depth[self.behind > DEEPEST] = -50
        depth = np.minimum(depth, self.away_from(self.sight) - SIGHT)
        self.from_built = self.away_from(self.built)
        depth = np.minimum(depth, self.from_built - 3)
        is_forest = depth > 0
        self.depth = np.where(is_forest, distance_transform_edt(is_forest), -distance_transform_edt(~is_forest)) * CELL
        self.way_in = np.stack(np.gradient(gaussian_filter(self.depth, 2)), -1)

    def vine_rows(self, plant=1.25, apart=2.4):
        """Where the scene has vines: for each row its feet, `plant` m from one to the next, going away from the track. As `rows` in
        game/scenery/src/all/country.rs has them."""
        out = []
        built = self.away_from(self.stands_on & (self.behind > 0))
        for field in self.scene.get("vines", []):
            start, reach, side = field["from"], (field["to"] - field["from"]) % self.length, field["side"]
            middle = self.road[int(start + reach / 2) % len(self.road)]
            turn = np.radians(field["turn"])
            along = middle[6:8] * side * np.cos(turn) + middle[4:6] / np.hypot(*middle[4:6]) * np.sin(turn)
            across = np.array([along[1], -along[0]])
            for row in range(-int((reach / 2 + 40) / apart), int((reach / 2 + 40) / apart) + 1):
                steps = np.arange(-int(40 / plant), int((field["offset"] + field["depth"] + 60) / plant))[:, None]
                feet = middle[1:3] + across * row * apart + along * steps * plant
                away, at = self.line.query(feet)
                offset = ((feet - self.middle[at]) * self.left[at]).sum(-1) * side
                good = ((at - start) % self.length < reach) & (offset > field["offset"]) & (offset < field["offset"] + field["depth"])
                wall = self.road[at, 10 if side > 0 else 11]
                good &= offset > np.where(wall < 90, wall, self.road[at, 8 if side > 0 else 9] + 1) + 3
                for bank in self.scene.get("banks", []):
                    if bank["side"] == side:
                        there = (at - bank["from"]) % self.length < (bank["to"] - bank["from"]) % self.length
                        good &= ~(there & (offset - wall > 1 + 0.68 * bank["wide"]))
                cuts = np.flatnonzero(np.diff(np.concatenate([[False], good, [False]]).astype(int)))
                out += [np.column_stack([feet[a:b], self.height(feet[a:b])]) for a, b in zip(cuts[::2], cuts[1::2]) if b - a > 4]
        return out


class Surface:
    """Heights on triangles: the highest one at a place, as a wheel or a foot would find it."""

    def __init__(self, corners, triangles):
        c = corners[triangles]
        across = (c[:, 1, 0] - c[:, 0, 0]) * (c[:, 2, 1] - c[:, 0, 1]) - (c[:, 2, 0] - c[:, 0, 0]) * (c[:, 1, 1] - c[:, 0, 1])
        number = np.flatnonzero(np.abs(across) > 1e-6)
        c = c[number]
        self.levels = []
        low, high = c[..., :2].min(1), c[..., :2].max(1)
        size, begun = (high - low).max(1), 0.0
        # Squares at least as large as the triangles in them, so that each triangle is in four of them at most.
        for cell in (2.0, 8.0, 32.0, 128.0, 512.0, 1e5):
            mine = (size > begun) & (size <= cell)
            begun = cell
            if not mine.any():
                continue
            t, a, b = c[mine], np.floor(low[mine] / cell).astype(np.int64), np.floor(high[mine] / cell).astype(np.int64)
            keys, which = [], []
            for i in (0, 1):
                for j in (0, 1):
                    there = ((a[:, 0] + i) <= b[:, 0]) & ((a[:, 1] + j) <= b[:, 1])
                    keys.append(self.key(a[there] + (i, j)))
                    which.append(np.flatnonzero(there))
            keys, which = np.concatenate(keys), np.concatenate(which)
            order = np.argsort(keys, kind="stable")
            self.levels.append((cell, t, number[mine], keys[order], which[order]))

    @staticmethod
    def key(cells):
        return (cells[..., 0] + 2**30) * 2**31 + cells[..., 1] + 2**30

    def find(self, xy):
        """How high it is, or nan, and the number of the triangle, or -1."""
        best, which_one = np.full(len(xy), -np.inf), np.full(len(xy), -1)
        for cell, t, number, keys, which in self.levels:
            key = self.key(np.floor(xy / cell).astype(np.int64))
            first, last = np.searchsorted(keys, key), np.searchsorted(keys, key, "right")
            for part in np.array_split(np.arange(len(xy)), max(1, int((last - first).sum()) // 4_000_000 + 1)):
                many = (last - first)[part]
                who = np.repeat(part, many)
                one = which[np.arange(many.sum()) - np.repeat(np.cumsum(many) - many, many) + np.repeat(first[part], many)]
                p, (a, b, c) = xy[who], t[one].transpose(1, 0, 2)
                whole = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])
                u = ((p[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (c[:, 0] - a[:, 0]) * (p[:, 1] - a[:, 1])) / whole
                v = ((b[:, 0] - a[:, 0]) * (p[:, 1] - a[:, 1]) - (p[:, 0] - a[:, 0]) * (b[:, 1] - a[:, 1])) / whole
                z = a[:, 2] + u * (b[:, 2] - a[:, 2]) + v * (c[:, 2] - a[:, 2])
                on = np.flatnonzero((u > -1e-4) & (v > -1e-4) & (u + v < 1 + 1e-4) & (z > best[who]))
                on = on[np.argsort(z[on], kind="stable")]
                # Of several at one place the last one stays, which is the highest.
                best[who[on]], which_one[who[on]] = z[on], number[one[on]]
        return np.where(which_one >= 0, best, np.nan), which_one


def scene_of(path):
    """A track's .scene file: for each section its rows, by the names of its columns."""
    found, columns, section = {}, [], None
    for line in Path(path).read_text().splitlines():
        line = line.split("#")[0].strip()
        if line.startswith("["):
            section = found.setdefault(line.strip("[]"), [])
        elif line.startswith("columns"):
            columns = [word.strip() for word in line.split("=")[1].split(",")]
        elif line and "=" not in line:
            section.append(dict(zip(columns, map(float, line.split(",")))))
    return found
