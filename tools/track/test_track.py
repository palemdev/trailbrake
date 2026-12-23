#!/usr/bin/python3 -I
"""Tests the tool: shapes and speeds that were worked out by hand, and layouts with a mistake that it has to find."""
import copy
import math
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import check
import layout
import track
from circuit import Circuit
from geometry import FREE, LEFT, RIGHT, Centreline, Corner, Heights, LayoutError, Straight
from lap import GRIP_USED, Car, Lap, racing_line, read_car

CAR = Car(read_car(track.CAR))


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
        self.saved = {name: getattr(layout, name) for name in ("ELEMENTS", "walls", "heights", "trees")}
        layout.ELEMENTS = copy.deepcopy(layout.ELEMENTS)

    def tearDown(self):
        for name, value in self.saved.items():
            setattr(layout, name, value)

    def errors(self):
        return "\n".join(check.layout_errors(Circuit()))

    def corner(self, number):
        return next(e for e in layout.ELEMENTS if isinstance(e, Corner) and e.number == number)

    def left_walls(self, change):
        walls = self.saved["walls"]
        layout.walls = lambda at: {**walls(at), LEFT: [(s, change(offset)) for s, offset in walls(at)[LEFT]]}

    def test_the_layout_itself(self):
        self.assertEqual(self.errors(), "")

    def test_stretches_on_each_other(self):
        # Dachsbau's centreline is 138 m from the long stretch's, and its wall is 32 m out.
        walls = self.saved["walls"]
        for offset, is_wrong in ((104.0, False), (110.0, True)):
            far = lambda at: [(at.middle(5, -20), 14.0), (at.middle(5), offset), (at.before(6, 330), offset), (at.before(6, 300), 14.0)]
            layout.walls = lambda at: {**walls(at), RIGHT: sorted(walls(at)[RIGHT] + far(at))}
            self.assertEqual("lies on the one at" in self.errors(), is_wrong)

    def test_too_much_banking(self):
        self.corner(2).features["bank"] = 9
        errors = self.errors()
        self.assertRegex(errors, "one banked corner")
        self.assertRegex(errors, "banking changes too fast")

    def test_a_wall_in_the_gravel(self):
        self.left_walls(lambda offset: min(offset, 25))
        self.assertRegex(self.errors(), "run-off at .* ends")

    def test_a_wall_beyond_the_middle_of_a_bend(self):
        self.left_walls(lambda offset: max(offset, 45))
        errors = self.errors()
        self.assertRegex(errors, "past the corner's centre")
        self.assertRegex(errors, "another stretch is as near")

    def test_trees_on_the_track(self):
        trees = self.saved["trees"]
        layout.trees = lambda at: trees(at) + [(at.after(13, 0), at.before(14, 0), RIGHT, 25.0, 170.0, 0.02)]
        self.assertRegex(self.errors(), "forest .* stands on the stretch")

    def test_a_hill(self):
        heights = self.saved["heights"]
        layout.heights = lambda at: [(s, 5 * z) for s, z in heights(at)]
        errors = self.errors()
        self.assertRegex(errors, "the height varies")
        self.assertRegex(errors, "the steepest slope")

    def test_no_run_off(self):
        self.left_walls(lambda offset: 14.0)
        circuit = Circuit()
        lap = track.estimate(circuit, CAR)
        errors = "\n".join(check.driving_errors(circuit, lap, check.run_off(circuit, lap), 1000))
        self.assertRegex(errors, "a car hits the wall after")

    def test_each_apex_has_its_kerb(self):
        circuit = Circuit()
        lap = track.estimate(circuit, CAR)
        for corner in circuit.corners:
            inside = [i for i, s in enumerate(circuit.stations) if corner.start <= s <= corner.end]
            i = max(inside, key=lambda i: lap.offsets[i] * corner.side)
            self.assertGreater(lap.offsets[i] * corner.side, circuit.half_width(circuit.stations[i]) - 1.5, corner.name)
            self.assertTrue(circuit.kerb_at(circuit.stations[i], corner.side), corner.name)

    def test_where_the_ribs_are(self):
        # On every exit, and inside the medium corners. Two kerbs of the same shape may have become one.
        inside = {"Weiher", "Försterei", "Holzplatz", "Stadiontor", "Kanzel", "Heimkehr"}
        ribbed = 0
        for row in Circuit().kerbs:
            names = [part.rsplit(", ", 1) for part in row[7].split(" and ")]
            has_ribs = any(place == "exit" or (place == "apex" and name in inside) for name, place in names)
            self.assertEqual(row[5:7], (0.008, 0.45) if has_ribs else (0.0, 0.0), row[7])
            ribbed += has_ribs
        self.assertEqual((len(Circuit().kerbs), ribbed), (37, 18))


if __name__ == "__main__":
    unittest.main()
