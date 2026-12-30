"""Vines in rows. A shape is five plants of a row, with their post and wires, and an end post is one of its own.

A thing stands upright on a slope, so there is a shape for each slope: `row_a_30` rises 30 cm for each m along x. One that falls is the
same turned round. Places say which one fits. The last shape shows from about 10 m on, so it is what one mostly sees from the road.
"""
import numpy as np

from lib.files import SIDE, colours
from lib.growing import BLADES, Growing
from lib.shapes import coded, shape, together, unit
from lib.solids import FOOT, Solids, same

THREADS = 4
PLANT, PLANTS = 1.25, 5
LONG = PLANT * PLANTS
WIRES = (0.80, 1.25, 1.70)
SLOPES = {"a": range(0, 50, 5), "b": range(15, 40, 5)}
# Of the soil: how it rises along x and to y, in cm for each m.
RISE, ASIDE = range(0, 40, 3), range(-54, 55, 6)
# The lowest leaves. The picture from the side goes on for a quarter of LONG from there.
LOW = 0.55
# On the scan of leaves: the middles of nine, and half of one's size. All look up.
SCAN, HALF = ("LeafSet025", "LeafSet025_2K-JPG_Color.jpg", "LeafSet025_2K-JPG_Opacity.jpg"), 0.158
MIDDLES = [(u, v) for u in (0.166, 0.502, 0.835) for v in (0.160, 0.493, 0.826)]
# On our own sheet: three sprays of leaves, and in its last quarter three leaves and a bunch of grapes.
SPRAYS = [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5)]
SPRAY = 0.62  # m that one shows
END = LONG / 4 * (SIDE // 6) / (SIDE // 4)  # m that a picture of a row from its end shows
LEAVES, GRAPES = [(0.5, 0.5), (0.75, 0.5), (0.5, 0.75)], (0.75, 0.75)


def half_wide(z):
    """Of the canopy at some height, in m."""
    return np.interp(z, (0.55, 0.85, 1.2, 1.7, 2.1), (0.14, 0.28, 0.31, 0.22, 0.05))


class Vines(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.bark, self.wood, self.steel = (k.surface(name) for name in ("bark", "planks_grey", "steel_painted"))
        self.scan = k.add_sheet(k.squared(SCAN[0], SCAN[1]), k.squared(SCAN[0], SCAN[2])[..., :1])
        self.white = k.add_sheet(np.full((SIDE, SIDE, 3), 0.735, np.float32))
        self.sprays = self.sheet_of_sprays()

    # ---- Parts

    def quad(self, at, tip, face, size, uv, sheet, sees, colour, fold=0.0, normal=None, wide=1.0):
        """A card around `at`, whose picture's top is at `tip`. With `fold`, its sides are bent back along its middle."""
        up = unit(np.asarray(tip, float))
        right = unit(np.cross(up, face))
        n = np.cross(right, up)
        (left, top), across = uv, 0.5 if sheet != self.scan and uv in SPRAYS else 0.25
        if sheet == self.scan:
            left, top, across = left - HALF, top - HALF, 2 * HALF
        columns = (-1, 0, 1) if fold else (-1, 1)
        p = [at + size * (right * c * wide + up * r) - n * fold * size * abs(c) for r in (-1, 1) for c in columns]
        t = [[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]] if fold else [[0, 1, 3], [0, 3, 2]]
        where = [[left + across * (0.01 + 0.98 * (c + 1) / 2), top + across * (0.99 - 0.98 * (r + 1) / 2)] for r in (-1, 1) for c in columns]
        return shape(p, where, n if normal is None else normal, sees, colour, sheet, 0, t)

    def tube(self, line, radius, sides, sheet, colour, sees=0.6):
        """Round, along places that go up or along the row."""
        line, radius = np.asarray(line, float), np.broadcast_to(radius, len(line))
        along = unit(np.gradient(line, axis=0))
        side = unit(np.cross(along, (0, 1.0, 0)))
        front = np.cross(side, along)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        out = np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * front[:, None]
        p = line[:, None] + radius[:, None, None] * out
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        uv = np.stack(np.broadcast_arrays(np.arange(sides + 1)[None] * 0.05, far[:, None] / 1.0), -1)
        n = sides + 1
        t = [q for r in range(len(line) - 1) for i in range(sides) for q in ([r * n + i, r * n + i + 1, r * n + n + i + 1], [r * n + i, r * n + n + i + 1, r * n + n + i])]
        return shape(p.reshape(-1, 3), uv.reshape(-1, 2), out.reshape(-1, 3), sees, colour, sheet, 1, t)

    def leaf_at(self, at, side, size, sheet, uv, sees=None, colour=None, fold=0.0):
        """One that hangs on the outside of the row, `side` 1 or -1, and turns to the light."""
        rng = self.k.rng
        out = unit(np.array([rng.normal(0, 0.55), side, rng.uniform(0.0, 0.9)]))
        tip = np.array([rng.normal(0, 0.5), 0.35 * side, -1.0])
        # As the canopy as a whole, or each leaf would have a light of its own.
        normal = unit(0.55 * out + np.array([0, 0.55 * side, 0.35]))
        return self.quad(np.asarray(at, float), tip - out * (tip @ out), out, size, uv, sheet, self.sees(at) if sees is None else sees, colour or self.tint(at), fold, normal)

    @staticmethod
    def sees(at):
        """How much of the sky, by how deep in the row it is."""
        deep = np.clip(abs(at[1]) / half_wide(at[2]), 0, 1.15)
        return float(np.clip(0.30 + 0.42 * deep ** 1.5 + 0.28 * np.clip((at[2] - 0.6) / 1.4, 0, 1), 0.25, 1))

    def tint(self, at):
        """The tips are younger and paler, and here and there a leaf is yellow."""
        rng = self.k.rng
        young = np.clip((at[2] - 1.65) / 0.45, 0, 1) * rng.uniform(0.3, 1)
        c = np.array([1 + 0.25 * young, 1 + 0.18 * young, 1 + 0.2 * young]) * rng.uniform(0.80, 1.18)
        return tuple(c * ((1.45, 1.15, 0.9) if rng.random() < 0.03 else (rng.uniform(0.93, 1.08), 1, 1)))

    # ---- Our own sheets

    def vine_green(self, seen, times=1.0):
        """Makes what a picture shows as bright as the table says, whatever its shade was."""
        solid = seen[..., 3] > 0.3
        seen[..., :3] *= np.array(colours()["vine"]) * times / np.maximum(seen[solid][:, :3].mean(0), 1e-4)
        return seen

    def shown(self, parts, name, wide):
        """The picture of some parts around 0 as seen from the front, `wide` m of them."""
        thing, camera = self.k.set_up(together(parts), name)
        seen = self.k.shot(camera, (0, -50, 0), (np.pi / 2, 0, 0), wide, int(wide / SPRAY * SIDE / 2 + 0.5) if wide >= SPRAY else SIDE // 4, SIDE // 2 if wide >= SPRAY else SIDE // 4)
        self.k.remove(thing)
        return seen

    def sheet_of_sprays(self):
        rng, whole = self.k.rng, np.zeros((SIDE, SIDE, 4), np.float32)
        put = lambda uv, seen: whole.__setitem__((slice(int(uv[1] * SIDE), int(uv[1] * SIDE) + len(seen)), slice(int(uv[0] * SIDE), int(uv[0] * SIDE) + len(seen))), seen)
        for number, uv in enumerate(SPRAYS):
            parts = []
            for i in range(52):
                # Along a shoot, the tips outside and before the rest.
                x, z = np.array([rng.uniform(-0.23, 0.23), rng.uniform(-0.22, 0.24)])
                deep = i / 51
                sees = 0.45 + 0.55 * deep
                out = unit(np.array([rng.normal(0, 0.35), -1, rng.uniform(-0.1, 0.7)]))
                tip = np.array([x * 2 + rng.normal(0, 0.35), 0, -1.0])
                parts.append(self.quad(np.array([x, -0.1 * deep, z]), tip - out * (tip @ out), out, rng.uniform(0.045, 0.072), MIDDLES[rng.integers(9)], self.scan, sees, (1, 1, 1), 0.15))
            put(uv, self.vine_green(self.shown(parts, f"spray{number}", SPRAY)))
        for number, uv in enumerate(LEAVES):
            leaf = [self.quad(np.zeros(3), (0, 0, 1.0), (0, -1.0, 0), 0.1, MIDDLES[(0, 3, 7)[number]], self.scan, 1.0, (1, 1, 1))]
            put(uv, self.vine_green(self.shown(leaf, f"leaf{number}", 0.2)))
        put(GRAPES, self.grapes())
        solid = whole[..., 3:] > 0.3
        mean = np.array(colours()["vine"])
        whole[..., :3] = np.where(solid, whole[..., :3] / np.maximum(whole[..., 3:], 0.3), mean)
        return self.k.add_sheet(coded(whole[..., :3]), np.minimum(whole[..., 3:] * 1.1, 1))

    def grapes(self):
        """Green ones, still hard. Each is a ball of its own."""
        rng, parts = self.k.rng, []
        q, h = np.linspace(0, 2 * np.pi, 13), np.linspace(-1, 1, 8)
        w = np.sqrt(1 - h * h)
        ball = np.stack([np.outer(w, np.cos(q)), np.outer(w, np.sin(q)), np.repeat(h[:, None], 13, 1)], -1).reshape(-1, 3)
        t = [k for r in range(7) for i in range(12) for k in ([r * 13 + i, r * 13 + i + 1, r * 13 + i + 14], [r * 13 + i, r * 13 + i + 14, r * 13 + i + 13])]
        for i in range(75):
            z = 0.075 - 0.15 * (i + 0.5) / 75
            wide = 0.042 * np.clip((z + 0.10) / 0.12, 0.25, 1)
            a = rng.uniform(0, 6.28)
            at = np.array([wide * np.cos(a), wide * np.sin(a), z])
            sees = np.clip(0.45 + 0.55 * ball @ np.array([-0.3, -0.6, 0.74]), 0.2, 1)[:, None]
            parts.append(shape(at + ball * 0.0095, np.full((len(ball), 2), 0.5), ball, sees * rng.uniform(0.85, 1), (1, 1, 1), self.white, 1, t))
        seen = self.shown(parts, "grapes", 0.2)
        solid = seen[..., 3] > 0.3
        seen[..., :3] *= np.array(colours()["vine_young"]) * 1.15 / seen[solid][:, :3].mean(0)
        return seen

    # ---- Five plants

    def plants(self, is_young):
        """What stems, arms and shoots are, and where they hold leaves: for each plant its x and how dense it is."""
        rng = self.k.rng
        out = []
        for i in range(PLANTS):
            young = i == is_young
            x = (i + 0.5) * PLANT - LONG / 2 + rng.uniform(-0.08, 0.08)
            t = np.linspace(0, 1, 7)
            lean = rng.normal(0, 0.05, 2)
            stem = np.column_stack([x + lean[0] * np.sin(2.6 * t) + 0.012 * rng.normal(size=7), lean[1] * np.sin(3 * t) + 0.012 * rng.normal(size=7), FOOT + (0.80 - FOOT) * t])
            out.append((x, young, stem, (0.016 if young else 0.040 - 0.012 * t) * (1 + (0.05 if young else 0.16) * rng.normal(size=7))))
        return out

    def wooden(self, plants, sides, arms):
        parts, brown = [], self.k.colour("bark", 0.9)
        for x, young, stem, thick in plants:
            keep = slice(None) if sides > 3 else [0, 4, 6]
            parts.append(self.tube(stem[keep], np.broadcast_to(thick, 7)[keep] * (1 if sides > 3 else 1.15), sides, self.bark, brown, np.linspace(0.75, 0.4, 7)[keep].repeat(sides + 1)[:, None]))
            if arms and not young:
                for way in (1, -1):
                    line = np.column_stack([np.linspace(0, way * 0.6, 4) + stem[-1, 0], np.linspace(stem[-1, 1], 0, 4), 0.79 + 0.03 * self.k.rng.normal(size=4)])
                    parts.append(self.tube(line, np.linspace(0.02, 0.01, 4), 4, self.bark, brown, 0.45))
        return parts

    def post(self, sides=4):
        grey = self.k.colour("planks_grey", 0.95)
        return self.log((0, 0.05, FOOT), (0.01, 0.05, 1.98), 0.036, sides, self.wood, colour=grey)

    def canopy(self, plants, count, make):
        """`count` places for each m of the row, more where shoots are, on both sides."""
        rng, out = self.k.rng, []
        knots = np.linspace(-LONG / 2, LONG / 2, 3 * PLANTS + 1)
        around = lambda low, high: np.interp(np.arange(3 * PLANTS + 1) % (3 * PLANTS), np.arange(3 * PLANTS), rng.uniform(low, high, 3 * PLANTS))
        bushy, tall = around(0.72, 1.2), around(1.66, 1.95)
        # Some shoots rise above the others.
        shoots = rng.uniform(-LONG / 2, LONG / 2, 2 * PLANTS)
        for i in range(int(count * LONG)):
            x = rng.uniform(-LONG / 2, LONG / 2)
            if plants[min(int((x / LONG + 0.5) * PLANTS), PLANTS - 1)][1] and rng.random() < 0.72:
                continue
            high, side = np.interp(x, knots, tall), rng.choice((-1, 1))
            z = LOW + 0.08 + (high - LOW - 0.08) * rng.beta(1.25, 1.1)
            if i % 16 == 0:
                x, z = rng.choice(shoots) + rng.normal(0, 0.04), high + rng.uniform(-0.05, 0.22)
            out.append(make(np.array([x, side * half_wide(z) * np.interp(x, knots, bushy) * rng.uniform(0.45, 1.05), z]), side))
        return out

    def near(self, plants):
        rng = self.k.rng
        parts = self.wooden(plants, 6, True) + self.post(7)
        zinc = self.k.colour("zinc", 0.8)
        for z in WIRES:
            parts.append(self.tube([(-LONG / 2, 0.01, z), (LONG / 2, 0.01, z)], 0.0022, 3, self.steel, zinc))
        parts += self.canopy(plants, 13, lambda at, side: self.spray(at * (1, 0.7, 1), side, 0.29, 0.85))
        parts += self.canopy(plants, 85, lambda at, side: self.leaf_at(at, side, rng.uniform(0.05, 0.078), self.sprays, LEAVES[rng.integers(3)]))
        for x, young, *_ in plants:
            for _ in range(0 if young else rng.integers(2, 5)):
                at = np.array([x + rng.uniform(-0.55, 0.55), rng.choice((-1, 1)) * rng.uniform(0.10, 0.2), rng.uniform(0.62, 0.78)])
                turn = rng.uniform(0, 3)
                for more in (0, np.pi / 2):
                    face = np.array([np.cos(turn + more), np.sin(turn + more), 0])
                    parts.append(self.quad(at, (0, 0, 1.0), face, 0.095, GRAPES, self.sprays, 0.7, (1, 1, 1), normal=unit(np.array([0, np.sign(at[1]), 0.6]))))
        return parts

    def spray(self, at, side, size, dark=1.0):
        rng = self.k.rng
        # Every fifth looks along the row, for who looks along it.
        ahead = rng.choice((-1, 1)) * rng.uniform(1.5, 3) if rng.random() < 0.22 else rng.normal(0, 0.4)
        out = unit(np.array([ahead, side, rng.uniform(-0.1, 0.5)]))
        tip = np.array([rng.normal(0, 0.35), 0, rng.choice((-1, 1))])
        normal = unit(0.35 * out + np.array([0, 0.75 * side, 0.4]))
        return self.quad(at, tip - out * (tip @ out), out, size * rng.uniform(0.85, 1.15), SPRAYS[rng.integers(3)], self.sprays, self.sees(at) * dark, self.tint(at), normal=normal)

    def middle(self, plants):
        return self.wooden(plants, 3, False) + self.post(4) + self.canopy(plants, 24, lambda at, side: self.spray(at * (1, 0.9, 1), side, 0.33))

    # ---- From afar

    def from_the_side(self, all_of):
        """One sheet with a strip for each of up to four rows, which goes on at its ends."""
        whole = np.zeros((SIDE, SIDE, 4), np.float32)
        quarter = SIDE // 4
        for number, plants in enumerate(all_of):
            leaves = self.canopy(plants, 480, lambda at, side: self.leaf_at(at, side, self.k.rng.uniform(0.05, 0.08), self.scan, MIDDLES[self.k.rng.integers(9)]))
            on = [(np.concatenate([c[:, :1] + by, c[:, 1:]], 1), t) for c, t in leaves for by in (-LONG, 0, LONG)]
            thing, camera = self.k.set_up(together(on), f"row{number}")
            middle = LOW + LONG / 8
            seen = self.k.shot(camera, (0, -50, middle), (np.pi / 2, 0, 0), LONG, SIDE, quarter)
            self.k.remove(thing)
            whole[number * quarter : (number + 1) * quarter] = seen
            if number < 2:
                # The same from its end, a plant and a half deep: three for each, in the third strip.
                for i, x in enumerate((-1.9, 0.0, 1.9)):
                    some = [(c - np.eye(1, 14)[0] * x, t) for c, t in on if abs(c[:, 0].mean() - x) < 0.5]
                    thing, camera = self.k.set_up(together(some), f"end{number}{i}")
                    end = self.k.shot(camera, (50, 0, middle), (np.pi / 2, 0, np.pi / 2), LONG / 4, SIDE // 6, quarter)
                    self.k.remove(thing)
                    at = (3 * number + i) * (SIDE // 6)
                    whole[2 * quarter : 3 * quarter, at : at + SIDE // 6] = end
        self.vine_green(whole)
        whole[3 * quarter :] = self.ground()
        solid = whole[..., 3:] > 0.3
        whole[..., :3] = np.where(solid, whole[..., :3] / np.maximum(whole[..., 3:], 0.3), np.array(colours()["vine"]))
        return self.k.add_sheet(coded(whole[..., :3]), np.minimum(whole[..., 3:] * 1.15, 1))

    def ground(self):
        """Three round pieces of worn earth with ragged edges, as seen from above, and a tuft of dry weeds from the side."""
        rng, side, out = self.k.rng, SIDE // 4, []
        seen = self.k.squared("farm_soil", "Diffuse.jpg")[..., :3]
        light = np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)
        light = light.reshape(SIDE // 2, 2, SIDE // 2, 2, 3).mean((1, 3))
        earth, mud, stone, lawn = (np.array(colours()[name]) for name in ("earth", "mud", "vineyard_stone", "lawn"))
        light *= (earth + mud) / 2 * 0.72 / light.mean((0, 1))
        at = np.stack(np.meshgrid(*[np.linspace(-1, 1, side)] * 2), -1)
        around, away = np.arctan2(at[..., 1], at[..., 0]), np.hypot(at[..., 0], at[..., 1])
        for number in range(3):
            part = light[side * (number // 2) :, side * (number % 2) :][:side, :side].copy()
            crumbs = part.mean(-1) / part.mean()
            edge = 0.74 + sum(0.10 / k**0.6 * np.sin(k * around + rng.uniform(0, 6.28)) for k in (2, 3, 5, 8, 13, 21, 34))
            inside = edge - away + 0.16 * (crumbs - 1)
            for _ in range(26):
                x, y, a, turn = *rng.uniform(-0.6, 0.6, 2), rng.uniform(0.012, 0.035), rng.uniform(0, 3.1)
                along, across = (at - (x, y)) @ (np.cos(turn), np.sin(turn)), (at - (x, y)) @ (-np.sin(turn), np.cos(turn))
                part[np.hypot(along, across * 1.5) < a] = stone * rng.uniform(0.55, 0.95)
            # Towards the edge there is more and more grass in it.
            green = np.clip(1 - inside / 0.35, 0, 1)[..., None] * np.clip(1.1 - 0.5 * crumbs, 0.2, 1)[..., None]
            part = part * (1 - 0.65 * green) + lawn * 0.6 * 0.65 * green
            out.append(np.dstack([part, np.clip(inside * 9 + 0.5, 0, 1)]))
        blade = self.k.scan("grass_bermuda_01", "grass_bermuda_01", "jpg")
        cards = Growing(self.k).cards(26, BLADES, blade, (1, 1, 1), 0.27, 0.8, 1, 0.45, (0.2, 0.05))
        thing, camera = self.k.set_up(together(cards), "weeds")
        weeds = self.k.shot(camera, (0, -50, 0.24), (np.pi / 2, 0, 0), 0.5, side, side)
        self.k.remove(thing)
        solid = weeds[..., 3] > 0.3
        weeds[..., :3] *= (0.4 * np.array(colours()["blades_dry"]) + 0.4 * np.array(colours()["grass_dry"])) / np.maximum(weeds[solid][:, :3].mean(0), 1e-4)
        return np.concatenate([*out, weeds], 1)

    def soil(self, sheet):
        """Ragged earth along the row, a round piece for each plant, and weeds. It is one shape, since many small places cost the
        processor most."""
        rng, parts = self.k.rng, []
        for i in range(PLANTS):
            number = i % 3
            half = 0.8 * rng.uniform(0.95, 1.15)
            x, y = (i + 0.5) * PLANT - LONG / 2 + rng.uniform(-0.1, 0.1), rng.uniform(-0.08, 0.08)
            turn = rng.uniform(0, 6.28)
            way, across = np.array([np.cos(turn), np.sin(turn), 0]) * half, np.array([-np.sin(turn), np.cos(turn), 0]) * half
            # Two that lie over each other are never at the same height.
            p = [np.array([x, y, 0.012 * (i % 2)]) + way * a + across * b for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            uv = [(number / 4 + 0.25 * a, 0.75 + 0.25 * b) for a, b in ((0.01, 0.99), (0.99, 0.99), (0.99, 0.01), (0.01, 0.01))]
            parts.append(shape(p, uv, (0, 0, 1), 0.72, np.full(3, rng.uniform(0.88, 1.08)), sheet, 1, [[0, 1, 2], [0, 2, 3]]))
        for _ in range(5):
            foot, turn = np.array([rng.uniform(-LONG / 2, LONG / 2), rng.uniform(-0.5, 0.5), -0.05]), rng.uniform(0, 3.1)
            way, up = 0.2 * np.array([np.cos(turn), np.sin(turn), 0]), np.array([0, 0, 0.38])
            uv = [(0.7525, 0.988), (0.9975, 0.988), (0.9975, 0.76), (0.7525, 0.76)]
            parts.append(shape([foot - way, foot + way, foot + way + up, foot - way + up], uv, (0, 0, 1), np.array([0.5, 0.5, 0.9, 0.9])[:, None], (1, 1, 1), sheet, 0, [[0, 1, 2], [0, 2, 3]]))
        return parts

    def far(self, plants, sheet, strip):
        """Both sides, cards across for who looks along the row, and leaves on top."""
        rng, parts = self.k.rng, []
        top = strip / 4
        v = lambda z: top + 0.25 * np.clip((LOW + LONG / 4 - z) / (LONG / 4), 0.012, 0.988)
        columns, rows = np.sort(np.append(np.linspace(-LONG / 2, LONG / 2, 6), (0.2 - LONG / 2, LONG / 2 - 0.2))), (LOW, 1.15, LOW + LONG / 4)
        last = len(columns) - 1
        for side in (1, -1):
            p, uv, n, sees = [], [], [], []
            # They meet within the last 20 cm of both ends, or one would see the lit inside of the other one there.
            for z, y, up, open_ in zip(rows, (0.15, 0.27, 0.06), (-0.1, 0.35, 0.9), (0.62, 0.86, 1.0)):
                for i, x in enumerate(columns):
                    wave = rng.uniform(-0.06, 0.06) if 1 < i < last - 1 else 0
                    p.append((x, side * max(y + wave, 0.02) * (1 if 1 < i < last - 1 else 0.7 if 0 < i < last else 0.04), z))
                    uv.append(((x / LONG + 0.5) * 0.998 + 0.001, v(z)))
                    n.append((0, side, up)), sees.append(open_)
            c = len(columns)
            t = [q for r in range(2) for i in range(c - 1) for q in ([r * c + i, r * c + i + 1, r * c + c + i + 1], [r * c + i, r * c + c + i + 1, r * c + c + i])]
            parts.append(shape(p, uv, unit(np.array(n, float)), np.array(sees)[:, None], (0.88, 0.9, 0.9), sheet, 0, t))
        for x, young, *_ in plants:
            if young:
                continue
            for by in (-0.31, 0.31):
                at, wide = x + by + rng.uniform(-0.12, 0.12), 0.31 * END
                z, left = LOW + LONG / 4, rng.integers(6) * (SIDE // 6) / SIDE
                below = lambda z: 0.5 + 0.25 * np.clip((LOW + LONG / 4 - z) / (LONG / 4), 0.012, 0.988)
                lean = rng.uniform(-0.12, 0.12)
                p = [(at - lean, -wide, LOW), (at + lean, wide, LOW), (at + lean, wide, z), (at - lean, -wide, z)]
                uv = [(left + u * 0.166, below(z)) for u, z in ((0.01, LOW), (0.99, LOW), (0.99, z), (0.01, z))]
                n = unit(np.array([(0, -0.6, 0.5), (0, 0.6, 0.5), (0, 0.4, 0.9), (0, -0.4, 0.9)]))
                parts.append(shape(p, uv, n, np.array([0.35, 0.35, 0.68, 0.68])[:, None], (0.72, 0.74, 0.74), sheet, 0, [[0, 1, 2], [0, 2, 3]]))
            # Leaves on top, which break its even line.
            for by in (rng.uniform(-0.3, 0.3),):
                face = unit(np.array([rng.normal(0, 0.25), rng.normal(0, 0.3), 1.0]))
                at = np.array([x + by, rng.uniform(-0.04, 0.04), rng.uniform(1.70, 1.84)])
                parts.append(self.quad(at, (rng.choice((-1, 1)), 0, 0), face, 0.32, SPRAYS[rng.integers(3)], self.sprays, 0.62, (0.8, 0.82, 0.82), normal=(0, 0, 1.0), wide=0.8))
        brown = self.k.colour("bark", 0.9)
        for x, _, stem, thick in plants:
            parts.append(self.tube(stem[[0, 6]], np.max(thick) * 1.2, 3, self.bark, brown, 0.55))
        return parts + self.post(3)

    def end_post(self, fine):
        """It leans out to +x against the wires, which an anchor in the ground holds."""
        grey = self.k.colour("planks_grey", 0.9)
        top, foot = np.array([0.42, 0, 1.92]), np.array([-0.12, 0, FOOT])
        parts = self.log(foot, top, 0.048 if fine else 0.052, 8 if fine else 4, self.wood, self.wood if fine else None, colour=grey)
        if fine:
            zinc = self.k.colour("zinc", 0.8)
            line = lambda a, b: self.tube([a, b], 0.003, 3, self.steel, zinc)
            parts.append(line(top - (0.03, 0, 0.12), (1.15, 0.001, -0.1)))
            for z in WIRES:
                parts.append(line((-0.9, 0, z), (0.42 * z / 1.92, 0.001, z)))
        return together(parts)


def sloped(parts, slope, aside=0.0):
    corners, triangles = together(parts)
    corners = corners.copy()
    corners[:, 2] += corners[:, 0] * slope + corners[:, 1] * aside
    return corners, triangles


def make(k):
    k.dice(3)
    v = Vines(k)
    rows = {"a": v.plants(-1), "b": v.plants(3)}
    sheet = v.from_the_side(list(rows.values()))
    kinds = {}
    for strip, (letter, plants) in enumerate(rows.items()):
        three = []
        for number, one in enumerate((v.near, v.middle, lambda plants: v.far(plants, sheet, strip))):
            k.dice(100 + 10 * strip + number)
            three.append(one(plants))
        for slope in SLOPES[letter]:
            kinds[f"row_{letter}_{slope:02}"] = [sloped(parts, slope / 100) for parts in three]
        print("KIT vines", letter, "triangles", [len(together(parts)[1]) for parts in three], flush=True)
    kinds["end_post"] = [v.end_post(fine) for fine in (True, False, False)]
    k.dice(200)
    soils = [v.soil(sheet) for _ in range(3)]
    for i, rise in enumerate(RISE):
        for j, aside in enumerate(ASIDE):
            kinds[f"soil_{i:02}_{j:02}"] = same(sloped(soils[(i + j) % 3], rise / 100, aside / 100))
    return kinds
