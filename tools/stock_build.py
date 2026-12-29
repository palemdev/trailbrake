#!/usr/bin/python3 -I
"""Compiles Trailbrake's crates, programs and tests with stock Rust in dependency order, in parallel, with content caching.

    tools/stock_build.py --out DIR [OPTION]... --crate NAME:FOLDER... [--program NAME:FOLDER...] [--test-program NAME:FOLDER:ROOT...]

Every artifact (`.rlib`, test binary, program) is keyed by SHA-256 of:
  - `rustc --version --verbose`, resolved linker version/binary (if `-C linker=...`), and all compiler flags
  - every file under the package's `src/` (and `stock.py` if present), plus `root_rel` and any extra files from `dep-info`
  - the direct `--extern` dependency list and the SHA-256 of every dependency `.rlib` (direct and transitive) plus link-arg files

Blobs are stored immutably at `bucket/{key}-{extras_hash}` so concurrent worktrees can never race or clobber each other.
Test binaries are cached only for compilation; when `--tests` is set, every test binary still runs on every invocation,
with the slowest test suites scheduled first.
"""
import argparse
import concurrent.futures
import hashlib
import heapq
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None

CACHE_VERSION = "v2"
TOP = Path(__file__).resolve().parents[1]
# By its bare name, Windows would take one beside python.exe before the one in PATH.
RUSTC = shutil.which("rustc") or "rustc"
# Run the slowest test suites first so they overlap with compiling and running the rest.
SLOW_TESTS = {
    "racecraft": 0,
    "host": 1,
    "sim": 2,
    "stewards": 3,
    "track": 4,
    "chassis": 5,
    "powertrain": 6,
    "driver": 7,
    "race": 8,
}


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        while chunk := file.read(1 << 16):
            digest.update(chunk)
    return digest.hexdigest()


