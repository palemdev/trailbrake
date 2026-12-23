# M0 results and the Rattle decision

Measured on 2026-12-23. This sums up [S0](spikes/S0.md), [S1](spikes/S1.md), [S2](spikes/S2.md), [S3 codec](spikes/S3-codec.md) and [S3 float](spikes/S3-float.md), against the pass conditions of [the plan](PLAN.md), section 9.

**Decision: go,** made by the owner on 2026-12-23, with the conditions below.

## Results

| Spike | Asked | Result | |
|---|---|---|---|
| S0 | How many proof builds fit at once | 3. The processor limits them, not memory. | measured |
| S1 | A Rattle program that owns a window, with a second thread, through our C backend | The 60 s check passes. The owner's check of gamepad, rumble and tone looks good. | pass |
| S1 | Can `game` get a verdict that lists its assumptions? | Yes, down to MIR. It assumes 17 C functions and nothing else. | recorded |
| S2 | A verdict for the headless car, with nothing assumed | Yes, down to machine code | pass |
| S2 | At most 100 lines of hand-written proof | 0, for 3,900 lines of code | pass |
| S2 | Re-check an edited crate in at most 2 minutes | 5 to 27 s | pass |
| S2 | A step in at most 10 µs (median) and 50 µs (99th percentile) | 1.5 µs and at most 2.6 µs | pass |
| S3 | `codec` proved correct, at most 10 proof lines per code line | 0.43, in 12 minutes. All 22 planted bugs refused. | pass |
| S3 | A float kernel, for information | Proved, at 14 lines per code line. A tyre-like curve took 28. | recorded |

M0 ends with `./ci.sh --cold`, which rebuilt and proved everything with no cache in 3 min 44 s.

## What a verdict is worth

- **It covers memory safety and data races,** for any input and any thread timing.
- **It doesn't cover correctness, crashes or hangs.** A spring with the wrong sign, an index past the end and an endless loop all got a verdict when planted. The vehicle tests carry that weight.
- **It is weaker for the game than for the simulator.** It stops before machine code and trusts every C function in the backend.
- **It rests on a new, unmaintained tool.** By its own threat model, Rattle's first stage "silently miscompiles some programs", and such a program can still get a verdict.

## Risks that remain

| Risk | What we do |
|---|---|
| Rattle is unmaintained, and a compiler bug has no upstream fix | `ci.sh` compiles the simulation with stock Rust and runs all its tests there too. That is the exit route. |
| Results differ from stock Rust in the last bit of `sin`, `cos`, `atan` and `atan2` | Condition 1 |
| A panic ends the game | `step` returns faults. Tests treat any fault as a failure. |
| No Windows target | Already accepted, decided at M3 |
| At ten times the code, a changed signature in the lowest crate takes an estimated 130 to 180 s to re-prove with three builds running | Small, stable low-level crates |
| `unsafe` always costs a hand-written proof | Hand state over with a `Mutex`, and copy bytes for the GPU |

## Conditions for a go

1. **The simulation gets its own `sin`, `cos`, `atan` and `atan2` early in M1,** before any replay or lap time is stored. In the test, sharing them made all 60,000 states identical between Rattle and stock Rust. `ci.sh` then compares the two exactly, which also guards against miscompilation. **Met on 2026-12-23** by `sim/elementary`.
2. **The simulation stays in `.rs` files.** Proving a part correct moves it to plain Rattle, which stock Rust can't compile, so each such part is a decision of its own. The tyre model in M2 is the next one, at an estimated 2,500 to 4,000 lines of proof.
3. **`ci.sh` checks the verdict itself** and refuses unproved modules and axioms in simulation crates. Done.

## What M0 leaves behind

- **The C backend,** ready for M1a: window, Vulkan drawing, offscreen images, gamepad, rumble and sound. Moving its tests off the owner's desktop exposed a hang with hidden windows, which is fixed.
- **The car,** with 85 driving checks. An independent review found no error of sign, unit, frame or balance. Its modelling findings are fixed.
- **`codec`,** proved, which M1 needs.
- **`tools/rbuild`, `tools/offscreen` and `ci.sh`.**
