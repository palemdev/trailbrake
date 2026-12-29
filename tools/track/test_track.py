#!/usr/bin/python3 -I
"""Tests the tool: shapes and speeds that were worked out by hand, and layouts with a mistake that it has to find."""
import copy
import math
import multiprocessing
import os
import sys
import time
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from types import SimpleNamespace

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import check
import track
from circuit import Circuit
from geometry import FREE, LEFT, RIGHT, Centreline, Corner, Heights, LayoutError, Straight
from lap import GRIP_USED, Car, Lap, racing_line, read_car

CAR = Car(read_car(track.car_file("roadster")))
layout, hills, street = track.load("falkenbruch"), track.load("rabenkamm"), track.load("moewenkai")


# m from the line, m to the left, and the height there by `sim/track`.
GROUND = [(-440, 35, -2.22), (-440, 65, -5.90), (-320, 80, -4.40), (-20, 20, -0.03), (160, 50, 1.31), (220, 65, 2.90)]
# The same on level land, if Kessel leans by 12 degrees: where it begins to lean, in its middle, and where it ends.
STEEP = [(4076, -35, 3.85), (4160, -15, 2.71), (4160, -35, 4.08), (4160, -60, 3.67), (4160, 30, -2.34), (4270, -35, 2.37)]


def square(ease):
    """Four right turns of 90 degrees with a radius of 50 m, and straights of 100 m."""
    corners = [Corner(i + 1, f"Corner {i + 1}", RIGHT, [(50, 90)], [ease, ease]) for i in range(4)]
    return [Straight(100), corners[0], Straight(100), corners[1], Straight(FREE), corners[2], Straight(FREE), corners[3]]


class Geometry(unittest.TestCase):
    def test_a_square_with_round_corners(self):
        line = Centreline(square(0), 0)
        # 400 m of straights and a whole circle.
        self.assertAlmostEqual(line.length, 400 + 100 * math.pi, 6)
        x, y, angle, _ = line.at(100 + 25 * math.pi)
        self.assertAlmostEqual(math.dist((x, y), (150, -50)), 0, 6)
        self.assertAlmostEqual(angle, -math.pi / 2, 9)
        self.assertAlmostEqual(math.dist(line.beside(50, 3), (50, 3)), 0, 9)

    def test_an_easing_curve_bends_evenly(self):
        line = Centreline(square(20), 0)
        # Half of each easing curve's 20 m counts as arc, so a corner is 20 m longer.
        self.assertAlmostEqual(line.length, 400 + 100 * math.pi + 80, 6)
        self.assertAlmostEqual(line.at(110)[3], -0.01, 9)
        # After u m of a clothoid of 20 m, the heading is u^2 / (2 * 20 * 50).
        self.assertAlmostEqual(line.at(110)[2], -100 / 2000, 9)

    def test_a_lap_that_does_not_close(self):
        elements = square(0)
        elements[1] = Corner(1, "Too far", RIGHT, [(50, 91)], [0, 0])
        with self.assertRaises(LayoutError):
            Centreline(elements, 0)

    def test_heights(self):
        # A closed spline through four points of a sine is close to it.
        heights = Heights([(0, 0), (25, 1), (50, 0), (75, -1)], 100)
        self.assertAlmostEqual(heights.at(12.5)[0], math.sin(math.pi / 4), delta=0.02)
        self.assertAlmostEqual(heights.at(25)[1], 0, 9)


    def test_the_ground_beside_the_road(self):
        circuit = Circuit(hills)
        for s, offset, height in GROUND:
            self.assertAlmostEqual(circuit.lie.height(s, offset), height, delta=0.05, msg=(s, offset))

    def test_the_ground_beside_a_road_that_leans_a_lot(self):
        steep = SimpleNamespace(**vars(hills))
        steep.ELEMENTS = copy.deepcopy(hills.ELEMENTS)
        next(e for e in steep.ELEMENTS if isinstance(e, Corner) and e.name == "Kessel").features["bank"] = 12
        steep.heights = lambda at: [(s, 0.0) for s, _ in hills.heights(at)]
        circuit = Circuit(steep)
        for s, offset, height in STEEP:
            self.assertAlmostEqual(circuit.lie.height(s, offset), height, delta=0.05, msg=(s, offset))

    def test_none_of_our_roads_leans_so_much(self):
        # The land would change beside such a road, and with it a track on which there are laps and recordings.
        for each in (layout, hills, street):
            self.assertEqual(Circuit(each).lie.edges, [], each.NAME)


