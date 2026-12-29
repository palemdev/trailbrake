# Drive in the browser: a demo on the website

Status, 2026-12-28: merged into `main`, and online with the website at https://trailbrake.gg/drive.html. It drives in Chromium and Firefox on Linux.

| Command | Does |
|---|---|
| `tools/web/setup` | Fetches the tools once, into a folder of their own |
| `tools/web/build` | Makes the demo in `target/web/demo`, in about half a minute |
| `tools/website/build` | Puts it into the website, with its page and the links to it. Without the demo, both are left out. |
| `tools/web/serve` | Shows the site on this computer, at `http://localhost:8767/drive.html`, with the rules of the real web server |
| `tools/web/check` | Drives it in a hidden Chromium and Firefox, before each release |

## Overview

A visitor of the website presses a button and drives, without a download.

1. **It is possible, with the real game.** The trial is the game's own code, compiled for the browser, with a new drawing part. It drives smoothly on Linux, on Windows and on a Mac mini.
2. **The physics are the same to the last bit.** A lap of 116.586 s ended in the same state in the PC's program and in the engines of Chrome, Firefox and Safari.
3. **It looks like the game at Medium,** also with images of half the size, which keep the download small.
4. **One car and one track are 6.7 MB,** more than the website's start page. So it loads only once somebody presses the button.
5. **It costs upkeep: whoever changes the drawing in the game has a second place to change it.**
6. **Two things aren't known.** Whether it runs well on a cheap laptop, since we have none to try. And whether people who drove in the browser then download the game.

**It gives way where it can't run.** It lowers its quality by itself if images take too long. A browser that lacks something shows a film and says why.

## 1. The ways to do it

