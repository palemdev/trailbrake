"""The map of the land, which says where cobbles, sand, fields and the like lie on the ground. README.md has the calls, and FORMATS.md
what the file has. `MAP` in the track's land.py says how large it is and which kinds there are.
"""
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt, gaussian_filter

from lib.files import GROUND, OWN, SIDE, Wrong

# As in backend/shaders/land.glsl. The edge of a tile has what is beyond it, so that the smaller copies meet each other, too.
EDGE, KINDS, TURNS = 16, 4, 32
INNER = SIDE - 2 * EDGE
FINER = 4  # so many times as fine a shape is drawn, and then made smaller


def coded(light):
    light = np.clip(light, 0, 1)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


def good_colour(colour):
    colour = np.asarray(colour, float)
    if colour.shape != (3,) or not ((colour >= 0) & (colour <= 1)).all():
        raise Wrong(f"a colour is three numbers from 0 to 1, and not {colour}")
    return colour


class Paint:
    def __init__(self, land, plan):
        self.land = land
        try:
            self.middle, self.wide, self.tiles, kinds = np.array(plan["middle"], float), float(plan["wide"]), plan["tiles"], plan["kinds"]
            self.kinds = {name: (sheet, float(size), float(relief), float(rough), good_colour(colour), *pattern) for name, (sheet, size, relief, rough, colour, *pattern) in kinds.items()}
        except (KeyError, TypeError, ValueError) as error:
            raise Wrong(f"land.py: MAP isn't as README.md has it: {error!r}") from None
        if self.tiles not in (1, 2) or self.wide % 1 or not 64 <= self.wide <= 16384 or self.middle.shape != (2,) or np.abs(self.middle).max() > 50_000 or not 1 <= len(self.kinds) <= KINDS:
            raise Wrong(f"land.py: MAP has tiles 1 or 2, wide in whole m from 64 to 16384, and one to {KINDS} kinds")
        for name, (sheet, size, relief, rough, _, *pattern) in self.kinds.items():
            if pattern not in ([], ["slabs"]) or not 0 <= relief <= 0.1 or not 0 <= rough <= 1 or sheet is not None and not (GROUND - 4 <= sheet < OWN and 0.1 <= size <= 10):
                raise Wrong(f"land.py: the kind {name} of MAP has an impossible number: a sheet from {GROUND - 4} to {OWN - 1} or None, 0.1 to 10 m, and a relief up to 0.1 m")
        self.cells = INNER * self.tiles
        self.cell = self.wide / self.cells
        # In quarters of a m, as the file has it.
        self.low = np.round((self.middle - self.wide / 2) * 4) / 4
        # The first of the shares is that of the game's own ground.
        self.shares = np.zeros((self.cells, self.cells, KINDS + 1), np.float32)
        self.shares[..., 0] = 1
        self.colour, self.has = np.zeros((self.cells, self.cells, 3), np.float32), np.zeros((self.cells, self.cells), np.float32)
        self.way = np.zeros((self.cells, self.cells), np.uint8)
        self.is_used = False

    # ---- The calls. Rows of the arrays go to the north, and columns to the east

    def area(self, points, kind, soft=1.5, colour=None, way=None, much=1.0):
        """What is inside of these points, x and y in the world."""
        self.lay([points], kind, soft, colour, way, much)

    def line(self, points, wide, kind, soft=1.5, colour=None, way=None, much=1.0):
        """A path along these points."""
        points = self.good(points, 2)
        if not wide > 0:
            raise Wrong("a line has to be wider than 0")
        shapes = []
        for a, b in zip(points, points[1:]):
            long = np.hypot(*(b - a))
            if long > 1e-6:
                aside = np.array([a[1] - b[1], b[0] - a[0]]) / long * wide / 2
                shapes.append([a + aside, b + aside, b - aside, a - aside])
        # Round ends and bends.
        round_it = np.arange(16) * np.pi / 8
        shapes += [p + wide / 2 * np.column_stack([np.cos(round_it), np.sin(round_it)]) for p in points]
        self.lay(shapes, kind, soft, colour, way, much)

    def beside(self, from_m, to_m, side, near, far, kind, soft=1.5, colour=None, way=None, much=1.0):
        """A strip along the lap, `near` to `far` m behind the wall. It may go past the start line."""
        if side not in (1, -1) or not far > near:
            raise Wrong("side is 1 for the left or -1 for the right, and far is more than near")
        long = (to_m - from_m) % self.land.length
        steps = from_m + np.linspace(0, long, max(2, int(long / 4) + 1))
        inner, outer = (np.array([self.land.beside(d % self.land.length, side, back)[0] for d in steps]) for back in (near, far))
        # Piece by piece, since a strip on the inside of a bend may lie over itself.
        self.lay([[inner[i], inner[i + 1], outer[i + 1], outer[i]] for i in range(len(steps) - 1)], kind, soft, colour, way, much)

    # ---- How it is done

    @staticmethod
    def good(points, least):
        points = np.asarray(points, float)
        if points.ndim != 2 or points.shape[1] != 2 or len(points) < least or not np.isfinite(points).all():
            raise Wrong(f"points are at least {least} pairs of x and y")
        return points

    def lay(self, shapes, kind, soft, colour, way, much):
        """All of the shapes together, as one."""
        if kind is not None and kind not in self.kinds:
            raise Wrong(f"MAP in land.py has no kind {kind}, only {', '.join(self.kinds)}")
        if not 0 <= much <= 1 or not 0 <= soft <= 200:
            raise Wrong("much is from 0 to 1, and soft from 0 to 200 m")
        shapes = [(self.good(shape, 3) - self.low) / self.cell for shape in shapes]
        room = int(np.ceil(soft / self.cell)) + 2
        low = np.floor(np.min([shape.min(0) for shape in shapes], 0)).astype(int) - room
        high = np.ceil(np.max([shape.max(0) for shape in shapes], 0)).astype(int) + room
        low, high = np.maximum(low, 0), np.minimum(high, self.cells)
        if (high <= low).any():
            return
        wide, tall = high - low
        drawn = Image.new("L", (int(wide) * FINER, int(tall) * FINER))
        pen = ImageDraw.Draw(drawn)
        for shape in shapes:
            pen.polygon([tuple(p) for p in (shape - low) * FINER - 0.5], fill=255)
        share = np.asarray(drawn, np.float32).reshape(tall, FINER, wide, FINER).mean((1, 3)) / 255
        if soft > self.cell / 2:
            share = gaussian_filter(share, soft / self.cell / 2.5, mode="nearest")
        share *= much
        at = np.s_[low[1]:high[1], low[0]:high[0]]
        self.is_used = True
        self.shares[at] *= 1 - share[..., None]
        self.shares[at][..., 0 if kind is None else 1 + list(self.kinds).index(kind)] += share
        if kind is None:
            return
        colour = self.kinds[kind][4] if colour is None else good_colour(colour)
        self.colour[at] = self.colour[at] * (1 - share[..., None]) + colour.astype(np.float32) * share[..., None]
        self.has[at] = self.has[at] * (1 - share) + share
        self.way[at][share > 0.3 * much] = int(np.floor((way or 0) / 180 * TURNS + 0.5)) % TURNS

    def layers(self):
        """The raw layers, as `pack map` takes them: the tiles' shares, and then their colours."""
        # Next to what is painted goes its colour, not black, since the graphics card mixes neighbours.
        there = self.has > 0.02
        if not there.any():
            raise Wrong("land.py has a MAP, and nothing is painted on it")
        nearest = tuple(distance_transform_edt(~there, return_distances=False, return_indices=True))
        colour = (self.colour / np.maximum(self.has, 1e-6)[..., None])[nearest]
        alpha = (self.way[nearest] + 0.5) / TURNS
        shares = np.dstack([coded(self.shares[..., 1:4]), self.shares[..., 4]])
        for number, whole in enumerate((shares, np.dstack([coded(colour), alpha]))):
            whole = np.pad(whole, ((EDGE, EDGE), (EDGE, EDGE), (0, 0)), mode="symmetric")
            for down in range(self.tiles):
                for right in range(self.tiles):
                    top, left = down * INNER, right * INNER
                    tile = np.round(whole[top : top + SIDE, left : left + SIDE] * 255).astype(np.uint8)
                    if number + down + right == 0:
                        self.note(tile)
                    yield tile

    def note(self, tile):
        """The numbers of MAP, each in blocks of 4 by 4 pixels in the edge, 20 bits to a block."""
        x, y = np.round((self.low + 2**17) * 4).astype(int)
        blocks = [x, y, int(self.wide), self.tiles]
        for sheet, size, relief, rough, _, *pattern in [*self.kinds.values(), *[(None, 0, 0, 0, None)] * (KINDS - len(self.kinds))]:
            blocks += [round(size * 100) << 10 | round(relief * 1e4), round(rough * 31) << 15 | (sheet or 0) << 5 | len(pattern)]
        for i, number in enumerate(blocks):
            five = np.array([number >> 15, number >> 10, number >> 5, number]) & 31
            tile[:4, 4 * i : 4 * i + 4] = np.round(five / 31 * 255)