class Speed(unittest.TestCase):
    def test_the_car(self):
        # By the car's file it does 68.4 m/s: there, the engine gives the drag, the rolling
        # resistance, and a little for the tyres' slip.
        speed = 68.4
        self.assertAlmostEqual(CAR.push(speed, 6)[0] / (CAR.drag * speed ** 2 + 128), 1, delta=0.03)
        self.assertAlmostEqual(CAR.height, 0.449, 3)
        self.assertAlmostEqual(CAR.front_share, 0.47, 3)

    def test_a_circle_is_driven_at_the_limit(self):
        n = 200
        places = [(100 * math.cos(2 * math.pi * i / n), 100 * math.sin(2 * math.pi * i / n)) for i in range(n)]
        lap = Lap(CAR, [i * math.pi for i in range(n)], places, [0] * n, [0] * n, [0] * n)
        expected = math.sqrt(GRIP_USED * CAR.lateral(9.81, 32) * 100)
        self.assertAlmostEqual(max(lap.speed), expected, delta=0.02 * expected)

    def test_the_racing_line(self):
        n = 360
        line = Centreline(square(20), 0)
        points, normals = [], []
        for i in range(n):
            x, y, angle, _ = line.at(i * line.length / n)
            points.append((x, y))
            normals.append((-math.sin(angle), math.cos(angle)))
        offsets = racing_line(points, normals, [-5] * n, [5] * n, 3, 8)
        self.assertTrue(all(-5 < o < 5 for o in offsets))
        # Inside at the apex of a right turn, and outside between two of them.
        corner = line.corners[1]
        self.assertAlmostEqual(offsets[round(corner.middle / line.length * n)], -5, delta=0.5)
        between = 0.5 * (corner.end + line.corners[2].start)
        self.assertAlmostEqual(offsets[round(between / line.length * n)], 5, delta=0.5)


