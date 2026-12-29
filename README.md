# Trailbrake

A sim racing game with its own engine and physics, written in [Rattle](https://github.com/anthropics/rattle).

**[trailbrake.gg](https://trailbrake.gg)** shows the game and leads to the download. You can also [drive a lap in your browser](https://trailbrake.gg/drive.html), without a download.

![Twelve GT3 cars just after the start, each with its own livery](assets/itch/screenshot-1.jpg)

**Status:** an early test version, with three cars, from an open roadster to a GT3, and three tracks: the Falkenbruchring, the hilly Rabenkamm and the Möwenkai, a street circuit. The first three milestones are done: the test of Rattle (M0), the first drive with the real car, the track and their feel (M1), and ghosts, menus, car setup, tyre heat and a new look (M2). [docs/PLAN.md](docs/PLAN.md) has the plan and what comes next, and [docs/CONVENTIONS.md](docs/CONVENTIONS.md) tells how the code is laid out.

**Races against computer opponents (M4) are in `main`.** They were made on a Mac, and since 2026-12-26 they are proved and tested on Linux too, and the Windows version is tested under Wine. How they race on a real Windows PC is for the testers to say. A race weekend adds practice and qualifying, which decides where one starts.

**Steering wheels with force feedback (M3) are in `main`.** They were tested with direct drive, and we want to hear how other wheels feel. In the automatic tests, a made-up wheel stands in for a real one. The memory safety is proved, but not yet that the limiter of the force keeps its limits. "Owed on the Linux PC" in [docs/M3-WHEELS.md](docs/M3-WHEELS.md) says what is still to be done. **A strong wheel can hurt your hands, so read [docs/WHEEL-TEST.md](docs/WHEEL-TEST.md) before you connect one.** Without its setup in the game, a wheel gets no force.

**Driving with others over the internet (M5) is in `main` as an experiment.** In the tests, only scripted players have driven together, on one computer. The program for a server is part of the repository, so anybody can run one. "Owed" in [docs/M5-MULTIPLAYER.md](docs/M5-MULTIPLAYER.md) says what is still to be done.

The code was written, and the car's model made, with the help of AI.

## Build it

### On a Mac

This is the easiest way. It needs a Mac with Apple's own processor, Homebrew, rustup and Xcode's command line tools.

```sh
tools/macos/setup    # once: gets SDL, MoltenVK, the shader compiler and Rust 1.100.1
tools/macos/build    # makes target/macos/Trailbrake.app
```

It uses stock Rust, so this build has no proofs. [docs/MACOS.md](docs/MACOS.md) has the details. With Docker, a Mac also builds the game for Linux without proofs, by `tools/release/linux --stock`.

### On Linux, with proofs

Rattle targets x86-64 Linux only and has to be built from source, which takes four to six hours. **For now this works only on the owner's PC:** `MODULE.bazel`, `.bazelrc` and `tools/rbuild` contain paths of that machine, which you would have to change. There, builds go through a queue that sets everything up:

```sh
tools/rbuild quick //simlab   # compile and run the headless simulator, without proofs
./ci.sh                       # prove, build and test everything
```

`tools/play` builds and starts the checkout, and `tools/install-test Rain` installs it as "Trailbrake Test Rain", beside other test versions. All of them keep their settings and recordings in `~/.local/share/trailbrake-test-data`, apart from those of the released game.

### For Windows

The game for Windows is built on Linux, a Mac or Windows, also with stock Rust and without proofs. [docs/WINDOWS.md](docs/WINDOWS.md) has the details.

### A server for several players

`tools/server/build` makes the server for Linux in `target/server/linux`, also on a Mac. The ones for Windows and macOS come with the game's builds. [docs/SERVER.md](docs/SERVER.md) says how anybody can run one, and [docs/M5-MULTIPLAYER.md](docs/M5-MULTIPLAYER.md) how it works.

## Taking part

Reports and ideas are welcome as issues, and changes as pull requests. [CONTRIBUTING.md](CONTRIBUTING.md) says what helps in both.

## Licence

Trailbrake is under the [MIT License](LICENSE): the code, the car's model, the track, the pictures and the documents. These parts come from the [Rattle repository](https://github.com/anthropics/rattle) at commit `3237c1496`, and stay under its Apache License 2.0:

- `.claude/skills/rattle` and `.claude/skills/antt`, copied unchanged. Each folder carries that repository's `LICENSE` and `NOTICE`.
- The settings of the Rust toolchain in `MODULE.bazel`, and Rattle's own flags at the top of `.bazelrc`.

The downloads of the game also contain work of others, such as SDL. `LICENCES.txt` in each download has their licences.
