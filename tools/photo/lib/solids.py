"""What people have built, and models of scans. A kit makes `Solids(k)`, or a class of its own on top of it.

All is in m. A thing's front looks to -y, where the track is, and x goes along it. Its foot is at 0, and walls go on below that,
to FOOT, since land is never quite level. Each method gives a list of parts, which `together` joins.
"""
import numpy as np

from lib.kit import Mesh
from lib.shapes import shape, together, unit

FOOT = -0.6


class Solids:
    def __init__(self, k):
        self.k = k
        # Sheets that `gable` and `window` need: of planks, of planks in the shade, and of something plain and pale.
        self.planks = self.dark_planks = self.plain = None

    # ---- Faces

    def face(self, corners, sheet, colour=(1, 1, 1), wide=None, sees=None, normal=None):
        """Flat, counterclockwise from outside. The sheet's vertical goes with the steepest way in it, and it is `wide` m."""
        c, wide = np.asarray(corners, float), wide or self.k.wide(sheet)
        n = unit(np.cross(c[1] - c[0], c[-1] - c[0]))
        up = np.array([0, 0, 1.0]) - n * n[2]
        up = unit(up) if np.linalg.norm(up) > 0.05 else np.array([0, 1.0, 0])
        uv = np.column_stack([c @ np.cross(up, n), -c @ up]) / wide
        uv -= np.floor(uv.min(0))
        if sees is None:
            # Darker near the ground, and below what hangs over.
            sees = np.clip(0.60 + 0.16 * c[:, 2:3], 0.5, 0.95) * (0.62 if n[2] < -0.3 else 1.0)
        count = len(c)
        return shape(c, np.clip(uv, 0, 15.9), n if normal is None else normal, sees, colour, sheet, 1, [[0, i, i + 1] for i in range(1, count - 1)])

    def box(self, x, y, z, sheet, colour=(1, 1, 1), wide=None, turn=0.0, about=(0, 0), top=True, sees=None):
        """From x[0] to x[1] and so on."""
        c, s = np.cos(turn), np.sin(turn)
        at = lambda i, j, k: (about[0] + c * (x[i] - about[0]) - s * (y[j] - about[1]), about[1] + s * (x[i] - about[0]) + c * (y[j] - about[1]), z[k])
        sides = [((0, 0), (1, 0)), ((1, 0), (1, 1)), ((1, 1), (0, 1)), ((0, 1), (0, 0))]
        out = [self.face([at(*a, 0), at(*b, 0), at(*b, 1), at(*a, 1)], sheet, colour, wide, sees) for a, b in sides]
        if top:
            out.append(self.face([at(0, 0, 1), at(1, 0, 1), at(1, 1, 1), at(0, 1, 1)], sheet, colour, wide, sees))
        if z[0] > 0.3:
            out.append(self.face([at(0, 1, 0), at(1, 1, 0), at(1, 0, 0), at(0, 0, 0)], sheet, colour, wide, sees))
        return out

    def beam(self, a, b, thick, sheet, colour=(1, 1, 1), wide=None):
        a, b, wide = np.asarray(a, float), np.asarray(b, float), wide or self.k.wide(sheet, 1.0)
        along = unit(b - a)
        side = unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(side, along)
        ring = [thick / 2 * (side * i + up * j) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        return [self.face([a + ring[i], a + ring[(i + 1) % 4], b + ring[(i + 1) % 4], b + ring[i]][::-1], sheet, colour, wide) for i in range(4)]

    def log(self, a, b, radius, sides, sheet, ends=None, colour=(1, 1, 1), wide=None, sees=0.7):
        """Round, with the picture of a cut end if there is one."""
        a, b, wide = np.asarray(a, float), np.asarray(b, float), wide or self.k.wide(sheet, 1.0)
        along = unit(b - a)
        side = unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up, length = np.cross(side, along), np.linalg.norm(b - a)
        angles = np.linspace(0, 2 * np.pi, sides + 1) + self.k.rng.uniform(0, 6)
        out_ = np.cos(angles)[:, None] * side + np.sin(angles)[:, None] * up
        shift = self.k.rng.uniform(0, 1, 2)
        across = max(1, round(2 * np.pi * radius / wide)) * np.linspace(0, 1, sides + 1)
        place = np.concatenate([a + radius * out_, b + radius * out_])
        uv = np.concatenate([np.column_stack([across, np.zeros(sides + 1)]), np.column_stack([across, np.full(sides + 1, length / wide)])]) + shift
        n = sides + 1
        t = [[i, i + 1, n + i + 1] for i in range(sides)] + [[i, n + i + 1, n + i] for i in range(sides)]
        shade = np.clip(sees + 0.2 * np.concatenate([out_, out_])[:, 2:3], 0, 1)
        parts = [shape(place, np.clip(uv, 0, 15.9), np.concatenate([out_, out_]), shade, np.array(colour) * self.k.rng.uniform(0.8, 1.15), sheet, 1, t)]
        if ends is not None:
            spin = self.k.rng.uniform(0, 6)
            for centre, way in ((a, -along), (b, along)):
                corners = [centre + way * 0.004 + 1.06 * radius * np.sqrt(2) * (np.cos(q + spin) * side + np.sin(q + spin) * up) for q in np.arange(4) * np.pi / 2]
                parts.append(shape(corners, [[0, 0], [1, 0], [1, 1], [0, 1]], way, sees + 0.15, np.array((1, 0.95, 0.9)) * self.k.rng.uniform(0.75, 1.1), ends, 1, [[0, 1, 2], [0, 2, 3]]))
        return parts

    def mound(self, wide, deep, high, sheet, colour=(1, 1, 1), rings=7, sides=22, steep=1.6, rough=0.10, size=2.0):
        """A heap that ends in the ground."""
        r = np.linspace(0, 1, rings + 1)[1:]
        q = np.arange(sides) / sides * 2 * np.pi
        jag = 1 + rough * self.k.rng.standard_normal((rings, sides)) * r[:, None]
        x, y = wide / 2 * r[:, None] * np.cos(q) * jag, deep / 2 * r[:, None] * np.sin(q) * jag
        z = high * (1 - r[:, None] ** steep) * (1 + 0.6 * rough * self.k.rng.standard_normal((rings, sides))) - 0.12 * (r[:, None] >= 1)
        place = np.concatenate([[[0, 0, high]], np.column_stack([x.ravel(), y.ravel(), z.ravel()])])
        t = [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)]
        for k in range(rings - 1):
            for i in range(sides):
                a, b, c, d = 1 + k * sides + i, 1 + k * sides + (i + 1) % sides, 1 + (k + 1) * sides + (i + 1) % sides, 1 + (k + 1) * sides + i
                t += [[a, d, c], [a, c, b]]
        t = np.array(t)
        flat = np.cross(place[t[:, 1]] - place[t[:, 0]], place[t[:, 2]] - place[t[:, 0]])
        n = np.zeros_like(place)
        for k in range(3):
            np.add.at(n, t[:, k], flat)
        uv = (place[:, :2] + [wide, deep]) / size + 0.35 * place[:, 2:3] / size
        return [shape(place, np.clip(uv, 0, 15.9), unit(n), np.clip(0.62 + 0.25 * place[:, 2:3] / high, 0, 0.95), colour, sheet, 1, t)]

    def gable(self, x, y, eaves, ridge, over, sheet, colour=(1, 1, 1), wide=2.0, thick=0.12, fronts=None):
        """A roof whose ridge goes along x, and what closes its ends: `fronts` is a sheet and its colour. It needs `dark_planks`."""
        middle = (y[0] + y[1]) / 2
        fall = (ridge - eaves) / (middle - y[0])
        out = []
        for sign, edge in ((-1, y[0]), (1, y[1])):
            low = (edge + sign * over, eaves - fall * over)
            x0, x1 = (x[0] - over, x[1] + over) if sign < 0 else (x[1] + over, x[0] - over)
            out.append(self.face([(x0, low[0], low[1]), (x1, low[0], low[1]), (x1, middle, ridge), (x0, middle, ridge)], sheet, colour, wide, 0.95))
            out.append(self.face([(x0, middle, ridge - thick), (x1, middle, ridge - thick), (x1, low[0], low[1] - thick), (x0, low[0], low[1] - thick)], self.dark_planks, (0.7, 0.7, 0.7), 2.0, 0.35))
            out.append(self.face([(x0, low[0], low[1] - thick), (x1, low[0], low[1] - thick), (x1, low[0], low[1]), (x0, low[0], low[1])], self.dark_planks, (0.8, 0.8, 0.8), 1.0, 0.8))
        for at, turn in ((x[0] - over, 1), (x[1] + over, -1)):
            for sign, edge in ((-1, y[0]), (1, y[1])):
                low = (edge + sign * over, eaves - fall * over)
                out += self.beam((at, low[0], low[1] - 0.05), (at, middle, ridge - 0.05), 0.16, self.dark_planks)
        if fronts:
            for at, order in ((x[0], (1, 0)), (x[1], (0, 1))):
                out.append(self.face([(at, y[order[0]], eaves), (at, y[order[1]], eaves), (at, middle, ridge - 0.02)], fronts[0], fronts[1], 2.0, 0.8))
        return out

    def window(self, x, z, y, size, shutters=None):
        """In a wall that looks to -y. It needs `plain`, and `planks` for its shutters."""
        w, h = size
        out = self.box((x - w / 2 - 0.08, x + w / 2 + 0.08), (y - 0.05, y), (z - 0.08, z + h + 0.08), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        out.append(self.face([(x - w / 2, y - 0.055, z), (x + w / 2, y - 0.055, z), (x + w / 2, y - 0.055, z + h), (x - w / 2, y - 0.055, z + h)], self.plain, (0.055, 0.07, 0.085), sees=0.9))
        out += self.box((x - 0.025, x + 0.025), (y - 0.075, y - 0.05), (z, z + h), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        out += self.box((x - w / 2, x + w / 2), (y - 0.075, y - 0.05), (z + h * 0.62, z + h * 0.62 + 0.04), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        if shutters:
            for side in (-1, 1):
                near, far = x + side * (w / 2 + 0.10), x + side * (w / 2 + 0.10 + w * 0.55)
                out += self.box((min(near, far), max(near, far)), (y - 0.06, y), (z - 0.05, z + h + 0.05), self.planks, shutters, 1.0)
        return out

    def model(self, folder, names, sheets, counts, size=1.0, paint=(1, 1, 1), turn=0.0, afar=True):
        """Some objects of a scan's .blend file as one, in fewer triangles, from near to far. `sheets` has a sheet for a word in a material's name."""
        sheets = sheets if isinstance(sheets, dict) else {"": sheets}
        shapes = []
        things = self.k.load(folder, names)
        meshes = [Mesh(thing.data) for thing in things]
        for thing, mesh in zip(things, meshes):
            world = np.array(thing.matrix_world)
            mesh.v = (mesh.v @ world[:3, :3].T + world[:3, 3])
        low = min(mesh.v[:, 2].min() for mesh in meshes)
        middle = (np.min([m.v[:, :2].min(0) for m in meshes], 0) + np.max([m.v[:, :2].max(0) for m in meshes], 0)) / 2
        c, s = np.cos(turn), np.sin(turn)
        total = sum(len(mesh.t) for mesh in meshes)
        for count in counts:
            parts = []
            for mesh, word, sheet in ((mesh, word, sheet) for mesh in meshes for word, sheet in sheets.items() if mesh.of(word).any()):
                fewer = mesh.thinned(word, max(12, int(count * mesh.of(word).sum() / total)))
                v = (fewer.v - [*middle, low]) * size
                v = np.column_stack([v[:, 0] * c - v[:, 1] * s, v[:, 0] * s + v[:, 1] * c, v[:, 2]])
                t = fewer.t
                flat = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
                n = np.zeros_like(v)
                for k in range(3):
                    np.add.at(n, t[:, k], flat)
                rows = np.column_stack([t.ravel(), np.round(fewer.uv.reshape(-1, 2), 5)])
                joined, back = np.unique(rows, axis=0, return_inverse=True)
                at = joined[:, 0].astype(int)
                sees = np.clip(0.55 + 0.35 * v[at, 2:3] / max(v[:, 2].max(), 0.1) + 0.1 * unit(n[at])[:, 2:3], 0.3, 0.98)
                parts.append(shape(v[at], np.clip(joined[:, 1:] - np.floor(joined[:, 1:].min(0)), 0, 15.9), unit(n[at]), sees, paint, sheet, 1, back.reshape(-1, 3)))
            shapes.append(together(parts))
        for thing in things:
            self.k.remove(thing)
        return [*shapes, None] if not afar else shapes


# How a thing looks from near to far: `make(True)` is fine and `make(False)` coarse. A `low` one isn't drawn from far away.

def whole(make, *rest):
    return [make(True, *rest), make(False, *rest), make(False, *rest)]


def low(make, *rest):
    return [make(True, *rest), make(False, *rest), None]


def same(one):
    return [one] * 3
