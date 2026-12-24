# Trailbrake

A sim racing game with its own engine and physics, written in [Rattle](https://github.com/anthropics/rattle). The name is a working title.

**Status:** M0, the test of Rattle, is done, and the project goes on with it. The results are in [docs/SPIKES.md](docs/SPIKES.md), and the plan is in [docs/PLAN.md](docs/PLAN.md). M1a, the first drive, and M1b, the real car and track, are accepted too. Next is M1c, the feel of the car. `tools/install-test` installs it as "Trailbrake Test", and `tools/play` builds and starts the checkout. The start screen shows the controls, and both keep their settings and recordings in `~/.local/share/trailbrake-test-data`, apart from those of the released game. [docs/CONVENTIONS.md](docs/CONVENTIONS.md) tells how the code is laid out.

## Setup

Rattle targets x86-64 Linux only and has to be built from source, which takes four to six hours. On this machine it is already built in `~/Projects/rattle-toolchain`. Builds go through a queue that sets everything up:

```sh
tools/rbuild quick //simlab   # compile and run the headless simulator, without proofs
./ci.sh                                    # prove, build and test everything
```

On a Mac, `tools/macos/setup` and then `tools/macos/build` make `target/macos/Trailbrake.app`, without proofs. [docs/MACOS.md](docs/MACOS.md) has the details.

## Agent skills

`.claude/skills/rattle` and `.claude/skills/antt` are copied unchanged from the Rattle repository at commit `3237c1496`, under the Apache License 2.0. Each folder carries that repository's `LICENSE` and `NOTICE`.
