"""People: the crowd in the stands, and single figures who stand or sit beside the track.

Bodies are MakeHuman's base mesh, changed by its targets for sex, age, origin and build, which are CC0: see sources/people.txt.
Clothes, hair and what they hold are made here, from the body's own surface. Nobody real is shown.
Every figure is made fine and in its pose first, and then thinned to what each distance needs. All of it is in m, front to -y.
"""
import json

import numpy as np

try:
    import bpy
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    from mathutils.kdtree import KDTree

    from lib.kit import Mesh
except ImportError:
    # The places use what is below `make`, without Blender.
    bpy = None

from lib.files import AS_IT_IS, SIDE
from lib.shapes import coded, shape, together, unit

THREADS = 2
WARMER = np.array((1.08, 1.03, 0.98))  # what the cards of a crowd lack of the light that the people themselves throw on each other
SEATS, BLOCK = 8, 4.45  # of a block of the game's stands, and about how long it is in m
FRONT, STAIR, BLOCKS = 1.2, 1.3, 4  # the lowest row above the ground, how wide a stair is, and how many blocks are between two
# Rows, how deep and how high each is, how long a block is at its front, and how many different ones there are, as `seats` in
# game/scenery/src/all/stands.rs has them. Those of the bends are as long as the average there.
STANDS = {"start": (15, 16 / 15, 9.8 / 15, 4.457, 3), "talsohle": (11, 12 / 11, 6.8 / 11, 3.9, 2), "kessel": (13, 14 / 13, 7.8 / 13, 5.3, 2), "promenade": (11, 12 / 11, 6.8 / 11, 4.675, 2)}

# Where each part's picture is on the one sheet of the kit: left, top, right and bottom, in 256ths of a quarter of it.
AREAS = {name: (i % 4, i // 4) for i, name in enumerate((
    "face_woman", "face_man", "face_old", "face_beard",
    "hair", "denim", "chino", "plain",
    "tee", "print", "stripes", "check",
    "polo", "flowers", "vest", "team"))}


# ---- Small helpers

def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def about(axis, angle):
    """A turn about an axis, in degrees."""
    x, y, z = unit(np.asarray(axis, float))
    c, s = np.cos(np.radians(angle)), np.sin(np.radians(angle))
    return np.array([[c + x * x * (1 - c), x * y * (1 - c) - z * s, x * z * (1 - c) + y * s],
                     [y * x * (1 - c) + z * s, c + y * y * (1 - c), y * z * (1 - c) - x * s],
                     [z * x * (1 - c) - y * s, z * y * (1 - c) + x * s, c + z * z * (1 - c)]])


def towards(a, b):
    """The shortest turn from one way to another."""
    a, b = unit(np.asarray(a, float)), unit(np.asarray(b, float))
    axis = np.cross(a, b)
    if np.linalg.norm(axis) < 1e-6:
        return np.eye(3)
    return about(axis, np.degrees(np.arctan2(np.linalg.norm(axis), a @ b)))


def normals(v, t):
    flat = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    n = np.zeros_like(v)
    for k in range(3):
        np.add.at(n, t[:, k], flat)
    return unit(n)


def grid(rows, columns, closed=False):
    """Triangles of a grid of corners, row by row."""
    out = []
    for r in range(rows - 1):
        for c in range(columns if closed else columns - 1):
            a, b = r * columns + c, r * columns + (c + 1) % columns
            out += [[a, b, b + columns], [a, b + columns, a + columns]]
    return np.array(out)


# ---- The one sheet: cloth with its folds, hair and faces. Painted here, 256 pixels for each.

class Paint:
    def __init__(self, k):
        self.rng, self.n = k.rng, SIDE // 4
        y, x = np.mgrid[0:self.n, 0:self.n] / self.n
        self.x, self.y = x, y

    def noise(self, across, down, seed_steps=1):
        """From -1 to 1, in lumps, which goes on at its left and right edge."""
        out = 0
        for step in range(seed_steps):
            a, d = across * 2**step, down * 2**step
            raw = self.rng.standard_normal((d + 3, a))
            u, v = self.x * a, self.y * d
            i, j = np.floor(u).astype(int), np.floor(v).astype(int)
            fu, fv = u - i, v - j
            fu, fv = fu * fu * (3 - 2 * fu), fv * fv * (3 - 2 * fv)
            at = lambda q, p: raw[q % (d + 3), p % a]
            out = out + ((at(j, i) * (1 - fu) + at(j, i + 1) * fu) * (1 - fv) + (at(j + 1, i) * (1 - fu) + at(j + 1, i + 1) * fu) * fv) / 1.7**step
        return out / 1.6

    def folds(self, lean, strong=1.0):
        """Light on cloth that hangs: long soft folds, which lean, and small ones between them."""
        bent = self.x + lean * self.y + 0.06 * self.noise(5, 4)
        a = np.sin(2 * np.pi * (5 * bent + 0.35 * self.noise(4, 3)))
        ridge = 1 - np.abs(self.noise(7, 5, 2)) * 1.6
        across = 1 - np.abs(self.noise(4, 11)) * 1.7
        light = 1 + strong * (0.07 * a * smooth(0.1, 0.8, self.y) + 0.07 * ridge + 0.08 * across - 0.07)
        weave = 1 + 0.035 * self.rng.standard_normal((self.n, self.n))
        return np.clip(light * weave, 0.45, 1.5)[..., None] * np.ones(3) * 0.2

    def line(self, away, wide):
        return np.clip(1 - np.abs(away) / wide, 0, 1)

    def seams(self, c, *heights):
        for y in heights:
            c = c * (1 - 0.35 * self.line(self.y - y, 0.008))[..., None]
        return c

    def shirt(self, kind):
        """All the way round a chest: its front is in the middle, its collar on top."""
        x, y = self.x, self.y
        c = self.seams(self.folds(0.10), 0.955)
        front = np.abs(x - 0.5)
        white = np.array((1.0, 0.98, 0.93))
        if kind == "print":
            # A made-up sign: a ring with a mountain in it, and a bar for words.
            r = np.hypot((x - 0.5) * 1.0, (y - 0.40) * 0.62)
            sign = (np.abs(r - 0.070) < 0.010) | ((r < 0.055) & (y - 0.36 > 1.3 * np.abs(x - 0.49) + 0.0)) | ((np.abs(y - 0.57) < 0.018) & (front < 0.075) & (np.sin(x * 420) > -0.5))
            c = np.where(sign[..., None], 0.36 * white * c / 0.2 * 0.95, c)
        if kind == "stripes":
            c = c * np.where((np.modf(y * 15)[0] < 0.42)[..., None], np.array((0.22, 0.27, 0.42)), white * 1.75)
        if kind == "check":
            a, b = np.modf(x * 26)[0] < 0.5, np.modf(y * 15)[0] < 0.5
            thin = (np.modf(x * 26 + 0.25)[0] < 0.08) | (np.modf(y * 15 + 0.25)[0] < 0.08)
            c = c * (1.5 - 0.42 * a - 0.42 * b)[..., None] * np.where(thin[..., None], np.array((1.3, 1.2, 0.9)), 1)
        if kind in ("check", "polo"):
            low = 1.0 if kind == "check" else 0.30
            c = c * (1 - 0.30 * self.line(front - 0.012, 0.004) * (y < low))[..., None]
            button = (np.hypot(x - 0.5, (np.modf(y * 8)[0] - 0.5) / 8 * 0.6) < 0.0045) & (y < low)
            c = np.where(button[..., None], 0.3, c)
        if kind == "flowers":
            for _ in range(170):
                u, v, r = self.rng.uniform(0, 1), self.rng.uniform(0, 1), self.rng.uniform(0.010, 0.022)
                q = np.hypot((x - u + 0.5) % 1 - 0.5, (y - v) * 0.8)
                c = np.where((q < r)[..., None], np.array(((1.6, 1.45, 1.2), (1.9, 0.8, 0.7), (0.6, 0.9, 0.5))[self.rng.integers(3)]) * 0.2, c)
        if kind == "vest":
            # Bands that throw light back, as marshals have them, and a zip.
            band = (np.abs(y - 0.62) < 0.032) | (np.abs(y - 0.78) < 0.032) | ((np.abs(front - 0.115) < 0.020) & (y < 0.62))
            edge = (np.abs(y - 0.62) < 0.045) | (np.abs(y - 0.78) < 0.045) | ((np.abs(front - 0.115) < 0.029) & (y < 0.62))
            c = np.where(edge[..., None], c * np.array((1.0, 2.3, 1.2)), c)
            c = np.where(band[..., None], c * np.array((1.35, 3.6, 12.0)), c)
            c = c * (1 - 0.4 * self.line(x - 0.5, 0.006))[..., None]
        if kind == "team":
            # A pale yoke with a dark edge, a belt, a zip, and two patches of brands that nobody has.
            c = np.where((y < 0.20 + 0.10 * front)[..., None], c * white * 2.2, c)
            c = np.where((np.abs(y - 0.215 - 0.10 * front) < 0.012)[..., None], c * 0.3, c)
            c = np.where((np.abs(y - 0.90) < 0.022)[..., None], c * 0.45, c)
            for u, wide in ((0.43, 0.035), (0.575, 0.028)):
                c = np.where(((np.abs(x - u) < wide) & (np.abs(y - 0.33) < 0.022))[..., None], np.array((0.34, 0.33, 0.30)) * np.where(np.sin(x * 700) > 0, 1, 0.45)[..., None], c)
            c = np.where(((np.abs((x + 0.5) % 1 - 0.5) < 0.13) & (np.abs(y - 0.34) < 0.035))[..., None], np.array((0.34, 0.33, 0.30)) * np.where((np.sin(x * 210) > -0.4), 1, 0.35)[..., None], c)
            c = c * (1 - 0.4 * self.line(x - 0.5, 0.005))[..., None]
        return c

    def trousers(self, kind):
        """Round one leg, from the waist to the foot."""
        c = self.folds(0.25, 1.15)
        knee = np.exp(-(((self.y - 0.55) / 0.10) ** 2))
        c = c * (1 + 0.10 * knee * np.sin(2 * np.pi * (9 * self.y + 2.0 * np.abs(self.x - 0.5))))[..., None]
        if kind == "denim":
            worn = smooth(0.25, 0.0, np.abs(self.x - 0.5)) * (0.5 + 0.5 * knee + 0.4 * smooth(0.5, 0.2, self.y))
            c = c * (0.80 + 0.55 * worn + 0.10 * self.noise(24, 24, 2))[..., None]
            c = c * (1 + 0.10 * self.rng.standard_normal((self.n, self.n)))[..., None]
        return self.seams(c * (1 - 0.25 * self.line((self.x + 0.25) % 0.5 - 0.0, 0.007))[..., None], 0.975)

    def hair(self):
        strand = self.noise(60, 3, 2) * 0.35 + self.noise(22, 2) * 0.35
        return np.clip(1 + strand, 0.35, 1.9)[..., None] * np.ones(3) * 0.2

    def face(self, kind):
        """Eyes are at 0.36 and 0.64 across and 0.42 down, the mouth at 0.70 and the chin at 0.88. The skin's own colour comes from its corners."""
        x, y = np.abs(self.x - 0.5), self.y
        own = np.ones((self.n, self.n, 3)) * (1 + 0.03 * self.noise(9, 9, 3))[..., None]
        shade = lambda at, much, tone=(1, 1, 1): own * (1 - np.clip(at, 0, 1)[..., None] * much * np.array(tone))
        lump = lambda u, v, wide, high: np.exp(-(((x - u) / wide) ** 2) - ((y - v) / high) ** 2)
        old, woman = kind == "face_old", kind == "face_woman"
        own = shade(lump(0.14, 0.405, 0.085, 0.050), 0.26, (0.8, 1, 1))               # the hollow of the eye
        own = shade(lump(0.21, 0.60, 0.07, 0.07), 0.10, (0.1, 1, 1))                   # a red cheek
        own = shade(lump(0.0, 0.612, 0.050, 0.014), 0.40, (0.8, 1, 1))                 # below the nose
        own = shade(lump(0.05, 0.50, 0.018, 0.07), 0.10)
        brow = np.clip(1 - np.abs(y - (0.335 + 0.5 * (x - 0.14) ** 2 * 6 - 0.02 * woman)) / (0.011 if woman else 0.017), 0, 1) * smooth(0.055, 0.075, x) * smooth(0.235, 0.205, x)
        own = shade(brow, 0.62 if not old else 0.30)
        eye = np.hypot((x - 0.14) / 0.052, (y - 0.42) / 0.017)
        own = np.where((eye < 1)[..., None], np.array((0.95, 0.98, 1.0)) * 0.85, own)
        iris = np.hypot(x - 0.14, (y - 0.418) * 0.95)
        own = np.where(((iris < 0.021) & (eye < 1.05))[..., None], np.array((0.13, 0.10, 0.08)), own)
        lid = np.clip(1 - np.abs(y - (0.42 - 0.019 * np.sqrt(np.clip(1 - ((x - 0.14) / 0.056) ** 2, 0, 1)))) / 0.008, 0, 1) * (np.abs(x - 0.14) < 0.056)
        own = shade(lid, 0.75 if woman else 0.6)
        own = shade(lump(0.14, 0.452, 0.05, 0.012), 0.12 + 0.12 * old)
        lips = np.clip(1 - np.hypot(x / 0.090, (y - 0.70) / (0.026 if woman else 0.020)), 0, 1)
        own = shade(np.minimum(lips * 3, 1), 0.42 if woman else 0.24, (0.35, 1, 0.95))
        own = shade(np.clip(1 - np.abs(y - 0.70 - 0.05 * x**2 * 8) / 0.006, 0, 1) * (x < 0.088), 0.55)
        own = shade(lump(0.0, 0.745, 0.06, 0.012), 0.14)
        if old:
            for line in (np.abs(x - 0.075 - 0.45 * (y - 0.57)) + 9 * np.clip(np.abs(y - 0.64) - 0.07, 0, 1), np.abs(y - 0.20) + 9 * np.clip(x - 0.16, 0, 1), np.abs(y - 0.25) + 9 * np.clip(x - 0.18, 0, 1)):
                own = shade(np.clip(1 - line / 0.010, 0, 1), 0.22)
        beard = smooth(0.565, 0.64, y + 0.35 * np.clip(x - 0.12, 0, 1) * 1.2) * smooth(0.0, 0.03, np.hypot(x / 0.105, (y - 0.70) / 0.036) - 1)
        if kind == "face_beard":
            own = shade(beard * (0.90 + 0.2 * self.noise(50, 40)), 0.80)
        if kind == "face_man":
            own = shade(beard, 0.16, (1, 0.85, 0.65))
        return own * 0.2

    def sheet(self):
        whole = np.zeros((SIDE, SIDE, 3))
        for name, (across, down) in AREAS.items():
            if name.startswith("face"):
                one = self.face(name)
            elif name == "hair":
                one = self.hair()
            elif name == "plain":
                one = np.ones((self.n, self.n, 3)) * 0.2 * (1 + 0.02 * self.noise(20, 20, 2))[..., None]
            elif name in ("denim", "chino"):
                one = self.trousers(name)
            else:
                one = self.shirt(name)
            whole[down * self.n : (down + 1) * self.n, across * self.n : (across + 1) * self.n] = one
        return coded(np.clip(whole, 0, 1))


