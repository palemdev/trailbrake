# M2: time trial, ghosts and replays

Status: reviewed, and decided by the owner on 2026-12-23 (section 8). Built: steps 1 to 8. The owner accepted M2 on 2026-12-24.

## Overview

Every drive on a track becomes a time trial. The car starts 250 m before the line, so that the first lap already counts. The best laps stay on disk, a see-through car drives the best one beside the player, and the display shows the gap to it at every moment. The player can watch any lap that was kept, and the drive they are on.

1. **Ghosts and replays are the car's path, not its inputs.** Fifty times a second the game notes where the car is and what display and sound need. That survives every change of the physics. Today's recordings of inputs stay as they are, for reports and tests.
2. **One format and one reader.** A ghost, a kept lap and a drive that is watched are the same thing.
3. **The ghost follows from the lap's clock alone,** so pauses and dropped ticks need no code for it.

## 1. Where things stand

Checked in the code at 6a24a97, and measured with `sim/replay/tool` and `simlab/lap`.

| | Now |
|---|---|
| Laps | `sim/timing` knows out-laps, sectors, valid and invalid laps. Its clock is proved to keep to a table of rules. |
| Gap and sector times | `Timer::details` works them out against the best lap of the run. Nothing shows them. |
| Best lap | Forgotten when the game ends, and when F5 brings another car |
| The end of a lap | The game only sees that `LapTimes::last` changed. Two equal times in a row look like none, and a lap that cut across the infield ends without a word. |
| Recordings | Inputs, format 3, 3.3 to 4.6 kB/s. 213 s play back in 0.69 s, to the same bits. |
| After an update | Another format or other fields in the state are refused: three of the six recordings in the owner's folder. If only a number in the physics changed, the recording drives off somewhere else, and only the hashes notice. |
| `simlab hashes` | Drives on planes only, with the car that we ship. A change of kerbs or walls doesn't show. |
| See-through meshes | None. `mesh.frag` always writes an alpha of 1. |

**The start costs the first lap 2.8 s.** The test driver, from rest at several places:

| Before the line | Wait until the lap begins | Speed at the line | First lap slower than the second by |
|---|---|---|---|
| 40 m (now) | 4.5 s | 71 km/h | 2.75 s |
| **250 m** | **11.2 s** | **142 km/h** | **0.16 s** |
| 300 m | 12.1 s | 146 km/h | 0.004 s |

At 300 m the car would stand in the middle of corner 14. At 250 m it stands on the short straight between the last two corners.

**A path is small and exact.** Measured in step 1 on the owner's three recordings of format 3, with kerbs, grass, walls and stops, tick by tick:

| | 50 samples a second | Limit |
|---|---|---|
| Place, at worst | 0.14 mm | 1 mm |
| Turn, at worst | 0.09 mrad | 0.3 mrad. At 25 samples a second it is 1.6 mrad. |
| Size | 3.5 kB/s: 0.4 MB a lap, 13 MB an hour | |
| Opening a drive of 213 s | 5 ms | |
| Going to another second | 18 µs | |

So 50 a second it stays. The tyres' new numbers will add to the size.

## 2. In and out

**In:** kept laps and best sectors, the ghost, gap and sector times on the display, the run-up, the list of laps, watching a lap or the present drive with pause, seeking and slow motion, a camera beside the track, and recording format 4.

**Out:** saving whole drives, sharing and online tables, medals, several ghosts, ghosts of other cars, films, playing backwards, and rewinding while driving. A lap file from somebody else in the folder counts as the player's own.

## 3. Design

### The run

| State | Clock | Ghost | Gap | Leaves when |
|---|---|---|---|---|
| Run-up, after the start or a reset | None | None | None | Over the line forward: a lap |
| Lap, valid | Runs | Where it was after the same time | Shown | Over the line: a lap ends and the next begins. Off the track, or a hard hit against a wall: invalid |
| Lap, invalid | Grey | The same | Grey | Over the line: shown as the last lap, never kept |
| Lap without a time: it jumped across the infield, or went back over the line | Grey | The same | None | Over the line forward: a lap. This one leaves no trace. |
| Out-lap, after a recovery, a fault, or another car or setup | None | None | None | Over the line forward: a lap |
| Faulted, after three faults in ten seconds | Stands | None | None | Reset only |

