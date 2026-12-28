# Taking part

Reports and ideas are welcome as issues, and changes as pull requests.

## Pull requests

- For anything larger than a small fix, please open an issue first, so that you don't build something that doesn't fit.
- Keep each pull request to one change, and say what it does and how you tried it.
- [docs/CONVENTIONS.md](docs/CONVENTIONS.md) has the axes, units and traps of the code.

Each change has to pass `ci.sh`, which proves and tests everything, and that runs only on the owner's PC so far. You don't have to run it yourself. The owner reads each pull request before it is built or run there, so an answer can take a while, and not every change is taken.

## Reporting a problem

Please say:

- what happened, and what you expected
- the version, which is in the window's title
- your system and graphics card

For anything about driving, the newest file in the recordings folder helps most, since it holds the whole drive. After a crash, `log.txt` does. An issue is public, so look through the log before you attach it: it names folders on your PC, and with them often your user name.

| System | Recordings and log |
|---|---|
| Windows | `%LOCALAPPDATA%\Trailbrake` |
| macOS | `~/Library/Application Support/Trailbrake` |
| Linux | `~/.local/share/trailbrake` |

## Security problems

Please don't open an issue for these. Use "Report a vulnerability" on the repository's "Security" page, which only the owner can read.
