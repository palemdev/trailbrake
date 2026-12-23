# S3: what a proof of floating-point physics costs

> **A record of M0.** The code is still in `spikes/s3/spring*`. The game doesn't use it.

Measured on 2026-12-23 with Rattle `3237c1496`. The other half of S3, the codec, is in `S3-codec.md`.

## Result

**Every claim that was asked for is proved, and also four claims on a curve like the tyre's.** No contract has a `requires`, and nothing is `unproved` or an axiom.

| | Spring and damper | Magic Formula curve |
|---|---|---|
| Crate | `spikes/s3/spring` | `spikes/s3/spring_tyre` |
| Code lines | 21 | 12 |
| Float operations | 4, and 4 clamps | 7, and 3 clamps |
| Spec lines | 55 | 24 |
| Proof lines | 286 | 339 |
| **Proof lines per code line** | **14** | **28** |
| The same without lemmas that can be reused | 8 | 17 |

Both took 18 minutes by the clock, planted bugs included. A proved tyre model is realistic. The library's `sin` and `atan` don't block it. What the S2 tyre would take is estimated at the end.

## The claims in plain words

`force(stiffness, damping, travel, speed)` returns `-(stiffness * travel + damping * speed)`. It first moves each input into its range: stiffness 1,000 to 1,000,000 N/m, damping 0 to 100,000 N s/m, travel -0.5 to 0.5 m, speed -10 to 10 m/s. A NaN counts as 1,000 N/m for the stiffness and as 0 for the others. For any input bits:

1. **Finite.** The result is never a NaN or an infinity.
2. **Bounded.** Its size is at most 1,500,000 N.
3. **Opposes.** If the clamped damping is 0, the force is below 0 for a travel above 0, above 0 for a travel below 0, and 0 for none. This is strict and holds for the smallest subnormal travel.
4. **Monotone.** With the other inputs the same, more travel never gives a greater force.
5. **Accurate.** The result is within 10⁻⁹ N of the formula in exact arithmetic on the clamped inputs.

`curve(slip, shape, curvature)` returns `sin(C atan(x - E (x - atan x)))`, S2's formula. It clamps the slip `x` to 0 to 100, the shape `C` to 1 to 2 and the curvature `E` to -20 to 1. For any input bits:

1. **Finite.**
2. **Bounded.** It is from -1 to 1.
3. **Forward.** It isn't negative if the slip is at least 10⁻⁹, the threshold that S2 uses.
4. **Accurate.** It is within 10⁻¹¹ of the formula over the real numbers, with the real sine and arctangent.

Not claimed for the curve:

- **Monotone.** It is false beyond the peak. The library promises an accurate result and doesn't promise that a greater input gives no smaller one, so a claim up to the peak would need an argument of its own.
- **The sign for a slip between 0 and 10⁻⁹.** The proof gets the sign from an absolute error bound, which is too coarse there.

## Lines for each claim

Counted by script: lines that aren't blank, a comment or an import. Code is `src/lib.rt` without its contract. Spec is the contract and `specs/Lib.antt`. Proof is `lemmas/` and `proofs/`. The imports are another 58 lines for the spring's proofs and 82 for the curve's.

| Spring | Spec | Proof |
|---|---|---|
| Shared: clamping (71), rounding of one operation (39), ranges and roundings of the steps (77) | 16 | 187 |
| Finite | 1 | 14 |
| Bounded | 3 | 7 |
| Accurate | 5 | 10 |
| Opposes | 8 | 46 |
| Monotone, with the float model that it needs | 22 | 22 |
| **Total** | **55** | **286** |

| Curve | Proof |
|---|---|
| Shared: error of each step (99), how an error passes through `atan` (86) | 185 |
| Finite, with a goal for each of four operations | 38 |
| Bounded | 11 |
| Accurate | 6 |
| Forward | 99 |
| **Total** | **339** |

The first claim pays for nearly everything. Once each step has a range and an error, bounds and accuracy cost about ten lines each. Signs cost most, since they need exact facts and not estimates.

The curve also imports the error rules of Rattle's ray tracer example (`examples/ray_tracer/lemmas`), which aren't counted.

## Agent time and checks

| Stage | Time |
|---|---|
| Reading the task's documents and examples | 1 min |
| Spring: clamping lemma | 2 min |
| Spring: the five claims | 2 min |
| `.rs` crate and its tests | 1 min |
| Planted bugs, first round, and sharing the float model | 1 min |
| Curve: reading the library's contracts, and stating the claims | 3 min |
| Curve: arctangent lemmas | 1.5 min |
| Curve: the four claims | 2.5 min |
| Curve's tests, planted bugs, second round | 2 min |
| Tidying, counting, `ci.sh` | 2 min |

These are differences between calls of `date`, for one agent. Writing this file isn't included.

There were 35 runs of `NAME.dev`, 19 for the spring and 16 for the curve, and 27 builds with planted bugs. A run takes seconds. A full build of both crates took 3 s.

## Tests

`spikes/s3/spring_user` is ordinary `.rs` code that calls both functions with no proof of its own. Its tests pass:

- 200,000 cases for each function. About half of the inputs are any 64 bits, so NaNs, infinities and subnormals come up.
- All 65,536 combinations of 16 special values for `force`.
- Known values, for the curve from Python.

## Planted bugs

Each made `tools/rbuild build` fail. "Code only" changes `src/lib.rt`. The `value` clause ties the spring's code to its float model, so a bug in the code alone already fails there. For "everywhere", the model, stated ranges and simple facts in the proof were changed to agree with the bug, so that only the false claim is left to fail.

