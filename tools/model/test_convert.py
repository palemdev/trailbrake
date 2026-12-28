#!/usr/bin/python3 -I
"""Tests the converter with a car made of boxes, and with ones that each have one mistake.

    test_convert.py             runs the tests
    test_convert.py --write     makes game/model/src/all/tests/box_car.hex again, the box car as the converter gives it

The tests of game/model read that file, and look whether each marked corner arrived in its place. Here a test compares it
with what the converter gives now. So both together cover the whole way.
"""
import multiprocessing
import os
import sys
import time
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import convert
import fit
from box_car import Car
import gltf
from gltf import ModelError

CAR = (convert.TOP / "content/cars/roadster.car").read_text()
HEX = convert.TOP / "game/model/src/all/tests/box_car.hex"


def as_hex(data):
    text = data.hex()
    return "".join(text[i : i + 120] + "\n" for i in range(0, len(text), 120))


class Boxes(unittest.TestCase):
    def test_the_box_car_fits(self):
        data, own = convert.convert(Car().file(), CAR)
        self.assertEqual(own.faults, [])
        self.assertTrue(HEX.exists() and HEX.read_text() == as_hex(data), "run tools/model/test_convert.py --write")


class Contract(unittest.TestCase):
    """What gltf.py and convert.py refuse."""

    def refused(self, why, file):
        with self.assertRaises(ModelError) as caught:
            convert.convert(file, CAR)
        self.assertIn(why, str(caught.exception))

    def refused_json(self, why, change):
        self.refused(why, Car().file(change))

    def test_the_file(self):
        good = Car().file()
        for length in (0, 11, 27, 28, 500, len(good) - 1):
            self.refused("the file", good[:length])
        self.refused("isn't a binary glTF", b"glTG" + good[4:])
        self.refused("bytes and says", good + bytes(4))
        self.refused("isn't glTF 2.0", Car().file(lambda j: j["asset"].update(version="1.0")))

    def test_what_nobody_agreed_on(self):
        for key in ("animations", "textures", "images", "skins", "cameras", "extensions", "extensionsUsed", "extras"):
            self.refused_json(f"`{key}`, which isn't in the contract", lambda j: j.update({key: []}))
        self.refused_json("`emissiveFactor`", lambda j: j["materials"][0].update(emissiveFactor=[1, 1, 1]))
        self.refused_json("`doubleSided`", lambda j: j["materials"][0].update(doubleSided=True))
        self.refused_json("`baseColorTexture`", lambda j: j["materials"][0]["pbrMetallicRoughness"].update(baseColorTexture={}))
        self.refused_json("`TEXCOORD_0`", lambda j: j["meshes"][0]["primitives"][0]["attributes"].update(TEXCOORD_0=0))
        self.refused_json("`sparse`", lambda j: j["accessors"][0].update(sparse={}))
        self.refused_json("`weights`", lambda j: j["nodes"][0].update(weights=[]))
        self.refused_json("else than triangles", lambda j: j["meshes"][0]["primitives"][0].update(mode=5))

    def test_nodes(self):
        self.refused_json("node `wing` isn't in the contract", lambda j: j["nodes"][0].update(name="wing"))
        self.refused_json("node `body` is there twice", lambda j: j["nodes"][1].update(name="body"))
        self.refused_json("node `body` is there twice", lambda j: j["scenes"][0]["nodes"].append(0))
        car = Car()
        del car.nodes["bonnet_camera"]
        self.refused("node `bonnet_camera` is missing", car.file())
        self.refused_json("isn't in the scene", lambda j: j["nodes"].append({"name": "body"}))
        self.refused_json("has a mesh, or lacks it", lambda j: j["nodes"][0].pop("mesh"))
        self.refused_json("has a mesh, or lacks it", lambda j: j["nodes"][-1].update(mesh=0))
        self.refused_json("points to nothing", lambda j: j["nodes"][0].update(mesh=99))
        self.refused_json("mirrored or flat", lambda j: j["nodes"][0].update(scale=[-1, 1, 1]))
        self.refused_json("mirrored or flat", lambda j: j["nodes"][0].update(scale=[1, 0, 1]))
        self.refused_json("the turn of node `body`", lambda j: j["nodes"][0].update(rotation=[0, 0, 0, 2]))
        self.refused_json("beyond 10 m", lambda j: j["nodes"][0].update(translation=[0, 0, 11]))
        self.refused_json("has to be 3 numbers", lambda j: j["nodes"][0].update(translation=[0, "1", 0]))

    def test_nodes_that_belong_together(self):
        for name in ("rim_front", "caliper_front", "rim_rear", "caliper_rear", "steering_axis"):
            car = Car()
            if name == "rim_front":
                car.nodes[name]["matrix"][13] += 0.001
            else:
                there = car.nodes[name].get("translation", [0, 0, 0])
                car.nodes[name]["translation"] = [there[0], there[1] + 0.001, there[2]]
            self.refused("aren't at the same place", car.file())
        car = Car()
        car.nodes["steering_axis"]["rotation"] = [0.01, 0, 0, 0.99995]
        self.refused("doesn't turn round the steering axis", car.file())

    def test_materials(self):
        self.refused_json("nobody knows the material `chrome`", lambda j: j["materials"][0].update(name="chrome"))
        self.refused_json("nobody knows the material `None`", lambda j: j["materials"][0].pop("name"))
        self.refused_json("the material of `body` points to nothing", lambda j: j["meshes"][0]["primitives"][0].pop("material"))
        car = Car()
        car.boxes["cabin"].append(("glass", (0, 0.1), (0, 0.1), (0.2, 0.3)))
        self.refused("`cabin` has the material `glass`", car.file())

    def test_the_zones_of_the_paint(self):
        for part, zone in (("steering_wheel", "paint"), ("driver", "stripe")):
            car = Car()
            car.boxes[part].append((zone, (0, 0.1), (0, 0.1), (0.2, 0.3)))
            self.refused(f"`{part}` has paint of the zone `{zone}`", car.file())
        for zone in fit.ZONES:
            car = Car()
            for part in ("body", "cabin"):
                car.boxes[part] = [("alloy" if own[0] == zone else own[0], *own[1:]) for own in car.boxes[part]]
            self.refused(f"nothing has paint of the zone `{zone}`", car.file())
        car = Car()
        car.boxes["cabin"] = [("paint roof", (0, 0.1), (0, 0.1), (0.2, 0.3))]
        self.refused("`cabin` is nothing but paint", car.file())

    def test_the_display(self):
        for name in ("display", "display_corner"):
            car = Car()
            del car.nodes[name]
            self.refused("only one of the nodes", car.file())
        for name, why, change in (
            ("display", "aren't at right angles", {"translation": None, "rotation": None, "matrix": [-1, 0, 0, 0, 0.1, 1, 0, 0, 0, 0, -1, 0, 0.33, 0.30, 0.45, 1]}),
            # So little that the axes nearly pass.
            ("display", "edges aren't at right angles", {"translation": None, "rotation": None, "matrix": [-1, 0, 0, 0, 0.002, 1, 0, 0, 0, 0, -1, 0, 0.33, 0.30, 0.45, 1]}),
            ("display", "looks away from the driver", {"rotation": [0, 0, 0, 1]}),
            ("display_corner", "isn't in its plane", {"translation": [0.24, 0.35, 0.451]}),
            ("display_corner", "has no size", {"translation": [0.33, 0.35, 0.45]}),
            ("display_corner", "isn't the upper right one", {"translation": [0.42, 0.35, 0.45]}),
        ):
            car = Car()
            car.nodes[name] = {key: value for key, value in {**car.nodes[name], **change}.items() if value is not None}
            self.refused(why, car.file())

    def test_a_car_without_a_display(self):
        car = Car()
        whole = convert.convert(car.file(), CAR)[0]
        del car.nodes["display"], car.nodes["display_corner"]
        data, own = convert.convert(car.file(), CAR)
        self.assertEqual(own.faults, [])
        # The flag follows the head and 22 numbers, and the display is 11 more.
        flag = 14 + 4 * 22
        self.assertEqual((whole[flag], data[flag]), (1, 0))
        self.assertEqual(data[flag + 1 :], whole[flag + 1 + 4 * 11 :])

    def test_numbers(self):
        def wrong_kind(j):
            j["accessors"][2]["componentType"] = 5121

        self.refused_json("isn't in the contract", wrong_kind)
        self.refused_json("reaches beyond the data", lambda j: j["accessors"][0].update(count=10**6))
        self.refused_json("reaches beyond the data", lambda j: j["bufferViews"][0].update(byteOffset=10**9))
        self.refused_json("is empty", lambda j: j["accessors"][2].update(count=0))
        self.refused_json("ends inside a triangle", lambda j: j["accessors"][2].update(count=4))
        self.refused_json("as many normals", lambda j: j["accessors"][1].update(count=5))
        # The normals in place of the positions' neighbours, and the other way round.
        self.refused_json("whose length isn't 1", lambda j: j["meshes"][0]["primitives"][0]["attributes"].update(NORMAL=0))
        car = Car()
        car.boxes["body"][0] = ("paint", (0.85, float("nan")), (-0.4, 0.4), (0.12, 0.45))
        self.refused("beyond 10 m", car.file())
        car = Car()
        good = car.file()
        # One corner more than there are, in the first list of indices.
        at = len(good) - len(car.data) + car.json["bufferViews"][2]["byteOffset"]
        count = car.json["accessors"][0]["count"]
        self.refused("whose corner isn't there", good[:at] + count.to_bytes(2, "little") + good[at + 2 :])

    def test_skies(self):
        def colourful(j):
            attributes = next(own["primitives"][0]["attributes"] for own in j["meshes"] if own["name"] == "driver")
            attributes["COLOR_0"] = attributes["POSITION"]

        self.refused_json("a colour that", colourful)
        self.refused_json("is normalized, or lacks it", lambda j: [own.pop("normalized", 0) for own in j["accessors"]])

    def test_each_point_has_its_own_sky(self):
        for kind in (gltf.FLOAT, gltf.BYTE, gltf.SHORT):
            car = Car()
            wanted = [0.0, 0.2, 0.6, 1.0]
            part, material = next(iter(car.skies))
            car.skies[part, material] = (wanted, kind)
            node = gltf.read(car.file(), convert.LOOKS)[part]
            opens = next(piece.opens for piece in node.pieces if piece.material == material)
            self.assertGreater(len(opens), len(wanted))
            for i, own in enumerate(opens):
                self.assertAlmostEqual(own, wanted[i % len(wanted)], places=4)