def on_sheet(area, uv):
    """From 0 to 1 within an area to the whole sheet, away from its edges, so that no other one shines in from afar."""
    return (np.array(AREAS[area]) + 0.02 + 0.96 * np.clip(uv, 0, 1)) / 4


# ---- MakeHuman's data

class Human:
    def __init__(self, k):
        self.k, self.targets = k, {}
        places, faces, group = [], {}, None
        for line in k.scans.file("makehuman", "base.obj").read_text().splitlines():
            word = line.split()
            if not word:
                continue
            if word[0] == "v":
                places.append([float(x) for x in word[1:4]])
            elif word[0] == "g":
                group = word[1]
            elif word[0] == "f":
                f = [int(x.split("/")[0]) - 1 for x in word[1:]]
                faces.setdefault(group, []).extend([f[0], f[i], f[i + 1]] for i in range(1, len(f) - 1))
        self.base = np.array(places)
        self.skin = np.array(faces["body"])
        self.eyes = np.array(faces["helper-l-eye"] + faces["helper-r-eye"])
        bones = json.loads(k.scans.file("makehuman", "default.mhskel").read_text())
        weights = json.loads(k.scans.file("makehuman", "default_weights.mhw").read_text())["weights"]
        self.bones = list(bones["bones"])
        self.parent = {name: one["parent"] for name, one in bones["bones"].items()}
        self.head_at = {name: bones["joints"][one["head"]] for name, one in bones["bones"].items()}
        self.tail_at = {name: bones["joints"][one["tail"]] for name, one in bones["bones"].items()}
        self.weights = np.zeros((len(self.base), len(self.bones)))
        for i, name in enumerate(self.bones):
            for at, much in weights.get(name, []):
                self.weights[int(at), i] = much
        # A corner without a bone goes with the head: only teeth and lashes, which nobody sees.
        self.weights[self.weights.sum(1) < 1e-6, self.bones.index("head")] = 1
        self.weights /= self.weights.sum(1, keepdims=True)
        self.order = []
        while len(self.order) < len(self.bones):
            self.order += [b for b in self.bones if b not in self.order and (self.parent[b] is None or self.parent[b] in self.order)]

    def below(self, bone):
        """That bone and all that hang on it."""
        out = [bone]
        for b in self.order:
            if self.parent[b] in out:
                out.append(b)
        return [self.bones.index(b) for b in out]

    def target(self, name):
        if name not in self.targets:
            rows = [line.split() for line in self.k.scans.file("makehuman", f"{name}.target").read_text().splitlines() if line and line[0] != "#"]
            whole = np.zeros_like(self.base)
            whole[[int(row[0]) for row in rows]] = [[float(x) for x in row[1:4]] for row in rows]
            self.targets[name] = whole
        return self.targets[name]

    def body(self, man, age, origin, muscle, weight, tall):
        """`age` is 0 for about 20 and 1 for about 85. `origin` are shares of the three groups of targets that MakeHuman has. The rest is 0.5 on average."""
        v, sex = self.base.copy(), "male" if man else "female"
        halves = lambda x: ((("min", max(0, 1 - 2 * x)), ("average", 1 - abs(2 * x - 1)), ("max", max(0, 2 * x - 1))))
        for years, share in (("young", 1 - age), ("old", age)):
            for name, part in zip(("caucasian", "african", "asian"), origin):
                if share * part > 0:
                    v += share * part * self.target(f"{name}-{sex}-{years}")
            for m, a in halves(muscle):
                for w, b in halves(weight):
                    if share * a * b > 0 and (m, w) != ("average", "average"):
                        v += share * a * b * self.target(f"universal-{sex}-{years}-{m}muscle-{w}weight")
        v = np.column_stack([v[:, 0], -v[:, 2], v[:, 1]]) * 0.1
        high = v[self.skin.ravel(), 2]
        return v * tall / (high.max() - high.min())


# ---- One figure: its body, what it wears, its pose

class Part:
    """A surface with what thinning needs. `role` says which of the figure's colours it has."""

    def __init__(self, v, t, uv, role, share, n=None):
        self.v, self.t, self.uv, self.role, self.share = np.asarray(v, float), np.asarray(t, int), np.asarray(uv, float), role, share
        self.n = normals(self.v, self.t) if n is None else n