| Way | Looks and feels | Costs | Verdict |
|---|---|---|---|
| **The real game, drawn with WebGL2** | As the game at Medium | Upkeep of about 1,000 lines | **Built** |
| The real game, drawn with WebGPU | The same | All shaders in another language. Firefox on Linux has it [only in test versions](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status). | No gain, since WebGL2 can do all that we need |
| The real physics with a simpler picture | The physics alone are 0.2 MB, but the picture is a poor advertisement | A second game to look after | Not needed, since the real one works |
| Streaming from a computer with a graphics card | Full quality, but the car answers late | $0.38 ([AWS](https://aws.amazon.com/ec2/instance-types/g4/)) to $0.89 ([Runpod](https://www.runpod.io/pricing)) an hour. By calculation $63 to $148 for 1,000 visitors of 10 minutes, if each has a machine and none ever idles. | No: it costs with each visitor, and somebody has to run it |
| No demo | The film and the pictures, as built | Nothing | What we have until then |

WebGL2 is in [97% of the browsers in use](https://raw.githubusercontent.com/Fyrd/caniuse/main/features-json/webgl2.json), WebGPU in [87%](https://raw.githubusercontent.com/Fyrd/caniuse/main/features-json/webgpu.json).

## 2. What the trial showed

It is in `~/.local/share/trailbrake-browser` on the owner's PC, with all its scripts, and was made of 47e870c. The PC has a Ryzen 9 5900X and an RTX 3080, and other agents' work ran on it all the time. All browsers ran on Linux.

### Physics

| | PC's program | Chrome's engine | Firefox's | Safari's |
|---|---|---|---|---|
| One car, one step of 1 ms, with driver and track | 3.0 to 3.1 µs | 3.9 to 4.3 µs | 4.3 to 5.4 µs | 3.7 to 3.8 µs |
| State after 260 s of driving | Reference | Same | Same | Same |

- **One car needs half a percent of the time.** 12 GT3 cars took 92 µs a step in Chrome's engine, against 74 in the PC's program. That is 9% of the time there is.
- **The simulation compiled unchanged,** with the stock Rust that also builds the game for Windows. A race of 12 cars gave the same result too.

### Speed

`--measure` draws a lap at 1920x1080 and Medium without pauses. Only these times say how hard the graphics card works.

| Time for an image, RTX 3080 | The game | In Chromium |
|---|---|---|
| Graphics card over a lap, median | 0.76 ms | 1.20 ms |
| Graphics card, 99 of 100 images | 1.33 ms | 3.76 ms |
| Processor for the list of what to draw, median | 0.24 ms | 0.31 ms |

So the browser needs about 1.6 times as much of the card in the median, and almost 3 times in the slowest images. The two ran one after the other on a busy PC, so both factors are rough. The game's aim is 60 images a second on a GTX 1650, and for built-in graphics it [promises nothing](M2-LOOKS.md). The browser can't promise more, and many visitors have a plain laptop. **This stays the largest open question.**

### Driving

The whole game with display and sound, driven by a script. The car's thread is folded into the page's loop.

| | Chromium 159, 1280x720 | Chromium 159, 1920x1080 | Firefox 162, 1280x720 |
|---|---|---|---|
| Time between images, median | 16.5 ms | 16.6 ms | 16 ms |
| The same, 99 of 100 | 18 ms | 22 ms | 25 ms |
| Longest | 39 ms | 32 ms | 39 ms |
| Processor for an image, median | 1.3 ms | 1.4 ms | 2.0 ms |
| From the program's start to the car, with all files there | 1.1 s | 1.3 s | 2.2 s |

- **These are short drives,** of 12 s each, without the first second. A longer one in Chromium at 1280x720, 70 s and through the forest, had the same median. 99 of 100 images came within 20 ms, 11 of 4,144 took more than 25 ms, and the longest took 83 ms.
- **Firefox had a little less to draw,** since it refused one kind of image, see section 4.
- **The sound had one gap** in Chromium's two short drives and two in the long one. Nobody has heard it: the browsers were silent on purpose, and Firefox had no sound device. A setting let it start without the click that a visitor has to make.
- **A pressed key drives the car,** but the page itself sent it. No person has driven yet, and no gamepad was tried.

### Pictures

`tools/looks` draws the game from 26 fixed places. Chromium drew the same ones, with images of full and of half size, and I compared them with those in `game/looks`.

| Without the one for three monitors, which the trial can't draw | Full size | Half size |
|---|---|---|
| Largest mean difference, of 255 | 0.55 | 0.55 |
| Worst small square, of 255 | 3.4 | 3.4 |
| Pictures over the game's own strict limit of 2.0 | 11 of 25 | 11 of 25 |

I looked at nine full-size and three half-size ones beside the game's and saw no difference. Half size needs one changed line in `light.glsl`: it names a step of blur by its number, which means something else in a smaller image. The line can be written so that nothing should change in the game, which `tools/looks` has to confirm.

### Step 0: other computers

The same trial on 2026-12-28, in Chrome 159. Both computers were locked. A whole lap was driven at Low, and 70 s at Medium, both at 1280x720.

| | Office One: Windows 11, i5-9600KF, RTX 2070 | Mac mini: M4, built-in graphics |
|---|---|---|
| Graphics card over a lap without pauses, Low, 1280x720, median | 1.9 ms | 2.8 ms |
| The same, Medium, 1280x720 | 2.3 ms | 5.4 ms |
| The same, Medium, 1920x1080 | 3.2 ms | 7.7 ms |
| Driving, time between images, median | 18.0 ms | 16.6 to 16.7 ms |
| Images over 25 ms, in the lap and in the 70 s | 1 of 11,145 and none | 1 of 11,140 and none |
| Processor for an image, median | 1.4 to 1.7 ms | 2.3 to 2.7 ms |

- **Windows draws it rightly,** through Direct3D, in Chrome and Edge. The Mac does too, in Chrome and Safari 27. An agent looked at pictures from each and saw no fault. By numbers they are further from the game's than on Linux, with 9.2 in the worst square. The pictures to compare with are from the owner's own card, so a part of that may be the card.
- **The 18 ms on Office One are the pace of its display,** as far as we can tell: a page that draws nothing came to 56 images a second there too. Simulations kept its processor busy all the time.
- **The Mac's drives had no window,** since it was locked. They still ran on its graphics chip.
- **Driving in Safari gave no result,** twice. The locked screen may be why.
- **A cheap laptop is still untried.** An M4 is far stronger than the built-in graphics of one.
- **Files can fail to load:** three runs stopped at the start with "Failed to fetch" and worked the second time. Our small server probably took too few requests at once, but that isn't proved. The real page asks again, and loads few files.

### What a visitor loads

| One car and one track | Images as in the game | Half size |
|---|---|---|
| Program | 1.0 MB | 1.0 MB |
| Images of ground, walls, leaves and people | 17.3 MB | 4.6 MB |
| Car, trees, track | 1.1 MB | 1.1 MB |
| **Together, packed with Brotli** | **19.4 MB** | **6.7 MB** |
| Together with gzip | 22.9 MB | 8.1 MB |

## 3. What the visitor gets

| | |
|---|---|
| Contents | The roadster on the Falkenbruchring, alone, against the ghost of a lap of 2:09. The computer drives it with 70% of the grip, and with all of it would take 1:56. So a newcomer can keep up. |
| Start | A picture with a button. Nothing loads before it is pressed. Then a bar, and the car stands on the track. |
| Until driving | About 3 to 9 s, estimated for 16 to 50 Mbit/s and a PC up to half as fast as the owner's |
| Control | Keyboard or gamepad, with the aids and automatic shifting on |
| Steering wheel | No. The site calls wheels an experiment anyway, and force feedback would be work of its own in each browser. |
| Sound | Yes, after the press of the button, since [browsers want one first](https://developer.chrome.com/blog/autoplay). It begins at half the volume, which the owner asked for on 2026-12-28, and the settings change it. |
| Left out | Other cars and tracks, races, driving with others, recordings, setups |
| Kept | Nothing. The best lap is gone with the page, so "the site stores nothing" stays true. |
| After a lap | Below the picture, the time and what the whole game has more. The download stands beside the keys. |
| Phones and tablets | No. There is no touch control, and many can't read our images. They see the film, and a line that says it needs a computer. |

### Where it runs

First version with all that the trial uses, from [Mozilla's compatibility data](https://github.com/mdn/browser-compat-data), read on 2026-12-28:

| Needs | Chrome, Edge | Firefox | Safari |
|---|---|---|---|
| Pausing the program until the next image (JSPI) | 137 | 153 | 27 |
| The game's way of measuring depth (`EXT_clip_control`) | 122 | 159 | 17.4 |
| Packed images (`EXT_texture_compression_bptc`) | 93 | 68, not on Android | 16 |
| WebAssembly under strict rules (`wasm-unsafe-eval`) | 97 | 102 | 16 |
| **All of it** | **137** | **159** | **27** |
| Rumble of a gamepad, not necessary | 68 | No | 16.4 |

- **How many that is:** about 81% of the use on computers, by my sum of [caniuse's figures](https://raw.githubusercontent.com/Fyrd/caniuse/main/data.json). But 64% of all use is on phones and tablets. If most visitors come from social media, most can't drive.
- **Tried:** Chromium 159 and Firefox 162 on Linux, Chrome and Edge 159 on Windows, all with NVIDIA cards, and Chrome 159 on a Mac. In Safari 27.2 only pictures and measurements.
- **Not tried:** AMD and Intel graphics, Firefox on Windows, and driving in Safari.
- **A browser that lacks something** gets the film and a sentence, not an error.
- **On a Mac it runs in Chrome,** though the site offers no download for it. The page says "for Windows and Linux" beside the download.

## 4. What it takes

### In the game

| Part | In the trial | As built |
|---|---|---|
| Physics, driver, track, display, camera | Unchanged | Unchanged |
| The car's thread | 60 changed lines in `game/session`, so that the page's loop does the steps | `Session::start_drawn`, with a test that the drive is the same as with a thread. It makes up at most 0.1 s and counts the rest as given up. No thread, so the site needs no special headers (COOP and COEP). |
| Other threads: loading, best laps, saving, recording | Loading runs at once. Saving and recording are off. | Done at once where there are no threads, in `content`, `laps` and `store`. Nothing is recorded. |
| **Ghost** | None | `game/content/ghost` drives it anew in each build, since it counts only for the same physics, car and track. The page puts it where the player's laps are. |
| **Pages** | Not looked at | `--demo`, also on a PC: a short pause page, no start page, and only settings that work. `game/check.sh demo` tries it. |
| **After a lap** | None | The page reads what the game prints anyway |
| Drawing | `gfx_web.c`, 550 lines in place of 3,900 for Vulkan | `backend/web/gfx_web.c`. No side monitors and no headset. |
| Shaders | The game's own, turned into WebGL's language by a script of 30 lines | `backend/web/shaders.py`, so there is one source. It also changes the one line for images of half size, see section 2, so the PC's stay as they are. |
| Images | Firefox refuses those of unevenness in their packing (BC5), so its surfaces were smooth | Packed as BC7, which it takes, and all of half size: `pack small` in `tools/images` |
| Window, keyboard, sound | SDL's own web version, with one flag changed | The same. Its sound runs in the page's loop, so a long image can leave a gap. |
| `backend/src/api.c` | A check for 64 bits taken out | The largest products are checked against the size of numbers there, when it is compiled |
| Clock | Works. Firefox rounds it to 1 ms. | Unchanged |
| Network | Left out | Left out |

For players on Linux and Windows, neither the pictures nor the hashes may change.

### What is left

| Step | Who |
|---|---|
| Drive it, with keyboard and gamepad | Owner |
| A plain laptop | A tester |

### Staying in step, and small

- **It is built from the commit of the website,** and `tools/website/deploy` refuses one from another commit. There is no second copy of the game's code, only of the drawing part. In the last 7 days, 39 commits touched the Vulkan one, its shaders or its headers.
- **It may stay behind.** Nothing connects it to servers or other players, so an older demo harms nobody until the next deployment, which builds it anew.
- **One check, before a release and not in `ci.sh`:** `tools/web/check` takes about 20 s. It finds what no other check can: whether page, rules and packed files fit together, and whether driving, full screen, pausing and a lost graphics card work in real browsers.
- **A limit on the size:** the build stops above 7.5 MB with Brotli.
- **The tools** (Emscripten) take 1.6 GB, in a folder of their own as for Windows.

## 5. The website

| | Now | With the demo |
|---|---|---|
| Rules for the browser (CSP) | Only our own style, script, images, film and font | On the demo's page alone also `'wasm-unsafe-eval'` in `script-src`, and `connect-src 'self'`. [The first](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/script-src) allows WebAssembly, but no script from text. Both browsers drove under exactly these rules without a complaint. Without the first, Chromium refused the program. |
| How that is set | One line for all pages | A `map` by address, as for caching. A `location` with a header of its own would lose all the others. |
| COOP and COEP | None | None |
| Packing | gzip for text, made for each visitor | Files that lie there packed with Brotli. nginx needs no module, only a header that says so. Each browser that can run the demo reads Brotli. |
| Caching | A day for images and film | The demo's files too, with a sum in their names |
| Traffic | About 5 MB for the start page | 6.7 MB for each visitor who presses the button, so 6.7 GB for 1,000 |
| Speed limit | From 2 MB of a file on | The images are one file of 5.4 MB, so its last 3.4 MB take at least 2.3 s |
| `tools/website/deploy` | Files in one folder, without folders in it | The demo's files lie in the same folder. It compares them packed, as they are sent. |
| Licences | `website/licences.txt` | `drive-licences.txt` has those of Emscripten, its C library, SDL and Rust's library. The scans in the images are CC0. |

**Another place for it** is the game's page on itch.io, which [takes games for the browser](https://itch.io/docs/creators/html5) of up to 500 MB. It would cost our server nothing. Whether it can stand there beside the download has to be looked at.

**What the page may say:** "the same physics as in the game, 1000 steps a second" is true. "Proved" isn't, as for the download. And that it is an experiment.

### Where it goes

Online like this since 2026-12-28, with the owner's go-ahead.

| Place | What is there |
|---|---|
| Top of the start page | A card with a picture from the demo and a play mark: "Drive a lap right here". The owner found a line of text too plain (2026-12-28). |
| Tracks and cars | A button "Drive it now" on the picture of the Falkenbruchring |
| `drive.html`, a page of its own | The demo: picture, start button, keys, and the download after a lap |

The start page stays small and keeps its strict rules, and posts can link to the demo itself. On phones both links are hidden.

## 6. Is it worth it?

The site's one goal is a download that somebody starts and tells us about.

- **For it:** the physics are what sets Trailbrake apart, and a film can't show them. Nobody has to trust an unsigned program first. And "drive it right here" is a better story to post than a link to a download.
- **Far more people try what runs in the browser.** Of 169 developers on itch.io who [answered a survey](https://howtomarketagame.com/2025/05/12/benchmark-itch-io-traffic/), 37% of a game's viewers played it in the browser in the median, and 7% downloaded one. They answered by choice, and most games there are small.
- **Whether they download afterwards, nobody says.** Some will have had enough after the demo.
- **Against it:** most visitors have only a keyboard at hand, and a sim is at its worst with one. Whoever slides off in the first corner may leave. And most phones are left out.
- **We would hardly see its effect.** The site counts nothing, and itch.io only sees that somebody came from it. A week with and a week without the button would be a rough answer.

The owner wanted it ready before the site opened, and it was.

## 7. Risks

| Risk | Response |
|---|---|
| It is slow on built-in graphics | A tester with a plain laptop. Low, and a smaller picture scaled up. A demo that jerks is worse than none, so it measures itself, and gives way to the film. |
| A laptop with two graphics cards uses the weak one | The page asks for the strong one, which the browser may ignore. |
| The upkeep of a second drawing part grows, with VR and new looks on their way | The demo may stay behind. If it does so for three releases, take it off. |
| A browser changes and breaks it | The check before each release. The page falls back to the film. |
| The first corner frustrates | Aids on, a ghost to follow, and one key puts the car back on the road. The owner's drive decides. |
| The sound has gaps on slow PCs | A longer queue in the browser, which is heard a little later |
| Many come at once | The files are fixed and packed, and nginx has its limits. Or it moves to itch.io. |

## 8. Decisions for the owner

| | Question | Answer |
|---|---|---|
| 1 | Do we do step 0? | Yes (2026-12-28), and it is done |
| 2 | What is in it? | The roadster, the Falkenbruchring and a ghost, no opponents (2026-12-28) |
| 3 | How large may it be? | 6.7 MB, with images of half size (2026-12-28) |
| 4 | Where? | On the website (2026-12-28) |
| 5 | Which place there? | As under "Where it goes" in section 5 |
| 6 | Do we build it? | Yes (2026-12-28), and the website opens only once it is ready |

## 9. What is measured, and what isn't

- **Measured:** the tables in section 2, that both browsers drive under the site's rules, and the sizes. The speeds are from a busy PC, so each time is rather too long than too short.
- **Read:** the versions of browsers, their share, prices and rules, from the linked pages on 2026-12-28.
- **Estimated:** all hours, all numbers of lines to come, the time until driving for a visitor, and the costs of streaming for 1,000 visitors.
- **Unknown:** a cheap laptop, AMD and Intel graphics, Firefox on Windows, driving in Safari, a gamepad, how it sounds, and a real person at the keys.
