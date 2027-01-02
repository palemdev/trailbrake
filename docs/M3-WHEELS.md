# M3: wheels

Status: 2026-12-24. The owner made the decisions in section 8 that day. Steps 1 to 6 are built and tested with stock Rust on the Mac, with programs in place of a wheel. Nobody had run it with a real wheel or on Windows then, and nothing of it was proved. On 2026-12-29 the owner said that it was tested with direct drive.

## Overview

The game drives with a wheel and pedals, and the wheel pushes back as the car's steering would. **Nobody who builds it has a wheel**, so the plan is made around that.

1. **Programs stand in for the wheel.** One is a wheel in the simulation, for how the force behaves. The other is a wheel that the computer believes in, for everything between the game and the driver. Both were tried for this plan, and both run on the Mac.
2. **The force is already there.** The physics works out the steering rack's force in every tick. M3 turns it into torque at the rim, adds what keeps the rim calm, and changes nothing in the physics. Best laps and recordings stay.
3. **The force has a thread of its own,** 1000 times a second. By the picture's rate a rim swings by itself, and kerbs can't be felt.
4. **A strong wheel can hurt, so the game counts on being wrong.** It finds out which way the wheel turns before it pushes, starts weak, and one small part has the last word on every number that goes out.

What no program can tell is how it feels. So M3 ends in two stages: **built**, which needs no wheel, and **confirmed**, which needs a person who has one.

## 1. Where things stand

Read in the code at d288238.

| | Now |
|---|---|
| Rack force | In every `Snapshot`, in N. At most 1402 N in a steady bend. It centres the wheels, also with the gyroscopic part. |
| Missing in it | Scrub radius, so braking on one side doesn't pull. Caster is 4°, and nobody could judge it yet. At a standstill there is no force at all. |
| Input | `RawInput` once a frame. `game/input` limits steering by speed and slows it down, which is right for a stick and wrong for a wheel. |
| Devices | The backend opens gamepads only. A wheel does nothing. |
| Assigning | Keys and buttons, no axes |
| Threads | The car's thread runs at 1000 Hz. The backend may be called from the main thread only. |
| Recording | Holds the finished steering and pedals of each tick, so a wheel changes nothing in it |

### The force, measured

By a scratch program on an Apple M1 Pro, with stock Rust and the real physics on warm tyres. The made-up wheel has a rim and motor of 0.05 kg m², 0.1 N m of friction, a motor that lags by 2 ms, and 900° from stop to stop. These four are **estimates**.

**Torque at the rim over a practised lap,** 1:1 as in a car without power steering:

| | Half of the lap below | 90% | 99% | Most | Largest change in 1 ms |
|---|---|---|---|---|---|
| Usual line | 7.9 N m | 11.7 | 12.9 | 13.3 | 0.07 |
| Over the kerbs | 7.8 N m | 11.6 | 13.2 | 15.4 | 1.41 |

That is a lot. By a maker of wheels, compact cars have 2 to 3 N m at the rim and performance cars 5 to 7.

**How often the force is renewed** matters on the ribs of a kerb, of which 90 pass in a second. The error there, at full strength:

| Every | 2 ms | 4 ms | 8 ms | 16 ms |
|---|---|---|---|---|
| Error on the ribs | 0.31 N m | 0.78 | 1.37 | 1.39 |

On smooth road 16 ms would do.

**Hands off.** The rim is let go while the car rolls at 2 to 60 m/s, with three weights of rim and two frictions, 60 cases in all. In how many does it still swing in the eighth second?

| Delay there and back, and rate | Damping | 100% of the force | 50% | 25% |
|---|---|---|---|---|
| 3 + 3 ms, 1000/s | None | 45 | 27 | 31 |
| | Fixed, 0.3 N m s/rad | 9 | 12 | 11 |
| | **0.2 + 0.2 × inertia × speed** | **0** | **0** | **2** |
| 5 + 5 ms, 500/s | The same | 0 | 0 | 2 |
| 10 + 10 ms, 250/s | The same | 17 | 0 | 1 |
| 20 + 20 ms, 60/s | The same | 40 | 16 | 1 |

- Players of other games complain about the same swinging on straights, and damping is the usual cure there too.
- Damping has to grow with the car's speed and the rim's inertia, so the game must know the inertia.
- A weak force isn't calm by itself: the car weaves on its own then.

**The wrong direction.** Some wheel, driver or library always has the sign the other way round. Then the car's force drives the rim away from the centre, and the damping drives it too. Let go at 5°, in 48 cases of speed, delay, inertia and friction, the fastest rim:

| Force | Nothing done | Every push fades on a fast rim |
|---|---|---|
| 100% | 6181 °/s | 1754 °/s |
| 40% | 2840 °/s | 1352 °/s |
| 20% | 1972 °/s | 1258 °/s |

