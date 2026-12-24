#!/usr/bin/env python3
"""Sets up a made-up steering wheel in the whole game, drives with it, and lets things go wrong.

    game/ride.py GAME SHADERS HANDS FOLDER [NAME...]

GAME is the program, HANDS the library made from game/hands.c, and FOLDER gets the files of each ride. It opens no window and
plays no sound: the caller sees to that. It looks at the torque that the rim feels, as game/base.c wrote it down, and at what
the game says. It takes about a minute. NAME picks some of them.
"""
import os
import re
import shutil
import subprocess
import sys

DOWN, UP, ENTER, ESCAPE, LEFT, PAGE_UP, KEY_W = 81, 82, 40, 41, 80, 75, 26
PRESSED, REST = -32768, 32767
BASE = 8.0  # N m, and what the setup is told

failures = []


def check(ride, holds, what):
    print(f"  {'ok    ' if holds else 'FAILED'} {ride}: {what}")
    if not holds:
        failures.append(f"{ride}: {what}")


class List:
    """What happens when, for game/hands.c."""

    def __init__(self, begin):
        self.time = begin
        self.lines = []

    def do(self, what, a=0, b=0, wait=0):
        self.lines.append((self.time, f"{what} {a} {b}"))
        self.time += wait
        return self

    def keys(self, *codes, gap=150):
        for code in codes:
            self.lines.append((self.time, f"key {code} 1"))
            self.lines.append((self.time + 40, f"key {code} 0"))
            self.time += gap
        return self

    def write(self, path):
        with open(path, "w") as file:
            for time, line in sorted(self.lines, key=lambda entry: entry[0]):
                file.write(f"{time} {line}\n")


def setup():
    """From the start screen through all of the setup, and into the first drive."""
    acts = List(2500).keys(DOWN, DOWN, ENTER, PAGE_UP, DOWN, DOWN, ENTER, ENTER)
    acts.keys(DOWN, ENTER)
    acts.do("rim", 440, 500, 900).keys(ENTER).do("rim", -440, 800, 1200).keys(ENTER)
    for axis in (1, 2):
        for _ in range(2):
            acts.do("pedal", axis, PRESSED, 200).do("pedal", axis, REST, 200)
        acts.keys(ENTER)
    acts.keys(ENTER)
    # 8 N m is six to the left of "I don't know".
    acts.keys(*[LEFT] * 6).keys(DOWN, ENTER)
    acts.do("rim", 0, 600, 900).do("free", wait=700).keys(ENTER, gap=9000).keys(ENTER, gap=1500)
    acts.keys(ESCAPE, ESCAPE, gap=300)
    # On the start screen, the focus is still on the settings.
    acts.keys(UP, UP, ENTER)
    return acts.do("rim", 0, 200, 300).do("pedal", 1, PRESSED, 3000).do("rim", 25, 400, 1500).do("quit")


def drive():
    """A run-up, a bend to the left, one to the right, and hands off."""
    acts = List(2500).do("rim", 0, 200, 1000).do("pedal", 1, PRESSED, 5000).do("pedal", 1, 0)
    acts.do("rim", 30, 500, 2500).do("rim", -30, 800, 2800).do("free", wait=3500)
    return acts


def into_a_bend():
    return List(2500).do("rim", 0, 200, 500).do("pedal", 1, PRESSED, 4000).do("rim", 30, 500, 2000)


RIDES = {
    "drive": (drive().do("quit"), []),
    "pause": (into_a_bend().keys(ESCAPE, gap=1500).do("quit"), []),
    "gone": (into_a_bend().do("gone", wait=1500).do("quit"), []),
    "hang": (into_a_bend().do("hang", 400, 0, 2500).do("quit"), []),
    "refuse": (into_a_bend().do("refuse", 1, 0, 1500).do("quit"), []),
    # A key takes over from the wheel.
    "key": (into_a_bend().do("key", KEY_W, 1, 1500).do("key", KEY_W, 0).do("quit"), []),
    # The rim is thrown away from the driver, and then nobody holds it.
    "thrown": (into_a_bend().do("push", 25000, 0, 250).do("free", wait=2500).do("quit"), []),
    # The picture stands still for longer than the car's thread believes in it.
    "stall": (into_a_bend().do("quit"), ["--stall", "800"]),
}


