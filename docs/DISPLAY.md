# The display as the player wants it: size, parts and places

Status: a plan of 2026-12-28. The owner asked for it and has decided the questions of section 6 on the same day. Part 1 is in `main` since 2026-12-29, after the owner's drive and yes. Part 2 follows on the same day, after the owner's test and yes.

## Overview

The display is what lies over the picture while one drives: times, map, gauges, radar, mirror, flags and messages. Today some of it can be switched off, and nothing can be moved or made larger outside VR.

1. **Part 1: a size for all of it, and a switch for each part that has none.** They get a page of their own, "On the screen", under Settings, Display.
2. **Part 2: a page on which the player puts seven parts where they want them,** each with a size of its own: the times, the list on a server, the map, the tyres, speed with gear, the radar and the mirror. They pull them with the mouse, or use sliders.
3. **The same page works in VR,** with places of its own there. That is what the owner wanted for the map, the times and the gauges ([VR.md](VR.md), section 9).
4. **What the driver must not miss stays where it is and on top:** flags, notices, starting lights and "Engine stalled".
5. **As the game comes, not a pixel changes.**

Physics, network, recordings, `types` and the backend stay as they are.

## 1. Where things stand

Read in the code at 7ad5776d.

| | Now |
|---|---|
| Size | `scale_of` in `game/hud/src/all.rs`: the window's height over 1080, and less in a window so narrow that the two panels at the bottom would meet |
| Places | Each part works out its own from the window's edge. Those in the middle assume that the left and the right are taken as wide as the lap times. |
| Never over each other | Unit tests make sure of it, for ten windows from 0x0 to 16384x16384 and for some usual ones |
| Switches | Radar, mirror, frame rate, attempts, the wheel's force. "Gauges in the cockpit" hides both lower panels, but only in a car with a display of its own. |
| No switch | Map, times and places, gap to the ghost, list on a server, and each lower panel by itself |
| VR | The same display on a pane of 1920x1080, which has a size, a distance and a height as a whole |
| Three monitors | All of it is on the middle one |
| Viewers of a race | Graphics of their own with a switch each, in `game/caption`. This plan leaves them alone. |

## 2. Part 1: size and switches

**The page "On the screen"** opens from Settings, Display, and leaves the display in sight, as the page for VR does. Each change counts at once.

| Entry | | At first |
|---|---|---|
| Size | 60 to 125% | 100% |
| Times and places | New switch | On |
| Gap to the ghost | New switch, with the time of each sector | On |
| Map | New switch | On |
| Speed, gear and pedals | New switch | On |
| Tyres and load | New switch | On |
| List on a server | New switch | On |
| Attempts, radar, mirror, frame rate, the wheel's force, gauges in the cockpit | They move here from Display | As now |

- **125% is the most that always fits.** In a window 1080 high, a full list on a server ends 642 down, and the panel below it is 212 high with its margin. With 8 between them that is 862, and 1080 / 862 = 1.25. More would need a shorter list.
- **A narrow window still makes it smaller,** so that the two halves never meet, whatever the player has set.
- **A window that is nearly square grows less.** A notice needs 1188 units between the times and the map. Without them it would be below both, and reach the gauges. So 1024x768 gets about 121% at most.
- **The size doesn't count in VR,** which has its own for the whole pane.
- **While one watches a lap, it is 100% at most.** The bar for that is 1000 wide in the middle, and the panels beside it would reach under it from about 115% on.
- **"Times and places" has a race's points and penalties too,** since they are in the same panel. The flags for them stay.
- **A part that is off leaves its place empty.** Nothing else moves up, so everything stays where the player knows it.
- **Always there:** flags, notices, starting lights, "Engine stalled", "Others can't touch you", and the times of an exercise, which is about nothing else.
- **"Gauges in the cockpit" stays as it is.** A lower panel shows if its own switch is on and that setting allows it.
- **In the file all of this is in `[display]`,** and what is there keeps its name. So nobody loses a setting.

**To look at in the test version:** at 125% the radar without a mirror ends 500 down of 1080, close to the horizon. If it is in the way, it stops growing at 400.

## 3. Part 2: places

**The page "Arrange the display"** opens from "On the screen". It is at the bottom in the middle, between the lower panels and below the radar, so at first it covers none of the seven parts.

| Entry | |
|---|---|
| Part | Times and places, list on a server, map, tyres and load, speed and gear, radar, mirror |
| Left to right | 0 to 100%, in steps of 0.5 |
| Up and down | The same |
| Size | 60 to 150% of the display's own |
| Back to its place | This part |
| All as they were | All seven |