- At full force the rim has turned by 45° after 0.2 s. Nobody reacts in that time.
- The fade takes away the push between 900 and 1300 °/s. **It has to take every push.** To take only those that speed the rim up sounds better and does nothing at all here, since the game believes that it is braking.
- It costs nothing: with the right direction, as few rims swing as without it.
- The game can notice the mistake, by a rim that turns at over 900 °/s against the push for 0.1 s. At 40%, that found 34 of the 48. Another 12 never got going, and 2 reached the stop. But by then the rim had turned by 180° or more. **So the direction must be known before the first drive,** and this is only the net below.

**Laps through the wheel.** The test driver steered by torque on the made-up rim, and lapped cleanly in 115.75 s, against 115.61 s without a wheel. With 20 + 20 ms and 60/s it was 115.81 s. So the driver doesn't need a good force, and lap times can't judge one.

### The stand-ins, tried

| | On this Mac | In Docker's Linux, on this Mac |
|---|---|---|
| Wheel and pedals | SDL's virtual joysticks, which `platform_test.c` uses already | A program that is a USB wheel to the kernel, by `uinput` |
| Force | The test program defines SDL's force functions itself | The real way: SDL 3.4.20, the kernel, the program |
| Result | Recognised as a wheel, and the force centres its rim. Turned round, it runs away. | Recognised, and centres its rim |
| 1000 times a second | With a real-time thread, never more than 0.1 ms late in 5 s. With an ordinary one, 362 of 4801 came over 0.5 ms late. | Reached, but with gaps of up to 14 ms. This Linux is no measure of time. |
| The base stops answering for 1.5 s | Not tried | **SDL's call blocks for 1.5 s** |
| The game is killed while it pushes | Not tried | The kernel ends the force at once |

By the kernel's source, a base that never answers may block a call for 30 s.

**What stands in for nothing:** Windows. Its way is DirectInput and the maker's driver, and most testers use it. A virtual wheel there (vJoy) has trouble with signed drivers on Windows 11 by reports in forums. Wine might reach the kernel's virtual wheel by its source. That needs the Linux PC and wasn't tried.

## 2. In and out

**In:** wheels with one force axis, separate pedals, several USB devices at once, a page to set them up, buttons and paddles, strength and a few settings of the force, a display of the force, a report file for testers, Linux and Windows.

**Out:** clutch and H-shifter (the clutch works by itself as before), handbrake, lights and displays on wheels, motion seats, effects that aren't in the car such as a shaking engine, profiles per car, wheels on the Mac (Apple's old service for it is nothing to count on), and changes to the physics. Caster and scrub radius come after somebody has felt the force.

## 3. Design

### Who does what

| Thread | Does |
|---|---|
| Main | Events, menus, the setup page. Reads buttons as before. |
| The car's | In each tick: takes the newest angle and pedals, steps the car, works out the torque, limits it, and hands it over |
| The eyes, new, in the backend | Every millisecond: read all axes |
| The motor, new, in the backend | Every millisecond: sends the newest torque. It alone calls SDL's force functions, which SDL says aren't safe from several threads. It never waits for SDL's lock on joysticks, which SDL holds while it looks for new devices. The two were one thread at first, the exchange, and the review showed that the force then stays on for as long as the lock is held. |

- The car's thread and the exchange swap numbers by one function that only copies and never waits. It is the one function of the backend that may be called from another thread than the main one.
- The session doesn't know the backend. It gets the wheel through a trait, as it gets the recording through `Tape`. `()` is no wheel.
- Steering and pedals of a wheel no longer wait for a frame. Paddles and buttons still do.
- **A base that hangs** stops only the motor's thread, and its axes count as old then. The car's thread sees that its numbers are old, and the game pauses as if the wheel were unplugged. On quitting, the game waits at most one second for that thread and then ends anyway.
- If one call takes longer than 2 ms, the exchange goes down to 500 and then 250 a second, and the report says so.

### From rack to rim

A new crate, `game/wheel`, of plain functions that know neither the backend nor the physics.

| Part | How |
|---|---|
| Force of the car | Rack force × steering arm × the car's lock ÷ half the rim's range × strength. At 900° that is 0.0085 N m for each N. |
| Damping | 0.2 + 0.3 × inertia × speed, in N m s/rad, and at most half of inertia ÷ delay. Section 1 measured with 0.2 in place of 0.3. The rest is a margin, since a rim that is heavier than believed swings. |
| Standing | More damping below 3 m/s, about 0.8, since a parked wheel would be limp. An estimate. |
| Stop | If the base turns further than the car, a firm spring at the car's lock |
| Fast rim | Every push fades from 900 to 1200 °/s, whichever way it points. Up to 1300, a rim at 40% still got to 1425. |
| Slow device | With more than 12 ms there and back, strength is held to 50%, since 100% swings there |
| Narrow range | If the car's wheel turns by less than 900°, strength is held to what such a range takes: 51% at 720°, 28% at 540°, 12% at 360° and 7% at 270°, and half of that for a slow device. The page says the number. |