class Fit(unittest.TestCase):
    """Each check fails for a car with one mistake, and no other does."""

    def fails(self, car, *faults):
        _, own = convert.convert(car.file(), CAR, getattr(car, "is_closed", False))
        for fault in own.faults:
            self.assertTrue(any(fault.startswith(start) for start in faults), fault)
        for start in faults:
            self.assertTrue(any(fault.startswith(start) for fault in own.faults), f"nothing says `{start}`: {own.faults}")

    def with_box(self, part, material, *place):
        car = Car()
        car.boxes[part].append((material, *place))
        return car

    def test_wheels(self):
        for end in ("front", "rear"):
            for axis, name in ((0, "y"), (1, "z"), (2, "x")):
                car = Car()
                for part in ("tyre", "rim", "caliper"):
                    own = car.nodes[f"{part}_{end}"]
                    if "matrix" in own:
                        own["matrix"][12 + axis] += 0.006
                    else:
                        own["translation"] = [v + (0.006 if i == axis else 0) for i, v in enumerate(own["translation"])]
                self.fails(car, f"{end} wheel's place, {name}", f"{end} tyre's middle, {name}")
            car = Car()
            radius, width = car.tyres[f"tyre_{end}"]
            car.tyres[f"tyre_{end}"] = (radius - 0.006, width)
            self.fails(car, f"{end} tyre's radius")
            car.tyres[f"tyre_{end}"] = (radius, width - 0.006)
            self.fails(car, f"{end} tyre's width")

    def test_outline(self):
        self.fails(self.with_box("body", "alloy", (2.0, 2.15), (-0.1, 0.1), (0.2, 0.3)), "nose")
        self.fails(self.with_box("body", "alloy", (-1.88, -1.8), (-0.1, 0.1), (0.2, 0.3)), "tail")
        self.fails(self.with_box("body", "alloy", (0.0, 0.1), (0.8, 0.89), (0.2, 0.3)), "left side")
        self.fails(self.with_box("body", "alloy", (0.0, 0.1), (-0.89, -0.8), (0.2, 0.3)), "right side")
        self.fails(self.with_box("driver", "suit", (0.0, 0.1), (0.3, 0.4), (0.08, 0.3)), "floor")
        self.fails(self.with_box("body", "paint", (1.24, 1.25), (0.0, 0.1), (0.7, 0.76)), "deck over", "the road")
        self.fails(self.with_box("body", "paint", (-1.84, -1.8), (0.0, 0.1), (0.7, 0.76)), "deck at the tail")
        self.fails(self.with_box("body", "alloy", (-0.7, -0.62), (0.0, 0.1), (1.2, 1.28)), "hoops, top")
        self.fails(self.with_box("body", "alloy", (-0.9, -0.62), (0.0, 0.1), (1.1, 1.2)), "hoops, place")
        self.fails(self.with_box("body", "alloy", (-0.7, -0.62), (0.5, 0.57), (1.1, 1.2)), "hoops, left")
        self.fails(self.with_box("body", "alloy", (-0.7, -0.62), (-0.57, -0.5), (1.1, 1.2)), "hoops, right")

    def test_a_mirror_does_not_count_as_width(self):
        self.fails(self.with_box("body", "alloy", (0.5, 0.6), (-1.0, -0.8), (0.76, 0.77)))

    def test_arches(self):
        # Over the wheel's middle, 1 mm too low for a wheel at the end of its travel, and then well above it.
        for x, y, name in ((1.245, 0.74, "front"), (-1.105, 0.75, "rear")):
            for z, faults in ((0.660, [f"{name} tyre clears"]), (0.673, [])):
                self.fails(self.with_box("body", "alloy", (x - 0.01, x + 0.01), (y - 0.01, y + 0.01), (z, 0.674)), *faults)
        # Free until the wheel is turned as far as it goes.
        self.fails(self.with_box("cabin", "cloth", (1.43, 1.45), (0.50, 0.53), (0.29, 0.31)), "front tyre clears")
        self.fails(self.with_box("body", "alloy", (-0.90, -0.85), (0.50, 0.56), (0.3, 0.35)))

    def test_a_long_triangle_through_a_tyre(self):
        # Its corners are all far from the tyre.
        self.fails(self.with_box("body", "alloy", (0.85, 1.7), (0.74, 0.75), (0.3, 0.31)), "front tyre clears")

    def test_the_driver(self):
        car = Car()
        for name in ("driver_eye", "driver"):
            there = car.nodes[name]["translation"]
            car.nodes[name]["translation"] = [there[0] - 0.66, *there[1:]]
        _, own = convert.convert(car.file(), CAR)
        self.assertTrue(any("sits on the left" in fault for fault in own.faults))
        car = Car()
        car.nodes["driver"]["translation"][0] = -0.66
        self.fails(car, "the driver is where")
        car = Car()
        car.nodes["steering_wheel"]["translation"][0] = 0.6
        self.fails(car, "the steering wheel is before")

    def test_the_view(self):
        self.fails(self.with_box("cabin", "cloth", (-0.05, -0.03), (0.32, 0.34), (1.08, 1.10)), "nothing solid within", "the road")
        self.fails(self.with_box("cabin", "cloth", (-0.30, -0.28), (0.32, 0.34), (1.08, 1.10)), "nothing solid within")
        # The bonnet 5 cm higher, and a thin bar whose corners are all outside what the camera shows.
        self.fails(self.with_box("body", "alloy", (1.6, 1.7), (0.2, 0.4), (0.3, 0.70)), "the road")
        self.fails(self.with_box("cabin", "cloth", (0.5, 0.501), (-1.5, 1.5), (0.95, 0.951)), "the road")
        # High above, it hides no road.
        self.fails(self.with_box("cabin", "cloth", (0.5, 0.501), (-1.5, 1.5), (1.18, 1.181)))
        # A windscreen and the driver's own body hide nothing.
        self.fails(self.with_box("glass", "glass", (0.5, 0.51), (0, 0.5), (0.7, 1.1)))
        self.fails(self.with_box("driver", "visor", (-0.14, -0.13), (0.3, 0.36), (1.0, 1.1)))

    def closed(self, *boxes):
        """The same car with a painted roof in place of its hoops, and more boxes."""
        car = Car()
        car.is_closed = True
        hoops = next(i for i, own in enumerate(car.boxes["body"]) if own[0] == "alloy")
        car.boxes["body"][hoops] = ("paint", *car.boxes["body"][hoops][1:])
        car.boxes["body"] += boxes
        return car

    def test_a_closed_car(self):
        self.fails(self.closed())
        # A wing at the tail is no roof, and what isn't painted doesn't count as one.
        self.fails(self.closed(("paint", (-1.74, -1.70), (-0.6, 0.6), (1.20, 1.30)), ("alloy", (-0.9, -0.62), (0.0, 0.1), (1.1, 1.2))))
        self.fails(self.closed(("paint", (-0.7, -0.62), (0.0, 0.1), (1.2, 1.28))), "roof, top")
        self.fails(self.closed(("paint", (-0.9, -0.62), (0.0, 0.1), (1.1, 1.2))), "roof, place")
        self.fails(self.closed(("paint", (-0.7, -0.62), (0.5, 0.57), (1.1, 1.2))), "roof, left")
        # The name says which rules a car gets, so paint on its hoops doesn't free the roadster from its own.
        car = self.closed()
        car.is_closed = False
        self.fails(car, "the car is open")
        self.fails(self.closed(("alloy", (-0.7, -0.62), (0.0, 0.1), (1.2, 1.6))), "all of it")

    def test_the_view_past_pillars(self):
        # The eye is at -0.17, 0.33 and 1.09. A pillar 1 m ahead and 0.6 m to the right of it, 4 and then 9 degrees wide.
        self.fails(self.closed(("alloy", (0.83, 0.84), (-0.35, -0.27), (0.7, 1.3))))
        self.fails(self.closed(("alloy", (0.83, 0.84), (-0.42, -0.20), (0.7, 1.3))), "the horizon is hidden")
        # So may a mirror be that ends below the horizon, but not one that is 17 degrees wide.
        self.fails(self.closed(("alloy", (0.83, 0.84), (-0.42, -0.20), (0.7, 1.05))))
        self.fails(self.closed(("alloy", (0.83, 0.84), (-0.55, -0.12), (0.7, 1.05))), "the road is hidden")
        self.fails(self.closed(("alloy", (0.83, 0.84), (0.36, 0.38), (0.7, 1.05))), "the road is free")
        # The roof's front edge, 5 degrees above the horizon.
        self.fails(self.closed(("alloy", (0.83, 0.84), (0.2, 0.5), (1.18, 1.19))), "within 10 degrees of straight ahead, the roof")
        # A bar 2 degrees above it that begins beside the middle.
        self.fails(self.closed(("alloy", (0.83, 0.84), (0.38, 1.1), (1.12, 1.13))), "within 10 degrees of straight ahead, the roof")

    def test_windings_and_counts(self):
        car = Car()
        car.boxes["glass"][0] = ("glass", (0.71, 0.70), (-0.5, 0.6), (0.6, 0.9))
        _, own = convert.convert(car.file(), CAR)
        self.assertTrue(any(fault.startswith("glass") and "wind against" in fault for fault in own.faults))
        car = Car()
        car.boxes["brake_lamps"] *= 51
        self.fails(car, "brake_lamps: 612 triangles")

    def test_a_turn_by_the_series(self):
        import math

        for i in range(-10, 11):
            cos, sin = fit.turn(i / 10)
            self.assertAlmostEqual(cos, math.cos(i / 10), 14)
            self.assertAlmostEqual(sin, math.sin(i / 10), 14)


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
    ids.sort(key=lambda name: (0 if name.startswith("Fit.") else 1, name))
    workers = int(os.environ.get("MODEL_TEST_JOBS") or min(4, os.cpu_count() or 4))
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
    if sys.argv[1:] == ["--write"]:
        HEX.write_text(as_hex(convert.convert(Car().file(), CAR)[0]))
        print(f"wrote {HEX}")
    elif len(sys.argv) > 1:
        unittest.main()
    else:
        run_parallel()
