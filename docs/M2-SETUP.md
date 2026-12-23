# M2: car setup

Status: reviewed, and approved by the owner on 2026-12-23. They leave the values and all testing to the checks, so no step waits for a drive of theirs.

## Overview

The player changes eight values of the car on a page of the menu, and drives on with them as soon as the page closes. Three setups come with the game: Standard, Steady and Lively. The test driver is 1.4 s a lap quicker with Lively than with Steady.

1. **Only values that do something.** Bars, springs, the differential, brake balance and gearing change how the car drives. Dampers, ride height, camber and toe do next to nothing in today's physics, so they aren't offered.
2. **A setup is a short list of changes on top of the car's file.** What the player didn't touch follows the car when we change it. The car's file says how far each value may go.
3. **The sliders stop before the car spins**. Two numbers, worked out from the setup without driving, tell when. On warm tyres, none of 285 setups within these limits spun in the lab.
4. **To session and recording, a setup is a changed car file,** as F5 brings one today. So the physics, the recording format and the test programs stay as they are.

## 1. Where things stand

Read in the code at 6a24a97. About 1,000 changed car files went through `simlab`, `simlab/lap`, `simlab/ride` and `game/input/lab`.

| | Now |
|---|---|
| Changing the car | F5 reads the file on a thread. `Session::change_car` puts the car in a queue, and the car's thread takes it before its next tick, also in the pause. The car then stands at rest where it was, in a new epoch. |
| What depends on the car | Meshes, display, sound and rumble use nothing that a setup changes. Only the automatic shifting does, through the final drive, and the session makes that anew by itself. |
| Best lap | Lost with every F5. The time trial's table replaces that. |
| Recording | Holds the car file's text, 12 KB, at the start and at each reload |

**Each value alone, from one end of its range to the other.** The lap is the better of two flying laps of the test driver without aids, and 0.2 s either way mean nothing. The tail is the widest slide in the lab's hairpin, braking into it on the stick without ABS. Today's car has 115.57 s and 15°, and the lab allows 20°.

| Value | Range, step, today | Lap in s | Tail | Besides |
|---|---|---|---|---|
| Front anti-roll bar | 8 to 20 N/mm, 1, 12 | 115.26 to 116.36 | 19 to 11° | Grip in a bend 0.98 to 0.94 g |
| Rear anti-roll bar | 0 to 6 N/mm, 1, 3 | 116.08 to 115.43 | 12 to 18° | 0.95 to 0.97 g |
| Front springs | 22.5 to 34.5 N/mm, 1, 26.5 | 115.45 to 116.06 | 17 to 13° | With all springs and bars, the car leans 3.5 to 2.1° at 1 g |
| Rear springs | 30.8 to 46.8 N/mm, 1, 36.8 | 116.08 to 115.14 | 12° to a spin | |
| Differential, on the throttle (power ramp) | 15 to 55%, 5, 35 | 115.12 to 116.32 | 15° | Runs wide: 20% more steering for the same bend |
| Differential, off the throttle (coast ramp) | 10 to 50%, 5, 20 | 115.53 to 115.82 | 16 to 13° | |
| Brake balance, front | 67 to 73%, 1, 70 | 115.58 to 115.72 | 18 to 13° | |
| Final drive | 3.7 to 4.3, 0.1, 4.1 | 115.91 to 115.67 | 14 to 15° | 0 to 100 km/h in 5.74 to 5.48 s |

**What does too little, or has one best end:**

- **Dampers,** 0.4 to 2 times: lap within 0.2 s, response to the steering within 3 ms. On a kerb the wheels jump 24 to 39 mm, which one can measure and hardly feel.
- **Ride height,** 30 mm either way: 0.1 s for each 10 mm, and lower is always better. In the car's file it is eleven fields and four tables. **Camber** by 3 to 5° and **toe** by 0.3°: lap within 0.2 s, and no drawback, since the tyre's best grip doesn't depend on them.
- **Preload of the differential** does what the locking off the throttle does, and above 90 N m the car swerves too far when braking half on grass. **Tyre pressure** isn't in the tyre model, and the tyres plan leaves it out.

**What makes the car spin.** Bars and springs act through one number, the front axle's share of the load that a bend moves to the outer wheels. It follows from the car's data. Braking into a corner, brake balance and locking off the throttle act on the tail as more of it would, but on the throttle they don't help.

| Number | Is | Today | Limit |
|---|---|---|---|
| On the throttle | The front axle's share, in % | 49.7 | 46 |
| On the brakes | The same + 0.73 for each point of brake balance above the car's own + 0.067 for each point of locking off the throttle above it | 49.7 | 48 |