There is no mode to choose. These are today's rules, and only the start moves. A reset leads to the run-up from every state. A lap that begins right after an invalid one counts, also if cutting the last corner made it faster: the player would only cheat themselves.

### What makes two laps comparable

A lap has `Rules`: its weather and three numbers. All have to be equal, or its time isn't compared.

| Number | What it is |
|---|---|
| `sim::PHYSICS` | A digest of reference drives, from when the driving last changed. The drives have a car and an oval of their own, and go over kerbs, into a wall and through the lap clock, besides two on a slippery slope, with and without aids. |
| Car | A digest of the car file without comments and blanks, before any setup. For a dry lap without `[rain_tyre]`. |
| Track | The same, without `name`, `start`, `[stands]` and `[trees]`, and for a dry lap without `[water]` |

- **The wet has a physics number of its own,** `sim::WET_PHYSICS`, from drives in the damp and in the rain (`wet.txt`). After a change that only the wet notices, `physics wet` writes it, and the best laps of the dry stay.
- **Nobody can forget it.** `ci.sh` runs the reference drives, `simlab/physics`, and fails if they differ from its `drives.txt`. Whoever changed them then says which it is: `physics rounding` or `physics rules`, and `PHYSICS` stays, or `physics driving`, and it becomes the new digest. `physics rules` is for which laps count, and leaves the best times from before as they are. Two branches can't take the same number for different physics, as they could with a count.
- **Aids, automatic shifting and the setup don't split the table**. Each lap says what it was driven with. An aid counts if it was on in any tick of the lap. ABS and TC gain a clean driver 0.02 s a lap in simulation.
- **After an update** that changes one of the numbers, the table starts empty. The laps before it stay on disk and in the list, marked as of an earlier version.

### Which laps are kept

- **For each car, track and rules:** the 10 quickest valid laps, those with the best time in a sector, and the lap that the player picked. That is about 6 MB. Laps of other rules are only deleted by hand.
- **Best sectors** come from these laps, so no second file can disagree. The list shows their sum.

| A lap is | Then |
|---|---|
| Finished, and valid | If it belongs to those above, it counts at once for table, ghost and display, and goes to the store. A lap with a break in its path is shown but not kept. |
| Being saved | Quitting stops the session first, takes its last notes, and then waits for the store, up to 5 s. |
| Saved | Only now are laps deleted that no longer belong to those above. Only laps that are on the disk themselves can push one out, and only files that this run has listed go. If the folder couldn't be listed in full, or the picked lap isn't known, none do. |
| Not saved, such as on a full disk | A notice, once. The lap counts until the game ends, and nothing is deleted for it. |
| Refused because the store is busy | It is tried again in each frame, as is every other request. |

### The ghost

| Source | When | Gap |
|---|---|---|
| None | No lap yet, or the list is still being read | None |
| Best | Unless the player picked one. A new best lap is the next one's ghost from memory. | Yes |
| Picked, in the list | Until the player goes back to the best or deletes it, so also after a new best | Yes |
| Earlier version | No lap of today's rules yet: the quickest of the newest earlier ones of this car, if the track's number is the same | None, since the times don't compare |

- **It is chosen as a lap begins, and holds to the line,** for ghost, gap and sectors alike. A switch hides the ghost, and the gap stays. A file that arrives later, a pick or another car counts from the next lap on. If its path can't be read, the next best lap takes its place.
- Its place is that of its lap at the player's lap time, `ticks - 1 + share` and never below 0, so it is as smooth as the player's car.
- It fades out as it comes nearer than 12 m to the player's car and is gone below 4 m, since both begin at the same place. It also fades within 6 m of the camera. After its lap it rolls on and fades within a second. It has the player's meshes, and no shadow, sound or collisions.