class Trace:
    """What the rim felt: rows of the time in ms, the motor's torque, the angle and the hand's torque."""

    def __init__(self, path):
        self.rows, self.marks = [], []
        with open(path) as file:
            for line in file:
                if not line.endswith("\n"):
                    continue
                if line.startswith("#"):
                    self.marks.append((self.rows[-1][0] if self.rows else 0.0, line[2:].strip()))
                else:
                    row = [float(word) for word in line.split()]
                    if len(row) == 4:
                        self.rows.append(row)

    def at(self, mark, which=0):
        times = [time for time, text in self.marks if text == mark]
        return times[which] if times else None

    def between(self, begin, end):
        return [row for row in self.rows if begin <= row[0] < end]

    def torque(self, begin, end):
        rows = self.between(begin, end)
        return sum(row[1] for row in rows) / max(1, len(rows))

    def most(self, begin, end):
        return max((abs(row[1]) for row in self.between(begin, end)), default=0.0)

    def last_push(self, begin):
        """How long after `begin` the motor still pushed, in ms."""
        times = [row[0] for row in self.rows if row[0] >= begin and row[1] != 0.0]
        return times[-1] - begin if times else 0.0


def start(program, shaders, hands, folder, acts, options, reversed_motor=False):
    os.makedirs(folder, exist_ok=True)
    acts.write(f"{folder}/hands.txt")
    environment = dict(os.environ, HANDS=f"{folder}/hands.txt", BASE=f"{folder}/base.txt", BASE_NM=str(BASE),
                       SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS="1")
    if reversed_motor:
        environment["BASE_REVERSED"] = "1"
    environment["DYLD_INSERT_LIBRARIES" if sys.platform == "darwin" else "LD_PRELOAD"] = hands
    command = [program, "--shaders", shaders, "--mute", "--window", "--plane", "--data", f"{folder}/data",
               "--picture", f"{folder}/end.ppm", *options]
    with open(f"{folder}/out.txt", "w") as out:
        return subprocess.Popen(command, env=environment, stdout=out, stderr=subprocess.STDOUT)


def finish(name, process, folder):
    try:
        code = process.wait(timeout=90)
    except subprocess.TimeoutExpired:
        process.kill()
        code = "none, it hung"
    out = open(f"{folder}/out.txt").read()
    check(name, code == 0, f"the game ends well: {code}")
    check(name, " 0 faults," in out, "the car had no faults")
    return Trace(f"{folder}/base.txt"), out


def look_at_setup(name, trace, folder):
    begin = trace.at(f"key {ENTER} 1", -3)  # "Test the motor"
    check(name, trace.most(0, begin) == 0.0, "nothing pushes before the player starts the test")
    done = trace.at(f"key {ENTER} 1", -2)
    test = trace.most(begin, done)
    check(name, 0.2 < test <= 1.51, f"the test pushes with up to {test:.2f} N m")
    furthest = max(abs(row[2]) for row in trace.between(begin, done))
    check(name, furthest < 0.35, f"the rim moves by up to {furthest * 57.3:.0f} degrees")
    drives = trace.at(f"key {ENTER} 1", -1)
    check(name, trace.most(done, drives) == 0.0, "nothing pushes between the test and the drive")
    report = open(f"{folder}/data/wheel.txt").read()
    found = re.search(r"motor: Some\(Found \{ is_reversed: (\w+), inertia: ([\d.]+), delay: ([\d.]+), friction: ([\d.]+)",
                      report)
    check(name, found is not None, "the motor passes its test")
    if found:
        is_reversed, inertia, delay, friction = found.groups()
        check(name, (is_reversed == "true") == (name == "reversed"), f"it turns the other way: {is_reversed}")
        # What is behind the delay: 4 ms of the motor, and up to 1 ms each at three places.
        check(name, 0.04 < float(inertia) < 0.08 and 0.002 <= float(delay) < 0.025 and 0.1 < float(friction) < 0.3,
              f"inertia {float(inertia):.3f} kg m^2, delay {1e3 * float(delay):.1f} ms, friction {float(friction):.2f} N m")
    bend = trace.at("rim 25 400")
    push = trace.torque(bend + 900, bend + 1400)
    check(name, push < -0.2, f"in a bend to the left the rim is pulled to the right: {push:.2f} N m")