- **Within the limits none of 285 setups spun.** The worst had 18°, and 101 of them lay within a point of the limit. Of 78 outside, 15 spun, the highest at 47.7. With keys, no setup at all went over 8°.
- The two weights come from 160 other cars. 156 fresh ones that don't spin gave nearly the same, 0.73 and 0.056, and the second number tells their angle within 0.6° (rms).
- 81% of all combinations are allowed. From Standard, one value alone has two to four steps towards loose, and more once the brakes go forward.
- 28 setups, half of them near the limit, drove laps without aids, with both, and with keys for pedals. No wheel left the road.
- **ABS and TC keep the car in hand but miss some of today's limits,** which were tuned to today's car: with TC 15° of slide out of a damp corner instead of 14, up to 8% less speed out of a corner, a stop with both pedals down 8% longer with the shortest gearing, one with a pumped pedal 1.5% longer. In 2 of 268 setups a single key press after 0.2 s no longer catches a slide at 70 km/h.
- **All this holds for tyres that are equally warm.** With 1.3% less grip at the rear, Standard slides 18°, Steady 12°, and Lively spins. With 2% less, Standard spins too. That isn't new, but a setup can't promise more than the car it starts from.

## 2. In and out

**In:** the eight values, the page with its explanations, a second page "What is the car doing?", three setups, own ones that save themselves, and the limits with their check.

**Out:** changes while driving (brake balance on a button comes with the wheels in M3), names that are typed, sharing inside the game, taking over the setup of an old lap, setups per track, dampers and ride height until the road is rough, and camber until the tyre answers to it. These go to `docs/IDEAS.md`. There is no pit lane, so a setup can be changed anywhere.

## 3. Design

### In the car's file

```
[setup]                                  # value = least, most, step
front_axle.anti_roll = 8000, 20000, 1000
powertrain.brake_bias = 0.67, 0.73, 0.01
limits = 0.46, 0.48, 0.73, 0.067         # on the throttle, on the brakes, and the two weights
[steady]                                 # a setup that comes with the car, and [lively] likewise
front_axle.anti_roll = 16000
```

- The three sections are optional. A car without `[setup]` can't be changed, and the page says so. Names other than our eight are refused, as are ranges that aren't in order or have more than 100 steps.
- Steps count from the car's own value, so that is always one of them. If it lies outside its range, as in an experiment with F5, it stays allowed, and the next step leads into the range.
- The limits hold for setups, not for the car itself: a car that is looser than them sets its own numbers as the limits.

### A saved setup

`setups/roadster/20261223-141502.txt` in the player's folder, through the menus' `store`: `name = Setup 3` under `[setup]`, and lines such as `front_axle.anti_roll = 16000` under `[values]`.

- It has only the values that differ from the car, as they are and not as differences, in SI units. The game never changes one by itself.
- **The date as the file's name** keeps two games at once, a friend's file and a deleted number from overwriting anything. The name inside is "Setup" and the highest number so far plus one.
- **`fit` makes it usable for the car as it is now:** each value goes to the nearest one allowed. If that is beyond a limit or not a valid car, all values go back towards the car's own, one step each in turn, until it is. That always ends, since the car's own values are allowed. The page shows beside a value what was saved, for as long as the two differ.
- **When the car's file changes,** the values that the player hadn't touched follow it. The others stay, through `fit`, so a range that narrows and widens again brings the saved value back. A value that can't be changed any more, or comes from a newer version, stays in the file and does nothing, and the page says so.

**In code,** in `sim/car_file`: `parse_setup_rules`, `parse_setup`, `write_setup`, `fit`, `balance`, and `apply(text, &Setup) -> text`, which replaces the values in the car file's text and leaves the rest alone. `parse_car` then checks the result like any car file.

### The page

It opens from the start screen and the pause.

| Item | Does |
|---|---|
| Setup: Standard, Steady, Lively, Setup 1, Setup 2 ... | Left and right go through them. Second action: delete an own one, after a question. Standard is chosen then. |
| The car now, in words: runs wide, steady, like Standard, lively, at the limit | Follows each step |
| Eight sliders | Below the selected one stands what more and less of it does. Second action: the car's own value. |
| Copy | A new own setup with the same values |
| What is the car doing? | The second page |

- **There is no save button.** Changing a value of one of our three makes a new "Setup N" of it. An own setup is written once one leaves it: another is chosen, the page closes, or the game quits. Going through the list writes nothing.
- **A slider stops at a limit** and says how to go on: "Any softer, and the tail comes round when you brake into a corner. Move the brake balance forward first." The same goes for "the car's own value" and for the remedies below.
- **Sharing** is a copy of the file. The page shows the folder.

