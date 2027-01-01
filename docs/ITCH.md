# The page on itch.io

An agent makes each release, and only after the owner's go-ahead for that very release. The same holds for creating or changing the page.

## The first time

This was done on 2026-12-23. It is kept in case the page has to be made again, and as a record of its settings.

The page can only be made in a browser that is signed in as StrikeSide, by the owner or by an agent that they told to.

1. Go to [itch.io/game/new](https://itch.io/game/new) and fill in:

   | Field | Value |
   |---|---|
   | Title | Trailbrake |
   | Project URL | `strikeside.itch.io/trailbrake` |
   | Short description | A sim racing game in beta: three cars, three tracks, honest physics |
   | Classification, kind | Game, downloadable |
   | Release status | In development |
   | Pricing | No payments |
   | Uploads | None here. `tools/publish` adds them. |
   | Description | The text below |
   | Genre, tags | Racing. `driving`, `simulation`, `3d` |
   | AI generation disclosure | Yes. The code was written with AI, and the car's model was made with it. |
   | Community | Comments, or off if the reports should come to you only |
   | Visibility | **Public**, with "Unlisted in search & browse" under "Configure settings...". Until 2026-12-26 it was restricted, with a password. |

2. Add the pictures from [assets/itch](../assets/itch): `cover.jpg` as the cover, and the screenshots.
3. Save the page.
4. Run `tools/publish` as below.
5. Reload the page's settings. All uploads should have the mark of their system: Windows, Linux or macOS. Tick it if it is missing, and save.
6. Open `https://strikeside.itch.io/trailbrake` in a private window. That link is what players get.

## Each release

**Each release is for Windows, Linux and macOS,** as the owner decided on 2026-12-31. So before step 4, build and check the same commit on a Mac with `tools/release/macos build` and `tools/macos/check`, and publish nothing if that fails. Right after step 4, run `tools/publish --mac-only --approved COMMIT` there, before `main` moves on. If that Mac has no login for itch.io or GitHub, run `tools/release/macos sign --without-apple` there instead, bring `target/release/macos/Trailbrake` to the Linux PC as a zip file with its links and rights, compare the sums of all files, and upload that folder with `butler push --no-fix-permissions` to `mac-alpha` as `push_mac` in `tools/publish` does, then run `tools/release/github --approved VERSION mac`. That is how `7cc32624` went out.

1. The agent writes a section at the top of [NEWS.md](NEWS.md), for the players, and merges it.
2. The agent runs `game/check.sh --release` on that commit of `main`, since `tools/publish` runs `ci.sh` at most. Then it says which commit it would release, and shows the owner that section.
3. The owner gives the go-ahead, for the release and the post.
4. The agent runs this in a clean checkout of that commit:

   ```sh
   tools/publish --approved COMMIT
   ```

It runs `ci.sh`, unless that has passed already, builds the downloads of the game and of the server, uploads them, puts the game's downloads on GitHub too, and posts the section to Discord. Without `--approved` it asks at the terminal before it uploads. It takes about five minutes. It stops if anything isn't committed, isn't on GitHub's `main`, or if strangers can't download from the page. `tools/publish --local` only makes the zip files in `target/release`.

**`ci.sh` is skipped** only if all of this holds, and `tools/publish` says in one line that it skips it, or why it runs:

- A commit passed the whole `ci.sh` on this PC. Each whole run writes that down itself, also in `tools/merge`. A run with a smaller scope, with single steps, that failed or was stopped, or with uncommitted changes doesn't count, and neither does one during which the checkout changed.
- Everything that differs between that commit and the one to release is documents that no program reads, as `tools/full-checks` decides it. One merge with a smaller scope in between, such as one of the game's screens, and it runs.
- The PC is as it was: the computer, kernel, graphics driver and system packages, the toolchains of Rattle and for Windows, Proton, the files of the quality "Photo", settings of Bazel and Python packages in the home folder, and the environment variables that builds and tests are known to read.

`tools/ci_passed check` says it without publishing anything. The records are in `~/.cache/trailbrake/ci-passes`. To have `ci.sh` run in any case, delete that folder.

It also stops if the files of the quality "Photo" aren't on the PC, which aren't in the repository: `tools/photo/files --check` says which. They are in `~/.cache/trailbrake/photo-files`, and a Mac needs a copy of that folder.

`tools/publish --from-mac --approved COMMIT` does the same on a Mac, and adds the game for macOS, which only a Mac can make. All three are built by stock Rust then, and **nothing is proved**, so `docs/NEWS.md` has to say so, and that nobody has run that version on Windows. The parts:

| Script | What it does |
|---|---|
| `tools/release/linux --stock` | Builds the game for Linux in a container with Debian 11, and packs it |
| `tools/release/check-linux` | Tries that game and the server in a container with Ubuntu 22.04: a drive, a drive on the server, the pictures and the reference drives |
| `tools/release/macos` | Builds the game for macOS, and signs it |

It needs Docker, `butler` and `gh` with their logins, the Discord webhook, and a "Developer ID Application" certificate. The owner decided on 2026-12-31 that the app isn't sent to Apple for its check, so macOS warns players who download it with a browser, and `README.txt` says what to do. The upload `mac-alpha` goes out with `--no-fix-permissions`, since `butler` can otherwise [break the signature](https://github.com/itchio/butler/issues/234). A release from the Linux PC leaves the one for macOS as it was, and then its players can't join servers of the new version.

`tools/publish --mac-only --approved COMMIT` adds the game for macOS to the release that is out, with the same version, so its players can join the same servers. It needs only `butler`, `gh` and the certificate, posts nothing to Discord, and stops if anything but documents, the website and tools has changed since that release.

The server goes out with every game, as `server-windows-alpha` and `server-linux-alpha`, because both need the same version. After a release, the owner's own server needs it too, or nobody can join: that is `tools/server/deploy`, with a go-ahead of its own.

People with the itch app get the update by themselves. The others download it again.

The check that the page is public looks for the download buttons that itch.io shows to strangers. If itch.io changes them, the script stops before it uploads anything.

## GitHub, for the website's buttons

A link can't start a download from itch.io, and its page has the downloads far below the text. So the buttons of trailbrake.gg lead to GitHub's releases, as the owner decided on 2026-12-31. `tools/release/github` takes the three games from itch.io, so that both places have the same files, and makes a release of them. `tools/publish` runs it. If only that fails, the release is out all the same, but **the website still offers the version before**, whose players can't join servers of the new one: run the command that `tools/publish` names.

GitHub counts the downloads of each file: `gh api repos/palemdev/trailbrake/releases/latest --jq '.assets[] | {name, download_count}'`. A file that is replaced, as by `--mac-only`, counts from zero again. The server's downloads are only on itch.io.

## Discord

`tools/release/announce` posts to the channel for releases, after the upload has worked. If only the post fails, the release is out all the same, and `tools/publish` says how to post it again. `tools/release/announce --show VERSION` prints the message without posting it. Discord takes 2,000 characters at most, so keep the top section of [NEWS.md](NEWS.md) under about 1,800: with a longer one, `tools/publish` stops before it uploads anything.

It uses a webhook, which can only write to that one channel. So Trailbrake Bot needs no more rights than it has. To set it up again: in Discord, open the channel's settings, "Integrations", "Webhooks", "New Webhook", "Copy Webhook URL", and put that address into `~/.config/trailbrake/discord-webhook`, readable by the owner alone. It is a secret and doesn't belong in this repository. Deleting the webhook in Discord makes it worthless.

## The description

This is the text for the release `d26b6818` of 2027-01-01, and it is on the page.

The owner decided on 2026-12-31 that the game is in beta from that release on, so its versions are called "beta DATE COMMIT". The uploads keep their names with "alpha", such as `windows-alpha`: under a new name they would be other uploads, and the itch app and the links of players would stay with the old ones.

> **Trailbrake is a sim racing game, now in beta.** Three cars, from an open roadster to a GT3, and three tracks: the fast Falkenbruchring, with its forest and its stadium, the hilly Rabenkamm, and the Möwenkai, a street circuit through a harbour town. A physics engine of its own calculates each car a thousand times a second.
>
> Drive alone against your own ghost, in the dry or in the rain, or race up to 11 computer opponents, also as a race weekend with practice and qualifying. Choose the time of day, from morning to night. Or, as an experiment, drive with others: three official servers are always open, and anybody can run one. What I'd like to know is how the cars feel, and whether the game runs on your computer.
>
> [trailbrake.gg](https://trailbrake.gg) shows more of the game, and there you can [drive a lap in your browser](https://trailbrake.gg/drive.html) without a download.
>
> **Start**
>
> - Windows: the itch app is the easiest way. If you download it with a browser, unpack the whole zip and start `Trailbrake.exe`. Windows may show "Windows protected your PC", because the game isn't signed yet. Choose "More info" and then "Run anyway".
> - Linux: unpack it and run `./Trailbrake`.
> - Mac: unpack it and open Trailbrake. macOS may say that it can't check the app, because Apple hasn't seen it. Then open System Settings, "Privacy & Security", scroll down and choose "Open Anyway".
> - The downloads named "server" are only for people who want to run a server.
>
> **You need**
>
> - Windows 10 or 11, or a Linux from about 2022 or later with a processor that has AVX2, or a Mac with Apple's own processor (M1 or later) and macOS 12 or later
> - On Windows and Linux, a graphics card with Vulkan 1.3, and its newest driver
> - Best with an Xbox controller. Keyboard and mouse work too. Steering wheels work too, and were tested with direct drive. A strong one can hurt your hands, so please read [this](https://github.com/palemdev/trailbrake/blob/main/docs/WHEEL-TEST.md) before you connect it.
> - VR is in beta, and was tested on Windows and Linux. There is no VR on a Mac.
>
> **Controls:** the start screen shows the main ones until you have driven once, then the pause does, and the settings list them all and let you change them. Start or Escape opens the pause. F11 changes between fullscreen and a window.
>
> **Strong graphics card?** Choose the quality "Photo" in the settings, under "Display". It makes all three tracks look almost like a photo, best on a dry afternoon. Not in VR.
>
> **Too slow?** Choose the low quality in the settings, under "Display". It has simpler trees and shadows, and draws the world at 70% of the resolution, unless you have set that yourself.
>
> **Something wrong?** Tell me what happened, with the version from the window's title or `README.txt`. If you can, send the newest file from the recordings folder too: it holds your whole drive, so I see just what you saw. `README.txt` says where it is. The game sends nothing about you by itself. At its start it asks trailbrake.gg which versions are out, which a setting turns off, and while "Multiplayer" is open, it asks there for the list of servers.
>
> The code was written, and the car's model made, with the help of AI.

The short description is "A sim racing game in beta: three cars, three tracks, honest physics". The tag `low-poly` is gone, since it isn't true any more.

Cover and screenshots: those in [assets/itch](../assets/itch). They are on the page since the release `6b46037` of 2026-12-27, and show the display in the car and the paint schemes. The owner chose them. They are real pictures of the game at high quality: screenshots 1, 2 and 5 are single images from races, and for the cover and screenshots 3 and 4 the cars were put in place, as for `--looks`. Only the logo, the name and the darker top of the cover were added.
