# The page on itch.io

Releases are manual, by the owner, since 2026-12-23. Agents prepare the build, the texts and the pictures. They don't create or change the page, and they don't run `tools/publish`.

## The first time

1. Go to [itch.io/game/new](https://itch.io/game/new), signed in as StrikeSide, and fill in:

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
   | AI generation disclosure | Yes. The code was written with AI. |
   | Community | Comments, or off if the reports should come to you only |
   | Visibility | **Restricted**, with "Also allow a password to view page" |

2. Add the pictures from [assets/itch](../assets/itch): `cover.jpg` as the cover, and the screenshots.
3. Save the page.
4. Run `tools/publish` as below.
5. Reload the page's settings. Both uploads should have the mark of their system, Windows or Linux. Tick it if it is missing, and save.
6. Copy the link with the password, which itch.io shows beside the password, and open it in a private window. That is what your testers will see.

## Each release

```sh
cd ~/Projects/trailbrake
tools/publish
```

It runs all tests, builds both downloads, shows the version, and uploads only after you type `yes`. It takes about five minutes. It stops if anything isn't committed, isn't on GitHub's `main`, or if the page isn't restricted. `tools/publish --local` only makes the two zip files in `target/release`.

People with the itch app get the update by themselves. The others download it again.

The check that the page is restricted goes by the words that itch.io shows to strangers. Those of a page with a password haven't been seen yet, so the first run may stop there for no reason. Nothing is uploaded then.

## The description

> **Trailbrake is an early test version of a sim racing game.** One open sports car and one track, the Falkenbruchring, with a physics engine of its own that calculates the car a thousand times a second.
>
> There are no menus, opponents or settings yet. What I'd like to know is how the car feels, and whether the game runs on your PC.
>
> **Start**
>
> - Windows: the itch app is the easiest way. If you download it with a browser, unpack the whole zip and start `Trailbrake.exe`. Windows may show "Windows protected your PC", because the game isn't signed yet. Choose "More info" and then "Run anyway".
> - Linux: unpack it and run `./Trailbrake`.
>
> **You need**
>
> - Windows 10 or 11, or a Linux from about 2022 or later with a processor that has AVX2
> - A graphics card with Vulkan 1.3, and its newest driver
> - Best with an Xbox controller. Keyboard and mouse work too.
>
> **Controls:** the game starts paused and lists them. Start or Escape goes on. F11 changes between fullscreen and a window, and F10 quits from a pause.
>
> **Something wrong?** Tell me what happened, with the version from the window's title or `README.txt`. If you can, send the newest file from the recordings folder too: it holds your whole drive, so I see just what you saw. `README.txt` says where it is. The game sends nothing by itself.
>
> The code was written with the help of AI.
