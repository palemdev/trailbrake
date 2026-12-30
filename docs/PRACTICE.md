# Practice: the same corner again and again

Status: a plan of 2026-12-27, reviewed by four independent reviewers, whose findings are worked in. The owner's decisions of that day are in section 7. The first part was begun on 2026-12-28. All its four steps are in `main` since that day. The closer plan for the second part is [PRACTICE-AGENT.md](PRACTICE-AGENT.md).

## Overview

One picks a piece of the track and drives it over and over, each time from the same moment and at the same speed. Later an AI agent sets up such exercises, through an MCP server.

1. **Each attempt begins in a moving car.** The car drives the last 2.5 s before the start by itself, with a countdown, and then hands over.
2. **That needs no new driver.** The game knows the car's state 2.5 s earlier and what was done since. The same physics with the same inputs leads to the same place, to the last bit.
3. **First from the present drive, by a button.** That is exact. Kept laps and watched drives come last, since they lack some of the car's state (section 1).
4. **It repeats by itself,** after the end point and after a mistake.
5. **It is a mode of the drive alone,** not another session. So the drive's film, its best laps and the steering wheel stay as they are.
6. **The agent comes later and stays outside.** It writes and reads files. The game has no AI, no open port and nothing of it on the network.

## 1. Where things stand

Read in the code at 914bc5b.

| | Now |
|---|---|
| Putting the car somewhere | `Runner::begin` takes any `State`, but is made for a car at rest: it lets go of the steering and counts the shifts from 0 |
| Shifts | The gearbox keeps the last count of shifts up and down, and takes a difference for up to two presses. A moving car whose counts begin at 0 again would shift by itself. |
| Steering filter | Remembers steering, pedals, how hard the car brakes and whether the driver steers against a slide. It moves steering and pedals at limited rates, but neither for a steering wheel. |
| Aids and automatic | Come with the driver's input, not with the car |
| Going back | R goes to the start at rest, 250 m before the line on the Falkenbruchring. T goes to where the car was last on the road, also at rest. |
| Kept laps, watched drives | About 50 samples a second of what one sees of the car, with the inputs. They lack the core's temperature of each tyre, how fast the wheels move up and down, the memory of the aids, and what is left of a shift. |
| A kept lap's setup | Is in the file, but the reader only takes its name |
| Recordings | Hold the state at each jump and the inputs of each tick, so an exercise fits in as it is. The folder keeps 100. |
| Clock | `sim/timing` times laps and sectors, from line to line. What counts as off the track is there too, but private. |
| Ghost, gap | `game/laps` has both for whole laps. A path can only be cut where a block of samples begins. |
| Session | Is one of four kinds: a drive alone, a race, a race to watch, or a drive on a server. A change stops the old one, and the film of the drive is gone. |
| Force of a steering wheel | `game/wheel/limit` has the last word: it rises in 0.5 s and falls in 0.1 s. An engine that gives no `feel` gets no force. |
| Controls | In a drive, the X key and A on the gamepad are free |

### Measured for this plan

A scratch program outside the repository, with stock Rust. The computer's driver drove the Falkenbruchring at the limit, on live tyres. The drive was written and read back as a lap's file. Then the car was sent to a point of it again, every 0.25 s over 104 s, so 416 times for each number. The numbers say how far from its true place it was on arrival.

| Begins with | Time before the point | Roadster without aids: median, 99%, worst | Roadster with ABS and TC | GT3 car with ABS and TC |
|---|---|---|---|---|
| The exact state and inputs | 2.5 s | 0, 0, 0 | 0, 0, 0 | 0, 0, 0 |
| A kept lap | 1 s | 0.2, 5, 20 cm | 0.3, 22, 37 cm | 0.6, 31, 85 cm |
| A kept lap | 2.5 s | 1.2, 13, 238 cm | 1.4, 80, 141 cm | 3.0, 141, 272 cm |
| A kept lap | 4 s | 2.6, 31, 938 cm | 3.2, 137, 320 cm | 7.1, 257, 456 cm |