- **A place is a share of the free room.** 0% is at the left margin, 100% at the right one, and 50% exactly in the middle. So no part can leave the window, and a layout fits any window, also after a change of the monitor.
- **A part that was never moved has no place in the file** and goes by today's rules. That is why nothing changes for whoever doesn't use the page. The sliders begin where the part is.
- **Each part has a frame on this page, and the chosen one an orange frame.** Parts that have nothing to show just then, such as the list when driving alone, show their name in a frame of their full size. The radar shows some made-up cars. Frames and the chosen part are drawn over the page, so that one can also move something behind it.
- **Parts may cover each other.** The page then says which, such as "The map covers the times." Refusing it would be worse, since one often has to pass over a part to get to the other side.
- **Fixed parts are drawn last,** so nothing of the player's covers a flag, a notice or the lights. The mirror's picture lies below the display, so any part can cover that. The page says so too.
- **Growing parts stay inside.** The list gets longer with each player, so at the bottom it grows upwards. The times count with the strip for a finished lap below them, so that they don't jump when it comes.
- **Two layouts are kept:** one for the window and one for VR. The page changes the one that is in use.

### With the mouse

- **Press on a part, pull it, let go.** The press chooses it, and the sliders follow. A right click puts it back to its place, as it gives a slider its default.
- **It snaps** to the margins and to the middle, within 8 units of the design. Else it goes where the pointer goes, to a tenth of a percent.
- **Which part a press means:** the chosen one first, since it is on top, then the page, then the smallest part there.
- **If the window loses the focus meanwhile,** the part stays where it was last.
- **In VR** the headset shows no pointer yet, so sliders are the way there. Whoever looks at the window can pull parts in its picture.

### The radar and the mirror

Today the middle of the window is arranged around these two. Whoever moves one frees its usual place.

| | At its usual place, as now | Moved |
|---|---|---|
| Mirror | Hidden while the lights, the gap to the ghost or an exercise are there. Smaller between the panels in a narrow window, or not there at all. | Always shown while there are other cars. Its size is its own, and less only where the window is too narrow for it. |
| Radar | Below the mirror, and smaller with it | As large as without a mirror |
| Radar, if only the mirror has moved | | Moves up and grows, as without a mirror |
| Notices and flags | Below the mirror, over the front edge of the radar, and with three lines at most while cars are near | Go by what is still at its usual place |
| "Engine stalled" | Below both | The same |
| Names above cars | Left out where the mirror is | The same, wherever the mirror is |

- **A larger mirror costs the graphics card more,** since it has more pixels. At 150% of a display at 125% it is 975 wide instead of 520. Measured on 2026-12-29 by `--measure` on an RTX 3080, in the view `mirror` at 1920x1080: 1.60 ms for the whole image instead of 1.46 ms, in two pairs of runs.

**In VR** the parts stay on the one pane. Whoever wants them further apart makes the pane larger and the parts smaller. Their text then has fewer pixels, so the test has to show whether it can still be read. A pane for each part, such as a map on the dashboard, would need a change in the backend and is left out.

## 4. How it is built

| File | Part | Change |
|---|---|---|
| `game/settings/src/all/table.rs`, `sheet.rs` | 1 | Seven settings, a `Tab` whose section in the file is `display`, and the button for its page |
| `game/hud/src/all.rs` | 1 | `Hud::set_size`, and `Hud::set_parts` with what is shown |
| `game/src/screens/display.rs`, new | 1 | The page "On the screen". Its items are `screen_items` in `game/settings`. |
| `game/pages`, a new file | 2 | What is on the page "Arrange the display", what an answer changes, and what the mouse holds, with their tests |
| `game/src/screens.rs`, `game.rs`, `painter.rs` | 1, 2 | Opening the pages, `shows_display` for them, and handing over what is set. `Screen::grabs` gives the mouse to the page "Arrange the display" before the menu gets it, as for the steering wheel's page. |
| `game/menu/src/all/page.rs`, `layout.rs`, `navigation.rs` | 1, 2 | `Place::Low`, at the bottom and 860 wide, is there since part 1. Part 2 adds whether the pointer is over the page. |
| `game/hud/src/all/places.rs`, new | 2 | `Part`, `Spot` (across, down, size), `Layout`, the one function that says where a part is, and which part is at a point |
| `laps.rs`, `race_view.rs`, `practice.rs`, `table.rs`, `map.rs`, `gauges.rs` in `game/hud` | 2 | Each gets its `Grid` and no longer works it out |
| `mirror.rs`, `radar.rs`, `all.rs` in `game/hud` | 2 | Both also at a place of their own, and the rules above for what is around them. `Hud::mirror` still says where the picture goes, so `view` and the backend stay as they are. |
| `game/settings/src/all/values.rs`, `file.rs` | 2 | Both layouts beside the controls, in sections `[places]` and `[places_in_vr]`, such as `map = 100, 5.5, 120` |

