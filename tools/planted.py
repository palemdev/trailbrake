#!/usr/bin/python3 -I
"""Plants one mistake at a time in a clone of the repository and checks that the build refuses it, or shows that it doesn't.

    planted.py [CASE]...     all cases take 2 to 5 minutes; `planted.py list` names them

docs/spikes/S2.md explains the cases. Run them whenever Rattle or its build rules change.
The clone of HEAD is in tools/target. A case that builds is run too, since some mistakes only show there.
"""
import os
import re
import resource
import shutil
import subprocess
import sys
from pathlib import Path

TOP = Path(__file__).resolve().parents[1]
CLONE = TOP / "tools/target/clone"
EXPECTED = {
    # What builds, with how the program ends: an exit code, or a signal, or "hangs".
    "clean": "exit 0",
    "module_unproved": "exit 0",
    "unsafe_right": "exit 0",
    "contract_right": "exit 0",
    "race_atomic": "exit 0",
    "race_sync_true": "exit 0",
    "foreign_listed": "exit 0, conditional",
    "axiom_listed": "exit 0, conditional",
    "wrong_sign": "exit 1",
    "bad_index": "signal 4",
    "deep_recursion": "signal 5",
    "forever": "hangs",
    "deadlock": "hangs",
    # What the build refuses, with a part of its message.
    "unsafe_raw": "this makes or follows a raw pointer",
    "unsafe_wrong": "has goals that its tactic doesn't prove",
    "unsafe_right_noproof": "has goals that proofs/ doesn't answer",
    "contract_wrong": "has goals that its tactic doesn't prove",
    "contract_wrong_noproof": "has goals that proofs/ doesn't answer",
    "contract_caller": "has goals that its tactic doesn't prove",
    "race": "this makes or follows a raw pointer",
    "race_cell": "`Send` or `Sync` bound that no contract or impl gives",
    "race_safe_code": "doesn't implement `Send`",
    "std_unproved": "which is foreign or which its crate's theorem leaves out",
    "module_unproved_ub_used": "this makes or follows a raw pointer",
    "module_unproved_ub_called": "which is foreign or which its crate's theorem leaves out",
    "module_misnamed": "no function's name starts with",
    "dep_unproved": "which isn't proved",
    "foreign_plain": "a crate below this program calls foreign code",
    "foreign_unlisted": "calls foreign code, so it needs either foreign `axioms`",
    "axiom_below_only": "and no `--axiom` allows that",
}


def clone():
    """Makes a new clone of HEAD and goes there."""
    shutil.rmtree(CLONE, ignore_errors=True)
    subprocess.run(["git", "clone", "-q", "--shared", TOP, CLONE], check=True)
    os.chdir(CLONE)


def reset():
    subprocess.run("git checkout -q . && git clean -fdq", shell=True, check=True, cwd=CLONE)


def sub(f, a, b):
    t = open(f).read()
    assert a in t, f"{f} has changed: it has no {a!r}"
    open(f, "w").write(t.replace(a, b, 1))


def put(f, t):
    os.makedirs(os.path.dirname(f), exist_ok=True)
    open(f, "w").write(t)


C = {}


def case(f):
    C[f.__name__] = f
    return f


MAIN="simlab/src/main.rs"; MATH="sim/math/src/all.rs"; TABLE="sim/math/src/all/table.rs"
TACTIC="""from RattleGenerated.Prelude use ThisTarget
mod proofs ⦃this_target : ThisTarget⦄ where

pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic
"""
@case
def clean(): pass
@case
def std_unproved():
    sub(MAIN,"    let mut report = Report::new();\n","""    let shared: std::rc::Rc<dyn std::any::Any> = std::rc::Rc::new(7u32);
    match shared.downcast::<u32>() { Ok(n) => println!("{n}"), Err(_) => println!("no") }
    let mut report = Report::new();
""")
@case
def dep_unproved():
    sub("sim/math/BUILD.bazel",'    name = "math",','    name = "math",\n    proved = False,')
@case
def module_unproved():
    sub("sim/chassis/BUILD.bazel",'    name = "chassis",','    name = "chassis",\n    unproved = ["all-suspension"],')
@case
def module_unproved_ub_used():
    C["module_unproved"]()
    sub("sim/chassis/src/all/suspension.rs","    let travel = state.travel[wheel];","    let travel = unsafe { *state.travel.as_ptr().add(wheel + 4) };")
