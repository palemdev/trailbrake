"""What grows: trees, low plants and grass, from scans. A kit makes `Growing(k)`."""
import numpy as np

from lib.files import SIDE
from lib.kit import Mesh
from lib.shapes import shape, together, unit

# So that they have the colours of the target pictures.
TINTS = {"fir": (0.64, 0.58, 0.72), "pine": (0.62, 0.72, 0.72), "tuft": (1.24, 1.20, 1.32), "blade": (1.18, 1.18, 1.18), "bark": (1.0, 1.0, 1.0),
         "broad": (0.80, 0.60, 0.58), "shrub": (0.62, 0.56, 0.60), "fern": (0.62, 0.70, 0.55), "nettle": (0.62, 0.72, 0.60)}


# Where each plant is on its scan's picture, in 640ths: left, top, right, bottom.
TUFTS = [(130, 480, 305, 569), (374, 482, 512, 551), (18, 556, 125, 628), (152, 566, 326, 628), (366, 566, 500, 636)]
BLADES = [(222, 14, 306, 201), (340, 14, 430, 150), (28, 268, 120, 348), (180, 254, 299, 346), (343, 224, 458, 350), (500, 200, 606, 350), (28, 430, 116, 636), (156, 398, 248, 636), (270, 434, 394, 636), (447, 420, 556, 636)]


def say(*words):
    print("KIT", *words, flush=True)


class Crown:
    """How far a tree reaches at each height, which says how deep inside it something is."""

    def __init__(self, places):
        self.tall = places[:, 2].max()
        level = np.clip(places[:, 2] / self.tall * 24, 0, 23.99).astype(int)
        r = np.hypot(places[:, 0], places[:, 1])
        far = np.array([np.percentile(r[level == i], 92) if (level == i).sum() > 5 else 0.3 for i in range(24)])
        self.far = np.maximum(np.convolve(np.pad(far, 1, "edge"), [0.25, 0.5, 0.25], "valid"), 0.35)

    def outward(self, p):
        """How much of the sky a leaf sees, and a normal as of the whole crown."""
        far = np.interp(p[:, 2] / self.tall * 24 - 0.5, np.arange(24), self.far)
        out = np.clip(np.hypot(p[:, 0], p[:, 1]) / far, 0, 1.1)
        up = p[:, 2] / self.tall
        sees = np.clip(0.22 + 0.62 * out**1.6 + 0.22 * up**2, 0, 1)
        return sees, unit(np.column_stack([p[:, :2] / far[:, None], 0.35 + 0.5 * up]))


