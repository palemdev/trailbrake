# A menu with polish, and a loading animation

Status: a plan of 2026-12-29. The owner decided the five questions of section 7 on the same day. They approved the whole plan, with section 4, later that day. Step 1 is in `main` since then (838ba4cb). Steps 4 and 5 followed on the same day, after the owner had tried and approved them. None of it is released yet. The sounds of step 8 are left.

## Overview

The menu works well with every device, but it looks like a list of settings. Loading is so short on the owner's PC that it only shows as a dark flash.

1. **Loading draws the track.** Its outline fills with orange as far as the loading has come, with a dot for the car at the tip. At the end the world fades in.
2. **Another track no longer cuts to a dark screen.** The page stays where it is, and the world behind it fades out and in.
3. **The start screen shows the car, and what matters is large:** Drive, Race and Multiplayer first, then car, livery and track, then the rest.
4. **Pages move a little:** the mark of the focus glides, pages fade, and all begin at the same height. Nothing ever makes the player wait.
5. **All other pages follow the same rules:** what one mostly wants is large and first, and what one seldom wants is last and quiet.
6. **Quiet sounds** for moving, choosing and going back come last, as a step of their own.

Physics, recordings, network, `types` and the backend stay as they are.

## 1. Where things stand

Read in the code at 580a3066, and seen in ten pictures of its pages at 1280x720. `~/.cache/trailbrake/menu-polish` has these pictures and the mock-up of all pages below, `menu-pages.html`. Its lettering isn't the game's, and its times are made up.

| | Now |
|---|---|
| Start of the game | The window opens after 0.37 to 0.41 s, and the car stands there after 0.55 to 0.67 s. In between, a thin bar on a dark screen shows for about 0.1 s. |
| The bar | It stands still at 2% while the track is made, then jumps to half and fills while the graphics card gets it |
| Another track | About half a second without any sign that something happens. Then page and world are gone for about 0.1 s, with only the bar on a dark screen, and come back at once. |
| "Drive" while a car or track is on its way | It counts, but nothing on the page says so |
| Start screen | Ten rows of the same size, with "Drive" as the fourth, and seven lines of controls below. "Quit" looks as important as "Race". |
| Behind it | The view from the cockpit, half hidden by the page. The car itself shows only while "Car" or "Livery" has the focus, and the picture jumps there and back. |
| Size of the text | In a window 720 high, the start screen's text is 10% smaller than that of the settings, since the list is too long |
| Place of the pages | Each is centred by its own height, so the title jumps up and down from page to page. Only pages with tabs begin at the top. |
| Movement and sound | None. [M2-MENUS.md](M2-MENUS.md) left both out on purpose. |
| Colour | The menu's amber is the display's, which means "look here" while driving. The brand's orange `#ff8a1a` isn't in the game. |

**The times** are from the owner's logs and from three runs of today on the same PC, while other work ran on it. The two track changes were filmed at about 30 pictures a second, so 0.1 s is right to within about 0.03 s.

**On an older Windows PC,** measured on 2026-12-29 with the finished step 1: Office One, with six cores of 2018, an RTX 2070 and an SSD. From the window to the car, it takes 0.34 to 0.36 s on the Falkenbruchring, 0.48 s on the Möwenkai and 0.64 s on the Rabenkamm, without the animation's least time. So players there see the line at work. With the animation, the car came after 1.10 s in place of about 0.66 s. The first start of all had its window only after 1.18 s, in place of 0.31 s. Not known are a start right after a reboot and one from a hard disk.

**The start screen has outgrown its window.** It needed 1,064 of the 1,080 units of height. "Time of day", in `main` since later on the same day (6ded9274), adds 46. So by calculation its text now shrinks a little in a window 1080 high too, and rain may add another row.

## 2. Loading

**At the start of the game**

- **The outline of the track is there from the first image,** faint, with its name, length and corners below. The track's file is read before the window opens, so this needs no waiting.
- **The orange line shows real progress:** images read, trees placed, pieces made, pieces on the graphics card. It has a pace of its own, slows down gently where the work stands still, and never goes backwards. It may be ahead of the work by an eighth of what is left, so that it doesn't stop dead.
- **At the end** the world fades in within 0.35 s, and the outline shrinks into the card at the lower right of the start screen.
- **On a fast PC the line is too short to be seen.** So it takes at least 0.7 s at the start of the game, which makes the start about half a second longer. Any key, button or click ends it at once.

**When the player chooses another track**

- **The card at the lower right changes at once** to the new name and outline, and its line fills while the track is made. That is the half second without any sign today.
- **Then the world fades to dark, changes and fades in,** about 0.4 s in all, with the page in front of it all the time. The old picture can't stay until the new one is there, since the graphics card gives the old track back first.
- **If it takes longer than 0.6 s in the dark,** the large outline shows there too, beside the page.
- **"Drive" pressed too early** says "Drive, as soon as the Rabenkamm is there".