### The path

A new crate `sim/trace` knows only `types`, `math`, `text` and `codec`.

- **Notes.** The car's thread writes what happens into a buffer, in order: samples, finished laps with their ticks, sectors, validity and aids, and changes of the car. `Session::take_notes` swaps it for an empty one, once a frame, and `stop` returns the rest. `read` stays as it is, since the game calls it several times a frame. So a lap can't be missed, or filed under the car that came after it. The buffer holds 10 s and never grows. If it runs full, the path has a break there.
- **Samples** are taken every 20th tick, and also where a lap or a sector begins, and before and after a jump, a hit, or a jolt such as the suspension at its stop. Each holds the `Snapshot`, the lap's state and whether shifting is automatic.
- **Blocks.** At most a second of samples, one channel after the other: the first number, then differences in the codec's short numbers. A block ends with the sample that begins the next one, and one also begins at the line and after a jump. So a lap is whole blocks and nothing else, and finding a moment means decoding one block.
- **Channels** have a name, a step and a kind: blended, turned the shorter way (angles, orientation, the distance at the line), or held (gear, surface, aids, the last blow). The body's place and turn go by a cubic with the stored speeds, the place in steps of 0.1 mm. Nothing is blended across a jump.
- **Room for later.** The file lists its channels. A reader skips a name that it doesn't know, and gives a missing one its value for "nothing". Without the body's place there is no path. The writer takes `Snapshot` apart field by field, so a new field doesn't compile before somebody has decided about it. A file of each version stays in the tests.
- **The present drive** stays in memory for its last hour. Another car or setup and the start screen begin a new one, so a path has only one car.
- **`timing::Pace`** says when a lap first got to a place, from pairs of distance and time out of the path. It replaces the marks that `details.rs` keeps for the best lap of the run.

### Files

`laps/falkenbruch/roadster/0115604-2026-12-23-141502z.lap` in the player's folder, with the time in ms and the date in UTC. `laps/falkenbruch/roadster.txt` says which lap the player picked, if any. A name with other signs than small letters, digits and hyphens gets a number, so that no two cars share a folder. The menus' `store` writes, lists and reads it. The recordings stay where they are.

A file has a header as text in the format of our data files, with a checksum: rules, names of track and car, `CarInfo` by field, setup, program, date, time, sectors, aids. A field that is missing in an older file gets a default. The channels and the blocks follow.

| What is wrong | What happens |
|---|---|
| Damaged header, or none of our files | Not in the list, which says how many files couldn't be read. Never deleted. One from a newer version of the format is listed as such, and not used. |
| Damaged path, found when it is opened | A message. The lap's time still counts. |
| Numbers that no car has, or absurd sizes | Every number is held to its channel's range, and every length is checked before memory is taken: a header of 16 KiB, 256 channels, an hour. |
| `laps` can't be read | An empty table and a notice. Driving goes on. |

**Recording format 4** has `sim::PHYSICS`, so that a recording of other physics is refused with a clear message. It needs no text of the setup: the car's file in it is the one with the setup's values.

### Watching

Two screens in the menus' sense: the list of laps, and the player. The drive stays paused behind them.

| State | What happens | Leaves when |
|---|---|---|
| Opening | The store reads the file. The present drive is there at once. | Read: playing. Failed: the page says why, and stays until the player closes it. Back: what arrives later is dropped. |
| Playing | At 1/4, 1/2, 1, 2 or 4 times the speed, and with sound only at 1 | Pause; the end, and paused there; focus or gamepad lost: paused |
| Paused | The picture stands, and cameras still change | Play, from the beginning if it is at the end |