class Figure:
    def __init__(self, human, spec):
        self.h, self.s, self.parts = human, spec, []
        self.rng = np.random.default_rng(spec["seed"])
        self.rest = human.body(spec["man"], spec["age"], spec["origin"], spec["muscle"], spec["weight"], spec["tall"])
        self.joint = {b: self.rest[human.head_at[b]].mean(0) for b in human.bones}
        self.tail = {b: self.rest[human.tail_at[b]].mean(0) for b in human.bones}
        self.normal = normals(self.rest, np.concatenate([human.skin, human.eyes]))
        self.measure()
        self.turn()
        self.dress()

    # ---- Where on the body a corner is

    def measure(self):
        h, j, v = self.h, self.joint, self.rest
        self.w_arm, self.w_leg, self.arm, self.leg = {}, {}, np.zeros(len(v)), np.zeros(len(v))
        for side in "LR":
            w = h.weights[:, h.below(f"upperarm01.{side}")].sum(1)
            a, b, c = (j[f"{one}.{side}"] for one in ("upperarm01", "lowerarm01", "wrist"))
            u = np.clip(((v - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1) + np.clip(((v - b) @ (c - b)) / ((c - b) @ (c - b)), 0, 1.6)
            self.arm = np.where(w > 0.15, u, self.arm)
            self.w_arm[side] = w
            w = h.weights[:, h.below(f"upperleg01.{side}")].sum(1)
            a, b, c = (j[f"{one}.{side}"] for one in ("upperleg01", "lowerleg01", "foot"))
            u = np.clip(((v - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1) + np.clip(((v - b) @ (c - b)) / ((c - b) @ (c - b)), 0, 1.5)
            self.leg = np.where(w > 0.15, u, self.leg)
            self.w_leg[side] = w
        self.arms, self.legs = self.w_arm["L"] + self.w_arm["R"], self.w_leg["L"] + self.w_leg["R"]
        self.w_head = h.weights[:, h.below("head")].sum(1)
        skin = np.unique(h.skin)
        self.is_skin = np.zeros(len(v), bool)
        self.is_skin[skin] = True
        self.eye_z = (j["eye.L"][2] + j["eye.R"][2]) / 2
        self.eye_x = abs(j["eye.L"][0])
        head = v[self.is_skin & (self.w_head > 0.6)]
        self.crown, self.back, self.brow = head[:, 2].max(), head[:, 1].max(), head[np.abs(head[:, 2] - self.eye_z - 0.03) < 0.01][:, 1].min()
        self.head_y = 0.5 * (self.back + self.brow)
        self.hip_z, self.neck_z = j["upperleg01.L"][2], j["neck01"][2]
        self.waist_z = self.hip_z + 0.36 * (j["spine01"][2] - self.hip_z)

    # ---- Its pose

    def turn(self):
        """A turn for each bone, from the root on. Ways are those of the body: x to its left, -y ahead, z up."""
        h, pose = self.h, self.s["pose"]
        own = {b: np.eye(3) for b in h.bones}
        lean, bend, twist, tilt = pose.get("lean", 0), pose.get("bend", 0), pose.get("twist", 0), pose.get("tilt", 0)
        for b in ("spine05", "spine04", "spine03", "spine02", "spine01"):
            own[b] = about((0, 0, 1), twist / 5) @ about((0, 1, 0), tilt / 5) @ about((1, 0, 0), bend / 5)
        look = pose.get("look", (0, 0, 0))  # to its left, down, to the side
        for b in ("neck01", "neck02", "head"):
            own[b] = about((0, 0, 1), look[0] / 3) @ about((1, 0, 0), look[1] / 3) @ about((0, 1, 0), look[2] / 3)
        world = {None: np.eye(3)}
        ways = {}
        for side, sign in (("L", 1), ("R", -1)):
            arm, leg = pose[f"arm{side}"], pose[f"leg{side}"]
            j = lambda one: self.joint[f"{one}.{side}"]
            flip = np.array([sign, 1, 1])
            if not isinstance(arm[0], str):
                ways[f"upperarm01.{side}"] = (j("lowerarm01") - j("upperarm01"), arm[0] * flip, "chest")
                ways[f"lowerarm01.{side}"] = (j("wrist") - j("lowerarm01"), arm[1] * flip, "chest")
            ways[f"upperleg01.{side}"] = (j("lowerleg01") - j("upperleg01"), leg[0] * flip, "root")
            ways[f"lowerleg01.{side}"] = (j("foot") - j("lowerleg01"), leg[1] * flip, "root")
            lifted = 0.3 if isinstance(arm[0], str) else max(0, arm[0][2] / np.linalg.norm(arm[0]) + 0.1)
            own[f"clavicle.{side}"] = about((0, 1, 0), -sign * (6 + 22 * lifted))
            curl = arm[2] if len(arm) > 2 else 25
            for finger in range(2, 6):
                for piece in (1, 2, 3):
                    own[f"finger{finger}-{piece}.{side}"] = ("curl", curl * (1 if piece < 3 else 0.7))
        self.turns, self.at = {}, {}
        # The arms come last, since a hand may lie on a knee or at the brow.
        arms = {h.bones[i] for side in "LR" for i in h.below(f"upperarm01.{side}")}
        for b in sorted(h.order, key=lambda b: b in arms):
            mother = h.parent[b]
            self.at[b] = self.joint[b] if mother is None else self.at[mother] + self.turns[mother] @ (self.joint[b] - self.joint[mother])
            if b in ("upperarm01.L", "upperarm01.R") and isinstance(pose[f"arm{b[-1]}"][0], str):
                ways.update(self.reach(b[-1], *pose[f"arm{b[-1]}"][:2]))
            up = self.turns.get(h.parent[b], about((1, 0, 0), lean))
            if b in ways:
                was, to, of = ways[b]
                frame = self.turns["spine01"] @ about((1, 0, 0), -5) if of == "chest" else np.eye(3)
                self.turns[b] = towards(up @ was, frame @ to) @ up
            elif b.startswith("foot."):
                # Flat on the ground, with the toes a little outside.
                side = b[-1]
                out = pose[f"leg{side}"][2] if len(pose[f"leg{side}"]) > 2 else 12
                sign = 1 if side == "L" else -1
                was = self.tail[b] - self.joint[b]
                yaw = np.degrees(np.arctan2(was[0], -was[1]))
                self.turns[b] = about((0, 0, 1), sign * out - yaw)
            elif isinstance(own[b], tuple):
                along = up @ (self.tail[b] - self.joint[b])
                side = b[-1]
                palm = up @ np.cross(self.joint[f"finger5-1.{side}"] - self.joint[f"finger2-1.{side}"], self.tail[f"finger3-1.{side}"] - self.joint[f"finger3-1.{side}"])
                palm = palm if side == "L" else -palm
                self.turns[b] = about(np.cross(along, palm), own[b][1]) @ up
            else:
                self.turns[b] = up @ own[b]
        self.R = np.stack([self.turns[b] for b in h.bones])
        self.T = np.stack([self.at[b] - self.turns[b] @ self.joint[b] for b in h.bones])

    def reach(self, side, what, by):
        """The ways of an arm whose wrist is at a place: so far from a knee, an eye or the breastbone. The elbow is outside and below."""
        sign, j = 1 if side == "L" else -1, self.joint
        by = np.array(by) * (sign, 1, 1)
        if what == "knee":
            place = self.at[f"lowerleg01.{side}"] + by
        else:
            bone, eye = ("head", j[f"eye.{side}"] - j["head"]) if what == "eye" else ("spine01", np.array((0, -0.10, 0)))
            place = self.at[bone] + self.turns[bone] @ (eye + by)
        a, b, c = (j[f"{one}.{side}"] for one in ("upperarm01", "lowerarm01", "wrist"))
        upper, lower, start = np.linalg.norm(b - a), np.linalg.norm(c - b), self.at[f"upperarm01.{side}"]
        far = np.clip(np.linalg.norm(place - start), 0.3 * upper, 0.985 * (upper + lower))
        along = unit(place - start)
        out = np.array((0.75 * sign, 0.25, -0.75))
        out = unit(out - along * (out @ along))
        share = (upper**2 + far**2 - lower**2) / (2 * upper * far)
        elbow = upper * (share * along + np.sqrt(max(0, 1 - share**2)) * out)
        return {f"upperarm01.{side}": (b - a, elbow, "world"), f"lowerarm01.{side}": (c - b, far * along - elbow, "world")}

    def posed(self, v, weights):
        R = np.einsum("ib,bjk->ijk", weights, self.R)
        return np.einsum("ijk,ik->ij", R, v) + weights @ self.T

    def hand(self, side):
        """The middle of a palm, the way of its fingers, and the way that it looks."""
        a, b, c = (self.at[f"{one}.{side}"] for one in ("wrist", "finger3-1", "finger5-1"))
        along = unit(b - a)
        palm = unit(np.cross(c - self.at[f"finger2-1.{side}"], along)) * (1 if side == "L" else -1)
        return a + 0.85 * (b - a), along, palm

    # ---- Clothes, from the body's own surface

    def cut(self, field, t=None):
        """What of the skin has a field above 0, cut exactly there. Each corner is a mix of two of the body."""
        t = self.h.skin if t is None else t
        inside = field[t] > 0
        whole = t[inside.all(1)]
        corners, known, out = [], {}, []

        def corner(a, b):
            key = (min(a, b), max(a, b))
            if key not in known:
                known[key] = len(corners)
                share = 0.0 if a == b else field[key[0]] / (field[key[0]] - field[key[1]])
                corners.append((*key, share))
            return known[key]

        for one in whole:
            out.append([corner(a, a) for a in one])
        some = inside.any(1) & ~inside.all(1)
        for one, is_in in zip(t[some], inside[some]):
            ring = []
            for i in range(3):
                a, b = one[i], one[(i + 1) % 3]
                if is_in[i]:
                    ring.append(corner(a, a))
                if is_in[i] != is_in[(i + 1) % 3]:
                    ring.append(corner(a, b))
            out += [[ring[0], ring[i], ring[i + 1]] for i in range(1, len(ring) - 1)]
        c = np.array(corners)
        a, b, share = c[:, 0].astype(int), c[:, 1].astype(int), c[:, 2:3]
        return np.array(out), lambda values: values[a] * (1 - share if values.ndim > 1 else 1 - share[:, 0]) + values[b] * (share if values.ndim > 1 else share[:, 0])

    @staticmethod
    def even(v, t, times, keep=0.0):
        """Smoother, corner by corner between its neighbours. The edge stays."""
        edges = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
        one, count = np.unique(np.sort(edges, 1), axis=0, return_counts=True)
        rim = np.zeros(len(v), bool)
        rim[one[count == 1].ravel()] = True
        many = np.bincount(one.ravel(), minlength=len(v)).astype(float)
        first = v
        for _ in range(times):
            total = np.zeros_like(v)
            np.add.at(total, one[:, 0], v[one[:, 1]])
            np.add.at(total, one[:, 1], v[one[:, 0]])
            v = np.where(rim[:, None], v, 0.4 * v + 0.6 * total / np.maximum(many, 1)[:, None])
            v = v * (1 - keep) + first * keep
        return v

    @staticmethod
    def hang(v, middle, fall, much, zones=40):
        """Cloth falls straight from what is widest above it, and narrows only by `fall` for each m."""
        x, y = v[:, 0] - middle[0], v[:, 1] - middle[1]
        q, r = np.arctan2(x, -y), np.hypot(x, y)
        top = v[:, 2].max()
        i, j = ((q / (2 * np.pi) + 0.5) * zones).astype(int) % zones, ((top - v[:, 2]) / 0.02).astype(int)
        far = np.zeros((j.max() + 1, zones))
        np.maximum.at(far, (j, i), r)
        far = np.maximum(far, 0.5 * (np.roll(far, 1, 1) + np.roll(far, -1, 1)))
        for row in range(1, len(far)):
            far[row] = np.maximum(far[row], far[row - 1] - fall * 0.02)
        f = (q / (2 * np.pi) + 0.5) * zones - 0.5
        a = np.floor(f).astype(int)
        wide = far[j, a % zones] * (1 - f + a) + far[j, (a + 1) % zones] * (f - a)
        new = r + np.maximum(wide - r, 0) * much
        out = v.copy()
        out[:, 0], out[:, 1] = middle[0] + x * new / np.maximum(r, 1e-6), middle[1] + y * new / np.maximum(r, 1e-6)
        return out

    def crumple(self, v, n, much):
        """Folds that show in the light, after the pose."""
        out = np.zeros(len(v))
        for _ in range(7):
            way = unit(self.rng.standard_normal(3) * (1, 1, 0.55))
            out += np.sin(v @ way * self.rng.uniform(45, 110) + 1.6 * np.sin(v @ unit(self.rng.standard_normal(3)) * 23) + self.rng.uniform(0, 6))
        return v + n * (much * out / 2.6)[:, None]

    def wear(self, field, area, role, share, off, uv, hang=None, soft=4, folds=0.003):
        """A piece of clothing where `field` is above 0. `off` is how far it is from the skin."""
        t, mix = self.cut(field)
        v = mix(self.rest) + unit(mix(self.normal)) * (mix(off) if np.ndim(off) else off)[..., None] if np.ndim(off) else mix(self.rest) + unit(mix(self.normal)) * off
        v = self.even(v, t, soft)
        if hang:
            v = hang(v, mix)
        w = mix(self.h.weights)
        places = uv(v, mix)
        v = self.posed(v, w)
        n = normals(v, t)
        v = self.crumple(v, n, folds)
        self.add(v, t, places, area, role, share)

    def add(self, v, t, uv, area, role, share):
        """`uv` goes round from 0 to 1, or is one for each corner of a triangle already."""
        uv = np.asarray(uv, float)
        if uv.ndim == 2:
            uv = uv[t]
            # A triangle across the back's seam.
            wide = uv[..., 0].max(1) - uv[..., 0].min(1) > 0.5
            uv[wide, :, 0] = np.where(uv[wide, :, 0] < 0.5, 1.0, uv[wide, :, 0])
        # Only the corners that it needs, each with its light from all around it.
        used, back = np.unique(t, return_inverse=True)
        self.parts.append(Part(v[used], back.reshape(-1, 3), on_sheet(area, uv), role, share))

    def dress(self):
        s, v, j = self.s, self.rest, self.joint
        never, bare = np.full(len(v), -1.0), np.full(len(v), -1.0)
        self.fields = []
        chest_y = j["spine02"][1] - 0.02
        limb = lambda u, limit, long: (limit - u) * long
        round_chest = lambda p, mix: np.column_stack([np.arctan2(p[:, 0], -(p[:, 1] - chest_y)) / (2 * np.pi) + 0.5, (self.neck_z + 0.04 - p[:, 2]) / (self.neck_z + 0.04 - self.hip_z + 0.06)])

        def sleeve_uv(p, mix):
            """An arm has the cloth's plain edge."""
            uv = round_chest(p, mix)
            arm = mix(self.arms)
            side = np.where(p[:, 0] > 0, 0.80, 0.20)
            u = side + 0.10 * np.sin(np.arctan2(p[:, 1] - chest_y, p[:, 2] - self.neck_z) * 2)
            uv[:, 0] = np.where(arm > 0.45, u, uv[:, 0])
            uv[:, 1] = np.where(arm > 0.45, 0.42 + 0.17 * np.clip(mix(self.arm), 0, 2), uv[:, 1])
            return uv

        def leg_uv(p, mix):
            left = p[:, 0] > 0
            x = np.where(left, 1, -1) * p[:, 0] - (0.5 * (j["upperleg01.L"][0] + np.abs(p[:, 0]).clip(0, 0.2)))
            q = np.arctan2(p[:, 0] - np.where(left, 1, -1) * np.interp(p[:, 2], [j["foot.L"][2], j["lowerleg01.L"][2], self.hip_z], [j["foot.L"][0], j["lowerleg01.L"][0], j["upperleg01.L"][0]]), -(p[:, 1] - j["upperleg01.L"][1]))
            return np.column_stack([q / (2 * np.pi) + 0.5, np.clip((self.waist_z + 0.05 - p[:, 2]) / (self.waist_z + 0.05 - j["foot.L"][2]), 0, 1)])

        # How far below the neck a collar is, less at the back.
        neck = self.neck_z + s.get("collar", 0.0) + 0.25 * (v[:, 1] - j["neck01"][1]) - v[:, 2]
        neck = np.where(self.arms > 0.3, 1, np.minimum(neck, 0.3 - 0.6 * self.w_head))
        top, low = s.get("top"), s.get("low")
        if s.get("overall"):
            sleeve = np.where(self.arms > 0.15, limb(self.arm, 1.90, 0.25), 1)
            legs = np.where(self.legs > 0.15, limb(self.leg, 1.93, 0.4), 1)
            field = np.minimum(np.minimum(sleeve, legs), neck + 0.02)
            upper, lower = np.minimum(field, v[:, 2] - self.waist_z + 0.02), np.minimum(field, self.waist_z + 0.02 - v[:, 2])
            upper = np.where(self.legs > 0.6, -1, upper)
            top_area = s["overall"]
            self.fields += [upper, lower]
            self.wear(upper, top_area, "top", 1.0, 0.018, sleeve_uv, lambda p, mix: self.fall(p, mix, 0.25, 0.8), 6, 0.006)
            self.wear(lower, "chino", "overall_low", 0.8, 0.018, leg_uv, lambda p, mix: self.fall_legs(p, mix, 0.05, 0.8), 6, 0.006)
        if top:
            area, sleeves, hem = top
            z = self.hip_z + (max(hem, 0.05) if s["sits"] else hem)
            sleeve = np.where(self.arms > 0.15, limb(self.arm, sleeves, 0.27), 1) if sleeves > 0 else np.where(self.arms > 0.15, 0.10 - self.arms, 1) - 0.35 * self.arms
            field = np.minimum(np.minimum(sleeve, neck), v[:, 2] - z)
            field = np.where((self.legs > 0.75) & (v[:, 2] < z + 0.02), -1, field)
            self.fields.append(field)
            loose = s.get("loose", 0.013)
            self.wear(field, area, "top", 1.0, loose, sleeve_uv, lambda p, mix: self.fall(p, mix, s.get("fall", 0.35), 0.9), 5, 0.004)
        if low:
            area, length = low
            legs = np.where(self.legs > 0.15, limb(self.leg, length, 0.42), 1)
            field = np.minimum(legs, self.waist_z - v[:, 2])
            field = np.where(self.arms > 0.2, -1, field)
            self.fields.append(field)
            if top:
                # Not below the shirt, where it would come through.
                field = np.minimum(field, 0.035 - self.fields[0])
            wide = 0.010 if area == "denim" else 0.015
            wide = np.where(self.fields[0] > 0, 0.004, wide) if top else wide
            self.wear(field, area, "low", 0.8, wide, leg_uv, lambda p, mix: self.fall_legs(p, mix, 0.03 if length < 1.2 else 0.11 if area == "denim" else 0.06, 0.9), 4, 0.003)
        if s.get("skirt"):
            self.skirt(*s["skirt"])
        # Shoes or sandals.
        if s.get("shoes", True):
            foot = np.where(self.legs > 0.5, self.leg, 0)
            field = (foot - (1.93 if not s.get("overall") else 1.90)) * 0.4
            field = np.where(self.legs > 0.5, field, -1)
            self.fields.append(field + 0.022)
            t, mix = self.cut(field)
            p = self.even(mix(v) + unit(mix(self.normal)) * 0.014, t, 45)
            p += normals(p, t) * 0.010
            floor = v[self.is_skin][:, 2].min()
            p[:, 2] = np.where(p[:, 2] < floor + 0.022, floor - 0.012, p[:, 2])
            p = self.posed(p, mix(self.h.weights))
            self.add(p, t, np.column_stack([np.full(len(p), 0.5), np.full(len(p), 0.5)]), "plain", "shoes", 0.25)
        self.skin(np.max(self.fields, 0) if self.fields else never)
        self.hair()
        self.things()
        self.settle()

    def fall(self, p, mix, fall, much):
        """A shirt below the chest."""
        arm = mix(self.arms)
        mine = arm < 0.12
        out = p.copy()
        out[mine] = self.hang(p[mine], (0, self.joint["spine03"][1]), fall, much)
        return out

    def fall_legs(self, p, mix, fall, much):
        out = p.copy()
        for side, sign in (("L", 1), ("R", -1)):
            mine = (p[:, 0] * sign > 0) & (p[:, 2] < self.hip_z - 0.09)
            if mine.sum() < 20:
                continue
            q = p[mine]
            a, b, c = (self.joint[f"{one}.{side}"] for one in ("upperleg01", "lowerleg01", "foot"))
            # Straightened along the leg first, so that it hangs in the leg's own direction.
            mx, my = (np.interp(q[:, 2], [c[2], b[2], a[2]], [c[i], b[i], a[i]]) for i in (0, 1))
            flat = np.column_stack([q[:, 0] - mx, q[:, 1] - my, q[:, 2]])
            flat = self.hang(flat, (0, 0), fall, much, 24)
            out[mine] = np.column_stack([flat[:, 0] + mx, flat[:, 1] + my, q[:, 2]])
        return out

    def skirt(self, area, long, flare):
        """A tube from the waist on, round both legs. `long` is how far below the hip it ends, in m."""
        v = self.rest[self.is_skin & (self.arms < 0.1)]
        own = self.h.weights[self.is_skin & (self.arms < 0.1)]
        rows, columns = 22, 44
        z = np.linspace(self.waist_z + 0.02, self.hip_z - long, rows)
        middle = np.array([0, self.joint["spine05"][1] - 0.01])
        q = np.arange(columns) / columns * 2 * np.pi
        far = np.zeros((rows, columns))
        ways = np.column_stack([np.sin(q), -np.cos(q)])
        for i, at in enumerate(z):
            near = v[np.abs(v[:, 2] - at) < 0.02][:, :2] - middle
            # The hull of what is there: as far as anything reaches in that direction.
            far[i] = (near @ ways.T).max(0) + 0.012
            if i:
                far[i] = np.maximum(far[i], far[i - 1] + flare * (z[i - 1] - z[i]))
        wave = 1 + 0.035 * np.sin(9 * q + 1)[None] * np.linspace(0, 1, rows)[:, None]
        far = far * wave
        p = np.stack([middle[0] + far * ways[:, 0], middle[1] + far * ways[:, 1], np.repeat(z[:, None], columns, 1)], -1).reshape(-1, 3)
        tree = KDTree(len(v))
        for i, one in enumerate(v):
            tree.insert(one, i)
        tree.balance()
        w = np.zeros((len(p), own.shape[1]))
        for i, one in enumerate(p):
            for _, at, away in tree.find_n(one, 12):
                w[i] += own[at] / (away + 0.02)
        w = (w / w.sum(1, keepdims=True)).reshape(rows, columns, -1)
        for _ in range(5):
            w = 0.4 * w + 0.3 * np.roll(w, 1, 1) + 0.3 * np.roll(w, -1, 1)
        p = self.posed(p, w.reshape(len(p), -1))
        if self.s["sits"]:
            # What would hang through the seat lies on it.
            knee = self.at["lowerleg01.L"]
            p[:, 2] = np.where(p[:, 1] > knee[1] + 0.04, np.maximum(p[:, 2], knee[2] - 0.075), p[:, 2])
        t = grid(rows, columns, True)[:, ::-1]
        uv = np.column_stack([np.tile((q / (2 * np.pi) + 0.5) % 1, rows), np.repeat(np.linspace(0.1, 0.94, rows), columns)])
        n = normals(p, t)
        self.add(self.crumple(p, n, 0.003), t, uv, area, "skirt", 0.8)
        # From below one would look through it.
        self.add(p - n * 0.012, t[:, ::-1], uv, "plain", "lining", 0.15)

    def skin(self, covered):
        """What is bare, and a little below each hem."""
        v, h = self.rest, self.h
        t = h.skin[~(covered[h.skin] > 0.022).all(1)]
        head = self.w_head[t].min(1) > 0.5
        p = self.posed(v, h.weights)
        uv = np.zeros((len(v), 2))
        # The face lies on the sheet with its eyes, mouth and chin where Paint.face has them.
        q = np.arctan2(v[:, 0], -(v[:, 1] - self.head_y))
        eye = np.arctan2(self.eye_x, -(self.joint["eye.L"][1] - self.head_y))
        chin = v[self.is_skin & (self.w_head > 0.5) & (np.abs(v[:, 0]) < 0.01) & (v[:, 1] < self.brow + 0.03)][:, 2].min()
        mouth = v[h.head_at["special04"]].mean(0)[2] if False else self.eye_z - 0.60 * (self.eye_z - chin)
        uv[:, 0] = 0.5 + 0.14 * q / eye
        uv[:, 1] = np.interp(-v[:, 2], [-self.crown, -self.eye_z, -mouth, -chin], [0.02, 0.42, 0.70, 0.90])
        front = head & (np.abs(q[t]).max(1) < 0.5 / 0.14 * eye * 0.95)
        self.add(p, t[front], uv, self.s["face"], "skin", 1.0)
        self.add(p, h.eyes, uv, self.s["face"], "skin", 0.05)
        self.add(p, t[head & ~front], np.full((len(v), 2), 0.5), "plain", "skin", 0.30)
        hand = (self.arm[t].min(1) > 1.95) & (self.arms[t].min(1) > 0.5)
        self.add(p, t[~head & hand], np.full((len(v), 2), 0.5), "plain", "skin", 0.7)
        rest = t[~head & ~hand]
        if len(rest):
            self.add(p, rest, np.full((len(v), 2), 0.5), "plain", "skin", 0.6)

    # ---- Hair, hats and glasses: all go with the head

    def on_head(self, v, t, uv, area, role, share):
        i = self.h.bones.index("head")
        self.add(v @ self.R[i].T + self.T[i], t, uv, area, role, share)

    def hair(self):
        s, v = self.s, self.rest
        style, hat = s.get("hair"), s.get("hat")
        high, front = v[:, 2] - self.eye_z, -(v[:, 1] - self.head_y)
        depth = 0.5 * (self.back - self.brow)
        ahead = front / depth  # 1 at the brow, -1 at the back
        # The line of the hair: above the brow, before the ear, and down to the nape.
        line = np.interp(ahead, [-1.0, -0.35, 0.0, 0.25, 0.55, 0.80, 1.1], [-0.075, -0.055, 0.005, 0.030, 0.060, 0.070, 0.075])
        if style == "receding":
            line = line + 0.05 * smooth(0.1, 0.7, ahead) + 0.02
        edge = 0.050 + 0.018 * ahead
        field = np.where(self.w_head > 0.5, high - line, -1)
        if hat:
            field = np.minimum(field, edge + 0.012 - high)
        about_head = lambda p: np.column_stack([np.arctan2(p[:, 0], -(p[:, 1] - self.head_y)) / (2 * np.pi) + 0.5, (self.crown + 0.03 - p[:, 2]) / 0.45])
        if style and style != "bald":
            thick = {"short": 0.012, "receding": 0.007, "crop": 0.011, "curly": 0.034, "bob": 0.020, "long": 0.018, "tail": 0.011, "bun": 0.011}[style]
            t, mix = self.cut(field)
            fade = np.clip(mix(field) / 0.03, 0.25, 1)
            rough = 1 + (0.35 if style == "curly" else 0.22) * np.sin(mix(v)[:, 0] * 95 + 2 * np.sin(mix(v)[:, 2] * 60)) * np.sin(mix(v)[:, 1] * 80 + 1)
            p = mix(v) + unit(mix(self.normal)) * (thick * fade * rough)[:, None]
            p = self.even(p, t, 3)
            self.on_head(p, t, about_head(p), "hair", "hair", 0.75)
        if style in ("bob", "long"):
            low = self.eye_z - (0.15 if style == "bob" else 0.30)
            rows, columns = 14, 30
            q = np.linspace(-1, 1, columns) * np.radians(118) + np.pi
            z = np.linspace(self.eye_z + 0.03, low, rows)
            body = v[self.is_skin & (self.arms < 0.3)]
            ways = np.column_stack([np.sin(q), -np.cos(q)])
            far = np.zeros((rows, columns))
            for i, at in enumerate(z):
                near = body[np.abs(body[:, 2] - at) < 0.018]
                near = near[np.abs(near[:, 0]) < 0.12][:, :2] - (0, self.head_y)
                far[i] = np.clip((near @ ways.T).max(0), 0.06, 0.135) + 0.013
                if i:
                    far[i] = np.maximum(far[i], far[i - 1] - 0.012)
            far *= 1 + 0.05 * np.sin(11 * q)[None] * np.linspace(0, 1, rows)[:, None] - 0.10 * np.linspace(0, 1, rows)[:, None] ** 3
            p = np.stack([far * ways[:, 0], self.head_y + far * ways[:, 1], z[:, None] + 0.012 * np.sin(17 * q)[None] * np.linspace(0, 1, rows)[:, None]], -1).reshape(-1, 3)
            t = grid(rows, columns)[:, ::-1]
            self.on_head(p, t, about_head(p), "hair", "hair", 0.4)
            self.on_head(p - normals(p, t) * 0.012, t[:, ::-1], about_head(p), "hair", "hair_in", 0.12)
        if style in ("tail", "bun"):
            root = np.array([0, self.back + 0.012, self.eye_z + 0.045])
            path = [root, root + (0, 0.035, 0.01), root + (0, 0.06, -0.06), root + (0.01, 0.055, -0.15), root + (0.015, 0.045, -0.23)] if style == "tail" else [root + (0, -0.012, 0.035), root + (0, 0.008, 0.035), root + (0, 0.030, 0.035), root + (0, 0.046, 0.035)]
            self.tube(path, [0.012, 0.024, 0.026, 0.020, 0.005] if style == "tail" else [0.022, 0.036, 0.034, 0.010], "hair", "hair", 0.15)
        if hat:
            t, mix = self.cut(np.where(self.w_head > 0.5, high - edge + 0.012 * smooth(0.2, 0.9, ahead), -1))
            p = mix(v) + unit(mix(self.normal)) * 0.020
            p = self.even(p, t, 12)
            p[:, 2] += 0.012 * smooth(0.06, 0.14, p[:, 2] - self.eye_z)
            plain = np.full((len(p), 2), 0.5)
            self.on_head(p, t, plain, "plain", "hat", 0.35)
            if hat == "cap":
                q, out = np.linspace(-1, 1, 11), np.linspace(0, 1, 4)
                rim = np.array([[0.090 * np.sin(a * 1.15), self.head_y - (depth + 0.014) * np.cos(a * 1.05) ** 0.7, self.eye_z + 0.069] for a in q])
                brim = np.concatenate([rim + np.stack([0.05 * o * q * 0, -0.075 * o * np.cos(q * 1.35) ** 0.6, -0.022 * o * np.ones(11) - 0.014 * q**2 * o], -1) for o in out])
            else:
                q = np.arange(28) / 28 * 2 * np.pi
                brim = np.concatenate([np.column_stack([(0.092 + 0.075 * o) * np.sin(q), self.head_y - (depth + 0.018 + 0.075 * o) * np.cos(q), self.eye_z + 0.058 + 0.018 * np.cos(q) - 0.022 * o**2 + 0.008 * o * np.sin(2 * q + 1)]) for o in (0, 0.5, 1)])
            t = grid(4, 11)[:, ::-1] if hat == "cap" else grid(3, 28, True)[:, ::-1]
            up = normals(brim, t)[:, 2].mean() > 0
            t = t if up else t[:, ::-1]
            plain = np.full((len(brim), 2), 0.5)
            self.on_head(brim, t, plain, "plain", "hat", 0.12)
            self.on_head(brim - (0, 0, 0.004), t[:, ::-1], plain, "plain", "hat_below", 0.10)
        if s.get("glasses"):
            for sign in (-1, 1):
                a = np.linspace(0, 2 * np.pi, 9)[:-1]
                wide, high_ = 0.028, 0.021
                x = sign * self.eye_x * 1.02 + wide * np.cos(a)
                y = np.full(8, self.joint["eye.L"][1] - 0.030) + 0.9 * (np.abs(x) - self.eye_x).clip(0) + 0.004
                p = np.column_stack([x, y, self.eye_z + high_ * np.sin(a)])
                t = np.array([[0, i, i + 1] for i in range(1, 7)])
                t = t if normals(p, t)[:, 1].mean() < 0 else t[:, ::-1]
                self.on_head(p, t, np.full((8, 2), 0.5), "plain", "glasses", 0.02)
                side = np.array([[sign * (self.eye_x + 0.028), y[0], self.eye_z + 0.012], [sign * 0.082, self.head_y - 0.01, self.eye_z + 0.006]])
                self.tube([side[0], side[1]], [0.003, 0.003], "plain", "glasses", 0.02, True, 4)

    def tube(self, path, thick, area, role, share, on_head=True, sides=9):
        path = np.asarray(path, float)
        ways = unit(np.gradient(path, axis=0))
        rows = []
        for p, way, r in zip(path, ways, thick):
            a = unit(np.cross(way, (0, 0, 1.0) if abs(way[2]) < 0.9 else (1.0, 0, 0)))
            b = np.cross(way, a)
            q = np.arange(sides) / sides * 2 * np.pi
            rows.append(p + r * (np.cos(q)[:, None] * a + np.sin(q)[:, None] * b))
        first, last = len(path) * sides, len(path) * sides + 1
        v = np.concatenate([*rows, path[:1], path[-1:]])
        end = (len(path) - 1) * sides
        t = np.concatenate([grid(len(path), sides, True), [[first, (i + 1) % sides, i] for i in range(sides)], [[last, end + i, end + (i + 1) % sides] for i in range(sides)]])
        uv = np.column_stack([np.append(np.tile(np.arange(sides) / sides, len(path)), (0.5, 0.5)), np.append(np.repeat(np.linspace(0.1, 0.9, len(path)), sides), (0.1, 0.9))])
        (self.on_head if on_head else self.add)(v, t, uv, area, role, share)

    def block(self, middle, axes, size, role, share=0.03):
        """A box in the world, by its three ways."""
        ways = np.array(axes) * (np.array(size) / 2)[:, None]
        v, t = [], []
        for i in range(3):
            for sign in (-1, 1):
                a, b, n = ways[(i + 1) % 3], ways[(i + 2) % 3], ways[i] * sign
                at = len(v)
                v += [middle + n - a - b, middle + n + a - b, middle + n + a + b, middle + n - a + b]
                good = np.dot(np.cross(a, b), n) > 0
                t += [[at, at + 1, at + 2], [at, at + 2, at + 3]] if good else [[at, at + 2, at + 1], [at, at + 3, at + 2]]
        self.add(np.array(v), np.array(t), np.full((24, 2), 0.5), "plain", role, share)

    def things(self):
        """What it holds, in the world, after the pose."""
        for what in self.s.get("holds", ()):
            up = np.array((0, 0, 1.0))
            if what in ("cup", "cupL"):
                at, along, palm = self.hand("R" if what == "cup" else "L")
                at = at + 0.035 * palm + 0.02 * along
                self.tube([at - 0.055 * up, at + 0.06 * up], [0.029, 0.039], "plain", "cup", 0.05, False, 10)
            elif what == "phone":
                at, along, palm = self.hand("R")
                head = self.at["head"] + (0, 0, 0.06)
                look = unit(at + 0.05 * along - head)
                side = unit(np.cross(look, up))
                self.block(at + 0.045 * along + 0.02 * look, (look, side, np.cross(side, look)), (0.009, 0.150, 0.075), "dark")
            elif what == "camera":
                (a, *_), (b, *_) = self.hand("R"), self.hand("L")
                eye = self.at["eye.R"]
                look = self.turns["head"] @ np.array((0, -1.0, 0))
                side = unit(np.cross(look, up))
                top = np.cross(side, look)
                middle = eye + 0.085 * look - 0.01 * top + 0.02 * side
                self.block(middle, (look, side, top), (0.075, 0.150, 0.100), "dark", 0.05)
                self.block(middle + 0.062 * top, (look, side, top), (0.060, 0.055, 0.030), "dark")
                self.tube([middle + 0.03 * look, middle + 0.13 * look, middle + 0.14 * look, middle + 0.30 * look, middle + 0.36 * look], [0.036, 0.040, 0.046, 0.050, 0.062], "plain", "lens", 0.10, False, 12)
                self.tube([middle + 0.355 * look, middle + 0.366 * look], [0.052, 0.052], "plain", "dark", 0.03, False, 12)
            elif what == "hanging":
                chest = self.at["spine01"] + self.turns["spine01"] @ np.array((0, -0.175, -0.16))
                self.block(chest, np.eye(3), (0.135, 0.07, 0.09), "dark", 0.05)
                self.tube([chest, chest + (0, -0.13, -0.05)], [0.036, 0.042], "plain", "dark", 0.05, False, 10)
            elif what == "extinguisher":
                at, along, palm = self.hand("R")
                self.tube([at + (0, 0, -0.06), at + (0, 0, -0.10), at + (0, 0, -0.15), at + (0, 0, -0.50), at + (0, 0, -0.52)], [0.018, 0.030, 0.062, 0.062, 0.050], "plain", "bottle", 0.08, False, 10)
                self.tube([at + (0, 0.05, -0.02), at + (0, -0.07, -0.05)], [0.011, 0.014], "plain", "dark", 0.02, False, 5)
            elif what == "radio":
                at, along, palm = self.hand("R")
                self.block(at + 0.03 * palm + 0.02 * along, (palm, np.cross(along, palm), along), (0.035, 0.058, 0.13), "dark", 0.04)
                self.tube([at + 0.03 * palm + 0.08 * along, at + 0.03 * palm + 0.20 * along], [0.006, 0.004], "plain", "dark", 0.02, False, 5)
            elif what == "backpack":
                turn = self.turns["spine01"]
                back = self.at["spine02"] + turn @ np.array((0, 0.19, 0.02))
                self.tube([back + turn @ np.array((0, 0, -0.20)), back + turn @ np.array((0, 0.02, -0.17)), back + turn @ np.array((0, 0.02, 0.06)), back + turn @ np.array((0, -0.01, 0.20))], [0.08, 0.135, 0.13, 0.07], "tee", "bag", 0.15, False, 12)
            elif what == "bag":
                at, along, palm = self.hand("L")
                self.block(at + (0.05, 0, -0.30), (np.array((1.0, 0, 0)), np.array((0, 1.0, 0)), up), (0.09, 0.30, 0.24), "bag", 0.05)
                self.tube([at + (0.05, -0.10, -0.19), at + (0, -0.02, -0.01), at + (0, 0.02, -0.01), at + (0.05, 0.10, -0.19)], [0.007] * 4, "plain", "bag", 0.03, False, 5)

    def settle(self):
        """Its lowest place on the ground, and its middle above the origin: where it sits, or between its feet."""
        low = min(part.v[:, 2].min() for part in self.parts)
        if self.s["sits"]:
            middle = self.at["root"][:2] - (0, 0.10)
        else:
            middle = (self.at["foot.L"][:2] + self.at["foot.R"][:2]) / 2 - (0, 0.05)
        if self.s["sits"]:
            bottom = [part for part in self.parts if part.role in ("low", "skirt")][0].v
            near = np.hypot(*(bottom[:, :2] - middle).T) < 0.17
            # A seat is 0.42 m high, whoever sits on it.
            low = bottom[near, 2].min() - 0.42
        self.shift = -np.array((*middle, low))
        for part in self.parts:
            part.v = part.v + self.shift

    # ---- Thinner, for each distance

    def thinned(self, count, only_front=False):
        """All parts in about so many triangles: corners, triangles, and the role of each corner."""
        total, out = sum(part.share for part in self.parts), []
        for part in self.parts:
            v, t, uv = part.v, part.t, part.uv
            if only_front:
                keep = part.n[t][..., 1].mean(1) < 0.45
                t, uv = t[keep], uv[keep]
            if len(t) < 2:
                continue
            want = count * part.share / total
            if only_front and part.share < 0.1 and part.role in ("lining", "hair_in", "hat_below", "glasses") or want < 1.2 and only_front:
                continue
            if len(t) > want and (only_front or len(t) > 24):
                t, v, uv = self.fewer(v, t, uv, max(want, 4))
            tree = KDTree(len(part.v))
            for i, one in enumerate(part.v):
                tree.insert(one, i)
            tree.balance()
            rows = np.column_stack([t.ravel(), np.round(uv.reshape(-1, 2), 4)])
            joined, back = np.unique(rows, axis=0, return_inverse=True)
            p = v[joined[:, 0].astype(int)]
            n = np.array([part.n[[i for _, i, _ in tree.find_n(one, 6)]].sum(0) for one in p])
            own = normals(v, t)[joined[:, 0].astype(int)]
            n = unit(unit(n) + 0.35 * own)
            out.append((p, joined[:, 1:], n, back.reshape(-1, 3), part.role))
        return out

    @staticmethod
    def fewer(v, t, uv, count):
        used, back = np.unique(t, return_inverse=True)
        mesh = bpy.data.meshes.new("part")
        mesh.from_pydata(v[used].tolist(), [], back.reshape(-1, 3).tolist())
        flat = uv.reshape(-1, 2).copy()
        flat[:, 1] = 1 - flat[:, 1]
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", flat.astype(np.float32).ravel())
        thing = bpy.data.objects.new("part", mesh)
        bpy.context.scene.collection.objects.link(thing)
        less = thing.modifiers.new("fewer", "DECIMATE")
        less.ratio = min(1, count / len(t))
        bpy.context.view_layer.update()
        done = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        found = Mesh(done)
        bpy.data.objects.remove(thing)
        bpy.data.meshes.remove(mesh)
        bpy.data.meshes.remove(done)
        return found.t, found.v, found.uv


# ---- Poses. Ways are x to the figure's own left (for its right side they are mirrored), -y ahead, z up. The third number of an arm
# is how much its fingers bend, and that of a leg how far its toes look outside.

def way(*numbers):
    return np.array(numbers, float)


DOWN = way(0.13, 0.02, -1), way(0.06, -0.22, -1), 28
HIP = way(0.62, 0.22, -0.72), way(-0.72, -0.42, -0.42), 45
CROSSED = (way(0.20, -0.30, -0.9), way(-0.95, -0.46, 0.26), 55), (way(0.20, -0.36, -0.9), way(-0.95, -0.34, 0.12), 55)
LAP = "knee", (-0.02, 0.24, 0.10), 18
KNEES = "knee", (-0.10, 0.02, 0.10), 38
FILM = "eye", (0.03, -0.33, -0.09), 50
CLAP = "chest", (0.035, -0.25, -0.06), 6
HOLD = way(0.18, -0.20, -0.95), way(-0.25, -0.88, 0.28), 48
CHEER = way(0.45, -0.20, 0.85), way(0.10, -0.25, 1), 60
SHADE = "eye", (0.095, -0.035, 0.062), 8
POCKET = way(0.30, 0.16, -0.92), way(-0.10, -0.42, -0.88), 30
EYES = "eye", (0.085, -0.085, -0.075), 50
LENS = "eye", (0.03, -0.26, -0.115), 45
RAIL = way(0.12, -0.52, -0.80), way(-0.20, -0.95, -0.10), 45
BACK = way(0.22, 0.32, -0.90), way(-0.72, 0.28, -0.55), 35

SEATED = way(0.20, -1, 0.02), way(0.02, -0.06, -1), 14
SPREAD = way(0.36, -1, 0.02), way(0.02, -0.14, -1), 24
CLOSED = way(0.03, -1, 0.02), way(-0.02, 0.06, -1), 4
FORWARD = way(0.16, -1, 0.02), way(0.04, -0.42, -1), 10
STRAIGHT = way(0.03, 0.0, -1), way(0.02, 0.05, -1), 12
EASY = way(0.09, -0.16, -1), way(0.05, 0.16, -1), 24
WIDE = way(0.10, 0.0, -1), way(0.07, 0.05, -1), 20


def pose(armL, armR, legL, legR, **more):
    return {"armL": armL, "armR": armR, "legL": legL, "legR": legR, **more}


# ---- Who there is

EUROPE, AFRICA, ASIA = (1, 0, 0), (0, 1, 0), (0, 0, 1)
SKINS = {"pale": (0.46, 0.285, 0.205), "fair": (0.42, 0.250, 0.170), "tan": (0.33, 0.185, 0.115), "olive": (0.27, 0.150, 0.090), "brown": (0.145, 0.074, 0.044), "dark": (0.092, 0.049, 0.033)}
HAIRS = {"black": (0.014, 0.012, 0.011), "dark": (0.030, 0.019, 0.013), "brown": (0.075, 0.042, 0.024), "blond": (0.260, 0.175, 0.085), "red": (0.170, 0.062, 0.026), "grey": (0.200, 0.195, 0.185), "white": (0.400, 0.390, 0.365)}


def person(man, age, origin, muscle, weight, tall, skin, hair, colour, face, pose, sits=False, **more):
    return {"man": man, "age": age, "origin": origin, "muscle": muscle, "weight": weight, "tall": tall, "skin": skin, "hair": hair, "hair_colour": colour, "face": face, "pose": pose, "sits": sits, **more}


def everyone():
    """`paints` are names of colours.txt for what it wears."""
    sit = dict(sits=True)
    people = {
        # ---- In the stands
        "sits_knees": person(True, 0.25, EUROPE, 0.6, 0.55, 1.80, "fair", "short", "brown", "face_man", pose(KNEES, KNEES, SPREAD, SEATED, lean=6, bend=26, look=(8, -22, 0)), **sit,
                             top=("tee", 0.62, -0.02), low=("denim", 1.88), paints=dict(top="cloth_blue", low="denim", shoes="paint_chalk")),
        "sits_lap": person(False, 0.12, EUROPE, 0.45, 0.42, 1.68, "pale", "long", "blond", "face_woman", pose(LAP, LAP, CLOSED, CLOSED, lean=-6, bend=4, look=(-14, 2, 4)), **sit,
                           top=("stripes", 0.55, 0.02), low=("chino", 0.62), collar=-0.02, paints=dict(top="canvas_white", low="paint_sand", shoes="canvas_white"), glasses=True),
        "sits_crossed": person(True, 0.55, EUROPE, 0.5, 0.80, 1.76, "fair", "receding", "grey", "face_old", pose(*CROSSED, SPREAD, SPREAD, lean=-12, bend=6, look=(20, 4, 0)), **sit,
                               top=("check", 0.75, -0.03), low=("chino", 1.86), hat="cap", paints=dict(top="paint_brick_red", low="hessian", shoes="door_brown", hat="canvas")),
        "sits_claps": person(False, 0.45, AFRICA, 0.5, 0.68, 1.66, "brown", "curly", "black", "face_woman", pose(CLAP, CLAP, SEATED, CLOSED, lean=2, bend=8, look=(-6, 0, -5)), **sit,
                             top=("flowers", 0.6, -0.06), low=("denim", 1.80), collar=-0.02, paints=dict(top="paint_straw", low="denim", shoes="canvas_white")),
        "sits_films": person(True, 0.05, ASIA, 0.45, 0.40, 1.74, "tan", "short", "black", "face_man", pose(LAP, FILM, SEATED, FORWARD, lean=-4, bend=8, look=(-10, -4, 0)), **sit,
                             top=("print", 0.70, -0.04), low=("chino", 0.85), holds=("phone",), paints=dict(top="steel_graphite", low="paint_olive", shoes="steel_white")),
        "sits_drinks": person(True, 0.35, AFRICA, 0.7, 0.60, 1.84, "dark", "crop", "black", "face_beard", pose(LAP, HOLD, SPREAD, SEATED, lean=-8, bend=6, look=(26, 2, 6)), **sit,
                              top=("polo", 0.60, -0.02), low=("chino", 0.90), holds=("cup",), paints=dict(top="steel_white", low="paint_navy", shoes="rubber")),
        "sits_shades": person(False, 0.75, EUROPE, 0.4, 0.60, 1.60, "pale", "bob", "white", "face_old", pose(LAP, SHADE, CLOSED, CLOSED, lean=-2, bend=14, look=(12, 2, 0)), **sit,
                              top=("polo", 0.9, -0.05), low=("chino", 1.80), paints=dict(top="paint_salmon", low="paint_sand", shoes="canvas")),
        "sits_cheers": person(True, 0.0, EUROPE, 0.55, 0.45, 1.79, "tan", "short", "dark", "face_beard", pose(CHEER, KNEES, SPREAD, SEATED, lean=0, bend=6, look=(-8, -10, 0)), **sit,
                              top=("tee", 0.55, -0.02), low=("denim", 0.92), glasses=True, hat="cap", paints=dict(top="steel_grey", low="denim", shoes="canvas_white", hat="paint_navy")),
        "sits_talks": person(False, 0.25, ASIA, 0.45, 0.45, 1.63, "tan", "tail", "black", "face_woman", pose(LAP, KNEES, CLOSED, FORWARD, lean=0, bend=10, twist=14, look=(38, 2, 6)), **sit,
                             top=("tee", 0.35, 0.03), low=("denim", 1.75), collar=-0.02, paints=dict(top="paint_ice_blue", low="steel_graphite", shoes="canvas_white")),
        "sits_sunhat": person(False, 0.6, EUROPE, 0.4, 0.72, 1.65, "fair", "bob", "brown", "face_old", pose(LAP, LAP, CLOSED, CLOSED, lean=-8, bend=4, look=(-22, 4, 0)), **sit,
                              top=("flowers", 0.5, 0.0), skirt=("chino", 0.40, 0.02), collar=-0.02, hat="sun", glasses=True, paints=dict(top="cloth_blue", skirt="canvas", shoes="canvas", hat="straw")),
        # ---- Who watch on their feet
        "stands_cap": person(True, 0.30, EUROPE, 0.55, 0.62, 1.81, "fair", "short", "brown", "face_beard", pose(CROSSED[0], CROSSED[1], WIDE, EASY, tilt=-3, look=(18, 6, 0)),
                             top=("polo", 0.62, -0.06), low=("denim", 1.90), hat="cap", paints=dict(top="paint_navy", low="denim", shoes="steel_white", hat="steel_graphite")),
        "stands_cup": person(False, 0.18, AFRICA, 0.45, 0.50, 1.70, "brown", "bun", "black", "face_woman", pose(HIP, HOLD, STRAIGHT, EASY, tilt=4, look=(-20, 2, 5)),
                             top=("stripes", 0.45, 0.02), low=("denim", 1.78), collar=-0.02, holds=("cup",), paints=dict(top="canvas_white", low="denim", shoes="canvas_white")),
        "stands_phone": person(True, 0.0, ASIA, 0.45, 0.35, 1.75, "tan", "short", "black", "face_man", pose(POCKET, FILM, EASY, STRAIGHT, bend=4, look=(-8, 0, 0)),
                               top=("print", 0.72, -0.08), low=("chino", 0.88), holds=("phone",), paints=dict(top="paint_bottle", low="hessian", shoes="rubber")),
        "stands_old": person(True, 0.85, EUROPE, 0.4, 0.55, 1.72, "pale", "receding", "white", "face_old", pose(BACK, BACK, STRAIGHT, STRAIGHT, bend=10, look=(10, -4, 0)),
                             top=("check", 0.70, -0.04), low=("chino", 1.92), glasses=False, paints=dict(top="paint_grey_blue", low="paint_umber", shoes="door_brown")),
        "stands_shades": person(False, 0.05, EUROPE, 0.5, 0.42, 1.73, "fair", "tail", "red", "face_woman", pose(DOWN, SHADE, EASY, STRAIGHT, tilt=-3, look=(24, 2, 0)),
                                top=("tee", 0.0, 0.05), low=("denim", 0.42), paints=dict(top="paint_chalk", low="denim", shoes="cloth_blue")),
        "stands_rail": person(True, 0.45, AFRICA, 0.6, 0.75, 1.86, "dark", "bald", "black", "face_man", pose(RAIL, RAIL, WIDE, WIDE, bend=14, look=(-26, -8, 0)),
                              top=("tee", 0.70, -0.08), low=("chino", 0.95), glasses=True, paints=dict(top="paint_sand", low="steel_graphite", shoes="steel_white")),
        # ---- Marshals
        "marshal_bottle": person(True, 0.35, EUROPE, 0.6, 0.58, 1.82, "fair", "short", "dark", "face_man", pose(HIP, DOWN, WIDE, EASY, look=(22, 2, 0)), overall="vest", holds=("extinguisher",), hat="cap",
                               paints=dict(top="plastic_orange", shoes="rubber", hat="plastic_orange")),
        "marshal_radio": person(False, 0.30, EUROPE, 0.55, 0.50, 1.70, "tan", "tail", "brown", "face_woman", pose(DOWN, HOLD, EASY, STRAIGHT, tilt=3, look=(-24, 4, 0)), overall="vest", holds=("radio",),
                                hat="cap", paints=dict(top="plastic_orange", shoes="rubber", hat="steel_white")),
        "marshal_waits": person(True, 0.60, AFRICA, 0.5, 0.72, 1.77, "brown", "crop", "grey", "face_beard", pose(*CROSSED, STRAIGHT, WIDE, bend=2, look=(-12, 4, 0)), overall="vest", glasses=True,
                                paints=dict(top="plastic_orange", shoes="rubber")),
        # ---- Mechanics
        "mechanic_hips": person(True, 0.20, EUROPE, 0.65, 0.48, 1.80, "fair", "short", "blond", "face_man", pose(HIP, HIP, WIDE, STRAIGHT, look=(-16, 4, 0)), overall="team", hat="cap",
                                paints=dict(top="cloth_blue", shoes="rubber", hat="cloth_blue")),
        "mechanic_crossed": person(True, 0.40, ASIA, 0.6, 0.60, 1.76, "olive", "crop", "black", "face_beard", pose(*CROSSED, EASY, WIDE, look=(14, 6, 0)), overall="team", paints=dict(top="paint_navy", shoes="rubber")),
        "mechanic_waits": person(False, 0.10, EUROPE, 0.55, 0.45, 1.71, "tan", "bun", "dark", "face_woman", pose(BACK, BACK, STRAIGHT, EASY, tilt=-3, look=(8, 2, 0)), overall="team", glasses=True,
                                 paints=dict(top="steel_graphite", shoes="rubber")),
        # ---- Photographers
        "photographer_lens": person(True, 0.40, EUROPE, 0.55, 0.58, 1.79, "fair", "short", "grey", "face_beard", pose(LENS, EYES, WIDE, EASY, bend=4, look=(0, 0, 0)), holds=("camera", "backpack"),
                                    top=("polo", 0.65, -0.05), low=("chino", 1.88), paints=dict(top="paint_umber", low="paint_olive", shoes="rubber", bag="steel_graphite")),
        "photographer_waits": person(False, 0.25, ASIA, 0.5, 0.48, 1.67, "tan", "bob", "black", "face_woman", pose(DOWN, RAIL, EASY, STRAIGHT, tilt=3, look=(26, 4, 0)), holds=("hanging", "backpack"),
                                     top=("tee", 0.55, -0.02), low=("chino", 0.95), hat="cap", paints=dict(top="paint_slate_blue", low="canvas", shoes="steel_graphite", hat="canvas", bag="steel_graphite")),
        # ---- Passers-by
        "passer_dress": person(False, 0.15, EUROPE, 0.42, 0.42, 1.70, "tan", "long", "brown", "face_woman", pose(DOWN, HIP, STRAIGHT, EASY, tilt=3, look=(16, 2, 4)), holds=("bag",), glasses=True,
                               top=("flowers", 0.0, 0.08), skirt=("flowers", 0.40, 0.22), collar=-0.03, paints=dict(top="paint_rose", skirt="paint_rose", shoes="canvas", bag="hessian")),
        "passer_pockets": person(True, 0.12, AFRICA, 0.6, 0.42, 1.83, "dark", "curly", "black", "face_man", pose(POCKET, POCKET, EASY, STRAIGHT, tilt=-3, look=(-20, 2, 0)),
                                 top=("check", 1.0, -0.06), low=("chino", 1.86), paints=dict(top="paint_ice_blue", low="canvas", shoes="steel_white")),
        "passer_pack": person(True, 0.50, EUROPE, 0.5, 0.66, 1.78, "pale", "bald", "grey", "face_beard", pose(DOWN, SHADE, STRAIGHT, WIDE, bend=2, look=(10, -2, 0)), holds=("backpack",),
                              top=("polo", 0.62, -0.05), low=("chino", 0.92), paints=dict(top="paint_slate_blue", low="hessian", shoes="door_brown", bag="paint_navy")),
        "passer_lady": person(False, 0.80, ASIA, 0.4, 0.55, 1.57, "fair", "bob", "grey", "face_old", pose(HOLD, DOWN, STRAIGHT, STRAIGHT, bend=8, look=(-14, 2, 0)), holds=("bag",), hat="sun",
                              top=("polo", 0.8, 0.0), skirt=("chino", 0.52, 0.10), paints=dict(top="paint_rose", skirt="paint_grey_blue", shoes="paint_umber", hat="canvas", bag="door_brown")),
        "passer_talks": person(False, 0.40, EUROPE, 0.45, 0.62, 1.68, "olive", "curly", "dark", "face_woman", pose(HOLD, HIP, EASY, STRAIGHT, twist=8, look=(20, 0, 5)),
                               top=("stripes", 0.7, 0.0), low=("chino", 1.70), paints=dict(top="canvas_white", low="paint_olive", shoes="canvas")),
    }
    for number, spec in enumerate(people.values()):
        spec["seed"] = 100 + number
    return people


# ---- All of it

class People:
    def __init__(self, k):
        self.k = k
        k.dice(26)
        self.sheet = k.add_sheet(Paint(k).sheet())
        self.human = Human(k)
        k.dice(27)
        self.specs = everyone()
        self.figures = {name: Figure(self.human, spec) for name, spec in self.specs.items()}

    def colours(self, spec, **other):
        """For each role what a corner's colour is, on a sheet that is 0.2 bright."""
        paint = {**spec["paints"], **other}
        own = lambda c: np.array(c) / 0.2
        out = {role: np.array(self.k.colour(name)) for role, name in paint.items() if role not in ("skin", "hair_colour")}
        skin, hair = own(SKINS[other.get("skin", spec["skin"])]), own(HAIRS[other.get("hair_colour", spec["hair_colour"])])
        out.update(skin=skin, hair=hair, hair_in=0.5 * hair, dark=np.array(self.k.colour("rubber")), glasses=np.array(self.k.colour("rubber", 0.6)), cup=np.array(self.k.colour("canvas_white")),
                   bottle=np.array(self.k.colour("steel_red")), lens=np.array(self.k.colour("steel_white", 0.85)))
        if spec.get("overall"):
            out["overall_low"] = out["top"]
        if "skirt" in out:
            out["lining"] = 0.35 * out["skirt"]
        if "hat" in out:
            out["hat_below"] = 0.5 * out["hat"]
        return out

    @staticmethod
    def shaded(parts, rays=28):
        """How much of the sky each corner sees, by looking."""
        v = np.concatenate([p for p, *_ in parts])
        at, t = 0, []
        for p, _, _, three, _ in parts:
            t.append(three + at)
            at += len(p)
        floor = [[-3, -3, 0], [3, -3, 0], [3, 3, 0], [-3, 3, 0]]
        tree = BVHTree.FromPolygons(v.tolist() + floor, np.concatenate(t).tolist() + [[at, at + 1, at + 2], [at, at + 2, at + 3]])
        i = np.arange(rays) + 0.5
        z, q = 1 - 2 * i / rays, np.pi * (1 + 5**0.5) * i
        ball = np.column_stack([np.sqrt(1 - z * z) * np.cos(q), np.sqrt(1 - z * z) * np.sin(q), z])
        out = []
        for p, _, n, _, _ in parts:
            seen = np.empty(len(p))
            for number, (place, up) in enumerate(zip(p, n)):
                ways = ball[ball @ up > 0.08]
                weight = ways @ up
                start = Vector(place + up * 0.012)
                hit = np.array([tree.ray_cast(start, Vector(one), 1.2)[0] is not None for one in ways])
                # The ground throws half of the light back.
                seen[number] = (weight * np.where(hit, np.where(ways[:, 2] < -0.1, 0.35, 0.12), 1.0)).sum() / weight.sum()
            out.append(np.clip(0.18 + 0.84 * seen, 0, 1))
        return out

    def figure(self, name, count, **more):
        """One in the colours of its own, as a shape."""
        spec, parts = self.specs[name], self.figures[name].thinned(count)
        paint, sees = self.colours(spec, **more), self.shaded(parts)
        return together([shape(p, uv, n, s, paint[role], self.sheet, 1, t) for (p, uv, n, t, role), s in zip(parts, sees)])

    # ---- The crowd: a block of eight seats, times all rows of a stand

    def crowd(self, count):
        """Each who sits, in so many triangles and only from the front, with its shade."""
        out = {}
        for name in self.specs:
            if name.startswith("sits_"):
                parts = self.figures[name].thinned(count, only_front=True)
                out[name] = parts, self.shaded(parts, 20)
        return out

    # As on a stand in summer: mostly white, grey, beige, denim and dark blue. One in four wears a colour, a pale or dark one. Orange is for marshals.
    TOPS = ("canvas_white",) * 3 + ("steel_white",) * 3 + ("paint_chalk",) * 3 + ("canvas",) * 2 + ("paint_sand",) * 2 + ("paint_grey_blue",) * 2 + ("steel_grey",) * 2 + ("steel_graphite",) * 2 + ("paint_navy",) * 3 + ("denim",) * 2 + ("paint_slate_blue",) * 2 + (
        "paint_ice_blue", "paint_rose", "paint_sage", "paint_straw", "paint_brick_red", "paint_green", "paint_salmon", "paint_yellow", "paint_bottle", "paint_oxblood")
    LOWS = ("denim",) * 4 + ("paint_sand", "hessian", "steel_graphite", "paint_olive", "paint_navy", "canvas", "paint_umber")
    HATS = ("canvas_white", "canvas", "paint_navy", "steel_graphite", "paint_sand", "straw")

    def seated(self, name, last):
        """One of the crowd, in colours by chance that fit it."""
        rng, spec = self.k.rng, self.specs[name]
        pick = lambda of: of[int(rng.integers(len(of)))]
        skins = {EUROPE: ("pale", "fair", "fair", "tan"), AFRICA: ("brown", "dark"), ASIA: ("tan", "fair", "olive")}[spec["origin"]]
        hairs = ("grey", "white") if spec["age"] > 0.7 else ("grey", "brown", "dark") if spec["age"] > 0.4 else ("blond", "brown", "brown", "dark", "red") if spec["origin"] == EUROPE else ("black",)
        top = pick([one for one in self.TOPS if one != last])
        paint = dict(top=top, low=pick(self.LOWS), skirt=pick(self.LOWS), shoes=pick(("steel_white", "rubber", "door_brown", "canvas")), hat=pick(self.HATS), skin=pick(skins), hair_colour=pick(hairs))
        return self.colours(spec, **paint), top

    def blocks(self):
        # Nobody but a camera is so near to a stand that it shows its near shape, which is up to some 14 m.
        crowd, out = self.crowd(190), {}
        names = list(crowd)
        far = np.zeros((SIDE, SIDE, 4), np.float32)
        # Twelve pictures of eight people beside each other, for whoever is far away.
        high = SIDE // 6
        wide_m, high_m = BLOCK, BLOCK / 2 * 1.0 * high / (SIDE / 2) * 2
        kept, last = [], None
        for number in range(12):
            row, last = self.row(crowd, names, None)
            kept.append(row)
            whole = together([shape(p, uv, n, s, c, self.sheet, 1, t) for p, uv, n, s, c, t in row])
            thing, camera = self.k.set_up(whole, f"row{number}")
            # The colours as they are, with the shade of each part, and light from above, which a flat card can't have itself. The game
            # lights all of it once more, and what `set_up` adds for trees made people far too dark. Measured in the game, sun and
            # shade are as bright as with the middle shape.
            above = 0.62 + 0.62 * np.clip(whole[0][:, 5:8] @ np.array([0.25, -0.45, 0.86]), -0.5, 1)
            shown = np.column_stack([whole[0][:, 9:12] / AS_IT_IS * whole[0][:, 8:9] * above[:, None], np.ones(len(whole[0]))])
            thing.data.color_attributes["shown"].data.foreach_set("color", shown.astype(np.float32).ravel())
            seen = self.k.shot(camera, (0, -50, high_m / 2), (np.pi / 2, 0, 0), wide_m, SIDE // 2, high)
            bpy.data.objects.remove(thing)
            far[number // 2 * high : number // 2 * high + high, number % 2 * SIDE // 2 : (number % 2 + 1) * SIDE // 2] = seen
        colour, alpha = self.filled(far), far[..., 3:]
        picture = self.k.add_sheet(coded(colour), np.minimum(alpha * 1.15, 1))
        # From further away the game mixes many pixels, and leaves out where less than half of them are somebody: hardly anybody was left.
        # So there it's closed between the people up to their shoulders, and a little darker there, as between those who really sit so.
        z = (1 - (np.arange(SIDE) % high + 0.5) / high)[:, None, None] * high_m
        z[6 * high :] = 9.0
        closed = np.where(z < 0.95, 1.0, np.minimum(alpha * 1.8, 1))
        lively = np.maximum(colour + 0.45 * (colour - colour[alpha[..., 0] > 0.5].mean(0)), colour * 0.5)
        distant = self.k.add_sheet(coded(np.clip(lively * (0.85 + 0.15 * alpha) * 1.22, 0, 1)), closed)
        for kind, (rows, tread, rise, wide, count) in STANDS.items():
            for number in range(count):
                near, middle, cards = [], [], []
                for r in range(rows):
                    # As much of the sky as the game's own rows see from under the roof.
                    open_ = 0.86 - 0.36 * r / rows
                    y, z = (r + 0.55) * tread, r * rise
                    row, _ = self.row(crowd, names, None, wide)
                    near += [shape(p + (0, y, z), uv, n, s * open_, c, self.sheet, 1, t) for p, uv, n, s, c, t in row]
                    one, flip = int(self.k.rng.integers(12)), self.k.rng.random() < 0.5
                    left, top = one % 2 * 0.5 + 0.002, one // 2 * high / SIDE + 0.002
                    u = (left + 0.496, left) if flip else (left, left + 0.496)
                    v = (top + high / SIDE - 0.004, top)
                    at = (0, y, z)
                    middle.append(self.relief(wide, high_m, u, v, at, open_, picture, SEATS, 0.96))
                    cards.append(self.relief(wide, high_m, u, v, at, open_, distant, 0, 1.0))
                out[f"crowd_{kind}_{'abc'[number]}"] = [together(near), together(middle), together(cards)]
        return out

    @staticmethod
    def filled(seen):
        """The picture's colours, and between the people those of whoever is nearest: from afar the game mixes both, and with one mean
        colour everywhere all of them turned brown."""
        levels = [seen]
        while len(levels[-1]) > 1:
            one = levels[-1]
            levels.append((one[::2, ::2] + one[1::2, ::2] + one[::2, 1::2] + one[1::2, 1::2]) / 4)
        out = levels[-1][..., :3] / np.maximum(levels[-1][..., 3:], 1e-9)
        for one in levels[-2::-1]:
            out = np.where(one[..., 3:] > 0.02, one[..., :3] / np.maximum(one[..., 3:], 0.02), out.repeat(2, 0).repeat(2, 1))
        return out

    @staticmethod
    def relief(wide, high, u, v, by, open_, picture, seats, bright):
        """Eight pictures of people on a sheet that is bent as one sits: up the shins, back along the lap, and up again to the head. With
        `seats`, each of them has a middle further out than its sides. So few triangles of the bodies themselves would only be splinters."""
        # How far behind the seat's middle, how high, and how much further out the middle is there.
        bent = [(-0.48, 0.0, 0.03), (-0.50, 0.47, 0.06), (-0.17, 0.62, 0.10), (-0.13, 1.02, 0.12), (-0.04, high, 0.10)]
        columns = [((seat + column / 2) / seats, column - 1) for seat in range(seats) for column in range(3)] or [(0.0, 0), (1.0, 0)]
        place, uv, normal = [], [], []
        for across, aside in columns:
            for number, (y, z, out) in enumerate(bent):
                place.append(((across - 0.5) * wide, y - (-0.02 if aside else out), z))
                uv.append((u[0] + (u[1] - u[0]) * across, v[0] + (v[1] - v[0]) * z / high))
                normal.append((0.62 * aside, -0.8, (0.05, 0.35, 0.40, 0.10, 0.25)[number]))
        n, three = len(bent), []
        for column in range(len(columns) - 1):
            if columns[column][1] < 1:
                a = column * n
                three += [t for i in range(a, a + n - 1) for t in ([i, i + n, i + n + 1], [i, i + n + 1, i + 1])]
        return shape(np.array(place) + by, uv, unit(np.array(normal)), open_, WARMER * bright, picture, 1, three)

    def row(self, crowd, names, last, wide=BLOCK):
        """Eight seats beside each other, of which one in nine is empty."""
        out, before = [], None
        for seat in range(SEATS):
            if self.k.rng.random() < 0.11:
                before = None
                continue
            name = names[int(self.k.rng.choice([i for i in range(len(names)) if names[i] != before]))]
            before = name
            parts, sees = crowd[name]
            paint, last = self.seated(name, last)
            flip = -1.0 if self.k.rng.random() < 0.5 else 1.0
            turn, size = np.radians(self.k.rng.uniform(-9, 9)), self.k.rng.uniform(0.95, 1.04)
            c, s_ = np.cos(turn), np.sin(turn)
            spin = np.array([[c, -s_, 0], [s_, c, 0], [0, 0, 1]]) @ np.diag((flip, 1, 1))
            at = np.array(((seat + 0.5) * wide / SEATS - wide / 2 + self.k.rng.uniform(-0.03, 0.03), self.k.rng.uniform(-0.04, 0.04), 0))
            for (p, uv, n, t, role), s in zip(parts, sees):
                out.append((p @ spin.T * size + at, uv, n @ spin.T, s, paint[role], t if flip > 0 else t[:, ::-1]))
        return out, last

    def everything(self):
        out = {}
        for name in self.specs:
            # The game shows them from 0, 6 and 23 m on, so the last one is what is mostly seen from the car.
            out[name] = [self.figure(name, 4200), self.figure(name, 1000), self.figure(name, 650)]
        out.update(self.blocks())
        return out


def make(k):
    return People(k).everything()


# ---- Where they are, for places/TRACK/people.py

def in_stand(land, kind, begin, reach, side, offset):
    """A block of the crowd between two stairs, all along a stand: its first row of the track's file, with those that go on in it."""
    units = max(1, round(reach / (STAIR + BLOCKS * 4.4)))
    unit = reach / units
    block, out = (unit - STAIR) / BLOCKS, []
    for i in range(units * BLOCKS):
        d = (begin + i // BLOCKS * unit + STAIR + (i % BLOCKS + 0.5) * block) % land.length
        at, part = int(d) % len(land.road), d % 1
        after = (at + 1) % len(land.road)
        middle, left = (np.array(one[at]) * (1 - part) + np.array(one[after]) * part for one in (land.middle, land.left))
        away = side * unit_of(left)
        foot = middle + away * offset
        # Nobody is twice in a row, not even three blocks further on.
        name = f"people/crowd_{kind}_{'abc'[(i + i // BLOCKS) % STANDS[kind][4]]}"
        turn = np.arctan2(-away[0], away[1])
        out.append([land.kind(name), *foot, land.height(foot)[0] + FRONT, turn, 1.0, land.rng.uniform(0.94, 1.06), 0])
    return np.array(out)


def unit_of(way):
    return way / np.hypot(*way)


def face(land, d, side):
    """The wall's face, also between two whole metres."""
    at, part = int(d % land.length) % len(land.road), d % 1
    after, column = (at + 1) % len(land.road), 10 if side > 0 else 11
    wide = lambda i: land.road[i, column]
    one, two = (land.middle[i] + side * land.left[i] * wide(i) for i in (at, after))
    return one * (1 - part) + two * part


def at_posts(land, names, floor=0.75):
    """Two marshals on each of the game's platforms, as `marshals` in game/scenery/src/all/signs.rs has them: 0.75 m above the ground
    at the wall, from 1.3 to 3.3 m behind it, and further where the wall bends away."""
    out, walls = [], Walls(land)
    for number, post in enumerate(land.scene.get("marshals", [])):
        d, side = post["at"], post["side"]
        foot, ends = face(land, d, side), [face(land, d - 2.5 + 4.3 * i / 8, side) for i in range(9)]
        ahead = unit_of(ends[-1] - ends[0])
        away = side * np.array([-ahead[1], ahead[0]])
        hollow = max(0, *((one - foot) @ away for one in ends))
        turned = np.arctan2(-away[0], away[1])
        for along, back, one in ((-0.70, 1.62, 0), (0.90, 1.72, 1)):
            xy = foot + ahead * (along + land.rng.uniform(-0.12, 0.12)) + away * (back + hollow)
            row = land.rows(land.kind(f"people/{names[(number + one) % len(names)]}"), [xy], turn=turned + np.radians(land.rng.uniform(-28, 28)), bright=(0.95, 1.05))
            row[:, 3] = land.height(foot)[0] + floor
            # Some have a brand's board just before them.
            for _ in range(4):
                if walls.hold(row, 0.3, 2.5)[0]:
                    row[:, 1:3] += 0.1 * away
            out.append(row)
    return out


def stand(land, name, d, side, back, turn=0, along=0):
    """One who stands on the ground."""
    return land.put(f"people/{name}", d, side, back, turn, land.rng.uniform(0.97, 1.03), along, 0.01)


def low_things(land, high=2.0):
    """Where lamps, boards and trees of the track's own scene are, as far as they are as low as people, for `has_room`."""
    from scipy.spatial import cKDTree

    return cKDTree(land.things[land.things[:, 2] < land.rough_height(land.things[:, :2]) + high][:, :2])


def has_room(land, rows, things=None, near=0.55):
    """Without those who would stand in one of `low_things`."""
    return rows[(things or low_things(land)).query(rows[:, 1:3])[0] > near]


def strollers(land, names, stretches, most=4):
    """Who walks through a town and has stopped: alone, or some who talk. `stretches` are from, to, side, how far behind the wall
    from and to, and how many m there are from one group to the next."""
    rng, out = land.rng, []
    for begin, end, side, near, far, step in stretches:
        d = begin + rng.uniform(0, step)
        while d < end:
            count = int(rng.choice(np.arange(1, most + 1), p=np.array([0.42, 0.33, 0.15, 0.10])[:most] / sum([0.42, 0.33, 0.15, 0.10][:most])))
            back, some = rng.uniform(near, far), rng.choice(len(names), count, replace=False)
            if count == 1:
                out.append(stand(land, names[some[0]], d, side, back, rng.choice([0, 0, 180, 90, -90]) + rng.uniform(-35, 35)))
            else:
                # In a ring, each to its middle.
                q0, wide = rng.uniform(0, 360), 0.42 + 0.10 * count
                for i, one in enumerate(some):
                    q = np.radians(q0 + 360 * i / count)
                    x, y = wide * np.sin(q), wide * np.cos(q)
                    out.append(stand(land, names[one], d, side, max(near - 0.2, back + y), np.degrees(-q) + rng.uniform(-18, 18), x))
            d += step * rng.uniform(0.35, 1.65)
    return has_room(land, np.concatenate(out))


def watchers(land, names, stretches):
    """Who watches from behind a wall or fence, in loose groups: from, to, side, how far behind the wall from and to, and how many."""
    rng, out = land.rng, []
    for begin, end, side, near, far, count in stretches:
        taken = []
        middles = rng.uniform(begin, end, max(1, count // 5))
        while len(taken) < count:
            # Most stand with others, and some alone.
            d = rng.choice(middles) + rng.normal(0, 1.6) if rng.random() < 0.8 else rng.uniform(begin, end)
            back = near + (far - near) * rng.random() ** 1.6
            if begin <= d <= end and all((d - x) ** 2 + (back - y) ** 2 > 0.36 for x, y in taken):
                taken.append((d, back))
        # Dealt along the wall like cards, so that nobody is there again before all others were.
        deck = []
        for d, back in sorted(taken):
            deck = deck or list(rng.permutation(names))
            out.append(stand(land, str(deck.pop()), int(d), side, back, rng.normal(0, 20), d % 1 * side))
    return has_room(land, np.concatenate(out))


def one_by_one(land, places):
    """Name, distance, side, how far behind the wall, and turn."""
    return [stand(land, *one) for one in places]


class Walls:
    """What the track itself has upright, such as walls, posts and houses. At corners there are tyres first, and the wall itself is
    only 0.6 to 1.1 m behind their face."""

    def __init__(self, land):
        from scipy.spatial import cKDTree

        self.a, self.way = land.upright[:, :2], land.upright[:, 2:4] - land.upright[:, :2]
        self.low, self.high = land.upright[:, 4], land.upright[:, 5]
        half = np.hypot(*self.way.T) / 2
        self.short, self.long = np.flatnonzero(half < 3), np.flatnonzero(half >= 3)
        self.tree = cKDTree((self.a + self.way / 2)[self.short])

    def hold(self, rows, room=0.32, longest=0.0):
        """Whether one of them is as near as `room` to somebody's middle, between knees and head."""
        out = []
        for x, y, z in rows[:, 1:4]:
            near = np.concatenate([self.short[self.tree.query_ball_point((x, y), 3 + room)], self.long])
            near = near[(self.low[near] < z + 1.7) & (self.high[near] > z + 0.5)]
            start, on = np.array((x, y)) - self.a[near], self.way[near]
            share = np.clip((start * on).sum(1) / np.maximum((on**2).sum(1), 1e-9), 0, 1)
            out.append(((np.hypot(*(start - on * share[:, None]).T) < room) & (np.hypot(*on.T) >= longest)).any())
        return np.array(out, bool)


def views(land):
    """The lines along which a driver sees the braking boards from 50 to 200 m before them, in the middle and at both sides of the
    road: from where and to where, without those that the track's own houses, walls and stands hide anyway."""
    walls, count = land.upright, len(land.middle)
    a, b, low, high = walls[:, :2], walls[:, 2:4], walls[:, 4], walls[:, 5]
    # White, 1.9 m wide and 1.3 m high: nothing else on a track is.
    is_board = (np.abs(np.hypot(*(b - a).T) - 1.9) < 0.02) & (np.abs(high - low - 1.3) < 0.01) & (land.upright_parts == 0)
    boards = []
    for one in np.flatnonzero(is_board):
        if not any(np.hypot(*(a[one] + b[one] - a[other] - b[other])) < 2 for other in boards):
            boards.append(one)
    eyes, spots = [np.zeros((0, 3))], [np.zeros((0, 3))]
    for one in boards:
        at = int(land.line.query((a[one] + b[one]) / 2)[1])
        eye = np.array([(*(land.middle[i] + land.left[i] * across), land.road[i, 3] + 1.05) for i in (at - np.arange(50, 201, 10)) % count for across in (-4, -2, 0, 2, 4)])
        spot = np.array([(*(a[one] + (b[one] - a[one]) * x), low[one] + 1.3 * y) for x in (0.1, 0.3, 0.5, 0.7, 0.9) for y in (0.15, 0.38, 0.62, 0.85)])
        e, t = np.repeat(eye, len(spot), 0), np.tile(spot, (len(eye), 1))
        least, most = np.minimum(eye.min(0), spot.min(0)), np.maximum(eye.max(0), spot.max(0))
        near = np.flatnonzero((np.maximum(a, b) >= least[:2]).all(1) & (np.minimum(a, b) <= most[:2]).all(1) & (high >= least[2]) & (low <= most[2]))
        way, free = t - e, np.ones(len(e), bool)
        for part in np.array_split(near, len(near) // 500 + 1):
            along, start = b[part] - a[part], a[part] - e[:, None, :2]
            cross = way[:, None, 0] * along[:, 1] - way[:, None, 1] * along[:, 0]
            cross = np.where(np.abs(cross) < 1e-9, np.nan, cross)
            share = (start[..., 0] * along[:, 1] - start[..., 1] * along[:, 0]) / cross
            on_wall = (start[..., 0] * way[:, None, 1] - start[..., 1] * way[:, None, 0]) / cross
            z = e[:, None, 2] + way[:, None, 2] * share
            free &= ~((share > 0) & (share < 0.995) & (on_wall >= 0) & (on_wall <= 1) & (z >= low[part]) & (z <= high[part])).any(1)
        eyes.append(e[free])
        spots.append(t[free])
    return np.concatenate(eyes), np.concatenate(spots)


def hides(lines, places, tall=1.95, wide=0.5):
    """Whether somebody at each of these places, x, y, z of the feet, would stand in one of `views`."""
    eyes, way = lines[0], lines[1] - lines[0]
    square = (way[:, :2] ** 2).sum(1)
    out = []
    for x, y, z in np.asarray(places, float).reshape(-1, 3):
        share = np.clip(((x - eyes[:, 0]) * way[:, 0] + (y - eyes[:, 1]) * way[:, 1]) / square, 0, 0.995)
        far = np.hypot(eyes[:, 0] + way[:, 0] * share - x, eyes[:, 1] + way[:, 1] * share - y)
        out.append(((far < wide) & (np.abs(eyes[:, 2] + way[:, 2] * share - z - tall / 2) < tall / 2)).any())
    return np.array(out, bool)


def settled(land, rows, lines, places=(), radii=(), others=()):
    """Whoever hides a braking board, stands in a wall or in one of the things at `places`, so far around each, steps back or goes on
    along the wall until all is well: all who stand together at once, or else each alone. Who finds no place within 45 m isn't
    there. They stay away from `others`, too."""
    rng, rows = np.random.default_rng(26), rows.copy()
    places, radii = np.asarray(places, float).reshape(-1, 2), np.asarray(radii, float)
    others = np.concatenate([np.zeros((0, 2)), *(one[:, 1:3] for one in others)])
    away = lambda xy, them: np.hypot(*(xy[:, None] - them).transpose(2, 0, 1))
    in_things = lambda some: (away(some[:, 1:3], places) < radii).any(1)
    stays, group, low, walls = np.ones(len(rows), bool), np.arange(len(rows)), low_things(land), Walls(land)
    for i, j in zip(*np.nonzero(away(rows[:, 1:3], rows[:, 1:3]) < 1.7)):
        group[group == group[i]] = group[j]

    def moved(who):
        now = rows[who]
        behind, at, is_left = (one[0] for one in land.past_walls(now[:, 1:3].mean(0)[None], True))
        side = 1 if is_left else -1
        foot, along, out = land.beside(at, side, behind)
        there = np.column_stack([(now[:, 1:3] - foot) @ along, (now[:, 1:3] - foot) @ out])
        rest = stays.copy()
        rest[who] = False
        them = np.concatenate([others, rows[rest, 1:3]])
        # Only what passes within 60 m of here matters.
        here, ends = now[:, 1:3].mean(0), (np.minimum(*lines)[:, :2], np.maximum(*lines)[:, :2])
        passing = ((ends[0] < here + 60) & (ends[1] > here - 60)).all(1)
        close = lines[0][passing], lines[1][passing]
        for number in range(450):
            # A step back first, and then further and further along the wall.
            reach = 1.5 + number * 0.1
            on, back = (0, 0.1 * (number + 1)) if number < 9 else (round(rng.uniform(-reach, reach)), rng.uniform(-1.2, 1.2))
            foot, ahead, out = land.beside(at + on, side, max(0.8, behind + back))
            new = now.copy()
            new[:, 1:3] = foot + there[:, :1] * ahead + there[:, 1:] * out
            new[:, 4] += np.arctan2(ahead[1], ahead[0]) - np.arctan2(along[1], along[0])
            if (away(new[:, 1:3], them) < (0.6 if on == 0 else 1.2)).any() or in_things(new).any():
                continue
            new[:, 3] = land.height(new[:, 1:3]) - 0.01
            if hides(close, new[:, 1:4]).any() or walls.hold(new).any() or len(has_room(land, new, low)) < len(new):
                continue
            if len(land.fitting(new)) == len(new):
                return new
        return None

    bad = in_things(rows) | hides(lines, rows[:, 1:4]) | walls.hold(rows)
    for one in np.unique(group[bad]):
        who = np.flatnonzero(group == one)
        new = moved(who)
        if new is not None:
            rows[who] = new
            continue
        for alone in who[bad[who]]:
            new = moved(np.array([alone]))
            stays[alone] = new is not None
            if new is not None:
                rows[alone] = new[0]
    return rows[stays]


# Who sits down on a bench. They sit 0.42 m high, with room for a back 0.19 m behind their middle.
ON_BENCHES = ("sits_lap", "sits_crossed", "sits_films", "sits_drinks", "sits_talks", "sits_sunhat")


def on_benches(land, benches, share):
    """Alone or as pairs on some of these benches: where the middle of each is, how it is turned in rad, half of its length, its
    height, how much nicer it is there than elsewhere, and whether it has a back. One looks to a bench's -y, and to both sides of one
    without a back."""
    rng, out = land.rng, []
    likes = np.array([one[4] for one in benches], float)
    chosen = rng.choice(len(benches), round(share * len(benches)), replace=False, p=likes / likes.sum())
    deck = []
    for i, number in enumerate(sorted(chosen)):
        xy, turn, half, high, _, has_back = benches[number]
        # Every other bench has a pair.
        middle = rng.uniform(-0.06, 0.06)
        places = (middle - 0.36, middle + 0.36) if i % 2 else (rng.choice((-1, 1)) * rng.uniform(0.15, half - 0.40),)
        for x in places:
            deck = deck or list(rng.permutation(ON_BENCHES))
            y = 0.0 if has_back else -0.04
            at = np.asarray(xy) + (np.cos(turn) * x - np.sin(turn) * y, np.sin(turn) * x + np.cos(turn) * y)
            # A little lower than the seat, so that the feet are still on the ground.
            row = land.rows(land.kind(f"people/{deck.pop()}"), [at], turn=turn + np.radians(rng.uniform(-6, 6)), bright=(0.95, 1.05))
            row[:, 3] = land.height(np.asarray(xy))[0] + high - 0.42 - 0.012
            out.append(row)
    return np.concatenate(out)


def at_tables(land, tables, seats, share, seat=0.46):
    """Two or three together at some of the tables, until this share of all seats is taken. `tables` are their middles, and `seats` have x, y,
    z and turn of each chair, whose back begins 0.2 m behind its middle."""
    rng, out, deck = land.rng, [], []
    whose = np.hypot(*(seats[:, None, :2] - np.asarray(tables)).transpose(2, 0, 1)).argmin(1)
    left = round(share * len(seats))
    for table in rng.permutation(len(tables)):
        chairs = np.flatnonzero(whose == table)
        many = min(left, len(chairs), int(rng.choice((2, 2, 3))))
        if many < 2:
            continue
        left -= many
        for x, y, z, turn in seats[rng.choice(chairs, many, replace=False)]:
            deck = deck or list(rng.permutation(ON_BENCHES))
            row = land.rows(land.kind(f"people/{deck.pop()}"), [(x, y)], turn=turn, bright=(0.95, 1.05))
            row[:, 3] = z + seat - 0.42 - 0.005
            out.append(row)
    return np.concatenate(out)