| Value | What the page says | Held to it by |
|---|---|---|
| Front bar | Softer: the front grips more and the car turns in willingly. Stiffer: it runs wide sooner and stays calm. | Grip on a circle, tail in the hairpin |
| Rear bar | Stiffer: the tail helps to turn. Softer: it stays put, and you can go on the throttle earlier. | The same, and the slide out of a damp corner |
| Front, rear springs | Work like the bars. Stiffer ones make the car lean less. Change both ends to keep the balance. | The same, and lean at 1 g |
| Differential, on the throttle | More: both rear wheels push alike, and the car runs wide out of corners. Less: it turns better under power. | Steering needed at 150 m |
| Differential, off the throttle | More: the car stays straighter when you lift or brake. Less: it turns in more easily. | Tail, on and off the brakes |
| Brake balance | Forward: stable on the brakes. Back: the tail comes round when you brake into a corner. | Tail |
| Final drive | Shorter: pulls harder, shifts more often. Longer: fewer shifts. | 0 to 100 km/h, number of shifts |

**What is the car doing?** has the next step for a player who has never heard of an anti-roll bar. Choosing a row makes it and goes back. If the first remedy is at its end, the second counts, and if both are, the row says so.

| Complaint | First, then |
|---|---|
| It runs wide in the middle of a corner | Front bar softer, rear bar stiffer |
| It runs wide when I get on the throttle | Less locking on the throttle, front bar softer |
| The tail comes round when I brake into a corner | Brake balance forward, more locking off the throttle |
| The tail comes round on the throttle | Rear bar softer, front bar stiffer |
| It leans and feels lazy | Front and rear springs stiffer, both bars stiffer |

### The three setups

| | Front, rear bar | Locking on, off the throttle | Brakes | On the throttle, brakes | Lap, tail |
|---|---|---|---|---|---|
| Standard | 12, 3 | 35, 20% | 70% | 49.7, 49.7 | 115.57 s, 15° |
| Steady | 16, 2 | 35, 40% | 71% | 52.8, 54.9 | 116.36 s, 10° |
| Lively | 10, 4 | 20, 30% | 71% | 47.7, 49.1 | 114.95 s, 16° |

The bars of 10 and 5 from M1c's comparison are allowed with the brakes at 72%.

### When a change counts

**As the page closes,** by Back or by driving on, and only if a value of the car differs. The page says so from the first difference on: "The car gets this when you close the page. The lap ends, and you go on from a standstill where you are." With the time trial it adds that the drive can't be watched any more.

`fit`, `apply` and `parse_car` take place in that same frame, and the car goes to the session before the pause ends. So no tick runs with the old car, and there is nothing to wait for. A setup is either **on**, which means that the car has it, or **chosen** on the page, until the page closes. If the car were refused, which the check should rule out, the old setup stays on, with a message.

| Overlap | What happens |
|---|---|
| F5 is reading or uploading as the page closes | The setup goes on the car of now. F5's car gets the setup that is on when it is handed over. |
| F5's car arrives while the page is open | It gets the setup that is on. The page takes over its ranges and fits what is chosen. |
| Both cars are in the session's queue | The later one wins, as today, and has both changes. Each car handed over has a number, and `Reading` says which one drives, so picture and laps can't take one for the other. |
| Reset, or a new drive, in the same frame | As today: first the car, then the reset |
| The car is in the air, on its roof or off the track | As with F5: it stands where it was, and T brings it back |
| `--compare` with F5 | All files count as the first one's car, so setups go on each of them |

**The next start** brings back the setup that was on: a setting without a row, with the file's name. It is read while the car loads, within the settings' second. If it is late, missing or damaged, the car is Standard, the start screen says so, and the setting stays until the player chooses. A script always has Standard.

### What can go wrong with the files

| Found | Then |
|---|---|
| The list is still being read | Our three can be chosen. The rest says "reading". |
| The folder can't be read, or saving fails | Setups count until the game ends. One message, and another try with the next change. |
| A line that can't be read, or an unknown one | The rest counts, and the page names it. The next change goes to a new setup, so the file stays as it was. |
| No text, over 4 KiB, or a file name that `store` doesn't take, such as `fast lap.txt` | A row that can't be chosen, with the reason |
| Deleted or changed outside, or by a second game | The list is read anew each time the page opens. The car keeps what it has. Of two writers the last one counts. |
| 50 own setups | Our three can't be changed and nothing copied, and the page says which to delete |
| A name in the file that is too long or has other signs | Cut to 24 characters, with `?` for them |

## 4. Steps