- **Controls** are a bar at the bottom, made of the menus' own parts: play or pause, a slider for the time, and the speed. The slider moves by 2 s and repeats while held, which makes 20 s a second. Cells below it go to the lap before or after, and to the next camera, as the camera's own button does. Back leaves, also while opening. While the film plays and nobody touches anything for 3 s, the bar goes away.
- **Every jump, in the path or by the player, is a new epoch,** so cameras and sound begin afresh. The cameras' springs go by the replay's time.
- **It holds the path as it was when opened,** and the car's `CarInfo` from the file. So F5, or a reload that ends meanwhile, changes only the paused drive. The menus' loop gives picture and sound the session's car again at the end.
- **The track** has to have the same number as the file's, or the lap can't be watched and the list says why.
- **Beside the track**: posts 2 m high inside the walls, rather on the outside of bends, about every 170 m. The camera turns with the car and zooms so that it keeps its size. `Track::posts` works them out, by whether one sees the car from there over hills and past walls until the next post takes over. `view` gets the place alone, since it doesn't know tracks. It is the last one of "Next camera" while a lap or a drive is watched, and driving doesn't offer it.

### The display

- **Gap:** a small panel at the top in the middle, such as `-0.31`, five times a second, green ahead and amber behind. Notices move below it.
- **End of a sector:** for 4 s it shows the sector's time and the difference to the ghost's, on green if the lap is valid so far and no kept lap was quicker.
- **Top left, as now,** with the best lap of the table, and a word for the ghost: `BEST`, `PICKED` or `EARLIER VERSION`.
- **Watching:** the same display above the menus' bar, without the gap.

## 4. Steps

| Step | Package | Delivers | Check |
|---|---|---|---|
| 1. The path, before any other part of M2 changes the physics | `sim/trace` | Blocks, reader, and a tool that turns a recording into a path and compares every tick | On the owner's three recordings of format 3: place within 1 mm and turn within 0.3 mrad, or 2 cm within 40 ms of a hit; size; time to decode a block. This settles the rate and the steps. Any bytes are read without a panic. Three drives of 5 s, with kerbs, grass, walls and stops, stay as test data, tick by tick. **Done.** |
| 2. Groundwork | `text`, `sim/sim`, `simlab`, `ci.sh`, `game/session` | Section 5 | A changed constant, kerb height or lap rule fails `ci.sh`. `simlab hashes` equal `main`'s. A lap that ends one tick before F5 or the end of the game is there, once and with the right car. Time per tick as before. |
| 3a. In parallel | `sim/timing` | `Pace` | Against itself, a lap that goes forward has a gap of 0 within 1 ms. **Done.** |
| 3b. In parallel | `game/hud` | Gap, sector, ghost's word, room for the menus' bar | No overlaps at any size that the tests have, and pictures from its lab. **Done**, without the room for the bar. |
| 3c. In parallel | `game/view`, `mesh.frag` | `set_ghost`, first with a pattern of holes, and since the looks are merged with their see-through car. | A picture from the game. **Done.** |
| 3d. In parallel | `tools/track`, `game/check.sh` | `start = -250`. The checks that need the long straight use a copy with -40. | `simlab/lap`: the first lap within 0.3 s of the second. **Done:** 0.15 s. |
| 4. Ghost and gap from memory, after the menus' step 1 | `game/laps` | The best lap of this run | `check.sh`: laps valid, invalid, with a reset, a recovery, F5 and a pause. **Done. First test version.** |
| 5. Table and files, after the menus' steps 2a and 2b | `sim/trace`, `game/laps` | The header, files, table, choice of the ghost | Damaged headers never panic. A second start finds the laps; every row of the tables for laps and files, also a disk that can't be written, and quitting right after the line. **Done.** |
| 6. List and player, after the menus' step 3 | `game/src/screens/` | The section above, with today's cameras | A script goes through every state and overlap. Each moment equals the drive's snapshot within step 1's limits. **Done. Second test version.** |
| 7. Beside the track | `sim/track`, `game/view`, `game/src` | The posts and the camera | From each post the car is in sight until the next one takes over. **Done:** 25 posts on the Falkenbruchring. |
| 8. Review, **done**: for steps 5 and 6, ten defects and 20 planted bugs that no test noticed, and for the list, the player and the cameras ten more defects, all mended or tested, apart from a gamepad that is unplugged while it is used only on pages | All | An agent that hasn't worked on it plants bugs, which the checks have to notice | `ci.sh`, `game/check.sh`, `tools/windows/check --window` with a lap file that Linux wrote |