- **A drive that is still in memory is exact.** So "start here" while driving has no error at all.
- **A kept lap is good at nearly all places,** within 17 cm at nine of ten with 2.5 s, and off by metres at a few. The game can find that out before the first attempt, since it only has to drive the 2.5 s once without a picture.
- **The same exercise always begins the same.** An error only means that it isn't quite the moment of the lap. All attempts are still equal to each other.
- **Not tried:** a person at the limit, and the handover to a driver. Steps 1 and 4 do that.

## 2. In and out

**First part, in:** start and end point by a button while driving, and later in a lap or drive that is watched. Lead-in with countdown, repeating by itself, time, ghost, key speeds, list of attempts.

**Second part, in:** exercises as files, goals and variation, an MCP server, trying an exercise out with the computer's driver, opponents with a chosen place, speed and strength.

**Out:**

- **Exercises on a server.** They are for driving alone.
- **Times of exercises among the best laps.** They never count there.
- **Values that the game doesn't offer,** such as less grip or another mass.
- **Orders for opponents,** such as "brake early here", and moments out of real races.
- **An AI in the game.** Players bring their own agent.
- **The coach that proves its advice.** It would be one more tool for the agent, and gets a plan of its own.

**Perhaps later:** setting the start after the corner, when one knows that it went wrong. The game would have to keep a minute of states instead of seconds.

## 3. What it is like

### Making an exercise while driving

One presses "Practise from here" before the corner, drives through, and presses it again. The time shows for 1.5 s, and then the first lead-in begins.

- **The start is a moment, not only a place:** speed, gear, tyres and all. The best one is on a straight, a little before one brakes, and the help says so.
- **The display shows that a start is set,** and that the same button sets the end.
- **The start is refused with a reason** if within the lead-in before it the car jumped, had a fault or left the track. So the lead-in is always whole and clean.
- **The second press** is ignored within 1 s, as a slip of the thumb, and refused with a reason until the car is 20 m further. The start stays in both cases.
- **The start is forgotten,** with a short notice, after 90 s of driving, after three quarters of a lap, and with every jump: R, T, a fault, or another car or setup. Other aids or another way of shifting forget it too, since the attempts couldn't be compared with that first drive. So R is also the way to call it off. A pause changes nothing.
- **If the drive through wasn't clean,** the exercise begins all the same. One often practises a corner because it went wrong. There is only no time to beat yet.
- **Not in a race, and not on a server.** The button then says so.

### An attempt

| State | What happens | Becomes |
|---|---|---|
| Lead-in | The car drives by itself for 2.5 s. Three lamps count down. Marks show the steering and the pedals of the car, and beside them what the driver's own would be. The last result stays until the handover. | Driving |
| Driving | The driver has the car, and the clock runs | Done at the end point, or Failed |
| Done | The time and the difference show. The driver keeps the car for 1.5 s. | Lead-in |
| Failed | The reason shows. The driver keeps the car for 2 s. | Lead-in |

What else can happen:

| | |
|---|---|
| R or T | The lead-in begins at once, in every state. A given up attempt counts as "restarted", and not as failed. |
| "Practise from here" | Asks for the review of the last attempt, which comes with the next lead-in. While driving, that is the present one. |
| Pause, or a device that is gone | In Driving all stands still and goes on from there, as in a drive. In every other state the lead-in begins again after the pause, so that nobody comes out of a menu into its last moment. |
| A fault in Driving | Failed. The car stands still, since a faulted state doesn't move. |
| A fault in the lead-in | The exercise ends and says why. It would come again each time. |
| A fault in Done or Failed | The lead-in begins at once |
| The third fault within 10 s | The drive stops with its page, as today |
| Several things in one tick | An order of the player's comes first, then a fault, then a failure, then the end point |

**Failed** is an attempt in which