class Mistakes(unittest.TestCase):
    """Each changes one thing in the real layout, and looks for the error that this has to give."""

    def setUp(self):
        self.saved = [(of, name, getattr(of, name)) for of in (layout, hills, street) for name in ("ELEMENTS", "walls", "heights", "trees", "stands", "ground", "bumps", "pools", "TARGETS")]
        self.walls = layout.walls
        layout.ELEMENTS = copy.deepcopy(layout.ELEMENTS)

    def tearDown(self):
        for of, name, value in self.saved:
            setattr(of, name, value)

    def errors(self, of=layout):
        return "\n".join(check.layout_errors(Circuit(of)))

    def corner(self, number):
        return next(e for e in layout.ELEMENTS if isinstance(e, Corner) and e.number == number)

    def left_walls(self, change):
        walls = self.walls
        layout.walls = lambda at: {**walls(at), LEFT: [(s, change(offset)) for s, offset in walls(at)[LEFT]]}

    def test_the_layout_itself(self):
        self.assertEqual(self.errors(), "")

    def test_stretches_on_each_other(self):
        # Dachsbau's centreline is 138 m from the long stretch's, and its wall is 32 m out.
        walls = self.walls
        for offset, is_wrong in ((104.0, False), (110.0, True)):
            far = lambda at: [(at.middle(5, -20), 14.0), (at.middle(5), offset), (at.before(6, 330), offset), (at.before(6, 300), 14.0)]
            layout.walls = lambda at: {**walls(at), RIGHT: sorted(walls(at)[RIGHT] + far(at))}
            self.assertEqual("lies on the one at" in self.errors(), is_wrong)

    def test_too_much_banking(self):
        self.corner(2).features["bank"] = 9
        errors = self.errors()
        self.assertRegex(errors, "Weiher is banked by 9")
        self.assertRegex(errors, "banking changes too fast")

    def test_a_wall_in_the_gravel(self):
        self.left_walls(lambda offset: min(offset, 25))
        self.assertRegex(self.errors(), "run-off at .* ends")

    def test_a_wall_beyond_the_middle_of_a_bend(self):
        self.left_walls(lambda offset: max(offset, 45))
        errors = self.errors()
        self.assertRegex(errors, "past the corner's centre")
        self.assertRegex(errors, "another stretch is as near")

    def test_a_pool_beside_the_asphalt(self):
        pools = layout.pools
        layout.pools = lambda at: [*pools(at), (at.middle(5), 6.0, 60.0, 4.0, 1.5)]
        errors = self.errors()
        self.assertRegex(errors, "the pool at .* m out, and the asphalt")
        self.assertRegex(errors, "the pool at .* m is 60.0 m long")

    def test_trees_on_the_track(self):
        trees = layout.trees
        layout.trees = lambda at: trees(at) + [(at.after(13, 0), at.before(14, 0), RIGHT, 25.0, 170.0, 0.02)]
        self.assertRegex(self.errors(), "forest .* stands on the stretch")

    def test_a_hill(self):
        heights = layout.heights
        layout.heights = lambda at: [(s, 5 * z) for s, z in heights(at)]
        errors = self.errors()
        self.assertRegex(errors, "the height varies")
        self.assertRegex(errors, "the steepest slope")

    def test_the_layout_in_the_hills(self):
        self.assertEqual(self.errors(hills), "")

    def test_what_only_hills_can_do(self):
        heights = hills.heights
        # The ridge 12 m higher, for a sharper crest, and so is Hang, for a steep bank down to the valley.
        hills.heights = lambda at: [(s, z + 12 * (z in (44.0, 3.0))) for s, z in heights(at)]
        errors = self.errors(hills)
        self.assertRegex(errors, "the crest at .* has a radius of")
        self.assertRegex(errors, "the ground at .* has a slope of")

    def test_bumps_that_jump_or_go_back(self):
        bumps = layout.bumps
        layout.bumps = lambda at: [*bumps(at), (at.after(15, 110), 0.9), (at.after(15, 105), 0.9)]
        errors = self.errors()
        self.assertRegex(errors, "the bumps change too fast after .* near Heimkehr")
        self.assertRegex(errors, "the places of the bumps aren't in order at .* near Heimkehr")

    def test_no_room_for_pits(self):
        heights, stands = hills.heights, hills.stands
        # A hump in the start straight beside the garages, and a stand where the paddock would be.
        hills.heights = lambda at: sorted([*heights(at), (100.0, 4.0)])
        hills.stands = lambda at: [*stands(at), (20.0, 80.0, LEFT, 45.0, 10.0, 8.0)]
        errors = self.errors(hills)
        self.assertRegex(errors, "the pits at .* above or below the road")
        self.assertRegex(errors, "a stand at .* is in the room for pits")

    def test_a_forest_of_another_stretch_in_the_pits(self):
        trees = hills.trees
        # Beside Hohlweg, which comes near the paddock.
        hills.trees = lambda at: [*trees(at), (3928.0, 3948.0, LEFT, 85.0, 12.0, 0.02)]
        self.assertRegex(self.errors(hills), "a forest at 39.. m is in the room for pits")

    def test_the_street(self):
        self.assertEqual(self.errors(street), "")

    def test_a_wall_on_the_kerb(self):
        # Steps as wide as beside a circuit stand on the road where a wall begins to stand back.
        street.TARGETS = copy.copy(street.TARGETS)
        street.TARGETS.wall_step = 3.0
        self.assertRegex(self.errors(street), "a row of the wall at .* near Kornmarkt, stands on the road or its kerb")

    def test_grass_in_the_town(self):
        ground = street.ground
        street.ground = lambda at: ground(at)[1:]
        self.assertRegex(self.errors(street), "the asphalt at .* ends .* before the wall")

    def test_a_corner_that_comes_too_suddenly(self):
        street.ELEMENTS = copy.deepcopy(street.ELEMENTS)
        next(e for e in street.ELEMENTS if isinstance(e, Corner) and e.number == 1).eases[0] /= 2
        circuit = Circuit(street)
        lap = track.laps(circuit, {"roadster": CAR})["roadster"]
        self.assertRegex("\n".join(check.driving_errors(circuit, lap, 600)), "the curvature at 1.. m changes too fast")

    def test_no_run_off(self):
        self.left_walls(lambda offset: 14.0)
        circuit = Circuit(layout)
        lap = track.laps(circuit, {"roadster": CAR})["roadster"]
        errors = "\n".join(check.crash_errors(circuit, check.run_off(circuit, lap), "roadster"))
        self.assertRegex(errors, "the roadster hits the wall after")

    def test_each_apex_has_its_kerb(self):
        circuit = Circuit(layout)
        lap = track.laps(circuit, {"roadster": CAR})["roadster"]
        for corner in circuit.corners:
            inside = [i for i, s in enumerate(circuit.stations) if corner.start <= s <= corner.end]
            i = max(inside, key=lambda i: lap.offsets[i] * corner.side)
            self.assertGreater(lap.offsets[i] * corner.side, circuit.half_width(circuit.stations[i]) - 1.5, corner.name)
            self.assertTrue(circuit.kerb_at(circuit.stations[i], corner.side), corner.name)

    def test_where_the_ribs_are(self):
        # On every exit, and inside the medium corners. Two kerbs of the same shape may have become one.
        inside = {"Weiher", "Försterei", "Holzplatz", "Stadiontor", "Kanzel", "Heimkehr"}
        ribbed = 0
        for row in Circuit(layout).kerbs:
            names = [part.rsplit(", ", 1) for part in row[7].split(" and ")]
            has_ribs = any(place == "exit" or (place == "apex" and name in inside) for name, place in names)
            self.assertEqual(row[5:7], (0.008, 0.45) if has_ribs else (0.0, 0.0), row[7])
            ribbed += has_ribs
        self.assertEqual((len(Circuit(layout).kerbs), ribbed), (37, 18))