@case
def module_unproved_ub_called():
    C["module_unproved"]()
    f="sim/chassis/src/all/suspension.rs"
    open(f,"a").write("\npub fn peek(xs: &[f64]) -> f64 { unsafe { *xs.as_ptr().add(xs.len()) } }\n")
    sub("sim/chassis/src/all.rs","mod suspension;","pub mod suspension;")
    sub(MAIN,"    let mut report = Report::new();\n",'    println!("{}", chassis::suspension::peek(&[1.0]));\n    let mut report = Report::new();\n')
@case
def module_misnamed():
    sub("sim/chassis/BUILD.bazel",'    name = "chassis",','    name = "chassis",\n    unproved = ["all-suspensionx"],')
def foreign():
    sub(MATH,"#[cfg(test)]\nmod tests","""unsafe extern "C" {
    safe fn abs(x: i32) -> i32;
}
pub fn size(x: i32) -> i32 { abs(x) }

#[cfg(test)]\nmod tests""")
    sub(MAIN,"    let mut report = Report::new();\n",'    println!("{}", math::size(-3));\n    let mut report = Report::new();\n')
    sub("sim/math/BUILD.bazel",'    name = "math",','    name = "math",\n    cc_deps = [],')
@case
def foreign_plain(): foreign()
@case
def foreign_listed():
    foreign(); sub("simlab/BUILD.bazel",'    name = "simlab",','    name = "simlab",\n    cc_deps = [],\n    axioms = ["math"],')
@case
def foreign_unlisted():
    foreign(); sub("simlab/BUILD.bazel",'    name = "simlab",','    name = "simlab",\n    cc_deps = [],')
@case
def axiom_listed():
    sub("simlab/BUILD.bazel",'    name = "simlab",','    name = "simlab",\n    axioms = ["Prim.Axiom.lem"],')
@case
def axiom_below_only():
    sub("sim/math/BUILD.bazel",'    name = "math",','    name = "math",\n    axioms = ["Prim.Axiom.lem"],')
def unchecked(test):
    sub(TABLE,"            if self.points[middle].0 <= x {","            if (if middle "+test+" self.points.len() { unsafe { self.points.get_unchecked(middle).0 } } else { 0.0 }) <= x {")
@case
def unsafe_right_noproof(): unchecked("<")
@case
def unsafe_right():
    unchecked("<"); put("sim/math/proofs/Lib.antt",TACTIC)
@case
def unsafe_wrong():
    unchecked("<="); put("sim/math/proofs/Lib.antt",TACTIC)
@case
def unsafe_raw():
    sub(TABLE,"let (x1, y1) = self.points[high];","let (x1, y1) = unsafe { *self.points.as_ptr().add(high + 1) };")
def contract(body):
    put("sim/math/src/slots.rt","""#[total]
pub fn slot(index: usize, count: usize) -> usize
    requires { 0 < count }
    ensures { result < count }
{
    %s
}
"""%body)
    sub("sim/math/src/lib.rt","mod all;","mod all;\npub mod slots;")
    put("sim/math/proofs/Lib.antt",TACTIC)
@case
def contract_right(): contract("if index < count { index } else { count - 1 }")
@case
def contract_wrong(): contract("if index <= count { index } else { count - 1 }")
@case
def contract_wrong_noproof():
    contract("if index <= count { index } else { count - 1 }"); os.remove("sim/math/proofs/Lib.antt")
@case
def contract_caller():
    """The dialect calls it without showing that count isn't 0."""
    contract("if index < count { index } else { count - 1 }")
    sub(TABLE,"/// A piecewise","use crate::slots::slot;\n\n/// A piecewise")
    sub(TABLE,"        let last = self.points.len() - 1;","        let last = slot(self.points.len(), self.points.len());")
@case
def race():
    """The simulation thread and the main thread write one plain counter."""
    f="simlab/src/threads.rs"
    sub(f,"struct Shared {","""struct Counter(std::cell::UnsafeCell<u64>);
unsafe impl Sync for Counter {}
impl Counter {
    fn bump(&self) -> u64 { unsafe { *self.0.get() += 1; *self.0.get() } }
}
struct Shared {""")
    sub(f,"    let simulation = thread::spawn(move || simulate(&its_car, &its_shared));","""    let counter = Arc::new(Counter(std::cell::UnsafeCell::new(0)));
    let its_counter = counter.clone();
    let simulation = thread::spawn(move || { for _ in 0..100000 { its_counter.bump(); } simulate(&its_car, &its_shared) });
    for _ in 0..100000 { counter.bump(); }""")
    sub(f,"    simulation.join().unwrap();",'    simulation.join().unwrap();\n    report.note(&format!("counter {}", counter.bump()));')