- the car is off the track, by the same rule as for laps: it touches the ground, and no wheel is over asphalt or a kerb,
- it moves backwards, so more than 90° away from where it points, at over 2 m/s,
- it has come back by 10 m along the track,
- it is slower than 2 m/s for 1 s,
- the simulation has a fault, or
- it takes three times as long as the first drive through, plus 10 s.

**The end point** is a distance from the start along the track, counted on over the line. An attempt is done in the tick in which the car gets there going forward. The first drive through is timed by the same rule.

### Handover

- **In the tick of the handover the driver has the car,** with the filter, the shifter and the counts of shifts as they were in the drive at that moment. Whoever holds stick or keys as then drives on as then, to the last bit.
- **With stick, mouse or keys** the steering and the pedals go to the driver's own at their usual rates, so nothing jerks.
- **With a steering wheel** steering and pedals have no such rates, so both go over in 0.3 s, also if the attempt fails before that.
- **Shifts during the lead-in don't count,** neither then nor afterwards.
- **A steering wheel gets no force** in the lead-in, in the 0.3 s after it, and in the last 0.1 s before a restart that comes by itself. The limiter then lets it rise and fall as always. Nothing about the limiter or its lock changes.

**Aids and automatic shifting stay as they were at the start,** or else the attempts couldn't be compared. Their buttons mean "Slower", "Faster" and "Next exercise" meanwhile. The same goes for F5, the setup and the car.

### What one sees

| | |
|---|---|
| Time | From the handover to the end point, in ticks as for laps. Then the difference to the best attempt. |
| Ghost | The best attempt that didn't fail. Before there is one, the drive that the exercise came from. None in the lead-in. It never changes during an attempt, and the gap goes against the same one. |
| Key speeds | Where one began to brake, the lowest speed and the speed at the end point, each with the difference to the best attempt. "Began to brake" is the first time that the pedal is beyond 10% for 0.1 s. If it already is at the start it says so, and without braking there is a dash. |
| Attempts | The last eight beside the picture, with time or reason. A page in the pause has the last 200, with best, median, and how many failed or were restarted. |
| The piece | It lights up on the map, with the names of its corners below it. Before the first attempt they also stand large in the picture. |
| Verdict | One line after each attempt, until the next one begins: "Slowest so far, but the fastest at the end: braked 43 m earlier than in attempt 2". It goes against the best attempt before, or the first drive. With ranges of starts, only against the first drive from the same one. |
| Review | A page with the car standing still, as the next lead-in begins: the last attempt against the first drive, with the piece as a picture, where each braked, and the time lost in each corner. After each attempt since 2026-12-30, and the next one begins only when the player presses a button. Before that, it came after five attempts. |

There is no lap time, sector or lap's ghost during an exercise. The ghost keeps its switch in the settings, and the list gets one as well. The cockpit's steering wheel turns with the car in the lead-in.

### Leaving

The pause has "End the exercise". The car then stands at the start with new tyres, as after R, and the player's own setup is back. The film of the drive before the exercise is still there, with a gap. A race, another car or another track ends the exercise too. **In the first part an exercise and its attempts are gone after it ends.** Files come in the second part.

### From a lap or a drive that is watched

The bar of the player gets "Practise from here" and "Until here", at the moments that are shown. In the pause it steps by 0.1 s, since the slider's 2 s are too coarse.

- **It is an estimate,** and the display says so. The game drives the lead-in once without a picture before it offers the exercise.
- **It is good enough** if the car arrives within 0.5 m, 1 m/s and 3° of its place, speed and direction, in the same gear, and with nothing on the way that would fail an attempt. Otherwise a lead-in of 1 s is tried by the same measure, with a shorter countdown. If that fails too, the game says that this moment can't be practised.
- **The car gets that lap's setup, aids and shifting** for the exercise.
- **It is refused with a reason** if the lap has another track, another car than the present one or older physics, or if it begins too shortly before the start.

## 4. How it is built

### First part

