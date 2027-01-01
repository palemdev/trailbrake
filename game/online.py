#!/usr/bin/env python3
"""Plays on a server with the whole game: by its pages, in a race, as one who comes late, broadcasts, or may not.

    game/online.py GAME SHADERS HANDS SERVER CROWD FOLDER

GAME, SERVER and CROWD are programs, HANDS is the library made from game/hands.c, and FOLDER gets the files. It opens no
window and plays no sound: the caller sees to that. All of it stays on this computer. It takes half a minute.
"""
import os
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time

from ride import DOWN, ENTER, ESCAPE, KEY_W, UP, List

BACKSPACE, KEY_T, KEY_V, RIGHT, KEY_F5 = 42, 23, 25, 79, 62
VERSION = "a check"
CODE = "seen by nobody"

failures = []


def check(name, holds, what):
    print(f"  {'ok    ' if holds else 'FAILED'} {name}: {what}")
    if not holds:
        failures.append(f"{name}: {what}")


def free_port():
    with socket.socket(socket.AF_INET6, socket.SOCK_DGRAM) as port:
        port.bind(("::", 0))
        return port.getsockname()[1]


def type_in(acts, text):
    for letter in text:
        acts.do("type", ord(letter), 0, 30)
    acts.time += 200
    return acts


def by_the_pages(port):
    """Types an address with a mistake in it, joins, drives, leaves, and finds the server on the page again."""
    acts = List(2500).keys(DOWN, DOWN, ENTER, gap=300)
    acts.keys(DOWN)
    type_in(acts, "Paula").keys(KEY_T, DOWN, ENTER, gap=300)
    type_in(acts, "a b").keys(*[BACKSPACE] * 3)
    type_in(acts, f"localhost:{port}").keys(DOWN, ENTER, gap=300)
    acts.time += 3500
    acts.do("key", KEY_W, 1, 3000).do("key", KEY_W, 0)
    acts.keys(ESCAPE, UP, UP, gap=400).keys(ENTER, gap=1500).keys(DOWN, ENTER, gap=600)
    return acts.do("quit")


def racing():
    """Presses "Ready" on the pause page, which closes it, and drives off when the race begins."""
    acts = List(6000).keys(ESCAPE, DOWN, ENTER, gap=300)
    return acts.do("key", KEY_W, 1, 19000).do("quit")


def watching():
    """Presses what broadcasters press, and what drivers do."""
    acts = List(6000).keys(ESCAPE, ESCAPE, gap=300)
    acts.do("key", KEY_W, 1, 1000).do("key", KEY_W, 0).keys(KEY_T, KEY_V, RIGHT, KEY_T, gap=500)
    acts.time += 15500
    return acts.do("quit")


class Program:
    def __init__(self, folder, name, command, **environment):
        self.name, self.path = name, f"{folder}/{name}.txt"
        with open(self.path, "w") as out:
            self.process = subprocess.Popen(command, stdout=out, stderr=subprocess.STDOUT,
                                            env=dict(os.environ, **environment))

    def text(self):
        with open(self.path) as file:
            return file.read()

    def wait_for(self, words, times=1):
        """Until the game has written this so many times, but at most 30 s."""
        patience = time.monotonic() + 30
        while time.monotonic() < patience and self.text().count(words) < times and self.process.poll() is None:
            time.sleep(0.05)

    def quit_after(self, words, times=1):
        self.wait_for(words, times)
        self.process.send_signal(signal.SIGTERM)
        return self.end(10)

    def end(self, seconds):
        try:
            return self.process.wait(timeout=seconds)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            return "none, it hung"


def other_content(folder, name, change, file):
    """A copy of the content with the same version, in which `change` has made another text of a file."""
    shutil.copytree("content", f"{folder}/{name}-files/content")
    shutil.copy(f"{folder}/version", f"{folder}/{name}-files/version")
    path = f"{folder}/{name}-files/content/{file}"
    with open(path) as old:
        text = old.read()
    with open(path, "w") as new:
        new.write(change(text))
    return f"{folder}/{name}-files/content"