## 5. Shared changes

| Where | What |
|---|---|
| `types` | Nothing. `timing::Details` says whether a lap will get a time. |
| `sim/sim`, `simlab/physics` | `PHYSICS`, as above. **Done.** |
| Recording format | 4, as above. **Done.** |
| `text` | `digest(text, without)`, which leaves out sections and single fields. **Done.** The header uses the menus' writer and lenient reader. |
| Track file | `start = -250`; `tools/track/check.py` allows up to 400 m. **Done.** |
| `session` | `take_notes`, and `stop` gives the last ones. `Reading::details` has the sectors. **Done:** 0.1 µs a tick, and 5 to 8 µs at worst. |
| `tools/check_packages.py`, `sim/stock.sh` | `sim/trace` and `game/laps`. **Done.** |
| **From the menus** | As planned there: the store with folders and `read_start`, `Shown`, the bar, driving controls as answers, and two settings (ghost on or off, the picked lap). Besides that, `Shown` has to carry the replay's speed, and a screen has to hear that focus or gamepad are lost. Entries: "Laps" on the start screen and in the pause, and there also "Watch this drive". The ghost's switch is among the settings, under "Display". The picked lap is in a file of its own, since each car has one on each track. **Done.** |
| **From the looks** | The see-through car, as planned there. We say how solid it is in each frame. **Done.** A lap that is watched gets the model of the car that is in the game, if it fits that lap's car, and else a made-up body. Once there are more cars, it has to find the model by its car's name. |
| **From the tyres** | After every reset the same warm tyres, as planned there. Its new fields become channels. |
| **From the kerbs** | A change to the ground gives a new `PHYSICS`, and one to the track file a new track number, so laps from before no longer drive as ghosts. `Wheel::ribs` becomes a channel, for the sound. |
| **From the setup** | A setup is text of at most 4 KiB with a name in it, kept apart from the car file. A change of it is a reload of the car. |

## 6. How the owner accepts it

1. First test version: does the ghost help or distract? Is the gap where the eyes are? Is a run-up of 11 s after each reset too long?
2. Go off, reset, recover, pause and press F5 in the middle of a lap: is what then happens what they expected?
3. Second test version: drive three laps, quit, start again. The best lap is there and its ghost drives. Beat it, and the ghost is the new lap. Then watch the drive, go to its best moment, slow it down, and change cameras.

## 7. Risks

| Risk | Response |
|---|---|
| Kerbs or walls are too quick for 50 samples a second | Not today's: step 1 measured them. The kerbs' plan makes them rougher, so it was measured again: over ribs of 8 mm, the place is within 0.1 mm, its turn within 0.06 mrad and a wheel's centre within 1.3 mm. |
| The ghost is in the way | It fades when near, and one switch hides it. The owner judges it at the first test version. |
| Every merge that changes the physics empties the tables | Meant so. Players only notice at a release, and the old best stays as the ghost. |
| Menus or looks come later than planned | Steps 1 to 4 need only the menus' first step, which is under way |

## 8. Decisions

Decided by the owner on 2026-12-23:

1. **After an update that changes how the car drives, best times start again.** Old laps stay in the list, and the best of them is the ghost until there is a new one, if the track is still the same. Otherwise an old time may be one that nobody can beat any more.
2. **One table for all aids and setups,** with both shown on each lap. Tables for each would mostly be empty.
3. **Watching in M2 is every kept lap and the present drive,** with a camera beside the track as the last step. Saving whole drives waits, so a drive is gone once one quits, returns to the start screen, or changes the car or its setup.
