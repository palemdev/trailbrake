"""Refuses what stands where it mustn't: on the road or its run-off, inside a wall, or before a camera beside the track.

It looks at the shapes themselves, as points some 40 cm apart, and not only at where their feet are.
"""
import numpy as np
from scipy.spatial import cKDTree

from lib.barriers import Barriers

# In m above the ground. What is lower lies on it, and cars go through below what is higher.
FLAT, OVERHEAD = 0.2, 4.5
# Grass on grass may be so high before the walls.
GRASS = 0.7
# So far a shape may reach through a wall's face: one with leaves, which are never quite where one wants them, and a solid one.
SPARE, SOLID = 0.3, 0.12
# So near to a camera's way to a car a thing hides some of it, and over so many m of the lap it may do so. The car may be so far
# from the edge of the asphalt.
ASIDE, HIDES, EDGE = 0.8, 8.0, 1.5
# So near to the track's own thing has to be what stands in for it, and its parts before a wall to one of the own one's feet.
SAME, FOOT = 0.1, 0.6
STEP = 4.0  # m of the lap from one look of a camera to the next
WALL = 0.3  # m above the land that a building's wall reaches at least
CAR = 0.6  # what is to be seen of a car, above the road
KINDS = ("the road", "a kerb", "the grass before the wall", "gravel", "the run-off")


def points(three, cell=0.4):
    """Points on a shape, about one in each cube of this size, from corners and edges of its middle distance."""
    corners, _, triangles = three[1] or three[0] or three[2]
    place = corners["place"].astype(float)
    t = triangles.reshape(-1, 3)
    out = [place]
    edges = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    a, b = place[edges[:, 0]], place[edges[:, 1]]
    parts = np.ceil(np.linalg.norm(b - a, axis=1) / cell).astype(int)
    for count in np.unique(parts[parts > 1]):
        mine = parts == count
        for i in range(1, count):
            out.append(a[mine] + (b[mine] - a[mine]) * i / count)
    out = np.concatenate(out)
    _, first = np.unique(np.floor(out / cell).astype(int), axis=0, return_index=True)
    return out[first]


def placed(rows, points_of):
    """All points of some rows in the world, and which row each is of."""
    out, whose = [], []
    for kind in np.unique(rows[:, 0]).astype(int):
        mine = np.flatnonzero(rows[:, 0] == kind)
        p, r = points_of[kind], rows[mine]
        cos, sin = np.cos(r[:, 4])[:, None], np.sin(r[:, 4])[:, None]
        x, y = p[None, :, 0] * r[:, 5:6], p[None, :, 1] * r[:, 5:6]
        out.append(np.stack([r[:, 1:2] + cos * x - sin * y, r[:, 2:3] + sin * x + cos * y, r[:, 3:4] + p[None, :, 2] * r[:, 5:6]], -1).reshape(-1, 3))
        whose.append(np.repeat(mine, len(p)))
    return np.concatenate(out), np.concatenate(whose)


