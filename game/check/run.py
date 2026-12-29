#!/usr/bin/env python3
"""What game/check.sh does after the build: runs the parts, and says what each of them found and how long it took.

Parts run side by side, but for those that measure time, whose second line says "Alone". A part that ends "late" is wrong in
a way that a busy computer can cause too. That is a failure only if it ran alone while nothing else was going on. Otherwise
it wasn't measured, and is repeated alone. If that can't be done, the whole check fails. A part that doesn't measure time and
says the same twice isn't tried a third time: a busy computer rarely does just the same again.
"""
import argparse
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from load import Load, group_of, told

TOP = Path(__file__).resolve().parent.parent.parent
PARTS = TOP / "game/check/parts"
# What each part said, which of them failed last, and a line about each run.
KEPT = TOP / "target/check"
FAILED = KEPT / "failed.txt"
HISTORY = KEPT / "history.txt"


def shared_times_path():
    try:
        base = Path(os.environ.get("XDG_CACHE_HOME") or (Path.home() / ".cache"))
        return base / "trailbrake/check-times.json"
    except RuntimeError:
        return None

# So many at the same time. tools/offscreen lets no more in.
BESIDE = 8
# So often a part runs alone until it is measured, and so many seconds a whole check waits for quiet before such repeats.
MOST_TRIES = 3
MOST_WAITING = 120


class Part:
    def __init__(self, path):
        lines = path.read_text().splitlines()
        self.name = path.stem
        self.title = lines[0].removeprefix("# ")
        self.is_alone = lines[1].startswith("# Alone")


def last_times():
    """How many seconds each part took when it last ran (shared across worktrees, with local history taking precedence)."""
    times = {}
    shared = shared_times_path()
    if shared is not None:
        try:
            loaded = json.loads(shared.read_text())
            if isinstance(loaded, dict):
                times.update({k: float(v) for k, v in loaded.items()})
        except (OSError, ValueError, TypeError):
            pass
    if HISTORY.exists():
        for line in HISTORY.read_text().splitlines():
            found = re.match(r"\S+ \S+ (\S+): \w+ after ([\d.]+) s", line)
            if found:
                times[found[1]] = float(found[2])
    return times


def save_shared_times(updated):
    shared = shared_times_path()
    if not updated or shared is None:
        return
    tmp = None
    try:
        times = {}
        if shared.exists():
            try:
                loaded = json.loads(shared.read_text())
                if isinstance(loaded, dict):
                    times.update({k: float(v) for k, v in loaded.items()})
            except (OSError, ValueError, TypeError):
                pass
        times.update(updated)
        shared.parent.mkdir(parents=True, exist_ok=True)
        tmp = shared.with_name(f".{shared.name}.{os.getpid()}.tmp")
        tmp.write_text(json.dumps(times, sort_keys=True))
        os.replace(tmp, shared)
    except OSError:
        if tmp is not None:
            try:
                tmp.unlink(missing_ok=True)
            except OSError:
                pass


def all_parts():
    return {path.stem: Part(path) for path in sorted(PARTS.glob("*.sh"))}


class Run:
    """One run of one part."""

    def __init__(self, part, is_beside, environment, load):
        self.part, self.is_beside, self.load = part, is_beside, load
        self.folder = Path(tempfile.mkdtemp(prefix=f"trailbrake-{part.name}-"))
        self.log = KEPT / f"{part.name}.txt"
        command = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "CPUWeight=10000", "--",
                   "tools/offscreen", *(["--beside"] if is_beside else []), "game/check/part.sh", part.name, self.folder]
        with open(self.log, "w") as log:
            # A session of its own, so that Ctrl-C reaches it only through `stop`.
            self.process = subprocess.Popen(command, cwd=TOP, env=environment, stdin=subprocess.DEVNULL, stdout=log,
                                            stderr=subprocess.STDOUT, start_new_session=True)
        self.asked = time.monotonic()
        own = group_of("self")
        self.group = None
        while self.process.poll() is None and self.group is None:
            try:
                group = group_of(self.process.pid)
            except OSError:
                break
            if group != own:
                self.group = group
                load.add(group)
            time.sleep(0.01)

    def has_begun(self):
        return (self.folder / "began").exists()

    def is_over(self):
        if self.process.poll() is None:
            return False
        ended = time.time()
        read = lambda file: (self.folder / file).read_text().strip() if (self.folder / file).exists() else ""
        began = float(read("began") or ended)
        self.took = ended - began
        # A part that says nothing was killed, or had no desktop.
        self.outcome = read("outcome") or "failed"
        self.seconds = self.load.between(began, ended)
        shutil.rmtree(self.folder, ignore_errors=True)
        return True

    def was_quiet(self):
        """Without a single look, nobody can say that the computer was busy."""
        return not self.is_beside and not any(second.is_busy() for second in self.seconds)

    def stop(self):
        if self.group is not None and self.process.poll() is None:
            try:
                (self.group / "cgroup.kill").write_text("1")
            except OSError:
                pass
        self.process.wait()
        shutil.rmtree(self.folder, ignore_errors=True)


