# Radar: the cars around the player

Status: the owner approved it on 2026-12-26. It is built, see section 7, and the owner approved the merge on the same day, after the test version. The proofs and `ci.sh` passed on the Linux PC on 2026-12-26.

## Overview

A see-through disc in the middle of the screen, above the road, shows the player's car from above and the cars close to it. It fades in when a car comes near and out when all are gone.

1. **Its rim warns, and its middle shows.** The rim turns red on the side where a car is beside the player, and amber at the bottom when one is behind. One notices that without looking at it.
2. **The arcs take the place of the amber arrows.** Those come back if the player switches the radar off.
3. **All the data exists already.** The other cars come with every reading, in races against the computer and on a server. Physics, network and backend stay as they are.
4. **What is new are pictures:** arcs and cars with round corners, beside the letters.

## 1. Where things stand

Read in the code at e558d0c.

| | Now |
|---|---|
| Car beside the player | An arrow at that side, if its middle is within 4.5 m along the car and 6 m across (`game/src/standings.rs`). Only in a race. |
| Car behind | The gap in seconds, and dots on the map of the whole track. Only in a race. |
| Free driving on a server | Names above the cars that are in the picture, and nothing about the others |
| Other cars' data | `OtherCar`: number, place and heading from the same tick as the player's, and how solid it is drawn |
| Drawing | Rectangles that can't be turned, with a colour or a part of the image of the letters. That image is made at the start: 2048 by 1308 pixels, 10.7 MB, in 21 ms on this Mac. |
| The track | Two stretches of the Falkenbruchring are never closer than about 44 m, so no car from another part of the track can show up |

## 2. What the player sees

In units of the design, which are pixels in a window 1080 high.

| | |
|---|---|
| Place | In the middle, from 100 to 400 down: below the starting lights and above the horizon. The player can move it and change its size: see [DISPLAY.md](DISPLAY.md), section 3. |
| Disc | Radius 150 for 13 m, without an edge, and slightly darker within 0.57 of that. Both are faint, but dark enough for white cars in front of a bright sky. |
| Cars | White, with round corners, as large as they are: 46 by 20. The player's is in the centre and points up. The others turn with their heading. They fade between 8.8 and 10.8 m, so that none reaches over the edge. |
| Red, left or right | A quarter of the rim, 10 thick, with a faint field inside it. It is full while a car is beside the player, by the measure of today's arrows, and grows from 9 m behind on. A car exactly behind lights neither side. |
| Amber, at the bottom | The same for the nearest car in the quarter behind. It grows from 25 m to 8 m, so it warns before the car itself is on the disc. |
| Ahead | No arc, since one sees that car |
| Coming and going | The whole radar is as solid as its strongest arc or car, so there is none without a car |
| Switch | "Radar" under Settings, Display, On the screen. On at first. |

How it gets on with the rest of the display:

| With | Rule |
|---|---|
| A notice | It lies over the front edge of the disc. Even three lines below the starting lights end above the player's car. |
| "Engine stalled" | Moves below the radar while there is one |
| Windows about as wide as high, or narrower | The disc shrinks, so that it stays between the panels and above the notice |
| Names above cars, on a server | They stay below the radar, which is see-through |

**Different from the owner's picture:** the disc is smaller, 28% of the window's height instead of 46%, since a larger one would reach over the road here. It is also a little darker.

**Out:** moving and resizing it with the mouse, a sound or a voice, distances in numbers, the edges of the track, the ghost, and mirrors. A mirror came later, and the radar is smaller below it: [MIRROR.md](MIRROR.md).

These sizes and distances are starting values. The first test version decides.

## 3. How it is built

- **New pictures in the image of the letters:** a quarter of the disc, the rim and the field for a side and for behind, and the car in 33 directions over a quarter of a turn. All are drawn for a radius of 150 and of 300, and mirrored for the rest. That adds 5.5 MB of graphics memory and 3 ms at the start.
- **Cars turn in steps of 2.8°.** The end of a car then moves by 1.1 units, which should look smooth.
- **`hud` gets plain data,** as for the names above the cars, and doesn't know where it comes from.
- **Arcs and arrows go by one sum,** which uses only the heading of the player's car. So leaning or rolling over doesn't swap the sides.

