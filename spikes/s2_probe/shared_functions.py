#!/usr/bin/python3 -I
"""Shows that the elementary functions are the only difference between S2 with Rattle and with stock Rust.

    shared_functions.py [NAME]...    names to share, from sin, cos, atan and atan2; the default is all four

In a clone of HEAD it takes the named functions from one source file, builds bench/ with both compilers, proved with
Rattle, and compares the state after every step. It needs the input that bench/run.sh records. OWN is slow and not
accurate enough for the game: it only has to be the same source for both.
"""
import os
import re
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import planted

OWN='''
/// Elementary functions from this file alone, so that every compiler gives the same bits.
pub trait Own {
    fn own_sin(self) -> f64;
    fn own_cos(self) -> f64;
    fn own_atan(self) -> f64;
    fn own_atan2(self, x: f64) -> f64;
}
fn quarter(x: f64) -> (i64, f64) {
    let k = (x * std::f64::consts::FRAC_2_PI + if x < 0.0 { -0.5 } else { 0.5 }) as i64;
    let n = k as f64;
    (k & 3, (x - n * 1.5707963267341256) - n * 6.077100506506192e-11)
}
fn sin_near(r: f64) -> f64 {
    let s = r * r;
    let (mut term, mut sum, mut k) = (r, r, 1.0);
    for _ in 0..9 {
        term = -term * s / ((k + 1.0) * (k + 2.0));
        sum += term;
        k += 2.0;
    }
    sum
}
fn cos_near(r: f64) -> f64 {
    let s = r * r;
    let (mut term, mut sum, mut k) = (1.0, 1.0, 0.0);
    for _ in 0..9 {
        term = -term * s / ((k + 1.0) * (k + 2.0));
        sum += term;
        k += 2.0;
    }
    sum
}
impl Own for f64 {
    fn own_sin(self) -> f64 {
        let (k, r) = quarter(self);
        if k == 0 { sin_near(r) } else if k == 1 { cos_near(r) } else if k == 2 { -sin_near(r) } else { -cos_near(r) }
    }
    fn own_cos(self) -> f64 {
        let (k, r) = quarter(self);
        if k == 0 { cos_near(r) } else if k == 1 { -sin_near(r) } else if k == 2 { -cos_near(r) } else { sin_near(r) }
    }
    fn own_atan(self) -> f64 {
        let big = self.abs() > 1.0;
        let mut x = if big { 1.0 / self } else { self };
        x = x / (1.0 + (1.0 + x * x).sqrt());
        x = x / (1.0 + (1.0 + x * x).sqrt());
        let s = x * x;
        let (mut power, mut sum, mut k) = (x, x, 1.0);
        for _ in 0..13 {
            power = -power * s;
            k += 2.0;
            sum += power / k;
        }
        let near = 4.0 * sum;
        if big { std::f64::consts::FRAC_PI_2.copysign(self) - near } else { near }
    }
    fn own_atan2(self, x: f64) -> f64 {
        if x == 0.0 { return if self == 0.0 { 0.0 } else { std::f64::consts::FRAC_PI_2.copysign(self) }; }
        let near = (self / x).own_atan();
        if x > 0.0 { near } else if self >= 0.0 { near + std::f64::consts::PI } else { near - std::f64::consts::PI }
    }
}
'''

CRATES = ["s2_math", "s2_tyre", "s2_powertrain", "s2_chassis", "s2_sim", "s2_data"]


def main():
    names = sys.argv[1:] or ["sin", "cos", "atan", "atan2"]
    given = planted.HERE / "bench/target/inputs"
    planted.clone()
    f = "s2_math/src/all.rs"
    planted.sub(f, "#[cfg(test)]", OWN + "\n#[cfg(test)]")
    for crate in ("s2_math", "s2_tyre", "s2_chassis"):
        for folder, _, files in os.walk(crate + "/src"):
            for file in files:
                path = os.path.join(folder, file)
                if not file.endswith(".rs") or file in ("tests.rs", "stock.rs"):
                    continue
                old = new = open(path).read()
                for name in names:
                    new = re.sub(rf"\.{name}\(", f".own_{name}(", new)
                if new == old:
                    continue
                if crate != "s2_math":
                    use = re.search(r"^use ", new, re.M)
                    if use:
                        new = new[:use.start()] + "use s2_math::Own;\n" + new[use.start():]
                    else:
                        new = new.replace("\npub(super) fn", "\nuse s2_math::Own;\n\npub(super) fn", 1)
                open(path, "w").write(new)
    bench = planted.CLONE / "spikes/s2_probe/bench"
    shutil.copytree(planted.HERE / "bench", bench, dirs_exist_ok=True, ignore=shutil.ignore_patterns("target*"))
    out = bench / "target"
    out.mkdir()
    run = lambda *words: subprocess.run([str(w) for w in words], check=True, cwd=bench, stderr=subprocess.DEVNULL)
    run("../../../tools/rbuild", "build", ":s2_bench")
    flags = ["--edition", "2024", "-L", out, "--out-dir", out, "-C", "opt-level=3"]
    for crate in CRATES:
        run("rustc", *flags, "--crate-type", "rlib", "--crate-name", crate, f"../../s2/{crate}/src/stock.rs")
        flags += ["--extern", f"{crate}={out}/lib{crate}.rlib"]
    run("rustc", *flags, "--crate-name", "s2_bench", "src/main.rs")
    car = "../../s2/data/roadster.car"
    run("../../../bazel-bin/spikes/s2_probe/bench/s2_bench", "hashes", car, given, out / "rattle.hashes")
    run(out / "s2_bench", "hashes", car, given, out / "stock.hashes")
    rattle, stock = ((out / f"{who}.hashes").read_text().split() for who in ("rattle", "stock"))
    first = next((i for i in range(len(rattle)) if rattle[i] != stock[i]), None)
    print(f"shared: {', '.join(names)}; first of {len(rattle)} states that differs: {first}")


if __name__ == "__main__":
    main()