class Check:
    def __init__(self, land, shapes):
        shapes = list(shapes)
        self.barriers = Barriers(land, shapes)
        self.land, self.points = land, [points(three) for three in shapes]
        self.reach = np.array([np.hypot(p[:, 0], p[:, 1]).max() for p in self.points])
        self.tall = np.array([p[:, 2].max() for p in self.points])
        # Leaves may reach through a wall's face a little, and what is solid hardly.
        self.spare = np.array([SPARE if ((three[1] or three[0] or three[2])[0]["what"] == 0).any() else SOLID for three in shapes])
        # Upright faces, and points on them 25 cm apart.
        faces = land.buildings
        # A track's own wall has only the side that one sees from the road. What is near it is judged by `on_road`.
        middle = (faces[:, 0:2] + faces[:, 2:4]) / 2
        faces = faces[land.past_walls(middle, True)[0] > 2.0] if len(faces) else faces
        long = np.hypot(*(faces[:, 2:4] - faces[:, :2]).T)
        count = np.maximum(np.ceil(long / 0.25).astype(int), 1)
        who = np.repeat(np.arange(len(faces)), count)
        share = (np.arange(count.sum()) - np.repeat(np.cumsum(count) - count, count) + 0.5) / count[who]
        self.upright = faces
        # An edge of stone just above the land, such as a quay's, is no wall of a building.
        middle = (faces[:, 0:2] + faces[:, 2:4]) / 2
        low = np.flatnonzero(faces[:, 5] < land.rough_height(middle) + 3.0) if len(faces) else np.zeros(0, int)
        beside = np.maximum(land.height(middle[low] - faces[low, 6:8] * WALL), land.height(middle[low] + faces[low, 6:8] * WALL)) if len(low) else np.zeros(0)
        self.walls = np.delete(faces, low[faces[low, 5] <= beside + WALL], 0)
        self.faces = cKDTree(faces[who, :2] + (faces[who, 2:4] - faces[who, :2]) * share[:, None]) if len(who) else None
        looks = []
        for number, (eye, to, left, wide) in enumerate(land.looks(STEP, 0)):
            # To cars in the middle and at both edges.
            for across in (0, wide[0] - EDGE, EDGE - wide[1]):
                way = to + (*(left * across), CAR) - eye
                far = max(1.0, np.linalg.norm(way))
                looks.append(np.column_stack([np.full(len(steps := np.arange(0.5, far, 0.5)), number), eye + way * steps[:, None] / far]))
        self.looks = np.concatenate(looks)
        self.sight, self.sight_flat = cKDTree(self.looks[:, 1:]), cKDTree(self.looks[:, 1:3])

    def wrong(self, rows, stands_in={}, instead={}):
        """For each row that mustn't stay its number, how bad it is, and why in words. `stands_in` says for kinds that take the
        place of a thing of the track's own which one that is. `instead` says the same for those of land.old, such as windows:
        they may be behind an eave or a sign, if one of the track's own was right there."""
        found, self.stands_in = {}, {kind: self.land.own[name] for kind, name in stands_in.items() if name in self.land.own}
        # A barrier is judged by the track's own one alone. If it is right there, it may stay.
        sorts = np.array([stands_in.get(int(kind)) if int(kind) not in self.stands_in else None for kind in rows[:, 0]], object)
        for number, much, why in self.barriers.wrong(rows, sorts):
            found[number] = (much, why)
        others = np.flatnonzero(np.equal(sorts, None))
        rows = rows[others]
        was_there = np.zeros(len(rows), bool)
        for name in set(instead.values()):
            olds, mine = self.land.old(name).foot, np.flatnonzero([instead.get(int(kind)) == name for kind in rows[:, 0]])
            if len(olds) and len(mine):
                was_there[mine] = cKDTree(olds).query(rows[mine, 1:4])[0] <= SAME
        for part in (self.on_road, self.in_wall, self.before_camera):
            for number, much, why in part(rows):
                if part != self.in_wall or not was_there[number]:
                    found.setdefault(others[number], (much, why))
        return [(number, *found[number]) for number in sorted(found)]

    def on_road(self, rows):
        land, reach = self.land, self.reach[rows[:, 0].astype(int)] * rows[:, 5]
        near = np.flatnonzero(land.past_walls(rows[:, 1:3], True)[0] < reach)
        if not len(near):
            return
        for part in np.array_split(near, len(near) // 4000 + 1):
            p, whose = placed(rows[part], self.points)
            behind, at, _ = land.past_walls(p[:, :2], True)
            inside = behind < 0
            p, whose, behind, at = p[inside], whose[inside], behind[inside], at[inside]
            across = ((p[:, :2] - land.middle[at]) * land.left[at]).sum(-1)
            under = land.ground[at, np.clip(np.round(across * 2).astype(int) + 120, 0, 240)]
            above, kind = p[:, 2] - under[:, 2], under[:, 3].astype(int)
            spare = self.spare[rows[part][whose, 0].astype(int)]
            is_wall = np.where(across > 0, land.road[at, 10], land.road[at, 11]) < 90
            # Grass may stand on grass, and nothing else before the walls.
            most = np.where((kind == 2) & (spare == SPARE), GRASS, FLAT)
            bad = (above < OVERHEAD) & (above > most) & (behind < -spare)
            for kind_in, feet in self.stands_in.items():
                # Its place is the middle between the feet.
                mine = rows[part][whose]
                same = (mine[:, 0] == kind_in) & (np.hypot(*(mine[:, 1:3] - feet[:, :2].mean(0)).T) <= SAME)
                bad &= ~(same & (np.hypot(*(p[:, None, :2] - feet[None, :, :2]).transpose(2, 0, 1)).min(1) <= FOOT))
            for one in np.unique(whose[bad]):
                mine = np.flatnonzero(bad & (whose == one))
                worst = mine[behind[mine].argmin()]
                where = f"it reaches {-behind[worst]:.1f} m before the {'wall' if is_wall[worst] else 'line where things may begin'}, over {KINDS[kind[worst]]}"
                yield part[one], -behind[worst], where

    def in_wall(self, rows):
        if self.faces is None or not len(rows):
            return
        kind = rows[:, 0].astype(int)
        middle = np.array([p[p[:, 2] < max(2.0, p[:, 2].min() + 0.5)][:, :2].mean(0) for p in self.points])[kind] * rows[:, 5:6]
        cos, sin = np.cos(rows[:, 4]), np.sin(rows[:, 4])
        at = rows[:, 1:3] + np.column_stack([cos * middle[:, 0] - sin * middle[:, 1], sin * middle[:, 0] + cos * middle[:, 1]])
        z = rows[:, 3] + np.minimum(0.5 * self.tall[kind] * rows[:, 5], 1.0)
        near = np.flatnonzero(np.isfinite(self.faces.query(at, distance_upper_bound=12)[0]))
        for number in near[self.is_inside(at[near], z[near])]:
            yield number, 1.0, "its middle is inside a building"

    def is_inside(self, at, z, cell=20.0, furthest=40.0):
        """Several ways out lead through the back of a wall. Not all do: houses of a row have no walls between them. From behind a
        board, or beside a house, it is one at most."""
        backs, f = np.zeros(len(at), int), self.walls
        cells = np.floor(at / cell).astype(int)
        for one in np.unique(cells, axis=0):
            # All at once that are near each other, since they have the same walls around them.
            mine = np.flatnonzero((cells == one).all(1))
            middle = (one + 0.5) * cell
            low, high = np.minimum(f[:, :2], f[:, 2:4]) - middle, np.maximum(f[:, :2], f[:, 2:4]) - middle
            near = f[((low < cell / 2 + furthest) & (high > -cell / 2 - furthest)).all(1)]
            if not len(near):
                continue
            for part in np.array_split(mine, len(mine) * len(near) // 2_000_000 + 1):
                a, along = near[None, :, :2] - at[part, None], near[:, 2:4] - near[:, :2]
                level = (near[None, :, 4] < z[part, None]) & (near[None, :, 5] > z[part, None])
                for q in np.arange(8) * np.pi / 4 + 0.1:
                    way = np.array([np.cos(q), np.sin(q)])
                    cross = way[0] * along[:, 1] - way[1] * along[:, 0]
                    cross = np.where(np.abs(cross) < 1e-9, 1e-9, cross)
                    far, share = (a[..., 0] * along[:, 1] - a[..., 1] * along[:, 0]) / cross, (a[..., 0] * way[1] - a[..., 1] * way[0]) / cross
                    far = np.where(level & (far > 0) & (share >= 0) & (share <= 1), far, np.inf)
                    first = far.argmin(1)
                    backs[part] += np.isfinite(far[np.arange(len(part)), first]) & (near[first, 6:] @ way > 0)
        return backs >= 3

    def before_camera(self, rows):
        reach = self.reach[rows[:, 0].astype(int)] * rows[:, 5] + ASIDE
        # Grass is lower than any look.
        near = np.flatnonzero((self.sight_flat.query(rows[:, 1:3], distance_upper_bound=60)[0] < reach) & (self.tall[rows[:, 0].astype(int)] * rows[:, 5] > GRASS))
        if not len(near):
            return
        for part in np.array_split(near, len(near) // 2000 + 1):
            p, whose = placed(rows[part], self.points)
            away, look = self.sight.query(p, k=8, distance_upper_bound=ASIDE)
            hit = np.isfinite(away)
            pairs = np.unique(np.column_stack([np.repeat(whose, 8)[hit.ravel()], self.looks[look[hit], 0].astype(int)]), axis=0)
            for one, count in zip(*np.unique(pairs[:, 0], return_counts=True)):
                if count * STEP > HIDES:
                    yield part[one], count, f"it hides cars from a camera beside the track over {count * STEP:.0f} m of the lap"


def where(land, xy):
    """A place in words."""
    behind, at, left = (one[0] for one in land.past_walls(np.asarray(xy).reshape(1, 2), True))
    return f"at {at} m, {abs(behind):.1f} m {'behind' if behind > 0 else 'before'} the {'left' if left else 'right'} wall (x {xy[0]:.1f}, y {xy[1]:.1f})"