**As built and filmed on the owner's PC:** a track change is wholly dark for 0.2 s, and takes 0.5 s from the first darkening to the full picture. The cameras beside the track are made on the track's own thread now, or else it would have been dark for longer. After the owner's first try on 2026-12-29, where the line seemed jagged, the uploads got half of the time between two images: at 3440x1440 and 144 Hz, these come 4 to 10 ms apart all the way, after the very first one.

**Rules for both**

- Tests with `--script`, `--go`, `--fast` or `--film` have neither the least time nor the fades, so no check takes longer.
- In VR it is on the pane, as the bar is now. With three monitors it is on the middle one.
- If a track can't be loaded, the old one comes back with its notice, as now.

## 3. The start screen

| Group | Rows | Look |
|---|---|---|
| What to do | Drive, Race, Multiplayer, and the AI agent's exercise if there is one | Large |
| With what | Car, Livery, Track, Time of day, and later weather | As now |
| The rest | Laps, Car setup, Settings, Quit | Smaller and quieter |

- **The car is always in the picture,** from the front as today under "Car", with a very slow move of the camera of a few degrees. It stays there on the pages that open from the start screen, so the picture doesn't jump. Only the pages for the display, three monitors and VR show the driver's view, as now. In VR nothing moves and it stays as now, since a camera that moves by itself makes people ill.
- **A card at the lower right** has the track's outline, name, length and corners, and the player's best lap with this car.
- **The controls leave this page.** They stay in the pause and in the settings. Until somebody has driven for the first time, the card shows them in place of the track, so that a new player still sees them.
- **The game's sign** stands beside the title, drawn from the same shapes as the icon.
- **The brand's orange** takes the place of the amber in the menu only. The display keeps its amber.

## 4. The other pages

Everything that is on a page now stays in reach, and nothing gets a new name. They get the three kinds of rows from the start screen, and one card at the lower right, which has either the track or the controls.

| Page | What changes |
|---|---|
| Race | "Start the race" and "Start a race weekend" are large. Then come opponents, laps, strength, place and rules, and "Watch a race" last. The card has the track. |
| Race weekend | Practice, qualifying and race are large, and each says how it stands, such as "Over", "Best lap 1:55.67" or "You start 3rd". The last part's result is below, with the player's own line in orange. How many laps and opponents there are moves into the line of help for the race. |
| Results | The player's own line is orange. "Race again" is large. |
| Pause, in all its kinds | "Continue" is large. Then what one does with the car, then laps, setup and settings, and "Start screen" and "Quit" last. The controls move to the card, so the page gets shorter and its text stays large. |
| Laps | The card has the track, and the ghost's time is orange |
| Multiplayer | The official servers are large, each with a map of its track, and icons for the time of day and the drivers. Since 2027-01-01 all others, joining by address and broadcasting are on pages of their own. There is no card, since the server has its own car and track. |
| Questions, such as "Quit Trailbrake?" | They stay in the middle, over a darker picture. The harmless answer is large and first, as it is first now. |
| Settings, car setup, steering wheel, monitors, VR, display | The same rows in the same order. Only colour, height and movement change. |

## 5. Movement and sound

| What | How | Time |
|---|---|---|
| Focus | The mark glides to the next row | 0.08 s |
| Another page | The new one fades in and comes 12 units from the side, back from the other side | 0.12 s |
| Switches, sliders, tabs | The knob and the line below the tab glide | 0.08 s |
| Darkness behind a page | Fades in place of switching | 0.12 s |
| Back to the car | **At once, without a fade,** since the car drives from that moment | 0 |

- **As built:** between two pages in the same corner the panel stays solid and grows or shrinks to its new size, and only what is on it fades. Otherwise the world would flash through. A script's drive, `--go`, a film and a picture have no movement, and a slider that the mouse holds follows it at once.
- **A press always counts at once.** Movement is only in the drawing. What the pointer hits goes by where things come to rest, as now.
- **All pages at the side begin at the same height,** as those with tabs do. So the title stays where it is.
- **Sounds:** three short, soft tones made by the game itself, like the one for flags. "Menu" gets its own slider under Settings, Sound. In a drive nothing changes.
- **A risk of the sounds:** at the beginning of a pause, up to 0.25 s of sound are queued ahead. A tone that comes so late feels broken. So this step begins by measuring the delay, and is left out if it can't be brought below about 0.05 s.

## 6. How it is built

`game/src` has 9,579 of the 10,000 lines that `tools/check_packages.py` allows. So nearly everything goes into other packages, where it can be tested without a window.

