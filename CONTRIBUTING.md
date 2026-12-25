# Taking part

Reports and ideas are welcome as issues.

**Pull requests aren't taken for now.** Each change has to pass `ci.sh`, which proves and tests everything, and that runs only on the owner's PC so far. You are free to change your own copy: the [licence](LICENSE) allows it.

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