`settings` may not use `hud`, so it keeps plain numbers and `Game::apply` turns them into a `Layout`, as with the unit of speed.

| Special case | Result |
|---|---|
| A wrong number in the file | That part has its usual place, and the notice names the line |
| An older version of the game reads the file | It keeps the lines that it doesn't know, as always |
| The demo in a browser | It has both pages, without what the demo leaves out already |
| Watching another drive's car, or a lap | The player's own layout |
| Car changed | The layout stays. It belongs to the player and not to the car. |

## 5. Steps

One agent, on the branch `display-layout`. The times are an agent's estimates, mostly for builds and checks.

| Step | Work | Done when | About |
|---|---|---|---|
| 1. Size and switches | Part 1 | The tests below pass | 30 min |
| 2. **First test version** | `tools/install-test` | The owner has driven with 125%, with 60% and with parts switched off | |
| 3. Merge part 1 | Review, `tools/full-checks`, `NEWS.md` | In `main`, after the owner's yes | 20 min |
| 4. Each part gets its grid | `game/hud` only | The rectangles are the same as before, to the last bit | 20 min |
| 5. Places, file and page, with sliders | Part 2 without radar and mirror | Their tests below pass | 40 min |
| 6. Radar and mirror | The rules of section 3 | Their tests below pass, and the larger mirror is measured | 30 min |
| 7. The mouse | Pulling, snapping, right click | Its test below passes | 30 min |
| 8. **Second test version** | `tools/install-test` | The owner has moved the map, the times, the gauges, the radar and the mirror, with the mouse in the window and with sliders in the Quest 3 | |
| 9. Merge part 2 | As step 3, and `VR.md`, `RADAR.md`, `MIRROR.md` and `CONVENTIONS.md` where they speak of places | In `main`, after the owner's yes | 20 min |

**Checks,** each with the mistake that it finds:

| Mistake | Found by |
|---|---|
| At another size, parts cover each other or leave the window | The tests in `game/hud` for that, run at 60 and 125% too |
| A switch hides the wrong part, or a flag with it | New unit test: with all switches off, only what is always there is left |
| A layout puts a part outside the window, or a broken number gets through | New unit test: the corners and some broken numbers, in all ten windows |
| Something of the player's covers a flag, a notice or the lights | New unit test: they come last in the list |
| A moved mirror or radar leaves a hole, or a notice still makes room for it | New unit test: with one of them, both or none moved, the rest is where section 3 says |
| The mirror's picture and its frame come apart | The test for that in `game/hud`, with a moved mirror too |
| A pulled part jumps, sticks to the pointer or goes to the page behind | New unit test in `game/pages`: press, pull, let go, and lose the focus, also with three monitors |
| Step 4 moves something | A comparison with `main` once, by the lab of `game/hud`. It isn't kept. |
| A place isn't saved, or a wrong one costs the player other settings | The tests of the file in `game/settings` |
| The pages or the mouse don't reach the game | Some presses and one pull more in the part `settings` of `game/check.sh`, in runs that are there already |

Together they should add less than 10 s, which is to be measured.

## 6. Decisions

By the owner, on 2026-12-28:

| | Decided | Not taken |
|---|---|---|
| 1. How freely? | Any place | Eight places at the edges, where parts line up by themselves |
| 2. Which parts can move? | All seven, with the radar and the mirror from the start | Those two later |
| 3. The mouse | Parts are pulled with it from the start. The sliders stay for all other devices. | Sliders alone at first |
| 4. How many layouts? | One for the window and one for VR | One for both |

**Out:** colours, other typefaces, several layouts to choose from, a layout for each car, parts from other people, the size of the pages, and the graphics for viewers.

## 7. Since then

**The ping on a server** is the eighth part, asked for on Discord and decided by the owner on 2027-01-02. It is off at first. Its usual place is above the map, beside the frame rate, and it moves and grows as the others do. Driving alone and broadcasting show none. [M5-MULTIPLAYER.md](M5-MULTIPLAYER.md) says under "Time" how it is measured.

## 8. What to know before

- **The room in `game/src` came with race weekends,** so part 1 is on top of `main` without `practice-goals`. That branch still changes `game/hud/src/all/practice.rs`, which step 4 needs. `tools/check_packages.py` refuses more than 10,000 lines in `game/src`, and with part 1 it has about 9,510.
- **The page of part 2 goes into `game/pages`** for the same reason. Only what opens it is in `game/src`.
- **Read the code again first,** if `main` has moved on.
- **`tools/looks` should show no change** in either part. If it does, something has moved that shouldn't.
