#!/usr/bin/env python3
"""Sets up a made-up steering wheel in the whole game, drives with it, and lets things go wrong.

    game/ride.py GAME SHADERS HANDS FOLDER [NAME...]

GAME is the program, HANDS the library made from game/hands.c, and FOLDER gets the files of each ride. It opens no window and
plays no sound: the caller sees to that. It looks at the torque that the rim feels, as game/base.c wrote it down, and at what
the game says. It takes about a minute. NAME picks some of them, and
without "setup" among them they take the setup that an earlier run left in FOLDER.
"""
import os
import re
import shutil
import subprocess
import sys
import time

DOWN, UP, ENTER, ESCAPE, LEFT, PAGE_UP, KEY_W = 81, 82, 40, 41, 80, 75, 26
PRESSED, REST = -32768, 32767
BASE = 8.0  # N m, and what the setup is told
BESIDE = 6 if sys.platform == "darwin" else min(14, max(6, (os.cpu_count() or 8) * 2 // 3))  # games at the same time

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

    def knobs(self, *buttons):
        for button in buttons:
            self.do("knob", button, 1, 60).do("knob", button, 0, 240)
        return self

    def write(self, path):
        with open(path, "w") as file:
            for time, line in sorted(self.lines, key=lambda entry: entry[0]):
                file.write(f"{time} {line}\n")


def to_the_test(is_set_up=False):
    """From the start screen through the setup, up to the test of the motor."""
    # "Settings" is the last item but one there.
    acts = List(2500).keys(UP, UP, ENTER, PAGE_UP, DOWN, DOWN, ENTER)
    # Once it is set up, that is the last item but one.
    acts.keys(*[UP, UP] if is_set_up else [], ENTER)
    acts.keys(DOWN, ENTER)
    acts.do("rim", 440, 500, 900).keys(ENTER).do("rim", -440, 800, 1200).keys(ENTER)
    for axis in (1, 2):
        for _ in range(2):
            acts.do("pedal", axis, PRESSED, 200).do("pedal", axis, REST, 200)
        acts.keys(ENTER)
    acts.keys(ENTER)
    # 8 N m is ten to the left of "I don't know".
    acts.keys(*[LEFT] * 10).keys(DOWN, ENTER)
    # A slow computer takes its time over a picture. The page hears no key in its first second.
    return acts.do("rim", 0, 600, 1500).do("free", wait=1500)


def setup():
    """All of the setup, and into the first drive."""
    return into_the_drive(to_the_test().keys(ENTER, gap=9000).keys(ENTER, gap=1500))


def into_the_drive(acts):
    """From the wheel's page to the start screen, and into a bend."""
    acts.keys(ESCAPE, ESCAPE, gap=300)
    # On the start screen, the focus is still on the settings.
    acts.keys(DOWN, DOWN, ENTER)
    return acts.do("rim", 0, 200, 300).do("pedal", 1, PRESSED, 3000).do("rim", 25, 400, 1500).do("quit")


def to_the_wheel(acts):
    """From a pause to the wheel's page. The third item from below is "Settings"."""
    return acts.keys(ESCAPE, gap=500).keys(UP, UP, UP, ENTER, PAGE_UP, DOWN, DOWN, ENTER)


def drive():
    """A run-up, a bend to the left, one to the right, and hands off."""
    acts = List(2500).do("rim", 0, 200, 1000).do("pedal", 1, PRESSED, 5000).do("pedal", 1, 0)
    acts.do("rim", 30, 500, 2500).do("rim", -30, 800, 2800).do("free", wait=3500)
    return acts


def into_a_bend():
    return List(2500).do("rim", 0, 200, 500).do("pedal", 1, PRESSED, 4000).do("rim", 30, 500, 2000)


def thrown():
    """The rim is thrown away from the driver, and then held again as before."""
    # A harder push has the rim at its end stop before the limiter has seen enough.
    return into_a_bend().do("push", 10000, 330, 850).do("rim", 30, 300, 1000)


# What happens in the setup itself, and then a drive that must have no force.
SETUPS = {
    # The test ends by leaving its page, by another window, and by a motor that refuses. The last one takes its time to open.
    "left": to_the_test().keys(ENTER, gap=1500).keys(ESCAPE, gap=1500),
    "focus": to_the_test().keys(ENTER, gap=1500).do("focus", 0, 0, 1000).do("focus", 1, 0, 500).keys(ESCAPE),
    "refused": to_the_test().keys(ENTER, gap=1500).do("refuse", 1, 0, 1500).keys(ESCAPE),
    "slow": to_the_test().keys(ENTER, gap=1500).keys(ESCAPE, gap=1500),
    # With a motor that has passed before, but not this time.
    "again": to_the_test(True).keys(DOWN, ENTER),
}

RIDES = {
    "drive": (drive().do("quit"), []),
    "pause": (into_a_bend().keys(ESCAPE, gap=1500).do("quit"), []),
    "gone": (into_a_bend().do("gone", wait=1500).do("quit"), []),
    "hang": (into_a_bend().do("hang", 400, 0, 2500).do("quit"), []),
    "refuse": (into_a_bend().do("refuse", 1, 0, 1500).do("quit"), []),
    # A key takes over from the wheel.
    "key": (into_a_bend().do("key", KEY_W, 1, 1500).do("key", KEY_W, 0).do("quit"), []),
    # The rim is thrown away from the driver, and then nobody holds it.
    "thrown": (into_a_bend().do("push", 10000, 330, 2750).do("quit"), []),
    # A setting is changed after that, which is no wish for a force. The item for it is the second in the pause.
    "locked": (to_the_wheel(thrown()).keys(DOWN, LEFT).keys(ESCAPE, ESCAPE, ESCAPE, gap=250).do("rim", 30, 100, 2500)
               .keys(ESCAPE, gap=500).keys(DOWN, ENTER, ESCAPE).do("rim", 30, 100, 2000).do("quit"), []),
    # By the wheel's own buttons: back to the drive, and out of a pause by "Continue". There a key goes up to "Quit",
    # and only the D-pad leads on from it. The wheel's page ends with three items, and above them are the buttons for the
    # menus, from "Tab after" to "Up".
    "menus": (to_the_wheel(into_a_bend()).keys(*[UP] * 7, ENTER).knobs(1).keys(UP, ENTER).knobs(0).knobs(1, 1, 1)
              .keys(ESCAPE, gap=500).keys(UP).do("hat", 4, 0, 100).do("hat", 0, 0, 200)
              .knobs(0).do("rim", 30, 100, 2000).do("quit"), []),
    "forget": (to_the_wheel(into_a_bend()).keys(UP, ENTER).keys(ESCAPE, ESCAPE, ESCAPE, gap=250).do("rim", 25, 100, 1500).do("quit"), []),
    "window": (into_a_bend().do("focus", 0, 0, 1500).do("quit"), []),
    "small": (into_a_bend().do("small", 1, 0, 1500).do("quit"), []),
    # A race takes the place of the session before.
    "race": (List(3500).do("rim", 0, 100, 0).keys(ENTER, gap=300).do("pedal", 1, PRESSED, 11000).do("rim", 30, 500, 2000)
             .keys(ESCAPE, gap=1500).do("quit"), ["--race", "1"]),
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


def start(program, shaders, hands, folder, acts, options, more=None):
    os.makedirs(folder, exist_ok=True)
    acts.write(f"{folder}/hands.txt")
    environment = dict(os.environ, HANDS=f"{folder}/hands.txt", BASE=f"{folder}/base.txt", BASE_NM=str(BASE),
                       SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS="1")
    environment.update(more or {})
    environment["DYLD_INSERT_LIBRARIES" if sys.platform == "darwin" else "LD_PRELOAD"] = hands
    command = [program, "--shaders", shaders, "--mute", "--window", *([] if "--race" in options else ["--plane"]), "--data", f"{folder}/data",
               "--picture", f"{folder}/end.ppm", *options]
    with open(f"{folder}/out.txt", "w") as out:
        return subprocess.Popen(command, env=environment, stdout=out, stderr=subprocess.STDOUT)


def finish(name, process, folder):
    code = process.poll()
    if code is None:
        process.kill()
        process.wait()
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


def look_at_failed(name, trace, folder, out):
    whole = trace.rows[-1][0]
    drives = trace.at("rim 25 400")
    check(name, drives is not None and whole > drives + 1000, "the car drove at the end")
    if name == "again":
        check(name, trace.most(0, whole) == 0.0, "nothing ever pushed")
        check(name, trace.at("the force is closed 0 0") is not None, "the motor was let go")
        return
    # Slow motors push for the first time only after they were opened.
    opened = trace.at("the force is opened 0 0")
    check(name, opened is not None and trace.most(0, opened) == 0.0, "nothing pushed before the motor was there")
    ends = {"left": f"key {ESCAPE} 1", "focus": "focus 0 0", "refused": "refuse 1 0", "slow": f"key {ESCAPE} 1"}[name]
    end = trace.at(ends)
    if name != "slow":
        check(name, trace.most(0, end) > 0.1, "the test had begun")
    check(name, trace.last_push(end) < 200, f"the force ended {trace.last_push(end):.0f} ms after the test, for good")
    report = f"{folder}/data/wheel.txt"
    passed = os.path.exists(report) and re.search(r"^motor: Some", open(report).read(), re.MULTILINE)
    check(name, not passed, "the motor didn't pass")


def steps(out):
    """How many ms the car was driven."""
    return int(re.search(r"ticks: (\d+) steps", out).group(1))


def look_at(name, trace, out):
    whole = trace.rows[-1][0]
    # 40% of a real car, on a base that could do more: never all of it.
    most = trace.most(0, whole)
    check(name, 0.3 < most < BASE, f"the motor pushes with up to {most:.2f} N m")
    bend = trace.at("rim 30 500")
    if name == "race":
        bend += 600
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
    if name == "locked":
        thrown_at, wish = trace.at("push 10000 330"), trace.at("rim 30 100", -1)
        slider, asked = trace.at(f"key {LEFT} 1"), trace.at(f"key {ENTER} 1", -1)
        check(name, trace.most(thrown_at + 600, asked) == 0.0 and slider < asked - 2000,
              "no force after the throw, also not with another strength")
        check(name, trace.torque(wish + 1000, wish + 1900) < -0.2, "it is back once the player wants it")
        return
    if name == "menus":
        paused, chosen, wish = trace.at(f"key {ESCAPE} 1", -1), trace.at("knob 0 1", -1), trace.at("rim 30 100", -1)
        check(name, trace.torque(paused - 150, paused) < -0.05, "Back on the wheel leads from its page to the drive")
        check(name, trace.most(paused + 400, chosen) == 0.0, "the pause has no force")
        check(name, trace.torque(wish + 1000, wish + 1900) < -0.2, "Choose on the wheel ends the pause")
        return
    begin = trace.at({"forget": f"key {ESCAPE} 1", "window": "focus 0 0", "small": "small 1 0", "race": f"key {ESCAPE} 1",
                      "pause": f"key {ESCAPE} 1", "gone": "gone 0 0", "hang": "hang 400 0", "refuse": "refuse 1 0",
                      "key": f"key {KEY_W} 1", "thrown": "push 10000 330"}[name])
    if name == "refuse":
        # Such a motor can't be told to stop either. What is left is to close it.
        check(name, trace.at("the force is closed 0 0") is not None, "the force is closed")
    limits = {"pause": 400, "gone": 60, "hang": 700, "refuse": 100, "key": 400, "thrown": 550, "forget": 400, "window": 400,
              "small": 400, "race": 400}
    ended = trace.last_push(begin)
    check(name, ended < limits[name], f"the force ends {ended:.0f} ms later, and stays away")
    if name in ("gone", "hang", "window", "small", "pause"):
        # It ran from the first second to `begin`, and so many ms before the end it still would.
        check(name, steps(out) < whole - trace.at(f"pedal 1 {PRESSED}") + 3000 - 700, "the car waits after that")
    words = {"gone": "unplugged", "hang": "no longer answer", "thrown": "turned fast against its force"}.get(name)
    if words:
        check(name, words in out, f"the player is told: {words}")


def ready(folder, name, kept=None):
    """The ride's folder, with the setup of an earlier one if it needs that."""
    os.makedirs(f"{folder}/{name}/data", exist_ok=True)
    if kept:
        shutil.copy(kept, f"{folder}/{name}/data/")
    return f"{folder}/{name}"


def all_of(wanted, folder, kept, launch):
    """Each game with what looks at it afterwards. Those that need the setup come after the one that makes it."""
    first, later = [], []
    for name in ("setup", "reversed"):
        # Without a setup from before, one has to be made.
        if name in wanted or (name == "setup" and not os.path.exists(kept)):
            more = {"BASE_REVERSED": "1"} if name == "reversed" else None
            acts = setup()
            first.append((acts.time, name, lambda name=name, more=more, acts=acts: launch(ready(folder, name), acts, [], more), look_at_whole_setup))
    for name in SETUPS:
        if name in wanted:
            needs = kept if name == "again" else None
            more = {"BASE_OPENS": "2500"} if name == "slow" else None
            acts = into_the_drive(SETUPS[name])
            begin = lambda name=name, needs=needs, more=more, acts=acts: launch(ready(folder, name, needs), acts, [], more)
            (later if needs else first).append((acts.time, name, begin, look_at_failed))
    for name, (acts, options) in RIDES.items():
        if name in wanted:
            options = options if name == "race" else ["--go", *options]
            begin = lambda name=name, acts=acts, options=options: launch(ready(folder, name, kept), acts, options, None)
            later.append((acts.time, name, begin, lambda name, trace, folder, out: look_at(name, trace, out)))
    # Start the longest rides first so none is left alone at the end.
    later.sort(key=lambda item: -item[0])
    return [(name, begin, look) for _, name, begin, look in first], [(name, begin, look) for _, name, begin, look in later]


def look_at_whole_setup(name, trace, folder, _):
    if os.path.exists(f"{folder}/data/wheel.txt"):
        look_at_setup(name, trace, folder)
    else:
        check(name, False, "there is a report")


def main():
    program, shaders, hands, folder = sys.argv[1:5]
    wanted = sys.argv[5:] or ["setup", "reversed", *SETUPS, *RIDES]
    kept = f"{folder}/setup/data/steering-wheel.txt"
    first, later = all_of(wanted, folder, kept, lambda folder, *rest: start(program, shaders, hands, folder, *rest))
    makes_setup = any(name == "setup" for name, *_ in first)
    running = []
    # A game ends by itself, and the next one takes its place at once.
    while first or later or running:
        while len(running) < BESIDE and (first or (later and not makes_setup)):
            name, begin, look = (first or later).pop(0)
            running.append((name, begin(), time.monotonic(), look))
        for run in list(running):
            name, process, began, look = run
            if process.poll() is None and time.monotonic() - began < 90:
                continue
            running.remove(run)
            print(f"== {name}, for {time.monotonic() - began:.0f} s")
            trace, out = finish(name, process, f"{folder}/{name}")
            look(name, trace, f"{folder}/{name}", out)
            if name == "setup":
                makes_setup = False
                if not os.path.exists(kept):
                    for _, process, *_ in running:
                        process.kill()
                    sys.exit("ride: there is no setup to drive with")
        time.sleep(0.05)
    if failures:
        sys.exit(f"ride: {len(failures)} failed")
    print("ride: all as it should be")


if __name__ == "__main__":
    main()