**Narrow ranges:** if the car's wheel turns by half as much, the same force is twice as strong at the rim, and there after half the way, so it is four times as steep. What counts for a calm rim is strength ÷ range². Until 2027-01-02, `wheel_lab check` tried the usual force only at 900°, and nobody noticed that at the start strength of 40% up to 21 of 60 rims swing at 540°, and about 31 at 360°. Then all three cars were tried with four delays, from 270 to 1440°, with and without the strongest bumps:

- Up to 80% of how steep 100% is at 900°, none of 60 swings at any range. At 90% one does (GT3, 540°, 5 + 5 ms, which counts as slow and now gets only half), at 100% up to 5, and at 125% up to 17. All of these are shares of the whole strength, also for the slow ones. Of those that count as quick, the slowest, with 5 + 4 ms, has 1 or 2 of 60 at 100% and none at 90%. So 80% is the limit up to 720°, and from there it grows to 100% at 900°. From 900° on, nothing has changed.
- With that limit, asked for 40% and for 100%, none swings and none is locked by mistake at ten ranges from 180 to 900°.
- At 540°, the force at the start strength is 72% of what it was, and still stronger than at 900°. At 360° it is 32%, and at 270° 18%. With a slow device, more than 12 ms there and back, it is half of that: 36% at 540°, which is 0.6 times the force at 900°, then 16% and 9%. At 720° it is 64% there, and with a quick one as before.
- Only the car's force is held to it. The most that may go out still goes by the strength that the player chose, as before, or the ribs of kerbs would be cut off.

**Strength** is a share of the real car's force. It starts at 40%, at most about 5 N m on the road, which is what that maker gives for performance cars. On a weaker base it starts at what the base can do. That is the first number to ask testers about.

**The base's own strength** can't be read: the game sends a share of the most that it can do. So the setup asks for it, with a list from 2 to 35 N m, which the strongest base on sale has as far as we found. "I don't know" counts as 40, so that a mistake makes the force too weak and never too strong.

### The last word

A limiter sees every torque just before it leaves. It knows nothing of cars.

| State | Force | Leaves it when |
|---|---|---|
| Off | None | All permissions are there → Rising |
| Rising | Its share grows from 0 to 1 in 0.5 s | → On, or a permission goes → Falling |
| On | As worked out | A permission goes → Falling |
| Falling | Its share goes to 0 in 0.1 s | → Off |
| Locked | None | The player switches the force on again |

- **Permissions,** all needed: set up, a drive is running, the window has the focus, the wheel is the device in use, and its numbers are at most 50 ms old.
- **Always:** never more than the limit in N m, and never a change of more than 2 N m in 1 ms at full strength. The kerbs need 1.41.
- **A thread that is late** makes up for the time that it missed, but the force changes by at most 2 ms' worth at once.
- **Locked** follows if the rim turns at over 1050 °/s against the car's force for 0.1 s, which is what a wrong direction looks like. Damping doesn't count, since it is against every movement. The quickest arms of the test driver reach 981 °/s. The game says what happened, and one press in the pause menu switches the force on again. The lock outlasts another setting, a pulled plug, another car and another drive. Besides that press, only a passed test of the motor ends it.
- The backend checks size and age again in C, so a mistake or a hang on the other side can't get past it.

This is a candidate for level 1 (section 8): in whole numbers it is small, and what it promises is easy to say.

### What happens when

| Event | The force | The car |
|---|---|---|
| Pause, menu, lost focus | Falls in 0.1 s | Pauses, as now |
| Going on | Rises in 0.5 s | Its steering is where the rim is |
| Reset, put back, F5 | Falls, then rises | The same |
| Fault of the simulation | Falls | As now |
| Wheel or pedals unplugged | Gone with the device | Pauses and says what is missing, as for a gamepad |
| Plugged in again | Rises after going on | Known by its USB number and name, and needs no new setup |
| Another device is used | Falls | That one drives. The wheel takes over again by a pedal or button, **not by turning**, since the force turns it too. |
| A pedal that hasn't moved yet | | Counts as not pressed until it was seen at rest once. SDL reports the middle until then, which would be half throttle. |
| The game crashes | The system ends it. Seen on Linux, not yet on Windows. | |
| The wheel's plug is in and it answers, but it always reports the same angle | **Stays,** as for a hand that holds the rim still. The game can't tell the two apart. | Drives on with that angle |
| The whole process is frozen, as by a debugger, or the base no longer listens | **May stay at the last value.** Nothing in the game can prevent this, only the switch on the base. | |

