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
   | Short description | An early sim racing game: one car, one track, honest physics |
   | Classification, kind | Game, downloadable |
   | Release status | In development |
   | Pricing | No payments |
   | Uploads | None here. `tools/publish` adds them. |
   | Description | The text below |
   | Genre, tags | Racing. `driving`, `simulation`, `3d`, `low-poly` |
   | AI generation disclosure | Yes. The code was written with AI, and the car's model was made with it. |
   | Community | Comments, or off if the reports should come to you only |
   | Visibility | **Restricted**, with "Also allow a password to view page" |

2. Add the pictures from [assets/itch](../assets/itch): `cover.jpg` as the cover, and the screenshots.
3. Save the page.
4. Run `tools/publish` as below.
5. Reload the page's settings. All uploads should have the mark of their system: Windows, Linux or macOS. Tick it if it is missing, and save.
6. Open `https://strikeside.itch.io/trailbrake?password=PASSWORD` in a private window. That link is what testers get, and it needs no typing. The password is in the page's settings, and doesn't belong in this repository.

## Each release

1. The agent writes a section at the top of [NEWS.md](NEWS.md), for the players, and merges it.
2. The agent says which commit of `main` it would release, and shows the owner that section.
3. The owner gives the go-ahead, for the release and the post.
4. The agent runs this in a clean checkout of that commit:

   ```sh
   tools/publish --approved COMMIT
   ```

It runs all tests, builds the downloads of the game and of the server, uploads them, and posts the section to Discord. Without `--approved` it asks at the terminal before it uploads. It takes about five minutes. It stops if anything isn't committed, isn't on GitHub's `main`, or if the page isn't restricted. `tools/publish --local` only makes the zip files in `target/release`.

`tools/publish --from-mac --approved COMMIT` does the same on a Mac, for as long as the Linux PC is away, and adds the game for macOS as `mac-alpha`. All three are built by stock Rust then, and **nothing is proved**, so `docs/NEWS.md` has to say so, and that nobody has run that version on Windows. The parts:

| Script | What it does |
|---|---|
| `tools/release/macos` | Builds the app for macOS 12 and later, signs it, and has Apple check it. [MACOS.md](MACOS.md) has more. |
| `tools/release/linux --stock` | Builds the game for Linux in a container with Debian 11, and packs it |
| `tools/release/check-linux` | Tries that game and the server in a container with Ubuntu 22.04: a drive, a drive on the server, the pictures and the reference drives |

It needs Docker, `butler` with its login, the Discord webhook, a "Developer ID Application" certificate in the keychain, and a login for Apple's check, by `xcrun notarytool store-credentials trailbrake`. It stops before the build if a login is missing.

The server goes out with every game, as `server-windows-alpha` and `server-linux-alpha`, because both need the same version. After a release, the owner's own server needs it too, or nobody can join: that is `tools/server/deploy`, with a go-ahead of its own.

People with the itch app get the update by themselves. The others download it again.

The check that the page is restricted goes by the words that itch.io shows to strangers. If itch.io changes them, the script stops before it uploads anything.

## Discord

`tools/release/announce` posts to the channel for releases, after the upload has worked. If only the post fails, the release is out all the same, and `tools/publish` says how to post it again. `tools/release/announce --show VERSION` prints the message without posting it. The link in it is the plain one, without the page's password.

It uses a webhook, which can only write to that one channel. So Trailbrake Bot needs no more rights than it has. To set it up again: in Discord, open the channel's settings, "Integrations", "Webhooks", "New Webhook", "Copy Webhook URL", and put that address into `~/.config/trailbrake/discord-webhook`, readable by the owner alone. It is a secret and doesn't belong in this repository. Deleting the webhook in Discord makes it worthless.

## The description

The page still shows an older text, without opponents, servers and the Mac. Changing it needs the owner's go-ahead.

> **Trailbrake is an early test version of a sim racing game.** One open sports car and one track, the Falkenbruchring, with a physics engine of its own that calculates the car a thousand times a second.
>
> Drive alone against your own ghost, race up to 11 computer opponents, or, as an experiment, drive with others on a server that anybody can run. What I'd like to know is how the car feels, and whether the game runs on your computer.
>
> **Start**
>
> - Windows: the itch app is the easiest way. If you download it with a browser, unpack the whole zip and start `Trailbrake.exe`. Windows may show "Windows protected your PC", because the game isn't signed yet. Choose "More info" and then "Run anyway".
> - Linux: unpack it and run `./Trailbrake`.
> - Mac: unpack it and open Trailbrake.
> - The downloads named "server" are only for people who want to run a server.
>
> **You need**
>
> - Windows 10 or 11, or a Linux from about 2022 or later with a processor that has AVX2. The graphics card needs Vulkan 1.3 and its newest driver.
> - Or a Mac with Apple's own processor (M1 or later) and macOS 12 or later
> - Best with an Xbox controller. Keyboard and mouse work too. Steering wheels are an experiment: please read the warning in the game's news first.
>
> **Controls:** the start screen shows the main ones, and the settings list them all and let you change them. Start or Escape opens the pause. F11 changes between fullscreen and a window.
>
> **Too slow?** Choose a lower quality or resolution in the settings, under "Display". The weakest graphics card that the game was tried on is an RTX 2070.
>
> **Something wrong?** Tell me what happened, with the version from the window's title or `README.txt`. If you can, send the newest file from the recordings folder too: it holds your whole drive, so I see just what you saw. `README.txt` says where it is. The game sends nothing by itself.
>
> The code was written, and the car's model made, with the help of AI.
