#!/usr/bin/python3 -I
"""Is the player's AI agent, for the part `agent`: sets two exercises by the agent's program and looks at the first attempts.

    agent.py PROGRAM CONTENT DATA GO

It says the exercise's name, and makes the files GO0, GO1 and GO2 when the player may go on from each of the three reviews. It begins as Claude Code 2.1 does, which asks in the new way first.
"""
import json
import pathlib
import subprocess
import sys

program, content, data, go = sys.argv[1:]
talk = subprocess.Popen([program, "--content", content, "--data", data], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
NEW = {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}}}


def asked(line):
    talk.stdin.write(line + "\n")
    return json.loads(talk.stdout.readline())


def call(tool, **arguments):
    """What the tool says. The check ends if it says no."""
    answer = asked(json.dumps({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": tool, "arguments": arguments, **NEW}}))
    if answer["id"] != 7 or answer["result"]["isError"]:
        sys.exit(f"{tool} says {answer}")
    return answer["result"]["content"][0]["text"]


def expect(is_so, what):
    if not is_so:
        sys.exit(f"the agent's program: {what}")


expect(asked("this is no message")["error"]["code"] == -32700, "a broken line gets no error")
found = asked(json.dumps({"jsonrpc": "2.0", "id": "a", "method": "server/discover", "params": NEW}))
expect(found["result"]["supportedVersions"] == ["2026-07-28"], f"it says {found}")
now = call("overview")
expect("on the track near in the car roadster" in now, f"the overview says {now}")
# The car waits after the first attempt of the exercise that runs, and nothing begins until the player goes on.
review = call("results", review=True, wait=20)
expect("a review of attempt 1 now" in review, f"no review of the first attempt came: {review}")
said = call("set_exercise", title="Second one", start={"place": 200, "speed": 90}, end_place=260, tyres="cold", goal={"then": "next"},
            more=[{"title": "Third one", "start": {"place": 200, "speed": 70, "speed_to": 80}, "end_place": 230}])
expect("begins as soon as the player goes on from the review" in said, f"the exercise is told as {said}")
name = said.split("The exercise is ")[1].split(".")[0]
pathlib.Path(f"{go}0").touch()
# The goal brings a review, which the agent hears of once. The car waits until the player closes it.
review = call("results", exercise=name, review=True, wait=20)
expect("a review of attempt 1 now" in review, f"no review came: {review}")
expect("sees it" in call("say", text="Brake a little later into the last corner."), "the player doesn't see its words")
# Its curves are out of the attempt that is over. The review is still open, so the page opens beside it.
shown = call("show_page", title="Keep your foot down", blocks=[
    {"kind": "chart", "channels": ["speed", "gap"], "drives": [{"attempt": 1}, {"attempt": 0}], "marks": [{"place": 220, "text": "Full throttle"}]},
    {"kind": "text", "text": "The car only rolls."}])
page = shown.split("The page is ")[1].split(",")[0].split(". ")[0]
expect("sees it now" in shown and f"Attempt 1 in {name}" in shown, f"the page is told as {shown}")
told = call("results", exercise=page)
expect(f"{page} is shown. It takes one sheet. The player has opened it." in told, f"the page became {told}")
pathlib.Path(f"{go}1").touch()
# It may have begun already, and then nothing new comes for a while.
for _ in range(16):
    results = call("results", exercise=name, wait=2)
    third = results.split("Exercise 2 of 2, Third one:\nStart 2 is at ")[1:]
    if third:
        break
# To get there is all that its goal asks for, and so the next exercise follows.
expect("\n1, 1, done, " in results and "The goal was reached by attempt 1." in results, f"no attempt reached the goal: {results}")
expect(third and 69 < float(third[0].split()[0]) < 81, f"the set didn't go on: {results}")
# It has a range, so the attempt after its first one begins at another speed.
call("results", exercise=name, review=True, wait=20)
pathlib.Path(f"{go}2").touch()
for _ in range(8):
    results = call("results", exercise=name, wait=2)
    another = results.split("\nStart 3 is at ")[1:]
    if another:
        break
expect(another and another[0].split()[0] != third[0].split()[0], f"each attempt has the same start: {results}")
both = call("results", exercise=name, attempt=1, other=0, every=20)
rows = [line.split(", ") for line in both.split("other_offset\n")[1].splitlines()]
# The computer's driver has the throttle down, and here nobody has. Both begin at 90 km/h.
expect([row[0] for row in rows[1:3]] == ["220.0", "240.0"] and abs(float(rows[0][2]) - 90) < 2 and float(rows[2][8]) > 0, f"the paths are {both}")
talk.stdin.close()
expect(talk.wait(5) == 0, "it doesn't end when the agent goes")
print(name)