def copy_atomic(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    fresh = target.with_name(f".{target.name}.tmp-{os.getpid()}-{threading.get_ident()}")
    try:
        try:
            subprocess.run(["cp", "--reflink=auto", str(source), str(fresh)], check=True, stderr=subprocess.DEVNULL)
        except (OSError, subprocess.CalledProcessError):
            shutil.copy2(source, fresh)
        os.replace(fresh, target)
    except BaseException:
        fresh.unlink(missing_ok=True)
        raise


def rustc_version():
    out = subprocess.run([RUSTC, "--version", "--verbose"], check=True, capture_output=True, text=True)
    return out.stdout.strip()


def linker_identity(flags):
    """Identify the `-C linker=...` binary if present in flags, so toolchain bumps invalidate linked binaries."""
    linker = None
    for i, flag in enumerate(flags):
        if flag.startswith("linker="):
            linker = flag.removeprefix("linker=")
        elif flag == "-C" and i + 1 < len(flags) and flags[i + 1].startswith("linker="):
            linker = flags[i + 1].removeprefix("linker=")
        elif flag.startswith("-Clinker="):
            linker = flag.removeprefix("-Clinker=")
    if not linker:
        return ""
    resolved = shutil.which(linker) or linker
    parts = [linker, str(Path(resolved).resolve()) if Path(resolved).exists() else resolved]
    try:
        ver = subprocess.run([resolved, "--version"], capture_output=True, text=True, timeout=5)
        parts.append((ver.stdout + ver.stderr).strip())
    except (OSError, subprocess.SubprocessError):
        pass
    if Path(resolved).is_file():
        parts.append(sha256_file(resolved))
    return "\n".join(parts)


def parse_build_deps(package_dir, pkg_to_crate, own_name):
    """Direct dependency crate names from BUILD.bazel, split into (normal_deps, test_deps)."""
    build_file = package_dir / "BUILD.bazel"
    if not build_file.exists():
        return None, None
    text = re.sub(r"#.*", "", build_file.read_text())

    def labels_in(attr):
        found = set()
        for block in re.findall(rf"\b{attr}\s*=\s*\[(.*?)\]", text, re.S):
            for pkg in re.findall(r'"//([^":]+)(?::[^"]*)?"', block):
                if pkg in pkg_to_crate and pkg_to_crate[pkg] != own_name:
                    found.add(pkg_to_crate[pkg])
        return found

    normal = labels_in("deps")
    for block in re.findall(r"\b_DEPS\s*=\s*\[(.*?)\]", text, re.S):
        for pkg in re.findall(r'"//([^":]+)(?::[^"]*)?"', block):
            if pkg in pkg_to_crate and pkg_to_crate[pkg] != own_name:
                normal.add(pkg_to_crate[pkg])
    test_only = labels_in("test_deps")
    return normal, normal | test_only


def hash_package_sources(package_dir, root_rel):
    """Deterministic digest of root_rel, every file under package_dir/src, and package_dir/stock.py.

    Deduplicates by package-relative path (not resolved symlink target) so distinct symlinks are all tracked.
    """
    digest = hashlib.sha256()
    seen = set()

    def add_file(path, label):
        if label in seen or not path.is_file():
            return
        seen.add(label)
        digest.update(label.encode() + b"\0")
        digest.update(path.read_bytes())
        digest.update(b"\0")

    add_file(package_dir / "stock.py", "stock.py")
    add_file(package_dir / root_rel, Path(root_rel).as_posix())
    src_dir = package_dir / "src"
    if src_dir.is_dir():
        for path in sorted(p for p in src_dir.rglob("*") if p.is_file()):
            add_file(path, path.relative_to(package_dir).as_posix())
    return digest.hexdigest()


def unescape_make(token):
    return re.sub(r"\\([ #$\\])", r"\1", token)


def parse_dep_info(dep_file, root_dir, tmp_dir):
    """Returns (cacheable, extra_paths) for files outside root_dir/src referenced by rustc's dep-info."""
    if not dep_file.exists():
        return False, []
    text = dep_file.read_text(errors="replace")
    lines = text.splitlines()
    if any(line.startswith("# env-dep:") for line in lines):
        return False, []
    # Join backslash-continued lines of the first rule (`target: dep1 dep2 ...`).
    rule_lines = []
    for line in lines:
        rule_lines.append(line.rstrip("\\"))
        if not line.endswith("\\"):
            break
    first_rule = " ".join(rule_lines)
    _, _, rhs = first_rule.partition(": ")
    tokens = re.findall(r"(?:\\.|[^\s\\])+", rhs)
    src_prefix = (root_dir / "src").resolve()
    tmp_prefix = tmp_dir.resolve()
    top_resolved = TOP.resolve()
    extras = []
    for tok in tokens:
        raw = unescape_make(tok)
        p = Path(raw)
        p = (TOP / p).resolve() if not p.is_absolute() else p.resolve()
        if not p.is_file():
            continue
        skip = False
        for prefix in (src_prefix, tmp_prefix):
            try:
                p.relative_to(prefix)
                skip = True
                break
            except ValueError:
                pass
        if skip:
            continue
        try:
            rel = p.relative_to(top_resolved).as_posix()
            extras.append(rel)
        except ValueError:
            # Referenced file outside repository and outside temp dir: skip caching to stay sound.
            return False, []
    return True, sorted(set(extras))


def hash_extras(rel_paths):
    """Hash the contents of all extra repo-relative files; returns None if any is missing."""
    digest = hashlib.sha256()
    for rel in sorted(rel_paths):
        p = TOP / rel
        if not p.is_file():
            return None
        digest.update(rel.encode() + b"\0")
        digest.update(sha256_file(p).encode() + b"\0")
    return digest.hexdigest()


def default_cache_dir(out_dir):
    env = os.environ.get("STOCK_CACHE", "")
    if env == "off":
        return None
    try:
        candidate = Path(env) if env else (Path.home() / ".cache/trailbrake/stock-cache")
        candidate.mkdir(parents=True, exist_ok=True)
        probe = candidate / f".probe-{os.getpid()}"
        probe.write_bytes(b"")
        probe.unlink(missing_ok=True)
        return candidate
    except (OSError, RuntimeError):
        local = out_dir / ".stock-cache"
        local.mkdir(parents=True, exist_ok=True)
        return local


class Builder:
    def __init__(self, out_dir, cache_dir, flags, extra_link_files, jobs):
        self.out_dir = out_dir
        self.cache_dir = cache_dir
        self.flags = flags
        self.jobs = jobs
        self.lock = threading.Lock()
        self.compiler = rustc_version()
        self.linker = linker_identity(flags)
        self.is_windows = any("x86_64-pc-windows" in f for f in flags)
        self.rlib_hashes = {}
        self.extra_link_hashes = []
        for p in extra_link_files:
            if not p.is_file():
                raise FileNotFoundError(f"missing --link-arg-file: {p}")
            self.extra_link_hashes.append((str(p), sha256_file(p)))
        self.cache_hits = 0
        self.cache_misses = 0

    def exe_suffix(self):
        return ".exe" if self.is_windows else ""

    def load_preexisting(self, allowed_rlibs=None):
        for rlib in sorted(self.out_dir.glob("lib*.rlib")):
            name = rlib.name.removeprefix("lib").removesuffix(".rlib")
            if allowed_rlibs is not None and name not in allowed_rlibs:
                rlib.unlink(missing_ok=True)
                continue
            self.rlib_hashes[name] = sha256_file(rlib)

    def make_key(self, kind, name, pkg_dir, root_rel, direct_deps, dep_closure, extra_flags):
        with self.lock:
            dep_hashes = sorted((d, self.rlib_hashes[d]) for d in dep_closure)
        payload = {
            "v": CACHE_VERSION,
            "kind": kind,
            "name": name,
            "root": root_rel,
            "compiler": self.compiler,
            "linker": self.linker if kind != "rlib" else "",
            "flags": self.flags + extra_flags,
            "env": {
                "MACOSX_DEPLOYMENT_TARGET": os.environ.get("MACOSX_DEPLOYMENT_TARGET", ""),
                "SDKROOT": os.environ.get("SDKROOT", "") if sys.platform == "darwin" else "",
            },
            "src": hash_package_sources(pkg_dir, root_rel),
            "direct": sorted(direct_deps),
            "deps": dep_hashes,
            "links": self.extra_link_hashes if kind != "rlib" else [],
        }
        return hashlib.sha256(json.dumps(payload, sort_keys=True).encode()).hexdigest()

    def try_restore(self, key, target_path):
        if not self.cache_dir:
            return False
        bucket = self.cache_dir / key[:2]
        meta_path = bucket / f"{key}.json"
        try:
            meta = json.loads(meta_path.read_text())
            extras = meta.get("extras", [])
            extras_digest = hash_extras(extras)
            if extras_digest is None:
                return False
            blob = bucket / f"{key}-{extras_digest}"
            if not blob.is_file():
                return False
            copy_atomic(blob, target_path)
            # Refresh mtime so LRU eviction keeps hot artifacts.
            try:
                os.utime(blob, None)
                os.utime(meta_path, None)
            except OSError:
                pass
            return True
        except (OSError, ValueError):
            return False

    def store_cache(self, key, built_path, extras):
        if not self.cache_dir:
            return
        extras_digest = hash_extras(extras)
        if extras_digest is None:
            return
        bucket = self.cache_dir / key[:2]
        bucket.mkdir(parents=True, exist_ok=True)
        # Immutable content-addressed blob: never mutated in place by concurrent worktrees.
        blob = bucket / f"{key}-{extras_digest}"
        if not blob.is_file():
            copy_atomic(built_path, blob)
        else:
            try:
                os.utime(blob, None)
            except OSError:
                pass
        meta_tmp = bucket / f".{key}.json.tmp-{os.getpid()}-{threading.get_ident()}"
        try:
            meta_tmp.write_text(json.dumps({"extras": extras}))
            os.replace(meta_tmp, bucket / f"{key}.json")
        except BaseException:
            meta_tmp.unlink(missing_ok=True)
            raise

    def compile_one(self, kind, name, pkg_dir, root_rel, direct_deps, dep_closure, extra_flags, target_path):
        key = self.make_key(kind, name, pkg_dir, root_rel, direct_deps, dep_closure, extra_flags)
        if self.try_restore(key, target_path):
            rlib_hash = sha256_file(target_path) if kind == "rlib" else None
            with self.lock:
                self.cache_hits += 1
                if rlib_hash is not None:
                    self.rlib_hashes[name] = rlib_hash
            return

        with self.lock:
            self.cache_misses += 1
        with tempfile.TemporaryDirectory(prefix=f"stock-{name}-", dir=self.out_dir) as tmp:
            tmp_dir = Path(tmp)
            root = pkg_dir / root_rel
            stock_py = pkg_dir / "stock.py"
            if kind != "program" and root_rel == "src/stock.rs" and stock_py.exists():
                gen_dir = tmp_dir / "gen"
                if (pkg_dir / "src").is_dir():
                    shutil.copytree(pkg_dir / "src", gen_dir, symlinks=False)
                # Windows can't start a script by its first line.
                subprocess.run([sys.executable, "-I", str(stock_py), str(gen_dir)], check=True, cwd=TOP)
                root = gen_dir / "stock.rs"

            out_tmp = tmp_dir / target_path.name
            dep_file = tmp_dir / f"{name}.d"
            cmd = [RUSTC, *self.flags, *extra_flags, "-L", str(self.out_dir)]
            for dep in sorted(direct_deps):
                cmd += ["--extern", f"{dep}={self.out_dir / f'lib{dep}.rlib'}"]
            if kind == "rlib":
                cmd += ["--crate-type", "rlib"]
            elif kind == "test":
                cmd += ["--test"]
            cmd += [
                "--crate-name", name,
                # For its object files, or else two builds side by side would write over each other's in `TOP`.
                "--out-dir", str(tmp_dir),
                "--emit=dep-info=" + str(dep_file) + ",link=" + str(out_tmp),
                str(root),
            ]
            done = subprocess.run(cmd, cwd=TOP, capture_output=True, text=True)
            if done.stderr:
                sys.stderr.write(done.stderr)
            if done.stdout:
                sys.stdout.write(done.stdout)
            if done.returncode != 0:
                raise RuntimeError(f"rustc failed for {kind} {name} (exit {done.returncode})")
            cacheable, extras = parse_dep_info(dep_file, pkg_dir, tmp_dir)
            copy_atomic(out_tmp, target_path)
            if cacheable:
                self.store_cache(key, target_path, extras)
            if kind == "rlib":
                rlib_hash = sha256_file(target_path)
                with self.lock:
                    self.rlib_hashes[name] = rlib_hash


def run_test_binary(path):
    done = subprocess.run([str(path), "--quiet"], cwd=TOP, capture_output=True, text=True)
    output = done.stdout + done.stderr
    if done.returncode != 0:
        raise RuntimeError(f"{path} failed:\n{output}")
    summary = next((line for line in output.splitlines() if line.startswith("test result")), "ok")
    print(f"{path.name}: {summary}", flush=True)


def transitive_closure(start_deps, dep_map):
    seen, stack = set(), list(start_deps)
    while stack:
        d = stack.pop()
        if d in seen:
            continue
        seen.add(d)
        stack.extend(dep_map.get(d, ()))
    return seen


DEFAULT_CACHE_MAX_MB = 4096
GC_THROTTLE_SECONDS = 600
GC_MIN_AGE_SECONDS = 300


def cache_max_bytes():
    raw = os.environ.get("STOCK_CACHE_MAX_MB", "")
    if not raw:
        return DEFAULT_CACHE_MAX_MB * 1024 * 1024
    try:
        mb = int(raw)
        return max(0, mb) * 1024 * 1024
    except ValueError:
        return DEFAULT_CACHE_MAX_MB * 1024 * 1024


def prune_cache(cache_dir, max_bytes=None, min_age_seconds=GC_MIN_AGE_SECONDS, throttle_seconds=GC_THROTTLE_SECONDS, force=False):
    """Best-effort LRU eviction for stock-cache so it stays bounded across concurrent builds."""
    if not cache_dir or not cache_dir.is_dir():
        return 0
    if max_bytes is None:
        max_bytes = cache_max_bytes()
    if max_bytes <= 0:
        return 0

    now = time.time()
    stamp = cache_dir / ".gc.stamp"
    if not force:
        try:
            if now - stamp.stat().st_mtime < throttle_seconds:
                return 0
        except OSError:
            pass

    lock_file = None
    try:
        if fcntl is not None:
            lock_file = open(cache_dir / ".gc.lock", "a+")
            try:
                fcntl.flock(lock_file, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return 0
        # Re-check throttle stamp inside lock so concurrent builds don't scan back-to-back.
        if not force:
            try:
                if time.time() - stamp.stat().st_mtime < throttle_seconds:
                    return 0
            except OSError:
                pass

        blobs = []  # (mtime, size, path)
        metas = []  # (mtime, path)
        total = 0
        for bucket in cache_dir.iterdir():
            if not bucket.is_dir() or len(bucket.name) != 2:
                continue
            try:
                entries = list(bucket.iterdir())
            except OSError:
                continue
            for entry in entries:
                if entry.name.startswith("."):
                    continue
                try:
                    st = entry.stat()
                except OSError:
                    continue
                if entry.suffix == ".json":
                    metas.append((st.st_mtime, entry))
                else:
                    total += st.st_size
                    blobs.append((st.st_mtime, st.st_size, entry))

        removed = 0
        if total > max_bytes:
            target = int(max_bytes * 0.85)
            blobs.sort(key=lambda item: item[0])
            for mtime, size, path in blobs:
                if total <= target:
                    break
                if now - mtime < min_age_seconds:
                    continue
                try:
                    path.unlink()
                    total -= size
                    removed += 1
                except OSError:
                    pass

        # Sweep orphaned .json metadata whose blob was evicted (skipping fresh files).
        if removed > 0 or force:
            live_prefixes = set()
            for bucket in cache_dir.iterdir():
                if not bucket.is_dir() or len(bucket.name) != 2:
                    continue
                try:
                    for entry in bucket.iterdir():
                        if not entry.name.startswith(".") and entry.suffix != ".json" and "-" in entry.name:
                            live_prefixes.add((bucket.name, entry.name.split("-", 1)[0]))
                except OSError:
                    continue
            for _mtime, meta_path in metas:
                try:
                    if time.time() - meta_path.stat().st_mtime < min_age_seconds:
                        continue
                except OSError:
                    continue
                if (meta_path.parent.name, meta_path.stem) not in live_prefixes:
                    try:
                        meta_path.unlink()
                    except OSError:
                        pass

        try:
            stamp.write_text(f"{int(now)}\n")
        except OSError:
            pass
        return removed
    except OSError:
        return 0
    finally:
        if lock_file is not None:
            try:
                lock_file.close()
            except OSError:
                pass


def self_test_gc():
    with tempfile.TemporaryDirectory(prefix="stock-gc-test-") as tmp:
        cdir = Path(tmp)
        b0 = cdir / "ab"
        b0.mkdir()
        now = time.time()

        def mk(name, size, age):
            p = b0 / name
            p.write_bytes(b"x" * size)
            os.utime(p, (now - age, now - age))
            return p

        old1 = mk("aaaa-1111", 500, 1000)
        old1_meta = mk("aaaa.json", 20, 1000)
        old2 = mk("bbbb-2222", 500, 800)
        old2_meta = mk("bbbb.json", 20, 800)
        # Fresh blob is 900 bytes > target (850), so only min_age_seconds protects it after old1 & old2 are evicted.
        fresh = mk("cccc-3333", 900, 10)
        fresh_meta = mk("cccc.json", 20, 10)
        fresh_orphan = mk("eeee.json", 20, 10)

        removed = prune_cache(cdir, max_bytes=1000, min_age_seconds=300, throttle_seconds=600, force=True)
        assert removed == 2, f"expected 2 evicted, got {removed}"
        assert not old1.exists() and not old1_meta.exists(), "oldest blob/meta not evicted"
        assert not old2.exists() and not old2_meta.exists(), "second-oldest blob/meta not evicted"
        assert fresh.exists() and fresh_meta.exists(), "fresh blob must be protected by min_age_seconds"
        assert fresh_orphan.exists(), "fresh orphaned meta must be protected by min_age_seconds"

        # Throttling: with force=False immediately after GC, another old blob is skipped until throttle expires.
        throttled = mk("ffff-5555", 1200, 1000)
        assert prune_cache(cdir, max_bytes=100, min_age_seconds=0, throttle_seconds=600, force=False) == 0
        assert throttled.exists(), "throttle did not skip immediate re-scan"

        # When .gc.lock is held, prune_cache must skip without blocking.
        if fcntl is not None:
            with open(cdir / ".gc.lock", "a+") as lf:
                fcntl.flock(lf, fcntl.LOCK_EX)
                assert prune_cache(cdir, max_bytes=100, min_age_seconds=0, force=True) == 0
                assert throttled.exists()
    print("stock_build --test-gc: all assertions passed")


def main():
    if sys.argv[1:] == ["--test-gc"]:
        self_test_gc()
        return 0
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--cache", default=None)
    default_jobs = int(os.environ.get("STOCK_JOBS") or min(8, os.cpu_count() or 4))
    parser.add_argument("--jobs", type=int, default=default_jobs)
    parser.add_argument("--tests", action="store_true")
    parser.add_argument("--clean-rlibs", action="store_true",
                        help="remove lib*.rlib in --out that are not in --crate or known sim/game lists")
    parser.add_argument("--flag", action="append", default=[])
    parser.add_argument("--lib-flag", action="append", default=[])
    parser.add_argument("--link-arg-file", action="append", default=[], type=Path)
    parser.add_argument("--crate", action="append", default=[])
    parser.add_argument("--program", action="append", default=[])
    parser.add_argument("--test-program", action="append", default=[])
    args = parser.parse_args()

    out_dir = args.out.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    if args.cache == "off":
        cache_dir = None
    elif args.cache:
        cache_dir = Path(args.cache)
        cache_dir.mkdir(parents=True, exist_ok=True)
    else:
        cache_dir = default_cache_dir(out_dir)

    # Parse crates in caller's topological order.
    crate_list = []
    pkg_to_crate = {}
    for spec in args.crate:
        name, folder = spec.split(":", 1)
        crate_list.append((name, TOP / folder))
        pkg_to_crate[folder] = name

    # Also know all sim/ and game/ crates' package paths and deps if they are pre-existing (e.g. tools/windows/build).
    pre_pkg = {}
    for list_file in ("sim/stock.sh", "tools/windows/build"):
        list_path = TOP / list_file
        if not list_path.exists():
            continue
        for m in re.finditer(r"crates\+?=\((.*?)\)", list_path.read_text(), re.S):
            body = re.sub(r"#[^\n]*", "", m.group(1))
            for tok in body.split():
                if ":" in tok:
                    c, f = tok.split(":", 1)
                    pkg_to_crate.setdefault(f, c)
                    pre_pkg.setdefault(c, TOP / f)
    game_list = TOP / "game/stock-crates.txt"
    if game_list.exists():
        body = re.sub(r"#[^\n]*", "", game_list.read_text())
        for tok in body.split():
            if ":" in tok:
                c, f = tok.split(":", 1)
                pkg_to_crate.setdefault(f, c)
                pre_pkg.setdefault(c, TOP / f)

    builder = Builder(out_dir, cache_dir, args.flag, args.link_arg_file, max(1, args.jobs))
    allowed_rlibs = ({c for c, _ in crate_list} | set(pre_pkg.keys())) if args.clean_rlibs else None
    builder.load_preexisting(allowed_rlibs=allowed_rlibs)
    preexisting = set(builder.rlib_hashes.keys())

    # Build exact DAG for libraries (including transitive deps of pre-existing crates).
    dep_map = {}
    for c in preexisting:
        if c in pre_pkg:
            normal, _ = parse_build_deps(pre_pkg[c], pkg_to_crate, c)
            if normal is not None:
                dep_map[c] = normal & preexisting
    test_dep_map = {}
    order_so_far = set(preexisting)
    for name, pkg_dir in crate_list:
        normal, with_tests = parse_build_deps(pkg_dir, pkg_to_crate, name)
        if normal is None:
            normal = set(order_so_far)
            with_tests = set(order_so_far)
        else:
            valid = order_so_far | {c for c, _ in crate_list}
            normal = normal & valid
            with_tests = with_tests & valid
        dep_map[name] = normal
        test_dep_map[name] = with_tests
        order_so_far.add(name)

    # Parse programs and standalone test programs.
    programs = []
    all_available = set(preexisting) | {c for c, _ in crate_list}
    for spec in args.program:
        parts = spec.split(":")
        name, folder = parts[0], parts[1]
        root_rel = parts[2] if len(parts) > 2 else "src/main.rs"
        pkg_dir = TOP / folder
        deps, _ = parse_build_deps(pkg_dir, pkg_to_crate, name)
        deps = (deps & all_available) if deps is not None else set(all_available)
        programs.append(("program", name, pkg_dir, root_rel, deps))

    test_programs = []
    for spec in args.test_program:
        parts = spec.split(":")
        name, folder, root_rel = parts[0], parts[1], parts[2]
        pkg_dir = TOP / folder
        _, deps = parse_build_deps(pkg_dir, pkg_to_crate, name)
        deps = (deps & all_available) if deps is not None else set(all_available)
        test_programs.append(("test", name, pkg_dir, root_rel, deps))

    waiting = {}
    dependents = {}
    node_meta = {}

    def add_node(node, dep_nodes, prio, fn):
        waiting[node] = set(dep_nodes)
        for d in dep_nodes:
            dependents.setdefault(d, []).append(node)
        node_meta[node] = (prio, fn)

    lib_names = {c for c, _ in crate_list}
    for idx, (name, pkg_dir) in enumerate(crate_list):
        deps = dep_map[name]
        dep_nodes = {("rlib", d) for d in deps if d in lib_names}
        closure = transitive_closure(deps, dep_map)

        def make_lib_fn(n=name, pd=pkg_dir, ds=deps, cl=closure):
            target = out_dir / f"lib{n}.rlib"
            return lambda: builder.compile_one("rlib", n, pd, "src/stock.rs", ds, cl, args.lib_flag, target)

        add_node(("rlib", name), dep_nodes, (0, idx), make_lib_fn())

        if args.tests:
            tdeps = test_dep_map[name]
            tdep_nodes = {("rlib", d) for d in tdeps if d in lib_names}
            tclosure = transitive_closure(tdeps, dep_map)
            test_name = f"{name}_tests"
            test_path = out_dir / (test_name + builder.exe_suffix())

            def make_test_fn(tn=test_name, pd=pkg_dir, ds=tdeps, cl=tclosure, tp=test_path):
                def run():
                    builder.compile_one("test", tn, pd, "src/stock.rs", ds, cl, [], tp)
                    run_test_binary(tp)
                return run

            prio = (1, SLOW_TESTS.get(name, 100 + idx))
            add_node(("test", test_name), tdep_nodes, prio, make_test_fn())

    for idx, (kind, name, pkg_dir, root_rel, deps) in enumerate(programs):
        dep_nodes = {("rlib", d) for d in deps if d in lib_names}
        closure = transitive_closure(deps, dep_map)
        target = out_dir / (name + builder.exe_suffix())

        def make_prog_fn(n=name, pd=pkg_dir, rr=root_rel, ds=deps, cl=closure, tp=target):
            return lambda: builder.compile_one("program", n, pd, rr, ds, cl, [], tp)

        add_node(("program", name), dep_nodes, (2, idx), make_prog_fn())

    if args.tests:
        for idx, (kind, name, pkg_dir, root_rel, deps) in enumerate(test_programs):
            dep_nodes = {("rlib", d) for d in deps if d in lib_names}
            closure = transitive_closure(deps, dep_map)
            target = out_dir / (name + builder.exe_suffix())

            def make_tprog_fn(n=name, pd=pkg_dir, rr=root_rel, ds=deps, cl=closure, tp=target):
                def run():
                    builder.compile_one("test", n, pd, rr, ds, cl, [], tp)
                    run_test_binary(tp)
                return run

            add_node(("test", name), dep_nodes, (1, 50 + idx), make_tprog_fn())

    ready = []
    for node, deps in list(waiting.items()):
        if not deps:
            heapq.heappush(ready, (node_meta[node][0], node))
            del waiting[node]

    running = {}
    failed = None
    with concurrent.futures.ThreadPoolExecutor(max_workers=builder.jobs) as pool:
        while (ready or running) and failed is None:
            while ready and len(running) < builder.jobs:
                _, node = heapq.heappop(ready)
                fut = pool.submit(node_meta[node][1])
                running[fut] = node
            done, _ = concurrent.futures.wait(running, return_when=concurrent.futures.FIRST_COMPLETED)
            for fut in done:
                node = running.pop(fut)
                try:
                    fut.result()
                except Exception as exc:
                    failed = exc
                    break
                for nxt in dependents.get(node, ()):
                    if nxt in waiting:
                        waiting[nxt].discard(node)
                        if not waiting[nxt]:
                            heapq.heappush(ready, (node_meta[nxt][0], nxt))
                            del waiting[nxt]
        for fut in running:
            fut.cancel()

    if failed is not None:
        print(f"stock_build: {failed}", file=sys.stderr)
        return 1
    if waiting:
        print(f"stock_build: dependency cycle involving {sorted(waiting)}", file=sys.stderr)
        return 1
    prune_cache(cache_dir)
    return 0


if __name__ == "__main__":
    sys.exit(main())