| Claim | Bug | Code only: what fails | Everywhere: what fails |
|---|---|---|---|
| Finite | Speed not clamped | Goals `not_nan_mul-damper` and `returns` | `speed_is`, the lemma that the speed is in its range, and goal `not_nan_mul-damper` |
| Bounded | Speed up to 20 | Goal `returns` | The bound in `damper_rounded` |
| Opposes | Stiffness may be 0 | Goal `returns` | Both signs in `opposes`: a tiny force rounds to 0 |
| Monotone | Minus sign lost | Goal `returns`, and the answers to all five clauses | `monotone`, and both signs in `opposes` |
| Accurate | Damping of at least 0.5 | Goal `returns` | `damping_is`, the lemma that the code uses the stated damping |
| Any | `clamped` lets a NaN through | Goal `returns` of `clamped` | |
| Curve finite | Slip not clamped | The answers to all goals `not_nan_*` | |
| Curve bounded | Result times 1.5 | Goal `not_nan_mul-result`, and the answers to all four clauses | |
| Curve accurate | Inner `atan` forgotten | The answers to `not_nan_*`, and the lemmas behind all four clauses | |
| Curve forward | Shape up to 3 | The answers to `not_nan_mul-angle` and all four clauses | `by_halves`, which keeps the angle below π, and the error's size in `angle_near` |
| Curve forward | Curvature up to 2 | not run | `bent_forward` alone |

In the curve, a bug in the code alone often breaks the text of a proof before it reaches the claim. The build fails either way, but the message doesn't always name the claim.

## What the elementary functions promise

PLAN section 2 says that only the operators and `f64::sqrt` rule out NaN. **That understates it.** The contracts of `sin`, `cos`, `tan`, `atan`, `atan2`, `exp`, `ln` and `powf` say that the result is a real number within a part in 2⁵⁶ of the true value, rounded, along with the special cases. From that:

- `Rattle.core.specs.Lemmas.Numbers.Elementary.OfAngles` has ready lemmas: `sin_bounded`, `cos_bounded`, `atan_bounded`, `atan_plus`, `tan_no_nan`, `atan2_bounded`.
- The ray tracer's `Near-sin` and `Near-cos` carry an error through.
- Nothing like them exists for `atan`. The library has the underlying fact in a private `proofs/` folder, which no other crate can import. `spring_tyre` proves its own.

## What was hard

- **Clamping** is trivial code and took 71 lines, for NaN, both infinities and three comparisons. It is needed once.
- **The strict sign.** `stiffness * travel` could round to 0 for a tiny travel. It doesn't because the least stiffness is 1,000, so the product is at least the travel, which is itself a float.
- **The curve's sign near π.** With shape 2 the angle reaches almost π. The proof uses that the float `PI` lies below π and is exactly twice the float `FRAC_PI_2`.
- **Goals name the code's variables.** After an edit to the code, proofs fail on a missing field and need rewording even if the claim still holds.
- **Imports** were the most common error, as the skill warns.

## Lemmas worth reusing

| Lemma | Says | File |
|---|---|---|
| `clamped_by_value`, `between_inside`, `clamped-fits` | `clamped` gives the exact clamped number, for every input | `spring/lemmas/Clamps.antt` |
| `add_rounded`, `sub_rounded`, `mul_rounded` | One operation with a known size gives a finite result with a known error | `spring/lemmas/Rounded.antt` |
| `atan_lipschitz`, `Near-atan` | An error grows at most threefold through `atan` | `spring_tyre/lemmas/Angles.antt` |
| `atan_below_slope`, `atan_away` | `atan x` is at most `x`, and at least `d` if `x` is at least `2d` | the same |
| `sin_forward` | The computed sine of an angle from 0 to `PI` isn't negative | the same |

The ray tracer's `Near` rules are the better base for a larger model: they cover division, square root and fused multiply-add. Its rounding checker (`check (search steps)` in `lemmas/specs/Estimate.antt`) finds the error of a whole formula by itself. It wasn't tried here, and could shorten the shared part a lot.

## Estimate for the S2 tyre model

This is an extrapolation from 33 lines of code, so treat it as a rough range.

S2's tyre has 220 lines of code, with about 80 float operations and 35 clamps and other bounds. Here, the proof specific to a crate took 40 lines for each operation in the spring and 30 in the curve. That gives **2,500 to 4,000 lines of proof**, 11 to 18 for each line of code, for:

- finite for every input
- friction as the limit on force
- the right signs
- a stated error for the curve

If the rounding checker does what it does for the ray tracer, 1,000 to 2,000 lines may be enough. At the pace of this spike that is one to two hours of one agent. I would allow **a full 8-hour spike**, which is a judgement and not a measurement, because these parts have no precedent here:

- **The combined force.** The friction ellipse is a claim on two forces at once, with a square root and a division by the combined slip.
- **Division by a small slip.** `curve / slip` turns an error of 10⁻¹¹ into 10⁻² at a slip of 10⁻⁹. It needs relative errors, or a larger threshold for the straight part.
- **State.** Slip carries over from step to step, so it needs an invariant that `follow`, `hold` and `release` all keep.

Three decisions come first, since they change the code:

- **NaN.** S2 lets a NaN through on purpose, so that the simulation notices it. In plain Rattle each operation must be proved never NaN. The function would have to check its inputs and return a fault.
- **Parameters.** `is_valid` has to become part of the type, or `step` has to clamp its parameters too.
- **Language.** The code moves from `.rs` to plain Rattle, so it no longer compiles with stock Rust and drops out of that comparison.

A cheaper first step is to prove only finite and bounded for the whole tyre, and the sign and accuracy for `curve` alone, which is done here for slips up to 100. The physics may still change, and each change to a formula means redoing the proofs of the steps after it.