| Package | What |
|---|---|
| `sim/exercise`, new | The rules of an attempt: states, clock, end point, failing, key speeds. It gets snapshots and says what happened, as `sim/timing` does. It knows no pictures, files or devices, so that `simlab` can use it later. |
| `sim/timing` | Its rule for off the track becomes public, so that there is only one. A `Pace` for a piece. |
| `sim/sim` | `Observer::begin` can take the first input, so that the first picture of a lead-in doesn't show hands off |
| `game/session` | The mode, in a module of its own beside `Runner`. `Orders`, `News` and `Note` get what it needs. |
| `game/input` | Filter and shifter can be kept and put back. The new control. |
| `types`, `game/settings`, `game/wheel/file`, `game/wheel/desk` | The new command, its place in the files and on a wheel's button |
| `game/laps` | Ghost and gap for a piece. Later a `Lead` out of a path. |
| `game/hud`, `game/src` | Lamps, marks, the result, the list, the page, refusals, and the buttons in the player's bar |

**The mode.** `Runner` keeps its clock, observer, tape and thread, and asks the mode in each tick who drives. While an exercise runs, the lap's timer rests and `News::laps` is `None`. Samples of attempts go out as notes of their own, so they come neither into the film nor among the laps.

*Why not a session of its own:* it would keep laps apart just as well. But the states are on the car's thread and would have to be brought over, the film and the wheel's seat would be made anew, a drive would become three recordings, and `Game::change_session` starts in real time even with `--fast`. The price is that `Runner` gets a second mode. So all of it that isn't a question to the mode stays in its own module.

**A `Lead`** has everything of the handover:

- the `State` at its beginning and each `ControlInput` up to the handover,
- the filter, and the shifter's counts and its time since the last shift by hand, as they were in that last tick,
- the aids and whether it shifts by itself.

**The history** is a ring of the inputs of the last 2.6 s and a state every 0.1 s. A press takes a copy, and drives on. So a lead-in is 2.5 to 2.6 s long, and the same for all attempts of an exercise. All memory is taken before the drive.

**At the handover** the counts of shifts go on from the lead's last ones, and the devices' counts from what they are now. A jump to a lead sets them the same way, and has the tick of its state.

- **A new control changes the settings file.** Files from before have to be read. X and A are only given out if they are free there.
- **Recordings stay as they are:** each jump to the lead-in's state is a reset, and the lead-in's inputs are ticks like all others.
- **The physics doesn't change,** so the players' best laps stay.
- **A tick must not take longer than today,** also in the tick of a press. Step 1 measures it.
- **The marks for the driver's own** come from a second filter that runs along in the lead-in. The raw stick would mislead, since at speed the filter turns the wheels far less than the stick moves.

### Second part, in outline

[PRACTICE-AGENT.md](PRACTICE-AGENT.md) is the closer plan, and holds where it says something else.

**An exercise is a file** in the format of the other data files. It holds track, car, setup, tyres, aids, start, end, opponents, what varies from attempt to attempt, the goal, and what happens once it is reached. A start is one of two things:

- **A moment:** a state with its inputs, taken from a drive or a lap. It is exact only with the same physics, so the file also has the place, speed and gear.
- **A wish:** a place, an offset to the side, a speed and a gear. The computer's driver drives there first, and that gives the lead-in. "5 km/h faster" is such a wish.

**The MCP server** is a program of its own that talks over its standard input and output, which any agent can start. It writes exercises into the player's folder and reads results from there. The game looks for new ones, finishes the present attempt, and then begins with a short notice.

| Tool | |
|---|---|
| What is there | Tracks with their corners, cars, setups, kept laps |
| Look at laps | Speed, pedals and steering along a piece, and the difference between two laps |
| Write an exercise | Checked at once, with a clear reason if something isn't possible |
| Try it out | The computer's driver drives it without a picture and says whether it can be done, and in what time |
| Read results | All attempts with times, reasons and key speeds |