def shared_counter(ty,sync,bump):
    f="simlab/src/threads.rs"
    sub(f,"struct Shared {","struct Counter("+ty+");\n"+sync+"impl Counter {\n    fn bump(&self) { "+bump+" }\n}\nstruct Shared {")
    sub(f,"    let simulation = thread::spawn(move || simulate(&its_car, &its_shared));","""    let counter = Arc::new(Counter(%s::new(0)));
    let its_counter = counter.clone();
    let simulation = thread::spawn(move || { for _ in 0..1000000 { its_counter.bump(); } simulate(&its_car, &its_shared) });
    for _ in 0..1000000 { counter.bump(); }"""%ty.replace("<u64>","::<u64>"))
@case
def race_cell():
    """No raw pointer: only the claim that the counter may be shared is wrong."""
    shared_counter("std::cell::Cell<u64>","unsafe impl Sync for Counter {}\n","self.0.set(self.0.get().wrapping_add(1));")
@case
def race_atomic():
    """The right version."""
    shared_counter("std::sync::atomic::AtomicU64","","self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);")
@case
def race_sync_true():
    """A true but unneeded claim."""
    shared_counter("std::sync::atomic::AtomicU64","unsafe impl Sync for Counter {}\n","self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);")
@case
def race_safe_code():
    """The same with a Cell in an Arc, which stock Rust refuses too."""
    f="simlab/src/threads.rs"
    sub(f,"    let simulation = thread::spawn(move || simulate(&its_car, &its_shared));","""    let counter = Arc::new(std::cell::Cell::new(0u64));
    let its_counter = counter.clone();
    let simulation = thread::spawn(move || { its_counter.set(1); simulate(&its_car, &its_shared) });
    counter.set(2);""")
@case
def wrong_sign():
    sub("sim/chassis/src/all/suspension.rs","        + axle.spring * travel","        - axle.spring * travel")
@case
def bad_index():
    sub(TABLE,"let (x1, y1) = self.points[high];","let (x1, y1) = self.points[high + 1];")
@case
def forever():
    sub(TABLE,"            if self.points[middle].0 <= x {\n                low = middle;","            if self.points[middle].0 <= x {\n                low = low;")
@case
def deep_recursion():
    sub("sim/sim/src/all.rs","pub fn initial(car: &Car) -> State {","fn deep(n: u64) -> u64 {\n    let mut kept = std::hint::black_box([n; 32]);\n    if n > 0 { kept[(n % 32) as usize] = deep(n - 1); }\n    kept[3] ^ kept[7]\n}\n\npub fn initial(car: &Car) -> State {")
    sub("sim/sim/src/all.rs","        tick: 0,","        tick: deep(10_000_000) & 0,")
@case
def deadlock():
    sub("simlab/src/threads.rs","    let mut held = shared.lock().unwrap();\n    let latest","    let _first = shared.lock().unwrap();\n    let mut held = shared.lock().unwrap();\n    let latest")


def run():
    """How the program ends. A tiny core limit keeps the desktop's crash notice away."""
    program = CLONE / "bazel-bin/simlab/simlab"
    limit = lambda: resource.setrlimit(resource.RLIMIT_CORE, (1, 1))
    try:
        code = subprocess.run([program], capture_output=True, timeout=20, preexec_fn=limit).returncode
    except subprocess.TimeoutExpired:
        return "hangs"
    return f"signal {-code}" if code < 0 else f"exit {code}"


def main():
    names = sys.argv[1:] or list(EXPECTED)
    if names == ["list"]:
        print(*EXPECTED, sep="\n")
        return 0
    clone()
    wrong = 0
    for name in names:
        reset()
        shutil.rmtree(CLONE / "bazel-bin", ignore_errors=True)
        C[name]()
        build = subprocess.run([CLONE / "tools/rbuild", "build", "//simlab"], text=True, capture_output=True)
        text = build.stdout + build.stderr
        expected = EXPECTED[name]
        if build.returncode == 0:
            found = run() + (", conditional" if "this verdict is conditional" in text else "")
            ok = found == expected
            found = f"verdict; {found}"
        else:
            errors = re.findall(r"^(?:error: |Error in fail: |.*Error in fail: )(.*)", text, re.M)
            found = "refused: " + (errors[0] if errors else text[-300:])
            ok = expected in text and not re.match("exit|signal|hangs", expected)
        wrong += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  {name:26} {found[:200]}", flush=True)
    reset()
    return wrong > 0


if __name__ == "__main__":
    sys.exit(main())