| Where | Change |
|---|---|
| `game/curtain`, new | From the share, the time, the outline, the track's facts and the last page, it makes the rectangles of the loading screen. It also has the rules for least times and fades. |
| `game/canvas`: `map.rs` | Draws a part of the line, and in more than one size |
| `game/content`: `files.rs` | Tells how far a track is, and its outline as soon as the file is read |
| `game/src/loading.rs`, `play.rs` | Ask `curtain` what to draw, and keep the last page's rectangles while the track changes |
| `game/menu`: `motion.rs`, new; `page.rs`, `layout.rs`, `drawing.rs` | Movement; large and quiet rows; a large row that says how it stands; a line in orange; a card; one height for all pages |
| `game/src/screens/`, `game.rs` | The new order and the cards, and the slow camera |
| `game/audio`: `tone.rs`, and `game/settings` | The three tones and their volume |
| `game/check/common.sh` | One table of the start screen's rows. Fourteen parts press keys or places in the menu today, and those that count rows from "Drive" would need new numbers with each new row. |

**Other branches at the same places:** `practice-goals` changes `start.rs` and `pause.rs`, `weekend-servers` may change the pages for races, and part 2 of [DISPLAY.md](DISPLAY.md) will change `game/menu`. `day-night`, which this plan was to wait for, is in `main` since 2026-12-29.

**Checks,** each with the mistake that it finds:

| Mistake | Found by |
|---|---|
| The line goes back, stands still at the end or never ends | Unit test in `game/curtain` with uneven, missing and broken shares |
| A press during a movement hits the wrong row, or is lost | The pointing tests of `game/menu`, run in the middle of a movement too |
| Something leaves the window or covers something else | The tests for that in `game/menu` and `game/curtain`, in all their windows |
| At rest a page looks different from what was agreed | `game/menu/lab` draws all kinds once more, for a person to look at |
| A page takes too long to draw | The lab's limit of 0.3 ms, as now |
| A press at the wrong moment while the track changes | The part `tracks` of `game/check.sh`, which does that already |
| The start gets slower without anybody noticing | The line "car after ... ms" in the game's report, compared before and after. No new check. |

I expect less than 5 s more in `ci.sh` and `game/check.sh` together, which is to be measured.

## 7. Decisions

By the owner, on 2026-12-29:

| | Decided | Not taken |
|---|---|---|
| 1. The animation at the start of the game | At least 0.7 s, and any press ends it | Never longer than the loading itself |
| 2. Controls on the start screen | Only until somebody has driven once | Always, in smaller rows |
| 3. Behind the start screen | Always the car from the front, moving slowly, but not in VR | The cockpit, and the car only under "Car" and "Livery" |
| 4. Colour of the menu | The brand's orange `#ff8a1a` | The display's amber |
| 5. Sounds of the menu | Last. They are left out if they come too late. | Together with the movement |

They saw section 4 with the mock-up afterwards and approved it as it is.

## 8. Steps

One agent, on the branch `menu-polish`. The times are an agent's estimates, mostly for builds and checks. The owner's drives come on top.

| Step | Work | Done when | About |
|---|---|---|---|
| 1. Loading, **in `main`** | Measuring on Office One, then section 2 with a first card | Its tests pass, and a film of a track change has no dark flash with the page gone | 40 min |
| 2. **First test version,** "Trailbrake Test Menu" | `tools/install-test Menu` | The owner has started it and changed tracks a few times | |
| 3. Merge | Review, `tools/full-checks` | In `main`, after the owner's yes | 25 min |
| 4. Start screen and the other pages, **in `main`** | Sections 3 and 4 | Their tests pass, also with one more row for the weather | 45 min |
| 5. Movement, **in `main`** | Section 5 without sound | Its tests pass, and a page takes less than 0.3 ms | 30 min |
| 6. **Second test version** | The same name | The owner has used it with gamepad, keys and mouse, and once in the Quest 3 | |
| 7. Merge | As step 3, with `NEWS.md` | In `main`, after the owner's yes | 25 min |
| 8. Sounds | Measuring the delay, then the tones | The owner likes them, or they are left out | 25 min |

## 9. Out

- **New pages, other names or another order of the settings.** This is about how the menu looks and feels.
- **Pictures or film as a background, and music.** The car on the track looks better than any picture, and costs no download.
- **A switch against movement.** It is short and small. If a tester asks for one, it is one more setting.
- **An empty window while a VR headset is looked for,** which by the code can last up to 10 s. Nothing can be drawn there before the graphics card is ready, so it needs a change in the backend.
- **The browser demo's own bar** on the website. Inside the demo, the new loading screen shows by itself.

Once the controls have left the start screen, the text on itch.io that says they are there needs a change, which needs the owner's go-ahead.