- **A file may come from a stranger.** It holds only values, never paths or commands. The reader refuses what is out of range, and is tested with damaged files as the others are.
- **The server has no tool** that changes settings, deletes laps, drives the car or reaches the network. The closer plan says how it is kept to its folder.
- **Files are read safely.** They are written under another name and then renamed, have a version and a largest size, and are looked for at fixed intervals.
- **Exercises and their results have a number,** so that the agent knows which result belongs to what. If two wait, the newer one counts. One that is refused never takes the place of the one that runs.
- **Buttons for "faster", "slower" and "next"** save the player from leaving the game to write to the agent.

## 5. Steps

| Step | What | Shown by |
|---|---|---|
| 1. Lead-in and handover | `sim/exercise`, the mode, the `Lead`, filter and shifter. Start and end from a drive. The rules for a steering wheel. | The tests below, and the time of a tick as before |
| 2. On the display | The control, lamps, marks, time, key speeds, list, page in the pause. **First test version.** | A scripted exercise in `game/check.sh` with `--fast`: enter, fail, restart, pause, end. Then a lap still counts and the film is still there. It is the part `exercise`. |
| 3. Ghost and gap | Best attempt, and before it the first drive through. **Second test version.** | Tests in `game/laps` |
| 4. From a kept lap or a watched drive | The buttons in the bar, the lap's setup, the trial without a picture. **Third test version.** | The measurement of section 1 again, now in `simlab` and with laps of people |
| 5 and later | The second part, in [PRACTICE-AGENT.md](PRACTICE-AGENT.md) | |

**Tests of step 1,** all without a window:

| Test | Which mistake it finds |
|---|---|
| A drive goes on past the start with stick and with keys. The exercise gets the same raw input after the handover, and is compared in the first ticks and at the end: the physical state has to be equal to the last bit. | A wrong handover. Equal attempts alone would also pass with one that is wrong each time. |
| The same with only shifts up before the start, in the middle of a shift, just after a shift by hand with the automatic on, and with counts about to wrap | Shifts that nobody asked for |
| Three attempts, with presses and a pause in the lead-ins | Something is left from one attempt to the next |
| The made-up steering wheel at a handover in a bend, a restart under load, and a pause | Force when the driver doesn't have the car, or a jump in steering or pedals |
| Each row of the two tables of section 3 once, and a clean piece over the line | A state without a way out, or a clean attempt that fails |
| A recording of an exercise plays back to the same hashes | An exercise that the recording doesn't describe |

What an observer adds, such as the angle of the wheels in the picture, isn't part of "equal": it begins anew with each jump.

**Step 1 as built,** where it says more than the plan above:

- A place that jumps by more than 5 m in a tick counts as off the track.
- The end point is the furthest place that the car got to in the first drive through, which is where it is unless it rolled back. So the first drive's time follows the same rule as all others.
- The first attempt that is done takes the place of the first drive as the best, also if it is slower. Not so if the computer drove first, as after "Faster": then its time stays the one to beat.
- In the drive's film an exercise takes no time, so that it doesn't push out what was driven before.
- A tick takes 5.7 microseconds with and without it, and the one in which the button is pressed about 9 more (stock Rust, 2026-12-28).

**Step 2 as built,** where it says more than the plan above:

- The lamps go out one after the other, and are green for 0.6 s once the driver has the car.
- The marks are in one panel with the lamps, at the top in the middle: white for the car, and amber for the driver.
- While one drives, the key values of the best attempt stand at the top left, to be beaten. A failed attempt shows no difference in its speeds, since it ended somewhere else.
- F5 refuses with a word. So did the switches of the aids, which are "Slower", "Faster" and "Next exercise" since the agent's step 8. And the setup is off in the pause. The settings still take the aids, and they count after the exercise.
- What becomes of a session's notes, and the list, is in `game/telling/src/all/practice.rs`. The scripted exercise is `--script practice`, and takes about 10 s in the part `exercise`. That the film of the drive goes on where it stopped is shown by two tests: `the_drive_stands_still_meanwhile` in the session, and `a_film_leaps_where_the_car_did` in `game/laps`.

