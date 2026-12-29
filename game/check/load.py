"""How busy this computer is with other things than a check, second by second."""
import os
import subprocess
import threading
import time
from pathlib import Path

GROUPS = Path("/sys/fs/cgroup")
# A second is busy if others use so many of the processor's threads, or so much of the graphics card, in %, or if the check's
# own programs waited for the processor for so much of it, in %.
MOST_THREADS = 0.3 * os.cpu_count()
MOST_CARD = 30
MOST_WAITING = 10


class Second:
    def __init__(self, at, threads, card, waiting):
        self.at, self.threads, self.card, self.waiting = at, threads, card, waiting

    def is_busy(self):
        return self.threads > MOST_THREADS or (self.card or 0) > MOST_CARD or self.waiting > MOST_WAITING


def group_of(process):
    """The folder of a process's control group."""
    return GROUPS / Path(f"/proc/{process}/cgroup").read_text().strip().split("::", 1)[1].lstrip("/")


def processor():
    """Seconds of work that all threads of the processor have done."""
    fields = [int(word) for word in Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:]]
    user, nice, system, _, _, irq, softirq, steal = fields[:8]
    return (user + nice + system + irq + softirq + steal) / os.sysconf("SC_CLK_TCK")


def of_group(folder):
    """Seconds of work of a group, and seconds in which one of its threads waited for the processor. None if it's gone."""
    try:
        work = int((folder / "cpu.stat").read_text().split()[1]) * 1e-6
        waited = int((folder / "cpu.pressure").read_text().split("total=")[1].split()[0]) * 1e-6
        return work, waited
    except (OSError, IndexError):
        return None


class Load(threading.Thread):
    """Looks once a second, until the program ends."""

    def __init__(self):
        super().__init__(daemon=True)
        self.lock = threading.Lock()
        self.groups = {}
        self.seconds = []
        self.card = None
        self.card_others = {}
        self.start()
        threading.Thread(target=self.watch_card, daemon=True).start()

    def add(self, group):
        """What this group does isn't somebody else's."""
        with self.lock:
            self.groups[group] = (0.0, 0.0)

    def watch_card(self):
        """What others do on the graphics card, by its driver's own list of programs. Without one it stays unknown."""
        try:
            process = subprocess.Popen(["nvidia-smi", "pmon", "-s", "u", "-d", "1"], stdout=subprocess.PIPE,
                                       stderr=subprocess.DEVNULL, text=True)
        except OSError:
            return
        # Each round begins with the same program as the one before.
        first, total, round_others, cmd_col = None, 0, {}, None
        for line in process.stdout:
            words = line.split()
            if not words:
                continue
            if words[0] == "#":
                if "command" in words:
                    cmd_col = words.index("command") - 1
                continue
            if len(words) < 4:
                continue
            if first in (None, words[1]):
                if first:
                    self.card = total
                    with self.lock:
                        self.card_others = dict(round_others)
                else:
                    self.card = None
                first, total, round_others = words[1], 0, {}
            if words[3].isdigit() and not self.is_own(words[1]):
                sm = int(words[3])
                total += sm
                if sm >= 5:
                    comm = None
                    try:
                        comm = Path(f"/proc/{words[1]}/comm").read_text().strip()
                    except OSError:
                        pass
                    if not comm:
                        comm = " ".join(words[cmd_col:]) if (cmd_col is not None and len(words) > cmd_col) else "?"
                    round_others[words[1]] = (sm, comm)
        self.card = None
        with self.lock:
            self.card_others = {}

    def is_own(self, process):
        try:
            group = group_of(process)
        except (OSError, IndexError):
            # It has ended, and those of a check do so all the time.
            return True
        with self.lock:
            return group in self.groups

    def run(self):
        then, all_then = time.time(), processor()
        while True:
            time.sleep(1)
            now, all_now = time.time(), processor()
            own = waited = 0.0
            with self.lock:
                for group, before in self.groups.items():
                    after = of_group(group)
                    if after is not None:
                        own += after[0] - before[0]
                        waited = max(waited, after[1] - before[1])
                        self.groups[group] = after
            passed = now - then
            threads = max(0.0, all_now - all_then - own) / passed
            with self.lock:
                self.seconds.append(Second(now, threads, self.card, 100 * waited / passed))
            then, all_then = now, all_now

    def top_others(self, limit=4):
        """Top external CPU/GPU processes right now, to explain why a check saw a busy computer."""
        with self.lock:
            gpu = dict(self.card_others)
        found = {}
        try:
            out = subprocess.check_output(["ps", "-eo", "pid=,pcpu=,comm=", "--sort=-pcpu"], text=True, stderr=subprocess.DEVNULL)
            for line in out.splitlines():
                parts = line.split(None, 2)
                if len(parts) < 3:
                    continue
                pid, pcpu_s, comm = parts
                try:
                    pcpu = float(pcpu_s)
                except ValueError:
                    continue
                if pcpu < 5.0 and pid not in gpu:
                    break
                if comm == "ps" or self.is_own(pid):
                    continue
                found[pid] = [comm, pcpu, gpu.get(pid, (0, comm))[0]]
                if len(found) >= limit * 2:
                    break
        except (OSError, subprocess.SubprocessError):
            pass
        for pid, (sm, comm) in gpu.items():
            if pid not in found and not self.is_own(pid):
                found[pid] = [comm, 0.0, sm]
        ranked = sorted(found.values(), key=lambda x: -(x[1] + x[2]))[:limit]
        parts = []
        for comm, cpu, sm in ranked:
            bits = []
            if cpu >= 5.0:
                bits.append(f"{cpu:.0f}% CPU")
            if sm >= 5:
                bits.append(f"{sm}% GPU")
            if bits:
                parts.append(f"{comm} ({', '.join(bits)})")
        return ", ".join(parts)

    def between(self, begin, end):
        with self.lock:
            return [second for second in self.seconds if begin <= second.at <= end + 1]

    def wait_for_quiet(self, most):
        """Until three seconds in a row were quiet, or for `most` seconds. Gives whether they were."""
        began = time.time()
        while time.time() - began < most:
            last = self.between(time.time() - 3.5, time.time())
            if len(last) >= 3 and not any(second.is_busy() for second in last):
                return True
            time.sleep(0.5)
        return False


def told(seconds):
    """In words, for people."""
    if not seconds:
        return "nobody looked how busy the computer was"
    mean = lambda values: sum(values) / len(values)
    threads = [second.threads for second in seconds]
    cards = [second.card for second in seconds if second.card is not None]
    card = f"{mean(cards):.0f}% of the graphics card (most {max(cards)}%)" if cards else "an unknown part of the graphics card"
    busy = sum(second.is_busy() for second in seconds)
    return (f"others used {mean(threads):.1f} of {os.cpu_count()} threads (most {max(threads):.1f}) and {card}, "
            f"it waited for the processor for {mean([second.waiting for second in seconds]):.1f}% of the time "
            f"(most {max(second.waiting for second in seconds):.0f}%), {busy} of {len(seconds)} s were busy")