### Setting up

A page in the settings, by mouse, keyboard or gamepad. The wheel's own buttons don't move through it, except that Back leaves it: hands belong off the rim for the test. Nothing pushes before its last step.

| Step | The player | The game learns |
|---|---|---|
| 1. Wheel | Turns it fully left, then right | Device, axis, direction, ends |
| 2. Pedals | Presses each one fully, twice | Device, axis, rest and end. Two pedals on one axis work too. |
| | Takes the feet off both | Whether they rest where they should. Somebody who still pressed one when they said that it was done would have it turned round: full throttle without a foot. |
| 3. Range and strength | Says how far the wheel turns (900° at first) and how strong it is | What can't be read |
| 4. Buttons | Presses one for each control, or skips it | As for the gamepad now |
| 5. Force | Takes the hands off and presses a key | See below |

**Step 5** is `Trial` in `game/wheel`. Two pushes grow slowly to each side, up to at most 1.5 N m, until the rim has moved by 2°. They show the direction and the friction. Two short ones then show the inertia and the delay. In between, the rim is braked gently. It takes about 6 s. There is no force, and the page says why, if:

- the rim doesn't move, or somebody holds or turns it
- the pushes don't agree with one another
- it moves by over 40° or faster than 230 °/s
- it seems lighter than any rim is. Then the base is far stronger than the player says, and every force would be too.

Driving works anyway. What it showed on 200 made-up devices, half of them with the sign turned round: all directions right, the rim never went further than 27° or faster than 155 °/s, the inertia came out at 76 to 100% of the real one, and the delay at most 3.6 ms too long. Of 2000 tries with hands that pulled at random, 896 found the direction, and none a wrong one.

Then there are strength, damping (100% is the rule above), the car's range (540, 720 or 900°), where the brake is full, and a small dead zone for each pedal. All of it is kept per device.

### The menus by the wheel

Once the wheel is set up, its buttons lead through every menu, so that no keyboard or gamepad is needed any more. The owner asked for it on 2026-12-28.

- On the wheel's page, below the buttons for the road, "Button in the menus" gives a button to each of up, down, left, right, choose, back, "Default, delete", and the tabs before and after. The same button can also have a job on the road, since the two never count at the same time.
- **A D-pad gives the four directions by itself.** SDL has it as a "hat", and the backend turns it into buttons from 128 on, so it can also be put on anything else.
- `game/input` knows which button is what, `Desk::press_of` says what it means now, and `menu` does the rest. A button that has a job in the menus never does its job on the road while a page is open. While the page waits for a new button, Back's own ends the wait, and Choose's can't become another one for the menus, or the wheel alone would get no further.
- The hints below a page name the wheel's buttons by their numbers, once one of them was used. What is on none has no hint.
- `steering-wheel.txt` keeps them. **A version of the game from before refuses a file that has them,** and wants the wheel to be set up again.

### What one sees

- A bar for the force on the display, red where the base can do no more. It can be switched off.
- The drawn steering wheel turns as far as the real one. With any other device, and in other cars, it goes by the front wheels with a ratio of 12, as before. The car has 14.
- The game has no F3 display. So the wheel's page shows the delay, the inertia and the state, and `wheel.txt` has the rate.

### The report

`wheel.txt`, beside the recordings, written by the setup and after each drive. It has the device's name and USB numbers, what SDL says it can do, everything that step 5 measured, rate and gaps, how often the base was at its limit, each lock with its reason, version and system. It holds nothing about the person. A tester sends it by hand, with the newest recording. The game can work out the car's force again from that recording, so a report such as "it jerked in the hairpin" can be looked into without a wheel.

## 4. Steps

| | Package | Delivers | Check |
|---|---|---|---|
| 1. The force | `game/wheel`, `simlab/wheel` | The torque's rules, and the made-up wheel around the real car. It now also has the 16-bit steps of a real sensor, standing, and hands that hold the rim loosely. | The limits below |
| 2. The last word | `game/wheel/limit` | The limiter | Each row of its table, 10 million random orders. Its proofs come later. |
| 3. The exchange | `backend` | The thread, a real-time one where the system has that, axes of all devices, the one new function, both stand-ins | Both stand-ins: reversed, hanging, unplugged, refusing the effect, dying. `backend/tests/wheel.sh` on the Mac, and `wheel_linux.sh` in Docker. |
| 4. The wheel drives | `types`, `game/input`, `game/session` | `Source::Wheel`, calibration, past the limits for sticks, the trait | Recordings play back to the same hashes. Gamepad and keys give the same bits as before. |
| 5. Setup and display | `game/settings`, `game/src/screens`, `game/hud`, `game/view` | The page, assigning axes, the bar, the report | The page by a script, with stand-ins that answer wrongly at each step |
| 6. Together | all | A whole drive with the stand-in | **First test version,** for the owner |
| 7. Review | all | An agent that hasn't worked on it plants bugs, first of all in signs, limits and states. Then `ci.sh`, `game/check.sh`, Windows, `NEWS.md`. | Every planted bug is noticed. **M3 is built.** |
| 8. A real wheel | all | Sections 6 and 8 | **M3 is confirmed** |