def _run_one_test(test_id):
    suite = unittest.defaultTestLoader.loadTestsFromName(test_id, sys.modules[__name__])
    result = unittest.TestResult()
    suite.run(result)
    problems = [(label, str(case), trace) for label, items in (("ERROR", result.errors), ("FAIL", result.failures)) for case, trace in items]
    problems += [("UNEXPECTED SUCCESS", str(case), "") for case in result.unexpectedSuccesses]
    return test_id, result.testsRun, problems, len(result.skipped)


def _iter_test_ids(suite):
    for item in suite:
        if isinstance(item, unittest.TestSuite):
            yield from _iter_test_ids(item)
        else:
            yield f"{type(item).__name__}.{item._testMethodName}"


def run_parallel():
    started = time.monotonic()
    ids = list(_iter_test_ids(unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])))
    # Submit heavy Mistakes tests first so the longest tests start immediately.
    ids.sort(key=lambda name: (0 if name.startswith("Mistakes.") else 1, name))
    workers = int(os.environ.get("TRACK_TEST_JOBS") or min(6, os.cpu_count() or 4))
    # Avoid nested ProcessPoolExecutor inside track.laps() so total workers stay bounded by `workers`.
    os.environ.setdefault("TRACK_LAP_JOBS", "1")
    ctx = multiprocessing.get_context("fork") if "fork" in multiprocessing.get_all_start_methods() else None
    total, skipped, all_problems = 0, 0, []
    with ProcessPoolExecutor(max_workers=max(1, min(workers, len(ids))), mp_context=ctx) as pool:
        for _, ran, problems, sk in pool.map(_run_one_test, ids):
            total += ran
            skipped += sk
            all_problems.extend(problems)
            sys.stderr.write(problems[0][0][0] if problems else ("s" if sk else "."))
            sys.stderr.flush()
    sys.stderr.write("\n")
    for label, case, trace in all_problems:
        sys.stderr.write(f"{'=' * 70}\n{label}: {case}\n{'-' * 70}\n{trace}\n")
    sys.stderr.write(f"{'-' * 70}\nRan {total} tests in {time.monotonic() - started:.3f}s\n\n")
    if all_problems:
        sys.stderr.write(f"FAILED (problems={len(all_problems)})\n")
        sys.exit(1)
    sys.stderr.write("OK" + (f" (skipped={skipped})" if skipped else "") + "\n")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        unittest.main()
    else:
        run_parallel()