class Check:
    def __init__(self, chosen, environment):
        self.chosen, self.environment = chosen, environment
        self.load = Load()
        self.waiting = MOST_WAITING
        self.has_told = False
        self.failed, self.unmeasured = [], []
        self.measured_times = {}
        # What was late in each run of a part.
        self.said = {}
        # If this is stopped, all that hasn't passed is still to do.
        known = all_parts()
        self.left = {part.name for part in chosen}
        if FAILED.exists():
            self.left |= {name for name in FAILED.read_text().split() if name in known}
        self.note()

    def note(self):
        FAILED.write_text("".join(f"{name}\n" for name in sorted(self.left)))

    def start(self, part, is_beside):
        return Run(part, is_beside, self.environment, self.load)

    def tell_of_waiting(self, run):
        if not self.has_told and not run.has_begun() and time.monotonic() - run.asked > 5:
            self.has_told = True
            print("          waiting for an invisible screen, since another worktree uses them", flush=True)

    def judge(self, run):
        """Says how a run went. True if the part has to run again."""
        name, load = run.part.name, told(run.seconds)
        how = "beside others" if run.is_beside else "alone"
        with open(HISTORY, "a") as file:
            file.write(f"{time.strftime('%F %T')} {name}: {run.outcome} after {run.took:.1f} s {how}; {load}\n")
        if run.outcome == "passed":
            self.measured_times[name] = round(run.took, 1)
            self.left.discard(name)
            self.note()
            print(f"  ok      {name:15} {run.took:4.0f} s  {run.part.title}", flush=True)
            return False
        lines = run.log.read_text().splitlines()
        self.said[name] = self.said.get(name, []) + [[line for line in lines if line.startswith("LATE")]]
        if run.outcome == "late" and not run.was_quiet():
            print(f"  again   {name:15} {run.took:4.0f} s  not measured {how}: {load}")
            others = self.load.top_others()
            if others:
                print(f"            busy others: {others}")
            print("".join(f"            {line}\n" for line in lines if line.startswith("LATE")), end="", flush=True)
            # The next run writes another one.
            shutil.copy(run.log, KEPT / f"{name}-not-measured.txt")
            return True
        self.failed.append(name)
        print("".join(f"          {line}\n" for line in lines), end="")
        print(f"  FAILED  {name:15} {run.took:4.0f} s  {how}; {load}", flush=True)
        if any(second.is_busy() for second in run.seconds):
            others = self.load.top_others()
            if others:
                print(f"            busy others: {others}", flush=True)
        return False

    def side_by_side(self, parts):
        """Gives those that have to run again."""
        waiting, running, again = list(parts), [], []
        try:
            while waiting or running:
                while waiting and len(running) < BESIDE:
                    running.append(self.start(waiting.pop(0), True))
                for run in running:
                    self.tell_of_waiting(run)
                for run in [run for run in running if run.is_over()]:
                    running.remove(run)
                    if self.judge(run):
                        again.append(run.part)
                time.sleep(0.05)
        finally:
            for run in running:
                run.stop()
        return again

    def alone(self, part):
        for number in range(MOST_TRIES):
            if number > 0:
                self.wait_for_quiet(part)
            run = self.start(part, False)
            try:
                while not run.is_over():
                    self.tell_of_waiting(run)
                    time.sleep(0.05)
            finally:
                run.stop()
            if not self.judge(run):
                return
            said = self.said[part.name]
            if not part.is_alone and len(said) > 1 and said[-1] == said[-2]:
                print(f"          {part.name} said the same twice, so look into that first", flush=True)
                break
        self.unmeasured.append(part.name)

    def wait_for_quiet(self, part):
        began = time.monotonic()
        is_quiet = self.waiting > 0 and self.load.wait_for_quiet(self.waiting)
        self.waiting -= time.monotonic() - began
        if not is_quiet:
            print(f"          the computer is still busy, so {part.name} tries as it is", flush=True)

    def run(self):
        # The long ones first, so that none is left at the end by itself.
        times = last_times()
        beside = sorted((part for part in self.chosen if not part.is_alone), key=lambda part: -times.get(part.name, 60.0))
        # One by itself has nobody beside it.
        if len(beside) == 1:
            beside = []
        again = self.side_by_side(beside)
        for part in self.chosen:
            if part not in beside or part in again:
                self.alone(part)
        save_shared_times(self.measured_times)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="only name the parts")
    parser.add_argument("--game", type=Path)
    parser.add_argument("--hands", type=Path)
    parser.add_argument("names", nargs="*", metavar="NAME")
    asked = parser.parse_args()
    known = all_parts()
    if asked.list:
        for part in known.values():
            print(f"{part.name:15} {part.title}")
        return
    environment = dict(os.environ, SDL_AUDIO_DRIVER="dummy", CHECK_GAME=str(asked.game), CHECK_HANDS=str(asked.hands))
    KEPT.mkdir(parents=True, exist_ok=True)
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    began = time.monotonic()
    check = Check([known[name] for name in dict.fromkeys(asked.names)], environment)
    check.run()
    print(f"{len(check.chosen)} parts in {time.monotonic() - began:.0f} s. target/check/NAME.txt has what each one said.")
    if check.unmeasured:
        print(f"NOT MEASURED: {', '.join(check.unmeasured)}. The computer was too busy each time, so nobody knows whether "
              "this is right. target/check/NAME-not-measured.txt has what the last one but one said.")
    if check.failed:
        print(f"FAILED: {', '.join(check.failed)}.")
    if check.failed or check.unmeasured:
        sys.exit("FAILED check.sh. `game/check.sh --failed` repeats only what hasn't passed.")


if __name__ == "__main__":
    main()
