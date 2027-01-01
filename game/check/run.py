#!/usr/bin/env python3
"""What game/check.sh does after the build: runs the parts, and says what each of them found and how long it took.

Parts run side by side, but for those that measure time, whose second line says "Alone". A part that ends "late" is wrong in
a way that a busy computer can cause too. That is a failure only if it ran alone while nothing else was going on. Otherwise
it wasn't measured, and is repeated alone. If that can't be done, the whole check fails. A part that doesn't measure time and
says the same twice isn't tried a third time: a busy computer rarely does just the same again.
"""
import argparse
import fcntl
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


def timing_lock_path():
    raw = os.environ.get("TRAILBRAKE_TIMING_LOCK")
    if raw:
        return Path(raw)
    try:
        return Path.home() / ".cache/trailbrake/timing-checks.lock"
    except RuntimeError:
        return None


def whole_lock_path():
    raw = os.environ.get("TRAILBRAKE_WHOLE_LOCK")
    if raw:
        return Path(raw)
    try:
        return Path.home() / ".cache/trailbrake/whole-game-check.lock"
    except RuntimeError:
        return None


def is_whole_check_busy():
    """True if a whole game/check.sh currently holds whole-game-check.lock."""
    whole = whole_lock_path()
    if whole is None or not whole.exists():
        return False
    try:
        probe = open(whole, "r")
    except FileNotFoundError:
        return False
    try:
        fcntl.flock(probe, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return False
    except BlockingIOError:
        return True
    finally:
        probe.close()


def wait_for_whole_check():
    """Wait until no whole game/check.sh holds whole-game-check.lock (strictly before taking timing-checks.lock)."""
    told_whole = False
    while is_whole_check_busy():
        if not told_whole:
            time.sleep(0.05)
            if not is_whole_check_busy():
                return
            print("          waiting for whole game check to finish", flush=True)
            told_whole = True
        time.sleep(0.5)


def has_outer_offscreen_turn():
    """True when running inside an active tools/offscreen turn (matches tools/offscreen's liveness check)."""
    turn = os.environ.get("TRAILBRAKE_OFFSCREEN_TURN", "")
    if ":" not in turn:
        return False
    outer = Path(turn.split(":", 1)[1])
    if not outer.is_dir():
        return False
    try:
        fd = os.open(outer, os.O_RDONLY)
    except OSError:
        return False
    try:
        fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
        return False
    except BlockingIOError:
        return True
    finally:
        os.close(fd)


def acquire_timing_floor(holding_whole=None):
    """Hold timing-checks.lock (shared) for # Alone: parts or quiet retries, yielding first to active whole/timing checks."""
    if os.environ.get("TRAILBRAKE_HOLDING_TIMING") == "1":
        return None
    lock_path = timing_lock_path()
    if lock_path is None:
        return None
    if holding_whole is None:
        holding_whole = os.environ.get("TRAILBRAKE_HOLDING_WHOLE") == "1"
    nested = has_outer_offscreen_turn()
    lock_path.parent.mkdir(parents=True, exist_ok=True)
    lock_file = open(lock_path, "a+")
    try:
        if nested:
            # When already nested inside an active tools/offscreen GPU turn, never block waiting for whole/timing locks:
            # a whole game/check.sh could be waiting on our outer GPU lock (deadlock).
            fcntl.flock(lock_file, fcntl.LOCK_SH)
            return lock_file
        told_timing = False
        while True:
            # Strict lock order: wait for any active whole game/check.sh BEFORE acquiring timing-checks.lock.
            if not holding_whole:
                wait_for_whole_check()
            try:
                fcntl.flock(lock_file, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                if not told_timing:
                    print("          waiting for timing checks to finish", flush=True)
                    told_timing = True
                time.sleep(0.5)
                continue
            # If a whole check started while we were waiting on timing-checks.lock, release and yield to it.
            if not holding_whole and is_whole_check_busy():
                fcntl.flock(lock_file, fcntl.LOCK_UN)
                time.sleep(0.1)
                continue
            # Downgrade to shared so tools/simrun pauses and external tools/offscreen calls yield, while
            # ci.sh speed/stock-speed (which take LOCK_SH) can still join without deadlocking.
            fcntl.flock(lock_file, fcntl.LOCK_SH)
            return lock_file
    except BaseException:
        lock_file.close()
        raise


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

    def start(self, part, is_beside, environment=None):
        return Run(part, is_beside, self.environment if environment is None else environment, self.load)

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

    def alone(self, part, take_timing_lock=False, holding_timing=False):
        for number in range(MOST_TRIES):
            timing_file = acquire_timing_floor(holding_whole=(self.environment.get("TRAILBRAKE_HOLDING_WHOLE") == "1")) if (
                not holding_timing and (take_timing_lock or number > 0)
            ) else None
            try:
                if number > 0:
                    self.wait_for_quiet(part)
                env = dict(self.environment, TRAILBRAKE_HOLDING_TIMING="1") if (holding_timing or timing_file is not None) else self.environment
                run = self.start(part, False, environment=env)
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
            finally:
                if timing_file is not None:
                    timing_file.close()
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
        remaining = [part for part in self.chosen if part not in beside or part in again]
        is_whole = self.environment.get("TRAILBRAKE_HOLDING_WHOLE") == "1"
        # In a whole game/check.sh, timing-checks.lock stays free during the non-timing beside phase (so tools/simrun
        # isn't paused), then is held continuously across all # Alone: parts and retries with no gaps between parts.
        hold_across = is_whole and any(part.is_alone or part in again for part in remaining)
        timing_file = acquire_timing_floor(holding_whole=True) if hold_across else None
        try:
            for part in remaining:
                self.alone(part, take_timing_lock=(part.is_alone or part in again), holding_timing=(timing_file is not None))
        finally:
            if timing_file is not None:
                timing_file.close()
        save_shared_times(self.measured_times)


def self_test():
    """Unit tests for standalone # Alone: timing-lock acquisition, nesting, downgrade, Check.run() wiring, and env propagation."""
    import contextlib
    import io
    import threading

    with tempfile.TemporaryDirectory(prefix="check-run-test-") as tmp:
        lock = Path(tmp) / "timing-checks.lock"
        whole_lock = Path(tmp) / "whole-game-check.lock"
        old_lock = os.environ.get("TRAILBRAKE_TIMING_LOCK")
        old_whole_lock = os.environ.get("TRAILBRAKE_WHOLE_LOCK")
        old_holding = os.environ.get("TRAILBRAKE_HOLDING_TIMING")
        old_holding_whole = os.environ.get("TRAILBRAKE_HOLDING_WHOLE")
        old_turn = os.environ.get("TRAILBRAKE_OFFSCREEN_TURN")
        os.environ["TRAILBRAKE_TIMING_LOCK"] = str(lock)
        os.environ["TRAILBRAKE_WHOLE_LOCK"] = str(whole_lock)
        os.environ.pop("TRAILBRAKE_HOLDING_TIMING", None)
        os.environ.pop("TRAILBRAKE_HOLDING_WHOLE", None)
        os.environ.pop("TRAILBRAKE_OFFSCREEN_TURN", None)
        try:
            def is_timing_locked():
                if not lock.exists():
                    return False
                p = open(lock, "r")
                try:
                    fcntl.flock(p, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    return False
                except BlockingIOError:
                    return True
                finally:
                    p.close()

            # 1. When TRAILBRAKE_HOLDING_TIMING=1 is already set, acquire_timing_floor is a no-op.
            os.environ["TRAILBRAKE_HOLDING_TIMING"] = "1"
            assert acquire_timing_floor() is None
            os.environ.pop("TRAILBRAKE_HOLDING_TIMING", None)

            # 1b. Standalone acquire_timing_floor() must wait while whole-game-check.lock is held,
            #     unless holding_whole=True (or TRAILBRAKE_HOLDING_WHOLE=1) or nested inside tools/offscreen.
            wf = open(whole_lock, "a+")
            fcntl.flock(wf, fcntl.LOCK_SH | fcntl.LOCK_NB)
            try:
                got_after_whole = threading.Event()

                def standalone_waiter():
                    with contextlib.redirect_stdout(io.StringIO()):
                        lf = acquire_timing_floor()
                    got_after_whole.set()
                    if lf is not None:
                        lf.close()

                wth = threading.Thread(target=standalone_waiter, daemon=True)
                wth.start()
                time.sleep(0.15)
                assert not got_after_whole.is_set(), "standalone acquire_timing_floor did not wait for whole-game-check.lock"

                # Whole check itself (holding_whole=True) must NOT wait on whole-game-check.lock.
                own_tf = acquire_timing_floor(holding_whole=True)
                assert own_tf is not None
                own_tf.close()
            finally:
                wf.close()
            assert got_after_whole.wait(2), "standalone acquire_timing_floor did not acquire after whole-game-check.lock release"
            wth.join(2)

            # 2. Standalone # Alone: takes LOCK_SH (blocks LOCK_EX probes like tools/offscreen and tools/simrun,
            #    while allowing shared LOCK_SH to join) and waits for any active holder first.
            f = acquire_timing_floor()
            assert f is not None
            try:
                assert is_timing_locked(), "expected LOCK_EX probe to block while timing floor is held"

                sh_probe = open(lock, "a+")
                try:
                    fcntl.flock(sh_probe, fcntl.LOCK_SH | fcntl.LOCK_NB)
                finally:
                    sh_probe.close()

                # 2b. Nested inside a live tools/offscreen turn: must NOT deadlock waiting for whole or timing lock.
                wf2 = open(whole_lock, "a+")
                fcntl.flock(wf2, fcntl.LOCK_SH | fcntl.LOCK_NB)
                outer_dir = Path(tmp) / "outer-turn"
                outer_dir.mkdir()
                outer_fd = os.open(outer_dir, os.O_RDONLY)
                try:
                    fcntl.flock(outer_fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    os.environ["TRAILBRAKE_OFFSCREEN_TURN"] = f"alone:{outer_dir}"
                    nested = acquire_timing_floor()
                    assert nested is not None, "nested acquire_timing_floor returned None"
                    nested.close()
                finally:
                    os.environ.pop("TRAILBRAKE_OFFSCREEN_TURN", None)
                    os.close(outer_fd)
                    wf2.close()

                # 2c. Non-nested second standalone acquire_timing_floor() must wait until f closes.
                acquired = threading.Event()

                def waiter():
                    with contextlib.redirect_stdout(io.StringIO()):
                        f2 = acquire_timing_floor()
                    acquired.set()
                    if f2 is not None:
                        f2.close()

                th = threading.Thread(target=waiter, daemon=True)
                th.start()
                time.sleep(0.15)
                assert not acquired.is_set(), "second standalone timing floor did not wait"
            finally:
                f.close()
            assert acquired.wait(2), "second standalone timing floor did not acquire after release"
            th.join(2)

            # 3. Drive Check.run() end-to-end (without touching shared check-times.json) to prove wiring:
            #    - Standalone: # Alone: takes lock per try and releases between tries; beside skips lock until late retry.
            #    - Whole (TRAILBRAKE_HOLDING_WHOLE=1): beside leaves timing-checks.lock FREE, then holds it continuously
            #      across all # Alone: parts and retries (no gap between parts), releasing when run() finishes.
            class FakePart:
                def __init__(self, name, is_alone):
                    self.name, self.title, self.is_alone = name, name, is_alone

            class FakeRun:
                def __init__(self, part, is_beside, env, outcome):
                    self.part, self.is_beside, self.env, self.outcome = part, is_beside, env, outcome
                    self.took, self.seconds = 0.1, []
                    self.log = Path(tmp) / f"{part.name}.log"
                    self.log.write_text("LATE\n" if outcome == "late" else "ok\n")
                def has_begun(self): return True
                def is_over(self): return True
                def stop(self): pass

            events = []
            between_tries_locked = []
            old_save_times = globals()["save_shared_times"]
            old_last_times = globals()["last_times"]

            class Harness(Check):
                def __init__(self, chosen, outcomes, environment=None):
                    self.chosen = chosen
                    self.environment = {} if environment is None else dict(environment)
                    self.load = None
                    self.waiting = 0
                    self.has_told = False
                    self.failed, self.unmeasured = [], []
                    self.measured_times, self.said = {}, {}
                    self._outcomes = list(outcomes)
                def wait_for_quiet(self, part): pass
                def start(self, part, is_beside, environment=None):
                    env = self.environment if environment is None else environment
                    events.append((part.name, is_beside, is_timing_locked(), env.get("TRAILBRAKE_HOLDING_TIMING")))
                    return FakeRun(part, is_beside, env, self._outcomes.pop(0))
                def judge(self, run):
                    self.said[run.part.name] = self.said.get(run.part.name, []) + [[run.outcome]]
                    return run.outcome == "late"
                def alone(self, part, take_timing_lock=False, holding_timing=False):
                    # Record whether timing-checks.lock is held right before each alone() call (catches gaps in whole mode).
                    between_tries_locked.append((part.name, is_timing_locked()))
                    super().alone(part, take_timing_lock=take_timing_lock, holding_timing=holding_timing)

            try:
                globals()["save_shared_times"] = lambda _u: None
                globals()["last_times"] = lambda: {}

                # 3a. Standalone: single # Alone: part + single non-alone part driven via Check.run().
                Harness([FakePart("settings", False), FakePart("wheel", True)], ["late", "passed", "passed"]).run()
                assert events == [
                    ("settings", False, False, None),
                    ("settings", False, True, "1"),
                    ("wheel", False, True, "1"),
                ], events
                # Standalone releases timing lock between parts and after run().
                assert between_tries_locked == [("settings", False), ("wheel", False)], between_tries_locked
                assert not is_timing_locked(), "timing lock leaked after standalone Check.run()"

                # 3b. Standalone multi-part beside: neither takes lock in beside; late one takes lock on retry.
                events.clear()
                between_tries_locked.clear()
                Harness([FakePart("pad", False), FakePart("tracks", False)], ["late", "passed", "passed"]).run()
                assert ("pad", True, False, None) in events and ("tracks", True, False, None) in events, events
                assert events[-1] == ("pad", False, True, "1"), events
                assert not is_timing_locked()

                # 3c. Whole check (TRAILBRAKE_HOLDING_WHOLE=1): beside parts run WITHOUT timing-checks.lock;
                #     then timing-checks.lock is held continuously across both # Alone: parts and late retry,
                #     and released on exit.
                events.clear()
                between_tries_locked.clear()
                Harness(
                    [FakePart("pad", False), FakePart("tracks", False), FakePart("sound", True), FakePart("wheel", True)],
                    ["late", "passed", "passed", "passed", "passed"],
                    environment={"TRAILBRAKE_HOLDING_WHOLE": "1"},
                ).run()
                assert ("pad", True, False, None) in events and ("tracks", True, False, None) in events, events
                assert events[2:] == [
                    ("pad", False, True, "1"),
                    ("sound", False, True, "1"),
                    ("wheel", False, True, "1"),
                ], events
                assert between_tries_locked == [("pad", True), ("sound", True), ("wheel", True)], between_tries_locked
                assert not is_timing_locked(), "timing lock leaked after whole Check.run()"

                # 4. Shell half of 2A: verify game/check.sh wiring and all 16 tools/offscreen yield-matrix cases.
                check_sh = (TOP / "game/check.sh").read_text()
                assert "whole-game-check.lock" in check_sh and "export TRAILBRAKE_HOLDING_WHOLE=1" in check_sh
                assert "timing-checks.lock" not in check_sh and "TRAILBRAKE_HOLDING_TIMING" not in check_sh

                offscreen = TOP / "tools/offscreen"
                outer_dir2 = Path(tmp) / "outer-turn-2"
                outer_dir2.mkdir()
                outer_fd2 = os.open(outer_dir2, os.O_RDONLY)
                fcntl.flock(outer_fd2, fcntl.LOCK_EX | fcntl.LOCK_NB)
                try:
                    for hold_whole in (False, True):
                        for hold_timing in (False, True):
                            wf_m = open(whole_lock, "a+") if hold_whole else None
                            tf_m = open(lock, "a+") if hold_timing else None
                            try:
                                if wf_m is not None:
                                    fcntl.flock(wf_m, fcntl.LOCK_SH | fcntl.LOCK_NB)
                                if tf_m is not None:
                                    fcntl.flock(tf_m, fcntl.LOCK_SH | fcntl.LOCK_NB)
                                cases = [
                                    # (env_overrides, expect_yield)
                                    ({}, hold_whole or hold_timing),
                                    ({"TRAILBRAKE_HOLDING_WHOLE": "1"}, hold_timing),
                                    ({"TRAILBRAKE_HOLDING_TIMING": "1"}, False),
                                    ({"TRAILBRAKE_OFFSCREEN_TURN": f"alone:{outer_dir2}"}, False),
                                ]
                                for extra_env, expect_yield in cases:
                                    env_m = dict(os.environ, TRAILBRAKE_WHOLE_LOCK=str(whole_lock), TRAILBRAKE_TIMING_LOCK=str(lock))
                                    env_m.pop("TRAILBRAKE_HOLDING_WHOLE", None)
                                    env_m.pop("TRAILBRAKE_HOLDING_TIMING", None)
                                    env_m.pop("TRAILBRAKE_OFFSCREEN_TURN", None)
                                    env_m.update(extra_env)
                                    res = subprocess.run([str(offscreen), "--test-yield"], env=env_m, capture_output=True, text=True)
                                    want_rc = 10 if expect_yield else 0
                                    assert res.returncode == want_rc, (
                                        f"offscreen --test-yield mismatch: whole={hold_whole} timing={hold_timing} "
                                        f"extra={extra_env} got rc={res.returncode} want {want_rc} stderr={res.stderr!r}"
                                    )
                            finally:
                                if wf_m is not None:
                                    wf_m.close()
                                if tf_m is not None:
                                    tf_m.close()
                finally:
                    os.close(outer_fd2)
            finally:
                globals()["save_shared_times"] = old_save_times
                globals()["last_times"] = old_last_times
        finally:
            if old_lock is None:
                os.environ.pop("TRAILBRAKE_TIMING_LOCK", None)
            else:
                os.environ["TRAILBRAKE_TIMING_LOCK"] = old_lock
            if old_whole_lock is None:
                os.environ.pop("TRAILBRAKE_WHOLE_LOCK", None)
            else:
                os.environ["TRAILBRAKE_WHOLE_LOCK"] = old_whole_lock
            if old_holding is None:
                os.environ.pop("TRAILBRAKE_HOLDING_TIMING", None)
            else:
                os.environ["TRAILBRAKE_HOLDING_TIMING"] = old_holding
            if old_holding_whole is None:
                os.environ.pop("TRAILBRAKE_HOLDING_WHOLE", None)
            else:
                os.environ["TRAILBRAKE_HOLDING_WHOLE"] = old_holding_whole
            if old_turn is None:
                os.environ.pop("TRAILBRAKE_OFFSCREEN_TURN", None)
            else:
                os.environ["TRAILBRAKE_OFFSCREEN_TURN"] = old_turn

    print("check/run.py: self-tests ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="only name the parts")
    parser.add_argument("--test", action="store_true", help="run self-tests of timing-floor locking")
    parser.add_argument("--game", type=Path)
    parser.add_argument("--hands", type=Path)
    parser.add_argument("names", nargs="*", metavar="NAME")
    asked = parser.parse_args()
    if asked.test:
        self_test()
        return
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