def main():
    program, shaders, hands, server, crowd, folder = sys.argv[1:7]
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder)
    shutil.copytree("content", f"{folder}/content")
    with open(f"{folder}/version", "w") as file:
        file.write(VERSION + "\n")
    shutil.copy(server, f"{folder}/trailbrake-server")

    def serve(name, *lines, port=None):
        port = port or free_port()
        with open(f"{folder}/{name}-settings.txt", "w") as file:
            file.write("\n".join(["[server]", f"port = {port}", "most_per_address = 12", *lines]) + "\n")
        command = [f"{folder}/trailbrake-server", "--settings", f"{folder}/{name}-settings.txt"]
        return port, Program(folder, name, command)

    def play(name, acts, *options, content=f"{folder}/content"):
        acts.write(f"{folder}/{name}-hands.txt")
        preload = "DYLD_INSERT_LIBRARIES" if sys.platform == "darwin" else "LD_PRELOAD"
        command = [program, "--shaders", shaders, "--mute", "--window", "--content", content, "--data",
                   f"{folder}/{name}", "--picture", f"{folder}/{name}.ppm", *options]
        environment = {preload: hands, "HANDS": f"{folder}/{name}-hands.txt", "SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS": "1"}
        return Program(folder, f"{name}-game", command, **environment)

    def robots(name, port, players, seconds):
        command = [crowd, f"localhost:{port}", str(players), str(seconds), "ready"]
        return Program(folder, name, command, CROWD_VERSION=VERSION)

    quiet_port, quiet = serve("quiet")
    race_port, race = serve("race", "race_laps = 1", "practice_minutes = 5", f"caster_code = {CODE}")
    solo_port, solo = serve("solo", "race_laps = 1", "practice_minutes = 5", "opponents = yes", "car = gt3", "rules = penalties")
    far_port, far = serve("far", "car = gt3", "track = rabenkamm.track")
    # That track doesn't come with the game.
    own_port, own = serve("own", "car = gt3", "track = test-oval.track")
    moving_port, moving = serve("moving", "car = gt3")
    # Who keeps the list, and then one that announces itself there at its start.
    list_port = free_port()
    keeper = Program(folder, "keeper", [f"{folder}/trailbrake-server", "--keep-list", f"{folder}/servers.txt", "--port", str(list_port), "--near"])
    listed_port, listed = serve("listed", "name = In the list", "car = touring", "hour = 23", "listed = yes", f"list = localhost:{list_port}")
    time.sleep(0.5)
    # Somebody new would get the first drive in front of the start screen.
    os.makedirs(f"{folder}/pages")
    with open(f"{folder}/pages/settings.txt", "w") as file:
        file.write("[driving]\nhas_driven = on\n")
    paula = play("pages", by_the_pages(quiet_port))
    # Its content has no version beside it, so it isn't the one that the server has.
    shutil.copytree("content", f"{folder}/other/content")
    refused = play("refused", List(6000).do("quit"), "--join", f"localhost:{quiet_port}", content=f"{folder}/other/content")
    nowhere = play("nowhere", List(6000).do("quit"), "--join", "nowhere.invalid")
    # Both want the same livery, and the first one gets it.
    for name in ("anna", "late"):
        os.makedirs(f"{folder}/{name}")
        with open(f"{folder}/{name}/settings.txt", "w") as file:
            file.write("[driving]\nlivery = white\n")
    anna = play("anna", racing(), "--join", f"localhost:{race_port}", "--player", "Anna")
    # The player has the roadster, so the game has to change to the GT3 first, and asks again.
    alone = play("alone", racing(), "--join", f"localhost:{solo_port}", "--player", "Solo")
    casts = ("--join", f"localhost:{race_port}", "--broadcast", "--player", "Tilda", "--code")
    # The game changes for this server once, which is all that it does for one wish. Then that begins anew elsewhere.
    taken = play("taken", List(60000).do("quit"), "--join", f"localhost:{moving_port}")
    moved = []

    def move():
        taken.wait_for("Server: Online")
        # The game takes along whoever was there for 10 s.
        time.sleep(11)
        moving.process.send_signal(signal.SIGTERM)
        moving.end(5)
        moved.append(serve("moved", "car = gt3", "track = rabenkamm.track", port=moving_port)[1])

    mover = threading.Thread(target=move)
    mover.start()
    # It is there before the others and sees all of the race. What drivers press does nothing.
    tilda = play("tilda", watching(), *casts, CODE)
    guesser = play("guesser", List(6000).do("quit"), *casts, "not the code")
    time.sleep(3)
    # On a busy computer they may need longer, and the scripted players would end the practice without them.
    patience = time.monotonic() + 10
    while time.monotonic() < patience and not all("Server: Online" in game.text() for game in (anna, tilda)):
        time.sleep(0.1)
    others = robots("crowd", race_port, 3, 24)
    # Everybody else is on the way by now. These have the roadster and the first track, and the servers have neither. Each
    # is told to quit once it has written its last line, however long that takes.
    to_far = ("--join", f"localhost:{far_port}")
    to_own = ("--join", f"localhost:{own_port}")
    stays = lambda: List(60000).do("quit")
    altered_content = other_content(folder, "altered", lambda text: text + "\n# Mine.\n", "cars/gt3.car")
    shutil.copy("content/tracks/test-oval.track", f"{folder}/renamed.track")
    # It presses F5 all the way, which would change to the car of --compare and so spoil the change to the server's.
    pressing = List(300).keys(*[KEY_F5] * 150, gap=60)
    pressing.time += 60000
    follower = play("follower", pressing.do("quit"), *to_far, "--compare", "content/cars/touring.car")
    altered = play("altered", stays(), *to_far, content=altered_content)
    broken = play("broken", stays(), *to_far, "--fail-track", "5")
    # The server's track under another name. Its content tells.
    renamed = play("renamed", stays(), *to_own, "--track", f"{folder}/renamed.track")
    lacking = play("lacking", stays(), *to_own)
    # Its server has been in the list for a while, on the page "Other servers" and there below "Join".
    chooser = play("chooser", List(4000).keys(DOWN, DOWN, ENTER, DOWN, DOWN, ENTER, gap=300), "--servers", f"{folder}/servers.txt")
    # The race runs by then.
    time.sleep(16)
    late = play("late", List(5000).keys(KEY_T).do("quit", wait=0), "--join", f"localhost:{race_port}", "--player", "Late")

    print("== by the pages")
    check("pages", (code := paula.end(40)) == 0, f"the game ends well: {code}")
    out = paula.text()
    check("pages", "Server: Online" in out, "the typed address leads to the server")
    check("pages", " 0 faults," in out, "the car had no faults")
    with open(f"{folder}/pages/servers.txt") as file:
        kept = file.read()
    check("pages", "Paula" in kept and f"localhost:{quiet_port}" in kept, "the name and the server are kept")
    check("pages", not os.path.exists(f"{folder}/pages/laps"), "nothing of it counts as a lap of a drive alone")

    print("== by the list")
    code = chooser.quit_after("Server: Online")
    out = chooser.text()
    with open(f"{folder}/servers.txt") as file:
        check("list", f":{listed_port}|{VERSION}|touring|falkenbruch|1380|" in (text := file.read()), f"the server is in the list: {text!r}")
    check("list", code == 0 and "Server: Online" in out, "choosing it leads there")

    print("== who can't play")
    refusals = (("refused", refused, "OtherVersion"), ("nowhere", nowhere, "NotFound"), ("guesser", guesser, "Refused(Code)"))
    for name, game, words in refusals:
        code = game.end(20)
        out = game.text()
        check(name, code == 0 and words in out and "Server: Online" not in out, f"the game says why, and goes on: {words}")

    print("== a server with another car on another track")
    to_rabenkamm, to_oval = (f'Elsewhere {{ car: "gt3", track: "{track}"' for track in ("rabenkamm", "test-oval"))
    code = follower.quit_after("Server: Online")
    out = follower.text()
    check("follower", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    asked = [out.find(words) for words in (to_rabenkamm, "track: rabenkamm", "Server: Online")]
    check("follower", -1 < asked[0] < asked[1] < asked[2], "it changes to both, begins anew, and joins")
    check("follower", out.count(to_rabenkamm) == 1, "one refusal is enough")
    # It is there only if there is something to keep.
    chosen = ""
    if os.path.exists(f"{folder}/follower/settings.txt"):
        with open(f"{folder}/follower/settings.txt") as file:
            chosen = file.read()
    check("follower", "gt3" not in chosen and "rabenkamm" not in chosen, "the settings keep the player's own choice")
    code = renamed.quit_after("Server: Online")
    check("renamed", code == 0 and "Server: Online" in renamed.text(), "the server's track in a file with another name will do")
    mover.join()
    code = taken.quit_after("Server: Online", 2)
    out = taken.text()
    asked = [out.find(words) for words in ("Server: Online", to_rabenkamm, "track: rabenkamm")]
    is_there = code == 0 and out.count("Server: Online") == 2 and "Not connected: " not in out
    check("taken", is_there and -1 < asked[0] and asked == sorted(asked), "it goes along when the server begins anew with another track")
    ends = (
        ("lacking", lacking, to_oval, 1, "and your game has no test-oval."),
        ("altered", altered, to_rabenkamm, 1, "The server has another car or track than your game, though the version is the same."),
        ("broken", broken, to_rabenkamm, 2, "and your game couldn't change to that."),
    )
    for name, game, named, times, words in ends:
        code = game.quit_after("Not connected: ")
        out = game.text()
        is_right = code == 0 and out.count(named) == times and out.count("Not connected: ") == 1 and words in out
        check(name, is_right and "Server: Online" not in out, f"the game says why, and goes on: {words}")

    print("== a race")
    code = anna.end(50)
    out = anna.text()
    check("race", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    phases = [phase for phase in ("Practice", "Countdown", "Race") if f"Server: {phase} at tick" in out]
    check("race", phases == ["Practice", "Countdown", "Race"], f"it goes through {', '.join(phases)}")
    check("race", "\nlivery: White," in out, "the car has the livery that its player wanted")
    code = tilda.end(30)
    out = tilda.text()
    check("broadcast", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    phases = [phase for phase in ("Practice", "Countdown", "Race") if f"Server: {phase} at tick" in out]
    check("broadcast", phases == ["Practice", "Countdown", "Race"], f"viewers see {', '.join(phases)}")
    check("broadcast", "Tilda joined to broadcast" in race.text(), "the server knows who broadcasts")
    check("broadcast", CODE not in out + race.text(), "the code is in no log")
    code = late.end(30)
    check("late", code == 0 and "Server: Race at tick" in late.text(), "one who comes late sees the race")
    # They look on, so their own livery is told apart from that of the car in the picture.
    liveries = [line for line in late.text().splitlines() if "livery: " in line]
    check("late", liveries and "White" not in liveries[-1], f"and has the livery that the server gave, not the one that Anna has: {liveries}")
    code = others.end(30)
    check("race", code == 0, f"the scripted players are content: {code}")

    print("== alone against the computer")
    code = alone.end(50)
    out = alone.text()
    check("alone", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    asked = out.find('Elsewhere { car: "gt3", track: "falkenbruch"'), out.find("This is gt3"), out.find("Server: Online")
    check("alone", -1 < asked[0] < asked[1] < asked[2], "the server says what everybody drives, and the game changes to it")
    check("alone", "Server: Race at tick" in out, "one player is enough for a race")

    for name, one in (("quiet", quiet), ("race", race), ("solo", solo), ("far", far), ("own", own), ("moved", moved[0]), ("listed", listed), ("keeper", keeper)):
        check(name, one.process.poll() is None, "the server still runs")
        one.process.send_signal(signal.SIGTERM)
        one.end(5)
        check(name, "panicked" not in one.text(), "and had no fault")
    if failures:
        sys.exit(f"online: {len(failures)} failed")
    print("online: all as it should be")


if __name__ == "__main__":
    main()