def look_at(name, trace, out):
    whole = trace.rows[-1][0]
    # 40% of a real car, on a base that could do more: never all of it.
    most = trace.most(0, whole)
    check(name, 0.3 < most < BASE, f"the motor pushes with up to {most:.2f} N m")
    bend = trace.at("rim 30 500")
    left = trace.torque(bend + 1200, bend + 1900)
    check(name, left < -0.2, f"in a bend to the left the rim is pulled to the right: {left:.2f} N m")
    if name == "drive":
        turn = trace.at("rim -30 800")
        right = trace.torque(turn + 1800, turn + 2700)
        check(name, right > 0.2, f"in one to the right, to the left: {right:.2f} N m")
        free = trace.at("free 0 0")
        middle = max(abs(row[2]) for row in trace.between(free + 2500, free + 3400))
        check(name, middle < 0.2, f"hands off, the rim is within {middle * 57.3:.1f} degrees of its middle after 2.5 s")
        # The limiter allows 2 N m in a ms at full strength, and this is 40%. Over some ms, so that a late one doesn't count.
        fastest = max(abs(b[1] - a[1]) / max(4.0, b[0] - a[0]) for a, b in zip(trace.rows, trace.rows[4:]))
        check(name, fastest < 0.8, f"the torque never jumps: at most {fastest:.2f} N m in a ms")
        return
    if name == "stall":
        # The last picture's end has no force. Longer than 500 ms without one, and it goes; so some of each second has none.
        rows = trace.between(bend, whole)
        rest = sum(row[1] == 0.0 for row in rows) / len(rows)
        check(name, rest > 0.05, f"the force goes while the game stands still: {100 * rest:.0f}% of the time")
        return
    begin = trace.at({"pause": f"key {ESCAPE} 1", "gone": "gone 0 0", "hang": "hang 400 0", "refuse": "refuse 1 0",
                      "key": f"key {KEY_W} 1", "thrown": "push 25000 0"}[name])
    if name == "refuse":
        # Such a motor can't be told to stop either. What is left is to close it.
        check(name, trace.at("the force is closed 0 0") is not None, "the force is closed")
    limits = {"pause": 400, "gone": 60, "hang": 700, "refuse": 100, "key": 400, "thrown": 500}
    ended = trace.last_push(begin)
    check(name, ended < limits[name], f"the force ends {ended:.0f} ms later, and stays away")
    words = {"gone": "unplugged", "hang": "no longer answer", "thrown": "turned fast against its force"}.get(name)
    if words:
        check(name, words in out, f"the player is told: {words}")


def main():
    program, shaders, hands, folder = sys.argv[1:5]
    wanted = sys.argv[5:] or ["setup", "reversed", *RIDES]
    print("== a setup from beginning to end, for a motor that turns either way")
    setups = {}
    for name in ("setup", "reversed"):
        setups[name] = start(program, shaders, hands, f"{folder}/{name}", setup(), [], name == "reversed")
    for name, process in setups.items():
        trace, _ = finish(name, process, f"{folder}/{name}")
        if os.path.exists(f"{folder}/{name}/data/wheel.txt"):
            look_at_setup(name, trace, f"{folder}/{name}")
        else:
            check(name, False, "there is a report")
    kept = f"{folder}/setup/data/steering-wheel.txt"
    if not os.path.exists(kept):
        sys.exit("ride: there is no setup to drive with")
    names = [name for name in RIDES if name in wanted]
    print("== rides with that setup")
    for i in range(0, len(names), 4):
        rides = {}
        for name in names[i:i + 4]:
            acts, options = RIDES[name]
            os.makedirs(f"{folder}/{name}/data", exist_ok=True)
            shutil.copy(kept, f"{folder}/{name}/data/")
            rides[name] = start(program, shaders, hands, f"{folder}/{name}", acts, ["--go", *options])
        for name, process in rides.items():
            look_at(name, *finish(name, process, f"{folder}/{name}"))
    if failures:
        sys.exit(f"ride: {len(failures)} failed")
    print("ride: all as it should be")


main()
