# Working in this repository

Trailbrake is a sim racing game with a custom engine and physics, written in Rattle. The plan is in [docs/PLAN.md](docs/PLAN.md). Read it before you start work.

## Toolchain

Rattle is not installed system-wide. It lives in `/home/pat/Projects/rattle-toolchain`.

- Run `. /home/pat/Projects/rattle-toolchain/env.sh` in every shell. It puts `bazel` on the PATH.
- Rattle's repository root is `/home/pat/Projects/rattle-toolchain/rattle`. Paths in the skills start there, so `rattle/docs/GUIDE.md` means `/home/pat/Projects/rattle-toolchain/rattle/rattle/docs/GUIDE.md`.
- The compiler is `rattle/build/rattle` below that root. Rebuilding it takes hours, so never start a bootstrap without asking.

## Before you write Rattle

Rattle is not Rust, and its proof language AnTT is not Lean or Agda. Read the matching skill first.

| To write | Read |
|---|---|
| Rattle code, contracts or proofs (`.rt` and `.rs` files, `specs/`, `proofs/`) | [.claude/skills/rattle/SKILL.md](.claude/skills/rattle/SKILL.md) |
| AnTT definitions or proofs (`.antt` files) | [.claude/skills/antt/SKILL.md](.claude/skills/antt/SKILL.md) |

Never get a proof to pass by weakening a contract, strengthening a `requires`, or adding `proved = False`, `unproved` or `axioms`, unless the task says to. If a claim can't be proved, report which goal is open and why.

## Long jobs

Start a job that may outlive the session with `systemd-run --user`. A job started with `setsid` or `nohup` is killed when the agent session ends.