Steps 1, 2 and 3 are independent of each other, and also of M4. **Step 4 waits for M4's step 5,** since both change the session, and has to serve races too.

**Owed to Linux:** the owner can't reach the Linux PC for now. As in M4, everything is compiled by stock Rust until then. Before a merge into `main`, `ci.sh` has to pass there with the proofs. That happened on 2026-12-26, after the merge, see "Owed on the Linux PC".

**Limits for step 1,** in the 60 cases of section 1:

| | Limit |
|---|---|
| Still swinging after 8 s, up to 5 + 5 ms | None at 100% and 50%, 2 at 25% |
| The same at 10 + 10 ms, with strength held to 50% | None |
| At 360, 540 and 720°, asked for 100% | None |
| Standing | Doesn't move by itself, and comes to rest within 0.5 s of a push |
| Inertia or delay measured wrong by half | At most 3 of 60 swing |
| Wrong direction, at the start strength | Never above 1400 °/s, and for a device that reports only every 8 or 16 ms, 12 °/s more for each ms, and locked or at rest in at least 46 of 48 cases |
| Right direction, hands off | Never locked |
| Laps through the wheel | Clean, within 0.5 s of the lap without |
| Time in a tick | At most 2 µs |

**What steps 1 and 2 showed,** by `simlab/wheel` and with stock Rust on the Mac: all 24 checks pass, and the wheel's part of a tick takes 0.02 µs. The limiter kept its promises in 10.8 million random orders.

- A wheel that turns the sign round gets to 1377 °/s at 40%, and is locked or at rest in 48 of 48 cases. At 20% it gets to 1206 °/s and is locked in 38 of 48. **It may still reach the stop,** 450° away, before that. So the setup has to find the direction, and this can't replace it.
- With the car standing or nearly so, there is too little force to tell a wrong direction from a player who turns the wheel quickly. There, only the fade and the setup protect.
- Two of 60 rims swing if they are twice as heavy as believed.
- The driver laps in 116.05 to 116.12 s through the wheel, against 115.90 s without.

**For step 3,** on the Mac: 99.9% of the exchanges at most 0.5 ms late over a minute, and the car's thread loses no tick while the base hangs for 5 s.

**What step 3 showed,** by `backend/tests/wheel.sh` on the Mac, plain and with the address and thread sanitizers, and by `wheel_linux.sh` in Docker:

- 1000 exchanges a second, none over 0.5 ms late in 5 s, and the longest gap 1.12 ms. The full minute hasn't been run, and neither has a game beside it.
- While the base hangs, neither the car's nor the main thread waited more than 2.4 ms. A base that never answers holds up the end of the game by one second.
- A wheel is unplugged, refuses, or is slow; four devices take turns; and the force that nobody renews ends after 50 ms.
- Through SDL and the kernel of Linux, the rim centres, survives 1.5 s of silence, and is let go when the game is killed.

**Known limits:** SDL holds a lock while it *opens* a device's force. A base that hangs just then would stop the main thread too, which can happen in the setup or at the start, but not while driving.

**Bases that let the force go,** since 2027-01-02: a player with a Simagic Alpha Mini reported that the force fades after a few seconds. With a test version that does what is below, they drove a whole session without "changes or gaps". The likely cause:

- SDL 3.4 counts an effect's length in us with 32 bits. On Windows and the Mac, an endless one becomes one of 4,294,966,296 us. By [another game's report](https://github.com/OverkillLabs3/driveclub-recomp/issues/239) with the same base, its driver keeps only 16 bits of that in ms, and lets go after about 35 s. Starting the effect again helped there.
- So the motor starts the effect again after 5 s, as soon as the force is weak, and after 10 s at the latest. Linux has a true endless effect and doesn't need it.
- The case `lasting` in `backend/tests/wheel_test.c` checks the times.

**"Bumps and kerbs",** since 2027-01-02: the player with the Simagic Alpha Mini found the road "quite flat". On the Falkenbruchring, the bumps of the road shake the rim on a straight by 0.05 to 0.12 N m at full strength, and by 40% of that at the start strength.

- The setting makes what is quicker than about 5 Hz in the car's force up to three times as strong, and twice for a base that is slower than 12 ms. Nothing in the car changes, so best times stay. At 100% the force is the same to the last bit.
- At 300%, 2.0 to 2.4 times as much shake reaches the rim, by `wheel_lab road`. The limiter has the last word as before.
- What is quick also comes from the rim itself. `wheel_lab check` lets go of 60 rims at the most for four delays, and with none of the three cars does one swing. At 400%, one to five of them did in the GT3 and the touring car, and with a slow base one did from 250%: hence these limits. A lap with loose hands stays on the line.
- Smooth kerbs stay smooth: entries and the apexes of slow corners have no ribs, by [M2-KERBS.md](M2-KERBS.md).

**"Minimum force" and "Soft start of the brake",** since 2027-01-02, both 0 by default: see [INPUT-TUNING.md](INPUT-TUNING.md). `steering-wheel.txt` has them only if they aren't 0, since an older game refuses a file with a field that it doesn't know.

**What the stand-in for Linux needs,** since it took a few attempts: two `--device-cgroup-rule`, but not `privileged`; device files by `mknod`; and, without udev, `SDL_JOYSTICK_DISABLE_UDEV=1` and `SDL_JOYSTICK_DEVICE`. SDL takes a device for a joystick only if it also has a Y axis and a trigger or a further axis.

**What step 4 has so far:** the types, the Rust side of the backend, and in `game/input` the calibration (`RigReader`), the buttons, and how a wheel takes over from other devices.

- Rim and pedals go through the filter as they are. The rim is tied to the road wheels, so nothing may lie between them.
- The steering lab prints the same bytes as before for the stick, the keys and the mouse, in all 280 checks.
- 31 bugs were planted in the new code. The tests caught 27 at first, and all of them after four additions.
- The way for the car's thread was tried from a second thread with a real backend, but no device: it refuses a number that isn't one, and works no more once the backend has ended.

**The setup and the seat** are built and tested too, without a page or a car yet:

- `RigFinder` in `game/input` finds the axes, and `Trial` in `game/wheel` tests the motor.
- `game/wheel/seat` is the one place that decides whether there may be a force. Without a passed test of the motor there is none, for three reasons that don't depend on one another. After a stall of over 50 ms, a lost device or a car that was put elsewhere, it begins from nothing.
- `game/wheel/file` keeps a setup by the USB numbers and names of its devices. A single mistake in the file refuses all of it, and then there is no force until the wheel is set up again.
- 52 bugs were planted in the first three. The tests catch 44. Of the other 8, 4 take away one of several safeguards for the same thing, and 4 make no difference that a player could meet.

**What steps 4 and 5 are now:**

- `game/session` has the `Cockpit`: the wheel on the car's thread, for a drive alone and for a race. There is a force only while the wheel drives, nothing is paused, and the main thread has been heard of in the last 500 ms.
- `game/wheel/desk` has the page and says what should be. It gives no orders, so a page that closes in the middle of something leaves nothing behind. `game/src/wheel.rs` is the one place that carries them out.
- The setup is kept in `steering-wheel.txt` and the report in `wheel.txt`, both in the player's folder.
- If the setup is saved while a box of buttons isn't plugged in, that box's buttons are lost and have to be chosen again.

**What step 6 showed,** by `game/ride.py`, which `tools/macos/check` runs. The whole game runs with a made-up wheel (`game/base.c`): a motor of 8 N m, a rim with a weight and friction, a delay of 4 ms, and a hand that holds, throws or lets go. It looks at the torque that the rim feels.

- The setup, by keys, for a motor that turns either way: nothing pushes before the test, the test takes at most 0.7 N m and moves the rim by 8°, and it finds the direction both times.
- In a bend to the left the rim is pulled to the right with 3.4 N m, and the other way round. Hands off, it is within 1° of its middle after 2.5 s. The torque never changes by more than 0.4 N m in a ms.
- The force ends after a pause (108 ms), an unplugged wheel (7 ms), a key that takes over (106 ms), a motor that refuses (14 ms), and a rim that is thrown (271 ms), and it stays away.
- **While a base hangs, it keeps its last force:** 407 ms for a hang of 400. Nothing in the game can end that, as section 3 says.
- The first try on screen showed that Enter pressed twice went past the question about the strength, and left the focus on "Drive without a force". Now each step begins with its first line, and what is still held counts for nothing.

**What the review of step 7 showed.** An agent that hadn't worked on it planted 101 bugs. The tests noticed 71. Of the other 30, 8 are covered by another safeguard or can't be met by a player. It found no way to a force before a passed test, and no wrong sign. It did find these, and all are mended and have a test:

- The lock after a runaway went away as soon as any setting changed, and by its reading also with another drive or a pulled plug.
- The force stayed on while SDL held its lock (see the threads in section 3).
- "I don't know" counted as 25 N m, and there are stronger bases.
- A turn that was 40 ms late could turn the force round by 12.8 N m in one step.
- Four devices that were replaced by four others between two frames were lost.

One more came up afterwards, through a ride on a computer that was too busy: the rim's rate was taken anew every ms, also if the device had told nothing new. With a report only every 8 or 16 ms, which older wheels may have, it fell and rose between two of them. With a wrong direction, only 12 of 48 made-up wheels were locked, and the rim reached 2300 °/s. The rate now comes from the time between two reports, and `simlab/wheel` tries slow ones too: all 48 are locked or at rest. The rim gets a little faster there before that, 1466 °/s with a report every 8 ms and 1568 °/s with one every 16 ms, against 1377 °/s. The game can't know of it sooner, and the lightest rim gains 12 °/s in each ms.

A throw on an awake computer then showed that one report that came 3 ms late was enough to restart the count of the lock, since the rate sank meanwhile. It now waits 4 ms longer than the last report took.

The backend's tests in a Linux container (debian:sid) found another: the first force that a Linux build gives to the wheel had no certain strength, since GCC from version 15 on clears only the first member of a union by `{ 0 }`. It is now cleared as a whole.

New tests and rides are for 17 of the 22 bugs that mattered. **Not covered yet:** a pedal's state that a new drive forgets, a running test that a new drive doesn't clear (its page can't be left for one), one of two ways in which a refused motor counts, and the settling time of 50 ms.

**What stays, and has no remedy in the game:** a player who says 2 N m for a base of 25 and holds the rim during the test feels up to 19 N m. The page asks for the real number and for hands off, and says why.

### Owed on the Linux PC

**Done on the Linux PC on 2026-12-26:** everything below except the limiter's own proofs and `wheel_linux.sh`. The memory safety of all named crates is proved, the made-up wheel gets through `tools/offscreen`, and Windows under Wine gives the same bits. The first look for a wheel takes the backend's thread about 22 ms, since it asks for its priority over D-Bus, so the tests wait for it. The list as it was:

- `ci.sh`, and with it the proofs of memory safety for `game/wheel`, `game/wheel/limit`, `game/wheel/seat`, `game/wheel/file`, `game/wheel/desk`, `simlab/wheel` and everything that changed: `types`, `backend/tb_backend`, `game/input`, `game/session`, `game/settings`, `game/hud`, `game/view`, `game/src`
- the limiter's own proofs (section 8)
- `game/check.sh`, which now has the ride with the made-up wheel too. `tools/offscreen` lets only one gamepad through, by a list for gamepads, which should leave the made-up wheel alone. Nobody has tried it.
- `tools/windows/check`, which compares the Windows build with the proved one
- `wheel_linux.sh`, which needs a real Linux. `backend/tests/platform.sh` and `wheel.sh` pass in a Linux container on the Mac (debian:sid), plain and with the address and thread sanitizers.
- `backend/tb_backend/layout` as Rattle lays the structs out. Stock Rust and C agree on the Mac.
- the build of `tools/windows/setup` and `build` on Linux, since both were changed for the Mac

## 5. Shared changes

| Where | What |
|---|---|
| `types` | `Source::Wheel`, events of wheels, and the numbers that are swapped. It proves everything again, so once and early. |
| `backend/include/tb_backend.h` | New functions and structs, with their size checks. The rule about threads gets its one exception. |
| `tools/check_packages.py` | `game/session` may use `game/wheel` |
| `sim/stock.sh`, `tools/windows/build`, `tools/macos/common.sh`, `ci.sh` | The new crates |
| `docs/CONVENTIONS.md` | The sign and unit of torque at the rim: positive turns it left, like the rack force |
| `docs/PLAN.md` | M3 has two stages |
| Physics, car and track files, kept laps, format 4 | Nothing |

## 6. How it is accepted

**By the owner, without a wheel,** after step 6. A stand-in is loaded with the game, as `game/hands.c` is for `game/check.sh`, and the gamepad's stick is the hands on its rim. On the Mac this way of loading is untried.

1. Drive a lap with the gamepad and one with the keys. Is everything as before?
2. Go through the setup with the stand-in. Does each step say clearly what to do? Do it wrong on purpose.
3. Drive with it and watch the bar. Pause, reset, change to the gamepad, pull its plug.

**By a person with a wheel,** after step 7. They need the game, one page of instructions, and about half an hour (an estimate).

1. **First with the hands off the rim** and the base's own limit low. The setup, then rolling slowly.
2. Three laps at the start strength. Is the direction right? Does it swing on the straight? Can you feel the front tyres give up in the hairpin, and the kerbs?
3. Strength and damping up and down. Which would you keep?
4. Pause, switch windows, pull the plug, and quit while driving.
5. Send `wheel.txt`, the recording and the answers.

[WHEEL-TEST.md](WHEEL-TEST.md) is that page of instructions.

**What only a person or a real wheel can tell:**

- how it feels: weight, damping at 100%, the loss of grip in front, the kerbs, and whether 40% is a good start
- whether a real base takes 1000 changes a second, what its delay is, and what its driver adds
- whether the test of the motor works by a hand's breadth from a real person: rims that aren't balanced, stiff belts, cogging
- whether DirectInput on Windows gives a motor to a game in a window, and takes it back when the game loses the focus or crashes
- whether real pedals and wheels are told apart, and whether the words of the page are clear

Until somebody had done this, the wheel was marked **experimental** in the game and on itch.io, and there is no force until the player has gone through the setup. Since the test with direct drive, the website and itch.io no longer say so, by the owner's wish of 2026-12-29. The game's own text changed the same day, and reaches players with the next release.

## 7. Risks

| Risk | Response |
|---|---|
| Someone gets hurt by a strong base | No drive with force before the direction is known, a weak start, the fade, the lock, the limiter twice, and instructions that begin with the hands off and with where the base's switch is |
| It works and feels bad | Expected at first. Each part has a setting, the report has the numbers, and a tester can try three strengths in a minute. Then caster and scrub radius are looked at. |
| **Windows behaves differently,** and no stand-in covers it | As little code as possible depends on the system. The first tester should have Windows. If the Linux PC is back, Wine is tried. |
| No tester is found | M3 stays built and experimental. M4 and M5 don't need it. |
| A maker's driver adds its own damping or reverses the force | The setup measures what really arrives. The report names the device. |
| The measured inertia is wrong | Step 1 checks errors of a half. Without a clear result there is no force. |
| A base can't take 1000 changes a second | The exchange slows down by itself |
| The model of a wheel is too kind | It is an estimate in four numbers. The first report replaces them by measured ones, and step 1's checks run again. |
| M4 changes the session at the same time | Step 4 waits for it |

## 8. Decisions

Made by the owner on 2026-12-24:

1. **Work starts as soon as M4 allows it.** Steps 1 to 3 don't need M4. Step 4 begins when M4's step 5 is committed, which the agents settle among themselves.
2. **The limiter will be proved at level 1, but not now.** Until then it is written in whole numbers, so that it can be, and tested. To prove: it never exceeds the limit, never changes faster than allowed, and without permission is at zero after 0.1 s and stays there. The two parts at level 1 so far have about one and three lines of proof for each line of code.
3. **Brake balance on a button comes later, on its own.** It changes the car during a lap, which recordings can't hold, so it needs a new format.

4. **It is released as experimental, and testers on Windows try it with their wheels.** The game and the page on itch.io say so. That release needs its own go-ahead, like any other. M3 is done once a tester with a direct-drive base has confirmed it.
5. **If the Linux PC is still out of reach by then, this release may be for Windows only, without `ci.sh`, without proofs and without a test on Windows before it.** The checks on the Mac have to pass. The news say that nobody has run it on Windows yet, and there is no force until the player has gone through the setup. `ci.sh` is still due before the merge into `main`. The upload from the Mac goes by `tools/publish --from-mac`, which needs the owner's sign-in for itch.io and the Discord webhook.

## Sources

- SDL 3.4.20, [its source](https://github.com/libsdl-org/SDL): threads, wheels that it knows, effects on each system
- Linux: [force feedback](https://docs.kernel.org/input/ff.html), and `uinput.c`, `ff-core.c` and `evdev.c` of version 6.15
- [Wheels under Linux](https://github.com/JacKeTUs/linux-steering-wheels), a list by users. Most direct-drive bases work with drivers of the kernel, some with an extra one.
- Torque in real cars, [by Fanatec](https://www.fanatec.com/ww/en/explorer/products/racing-wheels-wheel-bases/how-realistic-is-fanatec-torque-compared-to-a-real-car/), whose business is wheels
- Swinging and damping: [Fanatec's forum](https://forum.fanatec.com/discussion/comment/84654), [a guide to settings](https://simracingcockpit.gg/direct-drive-wheel-settings-guide/)
- [vJoy and Windows 11](https://www.github.com/shauleiz/vJoy/issues/57)
- Wine's `bus_udev.c`, for its way to the kernel's force