class Growing:
    def __init__(self, k):
        self.k = k
        # Whole trees, for the pictures of a forest, and the scan that the broadleaf ones are made of.
        self.forest, self.broad_scan = [], None

    def leaves(self, mesh, crown, word, sheet, tint, share, larger, as_cards, most=10**9):
        """Some of a tree's twigs, larger instead, whole or each as one flat card."""
        parts = [i for i in mesh.islands(mesh.of(word)) if len(i) <= most]
        out = []
        # By number, not each by chance: a small plant has few parts, and must not lose them all.
        kept = self.k.rng.permutation(len(parts))[:max(1, round(share * len(parts)))]
        for i in (parts[k] for k in sorted(kept)):
            p, uv = mesh.v[mesh.t[i]].reshape(-1, 3), mesh.uv[i].reshape(-1, 2)
            low, high = uv.min(0), uv.max(0)
            if as_cards:
                if min(high - low) < 0.03:
                    continue
                fit, *_ = np.linalg.lstsq(np.column_stack([uv, np.ones(len(uv))]), p, rcond=None)
                uv = np.array([[low[0], low[1]], [high[0], low[1]], [high[0], high[1]], [low[0], high[1]]])
                p = np.column_stack([uv, np.ones(4)]) @ fit
                t = np.array([[0, 1, 2], [0, 2, 3]])
            else:
                joined, back = np.unique(np.round(np.column_stack([p, uv]), 5), axis=0, return_inverse=True)
                p, uv, t = joined[:, :3], joined[:, 3:], back.reshape(-1, 3)
            # From the end that is nearest to the trunk, so that it still hangs on its branch.
            root = p[np.hypot(p[:, 0], p[:, 1]).argmin()]
            p = root + (p - root) * larger
            flat = unit(np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]).sum(0))
            sees, outward = crown.outward(p)
            flat = flat * np.sign(flat @ outward.mean(0) or 1)
            c = np.array(tint) * self.k.rng.uniform(0.86, 1.12) * (1, self.k.rng.uniform(0.95, 1.05), 1)
            out.append(shape(p, uv, unit(0.45 * flat + 0.75 * outward), sees[:, None], c, sheet, 0, t))
        return out

    def wood(self, mesh, crown, word, sheet, most):
        """Bark, whose sheet repeats: the largest parts, up to so many triangles."""
        out = []
        size = lambda i: np.ptp(mesh.v[mesh.t[i]].reshape(-1, 3), 0).max()
        for i in sorted(mesh.islands(mesh.of(word)), key=size, reverse=True):
            most -= len(i)
            if most < 0:
                break
            rows = np.column_stack([mesh.t[i].ravel(), np.round(mesh.uv[i].reshape(-1, 2), 5)])
            joined, back = np.unique(rows, axis=0, return_inverse=True)
            at = joined[:, 0].astype(int)
            uv = joined[:, 1:] - np.floor(joined[:, 1:].min(0))
            uv *= min(1, 15.9 / max(uv.max(), 1e-6))
            sees, _ = crown.outward(mesh.v[at])
            out.append(shape(mesh.v[at], uv, mesh.n[at], np.clip(sees + 0.1, 0, 1)[:, None], TINTS["bark"], sheet, 1, back.reshape(-1, 3)))
        return out

    # ---- Trees

    def conifer(self, folder, letter, leaf_sheet, bark_sheet, word, share, larger):
        coarse, = self.k.load(folder, [f"{folder}_{letter}_LOD2"])
        whole = Mesh(coarse.data)
        crown = Crown(whole.v[np.unique(whole.t[whole.of("twig")])])
        trunk_sheet = self.k.scan(folder, f"{folder}_trunk_{letter}", alpha=False)
        trunk = lambda count: self.wood(whole.thinned("trunk", count), crown, "trunk", trunk_sheet, 10**9)
        branches = lambda count: self.wood(whole.thinned("bark", count), crown, "bark", bark_sheet, count)
        is_pine = word == "pine"
        # The pine's cones and single needles are more than all the rest.
        twigs = lambda share, larger, as_cards: self.leaves(whole, crown, "twig", leaf_sheet, TINTS[word], share, larger, as_cards, 40 if is_pine else 10**9)
        near = trunk(700) + branches(2200) + twigs(share, larger, is_pine)
        middle = trunk(140) + branches(260) + twigs(share * 0.32, larger * 1.55, True)
        full = trunk(700) + branches(3000) + twigs(share * (1.5 if is_pine else 1.0), 1.1, is_pine)
        shapes = [together(near), together(middle), self.k.from_afar(together(full), folder + letter)]
        say(folder, letter, "triangles", [len(t) for _, t in shapes], "tall", round(crown.tall, 1))
        self.k.remove(coarse)
        self.forest.append(together(full))
        return shapes

    def broad(self, number, bark_sheet, spray_sheet, spray):
        """A broadleaf tree 15 m high. Its leaves are cards with a spray of them each."""
        whole = self.broad_scan
        SCALE = 3.3
        parts = whole.islands(whole.of("leaves"))
        middles = np.array([whole.v[np.unique(whole.t[i])].mean(0) for i in parts]) * SCALE
        crown = Crown(middles)
        trunk = lambda word, count: [(np.concatenate([c[:, :3] * SCALE, c[:, 3:]], 1), t) for c, t in self.wood(whole.thinned(word, count * 2), scaled_crown, "", bark_sheet, count * 3)]
        scaled_crown = Crown(middles / SCALE)

        def sprays(count, size):
            chosen = middles[self.k.rng.choice(len(middles), count, replace=count > len(middles))]
            sees, outward = crown.outward(chosen)
            out = []
            for p, one_sees, way in zip(chosen, sees, outward):
                left, top = 0.5 * self.k.rng.integers(2), 0.5 * self.k.rng.integers(2)
                # Leaves lie flat, and hang a little on the outside.
                up = unit(np.array([0, 0, 1.0]) + 0.9 * way + self.k.rng.normal(0, 0.45, 3))
                across = unit(np.cross(up, self.k.rng.normal(0, 1, 3)))
                ahead = np.cross(up, across)
                half = 0.5 * size * self.k.rng.uniform(0.75, 1.25)
                corners = p + half * np.array([-across - ahead, across - ahead, across + ahead, -across + ahead])
                uv = np.array([left, top]) + 0.5 * np.array([[0.02, 0.98], [0.98, 0.98], [0.98, 0.02], [0.02, 0.02]])
                colour = np.array(TINTS["broad"]) * self.k.rng.uniform(0.82, 1.15) * (self.k.rng.uniform(0.92, 1.1), 1, 1)
                out.append(shape(corners, uv, unit(0.4 * up + 0.8 * way), one_sees, colour, spray_sheet, 0, [[0, 1, 2], [0, 2, 3]]))
            return out

        near = trunk("trunk", 260) + trunk("branches", 700) + sprays(1300, spray * 1.42)
        middle = trunk("trunk", 90) + trunk("branches", 60) + sprays(340, spray * 2.4)
        full = together(trunk("trunk", 260) + trunk("branches", 900) + sprays(3600, spray * 1.05))
        self.forest.append(full)
        shapes = [together(near), together(middle), self.k.from_afar(full, f"broad{number}", 0.78)]
        say("broad", number, "triangles", [len(t) for _, t in shapes], "leaves", len(parts), "tall", round(crown.tall, 1))
        return shapes

    def sprays_of(self, folder, names, leaf_sheet):
        """A sheet with four sprays of leaves seen from above, and how many m wide each is there."""
        both, wide = np.zeros((SIDE, SIDE, 4), np.float32), 0.0
        things = self.k.load(folder, names)
        wide = max(max(thing.dimensions[:2]) for thing in things) * 1.04
        for number, thing in enumerate(things):
            mesh = Mesh(thing.data)
            corners = mesh.v[mesh.t].reshape(-1, 3)
            corners = corners - (corners.min(0) + corners.max(0)) / 2
            whole = shape(corners, mesh.uv.reshape(-1, 2), (0, 0, 1), 1.0, (1, 1, 1), leaf_sheet, 0, np.arange(len(corners)))
            seen, camera = self.k.set_up(whole, f"spray{number}")
            half = SIDE // 2
            both[number // 2 * half : (number // 2 + 1) * half, number % 2 * half : (number % 2 + 1) * half] = self.k.shot(camera, (0, 0, 50), (0, 0, 0), wide, half, half)
            self.k.remove(seen)
            self.k.remove(thing)
        return self.k.as_sheet(both), wide

    # ---- Forest that is only a picture

    def wall(self, name):
        """Some 16 m of dense forest: nothing is to be seen through its lower part."""
        WIDE, TALL = 16.0, 26.0
        parts = []
        for row in range(3):
            for i in range(5):
                corners, triangles = self.forest[self.k.rng.integers(len(self.forest))]
                size, turn = self.k.rng.uniform(0.8, 1.25) * (1 if row else 0.85), self.k.rng.uniform(0, 2 * np.pi)
                # It goes on at its ends, so that two walls beside each other match about.
                x = (i + self.k.rng.uniform(-0.4, 0.4)) / 5 * WIDE
                for aside in (-WIDE, 0, WIDE):
                    c = corners.copy()
                    c[:, 0] = size * (corners[:, 0] * np.cos(turn) - corners[:, 1] * np.sin(turn)) + x - WIDE / 2 + aside
                    c[:, 1] = size * (corners[:, 0] * np.sin(turn) + corners[:, 1] * np.cos(turn)) + 3.2 * row
                    c[:, 2] *= size
                    # The rows behind are darker.
                    c[:, 8] *= 1 - 0.25 * row
                    parts.append((c, triangles))
        thing, camera = self.k.set_up(together(parts), name)
        seen = self.k.shot(camera, (0, -100, TALL / 2), (np.pi / 2, 0, 0), TALL, int(SIDE * WIDE / TALL) // 2 * 2, SIDE)
        self.k.remove(thing)
        wide = np.asarray([np.interp(np.linspace(0, seen.shape[1] - 1, SIDE), np.arange(seen.shape[1]), row[:, k]) for row in seen for k in range(4)], np.float32).reshape(SIDE, 4, SIDE).transpose(0, 2, 1)
        # The gaps between trunks are dark.
        height = 1 - (np.arange(SIDE) + 0.5) / SIDE
        fill = np.clip((0.44 - height) / 0.08, 0, 1)[:, None] * (1 - wide[..., 3])
        wide[..., :3] += fill[..., None] * np.array([0.010, 0.016, 0.008])
        wide[..., 3] += fill
        # Its upper part gets narrower, or else a crown at its end would be cut straight.
        at = np.abs(np.linspace(-1, 1, SIDE))[None]
        ragged = sum(0.05 / k * np.sin(height[:, None] * 40 * k + 9 * k + 2 * np.sign(np.linspace(-1, 1, SIDE))[None]) for k in (1, 2.3, 5.1))
        wide *= np.clip((1 - 1.5 * np.maximum(height[:, None] - 0.40, 0) + ragged * (height[:, None] > 0.40) - at) * 40 + 1, 0, 1)[..., None]
        sheet = self.k.as_sheet(wide, 1.1)
        p = np.array([[x * WIDE / 2, 0, z * TALL] for z in (0, 0.5, 1) for x in (-1, 0, 1)])
        uv = np.array([[0.5 + x * 0.499, 0.997 - 0.994 * z] for z in (0, 0.5, 1) for x in (-1, 0, 1)])
        normal = unit(np.array([[0.5 * x, -0.9, 0.2 + 0.7 * z] for z in (0, 0.5, 1) for x in (-1, 0, 1)]))
        t = [[r * 3 + c, r * 3 + c + 1, r * 3 + c + 4] for r in range(2) for c in range(2)] + [[r * 3 + c, r * 3 + c + 4, r * 3 + c + 3] for r in range(2) for c in range(2)]
        say(name)
        # As bark, since what counts as leaves fades where it is seen from its edge, and one looks along these on every straight.
        return [shape(p, uv, normal, 0.75, (0.9, 0.9, 0.9), sheet, 1, t)] * 3

    # ---- What is low

    def low(self, folder, name, sheet, tint, tall, word="", share=(1.0, 0.4), larger=(1.0, 1.6), cards=(False, False), foot=None):
        """A plant of a scan, `tall` m high, whole and in larger parts. `foot` is a sheet for its bark."""
        thing, = self.k.load(folder, [name])
        mesh = Mesh(thing.data)
        size = tall / np.ptp(mesh.v[:, 2])
        mesh.v = mesh.v * size
        mesh.v[:, 2] -= mesh.v[:, 2].min()
        crown = Crown(mesh.v)
        stem = lambda count: self.wood(mesh.thinned("branches", count * 2), crown, "", foot, count) if foot is not None else []
        out = [together(self.leaves(mesh, crown, word, sheet, tint, s, l, c) + stem(n)) for s, l, c, n in zip(share, larger, cards, (120, 30))]
        self.k.remove(thing)
        say(name, "triangles", [len(t) for _, t in out])
        return [*out, None]

    def stump(self, folder, name, sheet, count, size):
        thing, = self.k.load(folder, [name])
        mesh = Mesh(thing.data)
        mesh.v = mesh.v * size
        mesh.v[:, 2] -= mesh.v[:, 2].min() + 0.05
        crown = Crown(np.maximum(mesh.v, 0.01))
        out = [together(self.wood(mesh.thinned("", n), crown, "", sheet, 10**9)) for n in (count, count // 5)]
        self.k.remove(thing)
        return [*out, None]

    # ---- Grass, a square metre each

    def cards(self, count, rects, sheet, tint, height, wide, rows, dark, half=(1.0, 1.0)):
        out = []
        for _ in range(count):
            left, top, right, bottom = np.array(rects[self.k.rng.integers(len(rects))]) / 640
            h = height * self.k.rng.uniform(0.7, 1.3)
            w = h * (right - left) / (bottom - top) * wide
            turn, lean = self.k.rng.uniform(0, 2 * np.pi), self.k.rng.normal(0, 0.35)
            across, ahead = np.array([np.cos(turn), np.sin(turn), 0]), np.array([-np.sin(turn), np.cos(turn), 0])
            foot = np.array([*(self.k.rng.uniform(-1, 1, 2) * half), -0.012])
            p, uv, n, sees = [], [], [], []
            for v in np.linspace(0, 1, rows + 1):
                for u in (0, 1):
                    p.append(foot + across * w * (u - 0.5) + ahead * lean * h * v * v + np.array([0, 0, h * v]))
                    uv.append([left + (right - left) * u, bottom + (top - bottom) * v])
                    n.append(np.array([0, 0, 1.0]) + ahead * 0.25 * np.sign(lean) + across * (u - 0.5) * 0.4)
                    sees.append(dark + (1 - dark) * v**0.8)
            t = [q for r in range(rows) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
            dry = self.k.rng.random() < 0.07
            c = np.array(tint) * self.k.rng.uniform(0.8, 1.15) * ((1.18, 1.0, 0.85) if dry else (1, 1, 1))
            out.append(shape(p, uv, unit(np.array(n)), np.array(sees)[:, None], c, sheet, 0, t))
        return out

    def square(self, tuft_sheet, blade_sheet):
        """Of a lawn, 2 m wide. It stands on the lawn that is painted on the ground, which goes on where this ends."""
        near = self.cards(540, TUFTS, tuft_sheet, TINTS["tuft"], 0.095, 0.95, 2, 0.25) + self.cards(200, BLADES[-4:], blade_sheet, TINTS["blade"], 0.12, 0.55, 2, 0.3)
        middle = self.cards(210, TUFTS, tuft_sheet, TINTS["tuft"], 0.11, 1.75, 1, 0.35)
        return [together(near), together(middle), None]

    def long_grass(self, tuft_sheet, blade_sheet):
        """A metre of what no mower reaches, along a wall."""
        half = (0.55, 0.22)
        dry = tuple(np.array(TINTS["blade"]) * (1.12, 1.0, 0.85))
        near = self.cards(70, BLADES, blade_sheet, dry, 0.34, 0.8, 3, 0.3, half) + self.cards(26, TUFTS, tuft_sheet, TINTS["tuft"], 0.15, 1.1, 2, 0.25, half)
        middle = self.cards(24, BLADES, blade_sheet, dry, 0.36, 1.5, 1, 0.35, half)
        return [together(near), together(middle), None]

    def reeds(self, blade_sheet):
        half = (0.8, 0.5)
        tint = tuple(np.array(TINTS["blade"]) * (1.05, 0.92, 0.72))
        return [together(self.cards(n, BLADES[-4:], blade_sheet, tint, 1.55, wide, rows, 0.25, half)) for n, wide, rows in ((60, 0.42, 3), (22, 0.8, 1))] + [None]

    def canopy(self, trees):
        """Some 16 m of the forest's inside, which one sees only from the air."""
        parts = []
        for i in range(7):
            corners, triangles = trees[self.k.rng.integers(len(trees))]
            c, turn, size = corners.copy(), self.k.rng.uniform(0, 2 * np.pi), self.k.rng.uniform(0.75, 1.15)
            x, y, nx, ny = corners[:, 0], corners[:, 1], corners[:, 5], corners[:, 6]
            at = np.array([i % 3 - 1, i // 3 - 1]) * 5.4 + self.k.rng.uniform(-2, 2, 2)
            c[:, 0], c[:, 1], c[:, 2] = size * (np.cos(turn) * x - np.sin(turn) * y) + at[0], size * (np.sin(turn) * x + np.cos(turn) * y) + at[1], corners[:, 2] * size
            c[:, 5], c[:, 6] = np.cos(turn) * nx - np.sin(turn) * ny, np.sin(turn) * nx + np.cos(turn) * ny
            c[:, 9:12] *= self.k.rng.uniform(0.8, 1.1)
            parts.append((c, triangles))
        return [None, None, together(parts)]

    def litter(self, name):
        """Old leaves on the ground, 5 m wide, with a ragged edge."""
        at = np.stack(np.meshgrid(*[np.linspace(-1, 1, SIDE)] * 2), -1)
        around, away = np.arctan2(at[..., 1], at[..., 0]), np.hypot(at[..., 0], at[..., 1])
        edge = 0.80 + sum(0.13 / k ** 0.7 * np.sin(k * around + self.k.rng.uniform(0, 6.28)) for k in (2, 3, 5, 9, 17, 31))
        seen = self.k.pixels(name, "Diffuse.jpg")
        step = len(seen) // SIDE
        seen = seen.reshape(SIDE, step, SIDE, step, 4).mean((1, 3))
        sheet = self.k.add_sheet(seen, np.clip((edge - away) * 12 + 0.5, 0, 1)[..., None])
        corners = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]])
        flat = shape(np.column_stack([corners * 2.5, np.full(4, 0.07)]), corners * 0.499 + 0.5, (0, 0, 1), 0.62, (0.46, 0.47, 0.44), sheet, 1, [[0, 1, 2], [0, 2, 3]])
        return [flat, flat, None]