**Step 3 as built,** where it says more than the plan above:

- The rules in `sim/exercise` say which attempt becomes the best one, and the ghost goes by that. If samples of that one are lost, there is no ghost rather than another one.
- Only the best attempt's path is kept, and nothing of it is a file.
- The gap shows once the green lamps are gone, 0.6 s after the handover, and goes as the attempt ends, when the result takes its place.
- As with laps, the ghost rolls on for 1 s after its end point, and is hard to see near the player's car. The switch "Ghost" is that of laps, and the gap stays without it.
- If the first drive wasn't clean, there is no ghost until an attempt is done.

**Step 4 as built,** where it differs from the plan above:

- **It is exact, and no estimate.** The recording of a drive has every input, so the game drives it again without a picture, and the button of the exercise is pressed at the two moments that were chosen. All the rules of an exercise in a drive hold by that. `game/session/src/all/lesson.rs` does it, on a thread of its own.
- **Measured with laps of the owner** (2026-12-28): a piece of 5 s was looked for every 2 s around a lap of the Möwenkai and one of the Rabenkamm. All 91 were found, in 1.7 s at most, in a drive of 6 minutes. It takes 3 to 5 microseconds for each tick of the drive, so 10 to 20 s after an hour of driving.
- **Without a recording there is no exercise,** and the player reads why. The game keeps the last 100 drives. The estimate from the path alone, with its limits of 0.5 m, 1 m/s and 3°, isn't built. Whether anybody misses it is still to be decided.
- The bar has a line "Practise" with "From here", "Until here", "0.1 s back" and "0.1 s on". The last two also stop the film. The slider keeps its 2 s in the pause.
- It works from the start screen as well, and the drive begins with the exercise then.
- The first drive through the piece is the ghost, as after the button in a drive.
- The car, its setup and its aids are those of the recorded drive, and the player's own car is back once the exercise is over. In the new recording both changes are reloads.
- A pause writes out what there is of a recording, so the last second of a drive can be practised too.
- What the recording can't say is what the hands were doing: the filter goes on from where a wheel and pedals would have been, and a shift by hand less than 3 s before the start doesn't hold the automatic back.

Steps 1 and 2 touch `game/session` and `game/hud`, where the race rules are being worked on too. `types` belongs to all packages. So look at those branches before the start, and merge early.

## 6. What the owner should try

1. Is 2.5 s of lead-in right? Too short to get ready, or too long to wait for the hundredth time?
2. Does the handover feel natural with the gamepad, with the brakes on and in the middle of a bend?
3. Do the marks for steering and pedals help, or are they in the way?
4. Do the attempts restart too early after a mistake?
5. Is A a good button, and does one think of pressing it before the corner?

**Not tested by anybody:** a real steering wheel. [WHEEL-TEST.md](WHEEL-TEST.md) gets a handover in a bend and a restart under load, before somebody with a wheel gets a test version.

## 7. Decisions

By the owner on 2026-12-27:

1. **The car drives itself first,** with a countdown.
2. **A scenario may change what the game offers:** cars, setups within their limits, tyres, aids, opponents.
3. **A new exercise from the agent begins by itself** after the present attempt.
4. **The first version is repeating a corner, without an AI.**
5. **Attempts repeat by themselves,** after the end point and after a mistake. A button restarts at any time.
6. **All four are shown:** time, ghost, key speeds, list of attempts.
7. **Opponents get a start and a strength,** and no orders.
8. **The first part begins now,** and the rest after the second track, the race rules and the touring car.

Chosen while writing, and open to change: the buttons A and X, the times of 1.5 and 2 s, what counts as failed, that aids can't be switched during an exercise, that exercises aren't kept in the first part, that the ghost comes before kept laps, and that the MCP server works through files.
