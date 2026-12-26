#!/usr/bin/env python3
"""Plays on a server with the whole game: by its pages, in a race, as one who comes late, and as one who may not.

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
import time

from ride import DOWN, ENTER, ESCAPE, KEY_W, UP, List

BACKSPACE, KEY_T = 42, 23
VERSION = "a check"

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
    type_in(acts, "a b").keys(*[BACKSPACE] * 3)
    type_in(acts, f"localhost:{port}").keys(DOWN)
    type_in(acts, "Paula").keys(KEY_T, DOWN, ENTER, gap=300)
    acts.time += 3500
    acts.do("key", KEY_W, 1, 3000).do("key", KEY_W, 0)
    acts.keys(ESCAPE, UP, UP, gap=400).keys(ENTER, gap=1500).keys(DOWN, ENTER, gap=600)
    return acts.do("quit")


def racing():
    """Presses "Ready" on the pause page, which closes it, and drives off when the race begins."""
    acts = List(6000).keys(ESCAPE, DOWN, ENTER, gap=300)
    return acts.do("key", KEY_W, 1, 19000).do("quit")


class Program:
    def __init__(self, folder, name, command, **environment):
        self.name, self.path = name, f"{folder}/{name}.txt"
        with open(self.path, "w") as out:
            self.process = subprocess.Popen(command, stdout=out, stderr=subprocess.STDOUT,
                                            env=dict(os.environ, **environment))

    def text(self):
        with open(self.path) as file:
            return file.read()

    def end(self, seconds):
        try:
            return self.process.wait(timeout=seconds)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            return "none, it hung"


def main():
    program, shaders, hands, server, crowd, folder = sys.argv[1:7]
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder)
    shutil.copytree("content", f"{folder}/content")
    with open(f"{folder}/version", "w") as file:
        file.write(VERSION + "\n")
    shutil.copy(server, f"{folder}/trailbrake-server")

    def serve(name, *lines):
        port = free_port()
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
    race_port, race = serve("race", "race_laps = 1", "practice_minutes = 5")
    solo_port, solo = serve("solo", "race_laps = 1", "practice_minutes = 5", "opponents = yes")
    time.sleep(0.5)
    paula = play("pages", by_the_pages(quiet_port))
    # Its content has no version beside it, so it isn't the one that the server has.
    shutil.copytree("content", f"{folder}/other/content")
    refused = play("refused", List(6000).do("quit"), "--join", f"localhost:{quiet_port}", content=f"{folder}/other/content")
    nowhere = play("nowhere", List(6000).do("quit"), "--join", "nowhere.invalid")
    anna = play("anna", racing(), "--join", f"localhost:{race_port}", "--player", "Anna")
    alone = play("alone", racing(), "--join", f"localhost:{solo_port}", "--player", "Solo")
    time.sleep(3)
    others = robots("crowd", race_port, 3, 24)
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

    print("== who can't play")
    for name, game, words in (("refused", refused, "OtherVersion"), ("nowhere", nowhere, "NotFound")):
        code = game.end(20)
        out = game.text()
        check(name, code == 0 and words in out and "Server: Online" not in out, f"the game says why, and goes on: {words}")

    print("== a race")
    code = anna.end(50)
    out = anna.text()
    check("race", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    phases = [phase for phase in ("Practice", "Countdown", "Race") if f"Server: {phase} at tick" in out]
    check("race", phases == ["Practice", "Countdown", "Race"], f"it goes through {', '.join(phases)}")
    code = late.end(30)
    check("late", code == 0 and "Server: Race at tick" in late.text(), "one who comes late sees the race")
    code = others.end(30)
    check("race", code == 0, f"the scripted players are content: {code}")

    print("== alone against the computer")
    code = alone.end(50)
    out = alone.text()
    check("alone", code == 0 and " 0 faults," in out, f"the game ends well: {code}")
    check("alone", "Server: Race at tick" in out, "one player is enough for a race")

    for name, one in (("quiet", quiet), ("race", race), ("solo", solo)):
        check(name, one.process.poll() is None, "the server still runs")
        one.process.send_signal(signal.SIGTERM)
        one.end(5)
        check(name, "panicked" not in one.text(), "and had no fault")
    if failures:
        sys.exit(f"online: {len(failures)} failed")
    print("online: all as it should be")


if __name__ == "__main__":
    main()