| File | Change |
|---|---|
| `game/canvas/src/all/sheet.rs`, `drawing.rs` | The new pictures, and drawing one mirrored |
| `game/hud/src/all/radar.rs`, new | `Radar`: the cars, each with metres ahead and to the left, turn and how solid, and the strength of the three arcs. Draws it. |
| `game/hud/src/all.rs`, `race_view.rs`, `messages.rs` | `Hud::set_radar`; no arrows while the radar is on; "Engine stalled" below it |
| `game/src/nearby.rs`, new | From the player's snapshot and the others to `Radar` |
| `game/src/standings.rs` | The arrows use the sum in `nearby.rs` |
| `game/src/painter.rs`, `game/src/game.rs` | Hand it over in each frame, and apply the setting |
| `game/settings/src/all/table.rs` | `Setting::Radar`, last on its page, `radar = on` in the file |

What happens in special cases:

| Case | Result |
|---|---|
| Driving alone, time trial, watching a lap | No radar |
| Free driving on a server | It works as in a race |
| Contact is off, or a car was just put back | As see-through on the radar as in the picture, and its arcs too |
| The server is silent for 300 ms | The cars and arcs fade out, as in the picture |
| Watching somebody else on a server | The cars around that one |
| Pause | It stands still with the rest of the display |
| A car on a bridge above | Left out, from 4 m of height on |
| A place that isn't a number | That car is left out |

## 4. Steps

One agent, on a branch of its own. Each step ends with `tools/macos/check`.

| Step | Work | Done when |
|---|---|---|
| 1. Pictures and disc | `game/canvas`, `game/hud` | Tests: each car is where it belongs and turned the right way; each arc lights on its side; nothing leaves the disc; the rules with the rest of the display hold in every window size; broken numbers draw nothing |
| 2. In the game | `game/src`, `game/settings` | Tests: left and right with the car turned round, on a slope and on its roof; arcs grow evenly and never flicker at a limit; arrows only with the radar off; the switch is saved. Pictures of a race with 11 opponents from all four cameras, drawn without a window, compared with the owner's picture. |
| 3. **Test version** | Installed as the app on the owner's Mac | The owner has driven with it |
| 4. Finish | Sizes and distances as the owner wants them; `CONVENTIONS.md` if needed, `M4-OPPONENTS.md`, `NEWS.md` | Merged |

**To try in step 3:** a race from the middle of the grid, in the cockpit. Let somebody past, and defend. Do the arcs come early enough? Does the disc hide anything in the road ahead, above all uphill and with the camera from above? Are the white cars easy to see in front of the sky?

## 5. What to know before

- **The test version can't join the owner's server.** Game and server need the same version, and any new commit is another one. Racing the computer is enough for step 3. `game/online.py` tries the game with a server on the Mac itself.
- **It should go out together with the opponents on the server,** which are being built on `server-opponents`. Each release locks players out until the server is updated, so one is better than two. That branch changes none of the files above. It has been in `main` since 2026-12-26, and this one is based on it.
- **Needed the Linux PC,** and done on 2026-12-26, as for M3 to M5: `ci.sh` and the proofs, here for `canvas`, `hud`, `settings` and `game`, and `menu`, which uses `canvas`. `tools/looks` shows no change, since none of its pictures has both the display and other cars.

## 6. Decisions

None are open. Taken from the owner's picture on 2026-12-26: a round see-through radar in the middle above the road, white cars, and red and amber arcs. That the arcs replace the arrows follows from it, since both would say the same.

## 7. What came out

On 2026-12-26, on the Mac, with stock Rust:

- **Pictures:** the image of the letters grew from 2048 by 1308 to 2048 by 1980 pixels, which is 16.2 instead of 10.7 MB, and takes 24 instead of 21 ms at the start.
- **In a race** against 11 opponents, looked at off the screen from all four cameras, it looks like the owner's picture. White cars are easy to see in front of the sky, the stands and the road.
- **From above,** the disc lies over the road ahead of the car. It is see-through, but the owner has to say whether it disturbs.
- **The arrows** now go by the same sum as the radar, only by where the car points on the ground. Before, a car on its side or roof mixed up left and right.
- **A ghost's gap** never meets the radar, since there is no ghost in a race or on a server.