| Step | Package | Delivers | Check |
|---|---|---|---|
| 1. Groundwork | `text`, `sim/car_file`, `game/session` | Section 5, the functions above, the sections in both car files | `simlab hashes` equal `main`'s. Any bytes never panic. For 100,000 random setups and rules, `fit` ends, is allowed, and changes nothing the second time. `apply` changes the eight lines and no other. |
| 2a. In parallel | `tools/check_setups`, `game/input/lab` | The check below, and a hairpin with ABS, from 0.5 to 0.9 of the brakes, faster, and downhill | Finds a loose planted car, a turned sign and swapped axles. The share agrees with the wheel loads that `simlab` measures. |
| 2b. In parallel, after the menus' steps 2b and 4 | `game/src/setups.rs`, `game/src/screens/setup.rs` | List, files, page | Every row of the tables for states, overlaps and files, with a full disk and a slow store. `game/check.sh`: change, drive, F5, quit, start again. Closing the page costs a frame at most 2 ms more. |
| 3. Test version | `tools/install-test` | Installed for the owner, if they want to look | |
| 4. What is the car doing? | `game/src/screens/setup.rs` | The second page | Each remedy at its end and at a limit |
| 5. Tuning, after tyres and kerbs are merged | `content/cars/`, `tools/check_setups` | Weights, limits, ranges and setups for the car as it is then | The whole check |
| 6. Review | all | An agent that hasn't worked on it plants bugs: signs, units, axles, limits | Every one is noticed. `ci.sh`, `game/check.sh`, Windows. |

**`tools/check_setups`** writes changed car files and runs today's programs on them. `ci.sh` runs ten: the three setups and the loosest and stiffest that are allowed. The whole check has 150 at random, a third of them near the limits, and takes about 6 minutes. It is run when car, tyres, aids, kerbs or ranges change.

| Row | Limit |
|---|---|
| Fault, in any program | None |
| Tail in hairpin, flick and swerve, by stick and keys | Today's limits |
| Laps without aids, with both, with keys for pedals | Valid, all wheels on the road |
| ABS and TC | Limits of their own for setups, measured in step 2a and explained one by one. Rows that only set the scene for another one don't count. |
| Just outside the limits | At least one spins, or the limits are too tight |
| Each sentence of the page | One step from Standard moves the number named beside it the right way |
| The rear with 1.3% less grip | Standard and Steady stay below 20° |
| The kerbs plan's rows, with the softest and the stiffest car | Theirs, without a fault |

## 5. Shared changes

| Where | What |
|---|---|
| Car file | `[setup]`, `[steady]`, `[lively]`, all optional |
| `text` | Replacing the number of one field in a text |
| `session` | A number for each car handed over, in `Reading` |
| `sim::State`, `types`, recording format, track file, backend, display | Nothing. **The time trial needn't wait for us with recording format 4.** |
| **From the time trial** | Its number for the car goes by the file before the setup, as planned there, and leaves out our three sections, or a wider range would empty the tables. A lap's header takes the setup's text, by the car's number. |
| **From the menus** | The entry "Car setup" on both screens, a setting without a row, and a `list` that also tells files whose names it doesn't take. Nothing new in `menu`: the page itself holds a slider at its limit. |
| **From the tyres** | Word if the rear can lose more than 1% against the front in clean driving. Its held tyres are what our check drives on. |
| **From the kerbs, the looks** | Nothing. The travel of the wheels and the floor's height don't change. The car leans by up to 3.5° at 1 g instead of 2.8. |

## 6. What the owner can try, if they want to

1. Three laps each with Standard, Steady and Lively, without looking which is which. Can you tell them apart? Is Lively still a car you trust?
2. Get the car to turn better with the page alone. Do you understand what it says?
3. Turn everything towards loose. Does the page stop you at the right place, and does it tell you the way out?
4. Make a setup, quit, start again: it is on.
5. Say what bothers you about the car on the second page. Does its remedy help?

## 7. Risks

| Risk | Response |
|---|---|
| The limits rest on one manoeuvre, braking into a hairpin | It was always the first to go. Step 2a drives it in more ways, and laps, flick, swerve and TC stay in the check. |
| Hot rear tyres make a car spin after a drift | Standard too. Step 5 measures it. If Lively is no fun then, it gets tamer, and if Standard is near a limit, the owner hears of it, since then the car is the problem. |
| The test driver isn't a person | It tells what spins, not what is fun. The owner accepts that, and the numbers stay easy to change in the car's file. |

## 8. Decisions

Decided on 2026-12-23, when the owner approved the plan with both recommendations:

1. **The eight values above can be changed,** without dampers, ride height, camber, toe and pressure, though other games have them. Here they would be sliders that do nothing or have one best end. They can follow once road and tyres answer to them.
2. **The sliders stop before the car spins,** and the page says what to change first. It costs freedom: from Standard, a single value has only two to four steps towards loose. A red warning without a stop would suit experts and drifting, but a beginner would blame the car.
