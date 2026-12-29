# Race rules

Status: a plan, revised on 2026-12-27 after a review by four independent reviewers. Steps 1 to 4 are built, and 4b and 4c, "Off the track" and the reference lap, with its new limits for later laps. So races alone in the game have the rules, and step 5 brought them to servers, as messages. With step 6a, time gained costs seconds alone in the game, and since 2026-12-29 on servers with `rules = penalties`. Alone it is the usual setting since the owner tried it on 2026-12-28. The lines "Off the track" and "No penalty" were taken out again on 2026-12-28. See "What step 1 found" and the four after it in section 4, and "What step 4c found", "After step 4c" and "What step 6a found" in section 9. [PENALTIES.md](PENALTIES.md) plans points for contact, the black flag and other judges, such as an AI. **Section 8 has what was decided overnight, for the owner to confirm. Section 9 has what they decided after their first two races:** "Off the track", a ready reference lap, and seconds.

## Overview

Races get a judge. It shows flags, takes away the power to disturb from whoever drives dangerously, and says who drove into whom. Later it can add seconds to a result. It is a part of the race itself, so it works alone, on a server and in a recording, on any track and with any car.

1. **Protection comes first.** Whoever drives the wrong way, stands on the road or keeps driving into others becomes see-through for a while: nobody can touch them. That helps most against strangers, and a mistake in it costs nobody a place.
2. **Then messages, and only then seconds.** A wrong penalty is worse than none. So the first test versions only say what the judge sees. Seconds are a step of their own, once the owner has seen that the messages are right.
3. **The judge only speaks up in clear cases.** In trials it found 4 of 22 hard hits by a driver who looks at nobody, and blamed the wrong car in 1 of 101 hits on one that braked for nothing. Everything else is a racing incident.
4. **Shortcuts are no problem on the Falkenbruchring today.** In 545 tries to cut a bend or run wide with the roadster, none was worth more than 0.03 s. The rule is for other cars and tracks.
5. **The computer's drivers keep the same rules,** and no longer defend against somebody who laps them.
6. **Everybody can switch it off,** and a server's owner chooses for all who play there.
7. **Qualifying waits.** On a server the best lap of practice decides the grid already. Alone it belongs to race weekends, in [RACE-WEEKENDS.md](RACE-WEEKENDS.md).

## 1. Where things stand

Read in the code at 5e594a0.

| | Now |
|---|---|
| Start | The race holds all cars on the brakes until the lights go out, so nobody can start too early |
| Leaving the road | Makes the lap invalid in `sim/timing`. In a race that changes nothing. |
| Shortcuts in a race | A lap counts if the car went through the line and through each sector's start in order. A tick in which its place jumps by more than 5 m goes through none. **What it does between them isn't looked at.** On the Falkenbruchring they are 1.2 to 1.9 km apart. |
| Being put back | To the last place where all four wheels were on the road. **After a cut that is the place behind the cut.** |
| Contact | `Together::touches` gives both cars and the speed of each blow of 0.5 m/s or more, for the last tick. Nobody keeps it, apart from tests. |
| See-through cars | `Presence::Apart` exists for each car: no contact and no tow. A race uses it for all cars or none. On a server, practice uses it for cars that were put back, and the packets have a mark for each car. **Such a car looks solid** until it is within 8 m, always for broadcasters, and always in a race alone. The computer's drivers brake for it as for any other. |
| The computer's drivers | Defend one lane before a bend, also against somebody who laps them. They get round cars that stand, brake hard or come the wrong way (`races rude`). |
| Grid | Alone: back, middle or front. On a server: by the best valid lap of practice, or of qualifying if it has one, which the countdown says. |
| End of a race | The results open 3 s after the last person is home or out, and at the latest 63 s after the first one. **A server stops the race then,** so the computer's drivers may never come home. Alone it goes on for up to 60 s behind the page. |
| Display | At the top in the middle is the mirror, or the starting lights. Notices stand below it. They go on running in a pause. |
| Recording | The race's start and what its people did. The race is driven again from that. Only races alone are recorded. |

### Measured for this plan

With stock Rust, in a copy outside the repository, with the roadster on warm tyres. A judge of about 200 lines watched races from outside, and its numbers were set by looking at the same trials. **So they are too good, and step 1 repeats them with other seeds and harder traps.**

**Leaving the road.** The computer's driver took lines that go up to 12 m beyond the road at each of the 11 bends: on the inside, on the outside, over both, and at the exit only.

| | |
|---|---|
| Tries that left the road with all four wheels | 545 |
| Best gain against the same driver on the road | 0.03 s |
| How much clean cars beat the best time of each piece of 20 m, over 300 m, after the first lap's start | 0.17 s at most, in 18,952 stretches of 52 races |
| The owner's four recorded races, 10 minutes in all | One moment off the road, after which they were put back |

Grass has 0.4 of the grip and slows the car, and walls on both sides leave no way across the infield. What wasn't tried: the GT3 car, and lines that only a person would think of.

**Contact.** Blows of 3 m/s and more.

| Trial | Who is to blame | Hits | Judged |
|---|---|---|---|
| Somebody who looks at nobody, among 11 of the computer's drivers, 24 races of 2 laps | They are, when they hit from behind | 22 | 4, all right |
| The same races, with a computer's driver behind | Mostly nobody: beside each other, or cut up at the start | 20 | 0 |
| A careful stranger, 24 races of 2 laps | Nobody | 6 | 0 |
| A car ahead brakes hard for nothing | The car ahead | 101 | **1, wrong** |
| A car ahead moves over in front of the other | The car ahead at first. Whoever hits it more than 1 s later has had some time to brake. | 27 | 9, all of the later kind |
| A car ahead is just slow | The car behind | 12 | 5, all right |
| The owner's four races | | 2 | 1: they drove into somebody at 3.4 m/s |

**What the judge misses most** are the first lap, where there is nothing to compare with yet, and places where cars brake for each other. **What it can get wrong** is a light brake test: no trial had one.

## 2. In and out

| | | Why |
|---|---|---|
| See-through cars | In, first | Work without knowing whose fault it was |
| Blue flag | In, as information | It is exact, and the computer's drivers block today |
| Yellow flag | In, as information | Warns of a car that can't be seen yet |
| "Wrong way" | In | Costs nothing |
| Contact from behind | In: a message in clear cases. Seconds later. | The one that people get angry about |
| Time gained off the road | In: a message. Seconds later. | Nothing to gain here today, but nobody knows the next track |
| Contact from the side, forcing off, weaving, blocking | **Out** | A program can't tell reliably who left too little room |
| Passing under yellow, ignoring blue | No penalty | Whether a pass had begun before is a matter of opinion |
| Giving a place back | Later | Leaving the road costs places here. Step 1 counts whether it ever gains one. |
| Qualifying alone | Later, with race weekends | It shares nothing with the judge. See the end of section 3. |
| Finished cars see-through, and the same protection in a server's practice | Later | Nobody has complained yet, and wrong way and standing cover the worst in a race |
| False starts | **Out** | The cars are held. Letting them go would only add a way to fail. |
| Driving through the pits, or stop and go | **Out** | No pit lane. Slowing down on the track as a penalty is dangerous, and hard to check. |
| Damage | **Out** | A blow costs time already. With damage, the one who was hit would pay for what no judge can decide. |
| Pit stops | **Out** | No pit lane, no fuel, and tyres last for a race of this length |
| Safety car | **Out** | For leagues and championships |
| Incident points, and disqualification for too many | In since 2026-12-28, alone in the game | [PENALTIES.md](PENALTIES.md) has them. They were out at first. |
| Race control by a person | A plan of its own | As [BROADCASTING.md](BROADCASTING.md) says |

## 3. Design

### The judge

A new crate `sim/stewards`, below `sim/race`. It knows only `math` and `types`, and gets for each tick what it needs of each car: progress, place on the track, speed along it, how much it slides, whether it is off the road or against a wall, whether anybody is steering it, and the blows between cars. It gives back flags, who is see-through, and rulings.

- **Why a crate:** `sim/race` has about 970 lines, near the limit. And a judge without cars can be tested with made-up ones.
- **Why inside the race:** the race alone decides about a race. So the judge's state is in `Field` and in its hash, and a recording plays the rulings again by itself.
- **With the rules off it isn't there:** it does nothing and isn't in the hash. So such a race is as today to the last bit, and `races hashes` proves it.
- **It never asks for a practised line,** so it works on a server without the computer's drivers. It never counts on walls, on a number of sectors or on a length of 3.96 m: a car's length comes from its body.
- **It has fixed room:** 16 cars, 4 s of the past of each, 16 open blows, and the last 32 rulings. A tick allocates nothing.
- **It is switched on like `without_contact`,** with `Race::with_rules` and `Contest::with_rules`. So no call that exists today changes.
- **The physics doesn't change.** `PHYSICS`, best laps and the time trial stay as they are.

### See-through cars

A see-through car can't touch anybody, gives no tow and gets none.

| Reason | Begins | Ends |
|---|---|---|
| Wrong way | After 2 s, faster than 3 m/s | When it drives the right way |
| In the way: slower than 0.35 of what others drive there, or than 5 m/s where nobody has driven yet | After 5 s, counted from the lights going out at the earliest | When it has been quicker than that for 1 s, so that nobody can creep on for good |
| Nobody steers it, since the player's connection stalls | At once, on servers only | With the first input |
| Drove into others: the second hit that was judged | At once | After 30 s, and after 60 s for each further one. Losing the tow is small, and driving through others would be a reward, so it doesn't last. |

| State | Becomes |
|---|---|
| Solid | See-through, when a reason begins |
| See-through, with one or several reasons | Clearing, when the last one has ended |
| Clearing: no reason, but others may be near | Solid, once there is room by the rule for cars that are put back: nobody within 8 m, and nobody arrives within 4 s. After 5 s of waiting, 8 m are enough. See-through again, with a new reason. |

- **Being put back** ends "wrong way" and "in the way", since the car then stands in a free place. A time for driving into others goes on.
- **Off the road, away or out:** nobody sees the car anyway. Times and counts go on.
- **When a server's race is over,** practice goes by its own rule. A car that is see-through then gets solid as soon as no other car's middle is within 8 m of its own.
- **One can see it:** the car is drawn half clear at any distance, and clearer when near. That is new for races alone, for broadcasters, and beyond 8 m.
- **The computer's drivers don't see it,** and drive through it like everybody.

**Could somebody use it?** Standing for 5 s costs more than driving through a queue gains. Two judged hits cost time too. But 30 s without contact in a tight bend may win places. **A stalled connection can be used,** as step 2 measured, and step 5 has to do something about it.

### Flags

| Flag | Shown to | From | Until |
|---|---|---|---|
| Blue | Whoever is about to be lapped | A solid car that still races, and is at least half a lap further, is less than 1.5 s behind on the road | It is past, more than 2.5 s behind, or no longer one of these |
| Yellow | All who are less than 300 m before the place, along the track | A car there is in the way or drives the wrong way for 0.5 s, 20 s after the start or later, and 5 s after it was put back, since it has to get going | It has driven normally for 1 s, is see-through, was put back or is out |

- **Yellow ends once the car can't be hit,** so nobody can hold it up for more than about 5 s at a time.
- **If both would show,** it is yellow.
- **Neither has a penalty.** In 52 races a car was in the way 10 times.

### Contact from behind

Judged in the tick of the blow. **All of these must hold,** or it is a racing incident:

| | Condition | It keeps out |
|---|---|---|
| 1 | The blow was at 3 m/s or more, and at least what the car's hardest braking makes in 0.25 s: 3 m/s for the roadster, 4.9 for the GT3 and the touring car, in `races judge`. In a race 3 m/s for all, since it doesn't tell the judge about brakes. | Leaning on each other. Online the other car is shown carried on by up to 235 ms, and braking alone makes that error. |
| 2 | Middles more than 0.7 of a car's length apart along the track, and less than 1.5 m across it | Side by side, corner to corner |
| 3 | They weren't beside each other in the last 2 s | Two who fight for a bend |
| 4 | The car ahead didn't come more than 0.7 m towards the other's lane in the last 2 s, from more than 0.85 of its width beside it. From nearer, it was in front already, and all move that much along a line through a bend. | Moving over in front of somebody |
| 5 | The car ahead was on the road for 3 s, touched no wall, doesn't slide, wasn't just put back, and is faster than 5 m/s | Spins, coming back onto the road, obstacles |
| 6 | It was no slower than 0.8 of what is usual there, and in the last 4 s it lost no more than 2% of its own speed there a lap earlier. What it had above that speed doesn't count. That speed counts as at least 0.95 of what is usual, or else the same trick in each lap would pass for a habit. | Braking for nothing, also lightly |
| 7 | Neither was hit by a third car in the last 1.5 s | Being pushed into somebody |
| 8 | Both were racing before that tick, somebody steered both, and the lights went out 8 s ago or more | The start, the lap after the finish, a stalled connection |
| 9 | Neither was shown a yellow flag in the last 3 s | Braking for a crash ahead |

**Usual** is the middle one of what at least two other cars did there, each by its last time. With fewer, nobody is judged: a car that brakes for nothing at the same place in each lap would look usual. So nobody is judged in the first lap, and never in a race of two.

**One blow:** touches of the same two cars belong together until they haven't touched for 1 s. The hardest one so far counts, with how the cars were at that moment. So a light tap doesn't hide the hard hit after it, also if the tap was judged as harmless already.

### Time gained off the road

This is how it is built, since step 4c with the reference lap of section 9, and since "After step 4c" there with these limits.

| | |
|---|---|
| Begins | When the car touches the ground and no wheel is over asphalt or kerb, as `sim/timing` says it |
| Ends | 100 m after a wheel is back on the road and has stayed there |
| Compared with | The sum of the least clean times for each piece of 20 m, of all cars of the same kind, or the reference lap if that is quicker. **Without a clean lap of its own, a car is compared with the reference lap alone,** since a quick driver is quicker than slow opponents everywhere. |
| Clean | Not off the road in the 3 s before or after, and not in the first 1,000 m after the start |
| Gained | If it was faster than that by more than 0.5 s, and by more than 2% of the time. Without a clean lap of its own, by more than 5%. |
| A jump | A stretch in less time than at 100 m/s is always a gain, also in the first lap. That is a cut across an infield. |
| Not judged | If the car was hit in the 2 s before it left the road, or was shown a yellow flag in the 3 s before. What happens later doesn't make it quicker. A jump always counts. |

| State | Becomes |
|---|---|
| On the road | Off |
| Off | Back, with a wheel on the road. Judged by the time so far, if it crosses the line at the end. Dropped, if it is put back or out: it goes back to where it left. |
| Back | Off again, as one stretch, within the 100 m. Judged after them, at the end of the race, **or when it is put back,** since it keeps its new place then. |

### Messages, and seconds later

**Until step 6 a ruling is a message** and changes nothing about the result. It says only what is certain: "You hit Anna from behind", "You gained 0.6 s off the road".

**Step 6 adds seconds.** Section 9 says which come first:

| For | Seconds |
|---|---|
| Contact from behind that made the other car spin, leave the road or lose a place to a third car within 3 s. Not if it was put back by its own wish, or left. | 5 |
| Time gained off the road | Twice the gain, rounded up to whole seconds, but at most 5 s more than the gain. So 0.6 s cost 2 s, and a jump that saves 30 s costs 35. |

- **Time stays time.** `Finish::ticks` is the time on the road, and the seconds stand beside it. Finished cars go by laps, then by both together, then as today. So nobody falls behind a car that they lapped.
- **All who show results use the same sum:** both pages of results, the captions, the order that the game works out itself online, and the server's log. Today each of them takes the difference of the times.
- **The results wait until they are certain:** 3 s after the last person is home as today, but also until every open blow is judged, and until the race's time has passed the sum of every finisher with seconds. Then nobody on the way can still beat them. The end after 60 s stays, and so does the server's own limit.
- **At a forced end,** open blows are dropped, and the order stands as it is.
- **Whoever leaves after the finish** is still judged for what was open.
- **During the race** the order is that on the road, with "+5 s" beside the name.

### Special cases

| What happens | What the judge does |
|---|---|
| Rules are off | Nothing |
| Contact is off on a server | No blows, and see-through changes nothing. Flags and "wrong way" work. |
| Cars hit each other in a pile | Each pair is judged alone, and condition 7 drops most of them |
| A blow in the tick of the finish | Counts, since both were racing before it |
| The connection stalls | After 250 ms nobody steers the car, and the server says so with `race::Wish::Unsteered`. It becomes see-through at once, and its blows aren't judged against anybody. After 5 s it is off the road, as today. |
| A car faults | As for being put back |
| The computer drives a person's car after the finish | Isn't judged |
| Two rulings in one tick | By the number of the car that they are about, contact first |

**In a tick:** orders, who is see-through, the cars' step, faults, progress and finishes, the judge, putting back, phase, order. The judge remembers who was racing before the step. So a car becomes see-through in the tick after the judge says so, except one that nobody steers: that is at once.

### The computer's drivers

- **They are judged like people.** In 48 races none of the 23 hard hits with one of them behind was judged against them.
- **Blue flag:** from 3 s before the other car is there, they don't defend, leave the line, and lift until they are at 0.6 of its speed or of their own plan, also under yellow. Further back than 1.5 s, they lift only for somebody quicker than their own plan is there. If somebody follows within 20 m, they lift only once the other car is beside them, since lifting before would bring that one into their tail. They pass back only somebody who is clearly slower.
- **See-through cars** don't exist for them. They drive through.
- **Yellow flag:** nothing new. They get round such cars already.
- **A message or seconds** change nothing about how they drive.

### Strictness

| Level | Flags | See-through | Messages | Seconds |
|---|---|---|---|---|
| `off` | | | | |
| `warnings` | Yes | Yes | Yes | |
| `penalties` | Yes | Yes | Yes | Yes |

- **Alone** it is the row "Rules" on the race page, where "Penalties" is the usual one since the owner tried them on 2026-12-28. **On a server** it is `rules = warnings` in `server.txt`, for all, and the table shows it.
- **The numbers can't be set.** They are tested as they are.

### Strangers on a server

Anybody can join, and there are no accounts. Seconds don't impress somebody who came to disturb, so see-through does the work. **What it doesn't stop:** side blows and blocking on purpose. Throwing people out needs somebody with that right, and belongs to race control.

### What the driver sees and hears

| | |
|---|---|
| Flag | In the place of notices, below the mirror: a bar in the flag's colour, and always a word. "Blue: let them past", "Yellow: car in 200 m". It stays as long as the flag. |
| Wrong way | "Wrong way" in the same place, before any other |
| A ruling | A notice for 5 s, to both cars |
| Being see-through | A line under one's place: "Others can't touch you" |
| Sound | One short tone for a new flag or ruling, made like the other sounds, with the overall volume. No voice. |

- **One at a time:** wrong way, yellow, blue, ruling, then all other notices. A ruling waits up to 5 s for its turn.
- **In a pause** notices have to wait, which they don't do today.

### Server and packets

As built in step 5. What changed since the plan is in "What step 5 found".

| Where | What |
|---|---|
| News, 31 times a second | One byte: the player's flag, whether it is the wrong way, and whether the car is off the road. One more says how far it is to a yellow, in steps of 10 m, and four since when the car is back or without a ruling. A mark says that somebody on the way can still take the player's place, because of a penalty. The see-through mark was there already, and the server takes it from the race in each tick. |
| Board | Whether there are rules, and with warnings or penalties. For each player the points, the seconds, the black flag, and the last contact: its tick, with whom, and its points. In each player's own row the last ruling about them: its tick, and the time gained. It begins afresh with each race. |
| Who joins or comes back | Gets no notices of rulings that are older |
| `server.txt` | `rules = warnings`, `off`, or since 2026-12-29 `penalties`, see [PENALTIES.md](PENALTIES.md), written out in the file that we ship. A missing line means "warnings". **An older server refuses a file with this line,** so `SERVER.md` says to take it out before going back a version. |
| The server's log | A line for each stretch off the road that lasts 0.3 s or more, or has a ruling: race time, player, lap, from where to where, how long it took, what it was compared with, and the ruling. It has no address. A computer driver gets one only with a ruling. Another line for a player's first five stalls in a race, and then for every fifth, with its number. There are only so many lines of each kind in a minute, and rulings have the most room. |

### Broadcasters

They see flags on nobody, and see-through cars as half clear. The line "Ben hit Anna from behind" and "+5 s" in the tower come with or after step 6, only with the owner's word, since broadcasting is paused.

### Recordings and settings

- **Race recording:** version 2 says whether the rules were on, and version 3 which of the three levels it was. The rulings come out of the race again. It needs no mark for a stalled connection, since only races alone are recorded.
- **`racecraft::JUDGE`** is the digest of two reference races with the rules on, both in `simlab/race/src/rules.rs`. `judged` has flags, see-through cars, a ruling and its penalty. In `lapped`, a driver of the computer makes way for a leader and a person's connection stalls. That person has a setup of their own, and at the end the judge is asked what it would compare them with, over 200 and 800 m, with a clean lap and without one. Otherwise a change of any of these wouldn't show: the limits of "After step 4c" at first left the number as it was. It is apart from `RULES`, so only recordings with the rules on are lost when the judge changes, and older ones can still be played.
- **The owner's four races:** step 1 wrote down what the judge saw in them, into a file beside the recordings on the owner's PC. It never comes into the repository.
- **Settings:** `rules` in "Race".

### Later: qualifying alone

Kept here so that it needn't be thought out again: a fourth choice for the place at the start. One drives alone for two laps that count, as in the time trial. The opponents' times come from their plans of a lap, which takes 0.3 ms each, instead of 22 laps that are really driven. No valid lap means the last place.

**Since 2026-12-28** [RACE-WEEKENDS.md](RACE-WEEKENDS.md) has the plan for it. It measured that such calculated times are up to 2.4 s too quick, and proposes driven laps instead.

## 4. Steps

One branch for each step. **Each can land alone:** until step 4 all races of the game run with the rules off, and all reference numbers stay.

"GT3 step 4" is the step of [GT3.md](GT3.md) that brings races and the server to the second car. It is being built on branch `gt3-car-4`.

| Step | Work | Can start | Done when |
|---|---|---|---|
| 1. The judge | `sim/stewards`, and `races judge` in `simlab/race`, which watches races from outside and lists the rulings, also of a recorded race | **Now,** with the roadster. The GT3 car's trials come once GT3 step 4 has its line and the choice of a car in `simlab/race`. | The numbers below are met. The owner gets the list for their own races. |
| 2. The race with rules | `sim/race`: flags, see-through, rulings, the mark for a car that nobody steers. No seconds, and the order stays. | **Now, after step 1.** GT3 step 4 doesn't touch `sim/race`. The second track's change to the grid there should land first. | Each row of the tables of see-through, flags and special cases has a test, also two at once. With the rules off, `races hashes` gives what it gives today. With them on, both compilers give the same. A tick with 12 cars takes at most 3 µs more. |
| 3. The computer's drivers | `sim/racecraft`: blue flag, and see-through cars | **After GT3 step 4,** which changes the same numbers | `check_races` keeps its limits with the rules on. In 54 trials with each car, somebody a lap ahead gets past within 1 km. Half of them lose at most 1 s, and 90% at most 2 s. **This goal was chosen after the numbers had been seen.** The first one, that nobody loses more than 1 s, was missed. |
| 4. Alone in the game, and **first test version** | Race page, flags, notices, tone, drawing, recording version 2, `JUDGE`. Built: see "What step 4 found". | **After GT3 step 4 and steps 2 and 3,** for `game/src/racing.rs`, the race page and `simlab/race` | A script brings up a flag and a ruling, looked at in pictures. A race with rulings plays back to the same hashes. The owner has driven three races and says whether each message was right. |
| 4b and 4c. "Off the track", and the reference lap | Section 9 | Both are built | As section 9 says |
| 5. Server, and **second test version** | `rules`, packets, table, log, and something against faked stalls (see "What step 2 found") | **After GT3 step 4 and step 4,** for the packets and `server.txt` | On the made-up net, a player who turns round is see-through for all, and both players get the same ruling, also with lost packets. An evening with friends. |
| 6. Seconds | Section 3, with all who show results | Alone in the game, for time gained, as step 6a of section 9 once the owner has tried 4c. The rest once both test versions were right. | Each case of the results has a test: overtaken by the clock, lapped, tied, left after the finish, forced end. Then the judge's list of the evening is right in every case. |
| 7. Broadcasters | A line and the tower | After step 6, only with the owner's word | Pictures, looked at |

**Each step plants the bugs of its own checks.** After step 5 an agent that hasn't worked on it reviews all, and `NEWS.md`, `SERVER.md` and `CONVENTIONS.md` are brought up to date.

**What step 1 has to reach,** with seeds that nobody has looked at while setting the numbers:

| | |
|---|---|
| Wrong rulings in 300 hits on a car that brakes for nothing: hard, by a dab of 0.3 to 0.6 s, by lifting in front of a tow, and 40 m too early | None. That still allows 1 in 100. |
| Rulings against the computer's drivers in 50 races | None that a look at the numbers can't explain |
| Hard hits by a driver who looks at nobody that are found, after the first lap | A third or more, so that a judge who says nothing fails too |
| A clean driver who is 5 to 10% quicker than the field, warm and cold tyres | No gain off the road |
| A planted jump across an infield, on a made-up track without walls | Found each time |
| Honest followers over a made-up line with 150 ms, by `simlab/net` | No ruling |

**If contact doesn't reach that,** its messages stay out as well, and flags and see-through go on without the fourth reason. The owner is told.

### What step 1 found

**The judge finds far too few hits, so contact messages and the fourth reason stay out.** It keeps its other goals as far as the trials could show. The code still lists contacts, but rules on them only if asked to, with `Stewards::with_hits`. `races judge` goes on saying that this goal fails.

"Loose" limits allow a loss of 4% against the car's own last lap, whatever that was. "Careful" ones are those of the table in section 3, and are in the code. Both were set by the same trials. The last two columns are the careful ones with seeds that nobody had looked at.

| | Goal | Loose | Careful | New seeds | New seeds, GT3 car |
|---|---|---|---|---|---|
| Wrong, of the hits on a car that brakes hard for nothing | 0 | 1 of 139 | 0 of 131 | 0 of 143 | 0 of 51 |
| Wrong, after a dab | 0 | 0 of 63 | 0 of 60 | 0 of 62 | 0 of 44 |
| Wrong, after a lift | 0 | 6 of 52 | 0 of 48 | 0 of 62 | 0 of 96 |
| Wrong, after braking 40 m too early | 0 | 10 of 60 | 0 of 52 | 0 of 71 | 0 of 50 |
| **Wrong in all** | **0 of 300** | **17 of 314** | **0 of 291** | **0 of 338** | **0 of 241** |
| **Found, of the hits by a driver who looks at nobody** | **A third** | **31 of 72** | **3 of 72** | **4 of 72** | |
| Found, of the hits on a car that is just slow | | 20 of 32 | 3 of 32 | 4 of 32 | 0 of 21 |
| Against the computer's drivers | 0 | 0 of 11 | 0 of 11 | 0 of 13 | |
| Gains where there was nothing to gain, in drives that ran wide | 0 | 0 | 0 of 14 | 0 of 14 | |
| Cuts across an infield that were found | All | 18 of 18 | | 18 of 18 | |

- **It isn't free of mistakes.** With an earlier set of new seeds, 1 of 322 was wrong, after a lift. And of 142 hits on a reckless driver around when it lifted to let others by, 4 were judged. Those aren't in the table, since nobody is clearly to blame there.
- **Why not both:** a car that is hit from behind has mostly lost 2 to 5% of its speed anyway, by driving another line or behind somebody. A lift in front of somebody looks the same. Limits in between do no better: by the recorded hits, 3% found 17 of 72 with 1 wrong.
- **Not shown:** the slow connection and the careful driver. In 12 and 25 races they never hit anybody in the back, so there was nothing to judge. The computer's drivers hit somebody only 13 times in 50 races.
- **The drives that ran wide lost 0.9 s or more,** so they would only show a judge that is wrong by over a second. Leaving the road costs that much here.
- **What could help later:** what the drivers did with their pedals, which the race knows, instead of how their cars moved. Then a lift and a slower line aren't the same any more. Nobody has tried it.
- **The owner's five recorded races** have one clear case: they hit a car from behind at 3.4 m/s.

### What step 2 found

**The race has its judge, behind `Race::with_rules` and `Contest::with_rules`, and nothing switches it on yet.**

| Goal | Found |
|---|---|
| With the rules off, all as before | `races hashes` gives the same 405 lines as before step 2, and `RULES` is the same |
| With them on, both compilers give the same | `races rules check`, by both compilers, since step 4: one race with see-through cars, both flags and a ruling, and one in which somebody is lapped and somebody stalls |
| At most 3 µs more for a tick with 12 cars | **1.4 µs more on average,** by `races ticks` on a quiet PC: 66.1 µs instead of 64.7. The slowest ticks take as long as before: 237 µs with the rules and 239 without. |
| A test for each row of the tables, also two at once | The judge's own tests have the rows, and those of `sim/race` show that the race does it. **Without a test in the race:** "drove into others" and a pile of cars, since races don't rule on contact, and who really drives a car after its finish. |
| Places won by see-through cars | See below |

**Whoever fakes a stalled connection wins places.** `races stalls` drives 12 races of two laps against 11 of the computer's drivers, with seeds from 700 on. The stranger of `races limits` drives in them, and only uses the rules differently:

| | See-through for | Places won while see-through | Finished on average |
|---|---|---|---|
| Drives as usual, with the rules or without them | 0 s | 0 | 6.1 |
| Stops on the road for 5.2 s once | 1.8 s | 0, and 0.6 lost | 10.9 |
| Lets the connection stall for 0.3 s behind others, 4.2 times in a race, and drives through them | 11.8 s | 3.6 | **3.3** |

Each stall of 0.3 s is worth about 3 s without contact, since the car only gets solid again once there is room. Nothing alone in the game can stall, so it matters from step 5 on. A stall of an honest player must stay harmless for others, so the way out isn't to leave the car solid. **Proposed for step 5:** from the third stall of a race on, the car is off the road at once and then put back, as today after 5 s. That costs more than it wins. Step 5 has tried it, and it was dropped: see "What step 5 found".

- **Recordings stay as they are.** They have no mark for a race with rules, and a stall isn't written down. A race with rules can be recorded, but doesn't play back. Nothing does that today, and step 4 adds the mark for the rules. A stall needs none, since only races alone are recorded.
- **Planted mistakes:** 11 of 12 in the race were noticed by its tests. The twelfth was that a car at a wall isn't reported to the judge, which only counts for who drove into whom.

### What step 3 found

**With the rules on, the computer's drivers let a leader past quickly. The first goal, that no leader loses more than 1 s, was missed:** 40 of 108 do. The goal is now that the leader loses at most 1 s at half of the cars that it laps, and at most 2 s at 90% of them. **It was chosen after the numbers had been seen,** so meeting it proves nothing today: it only says from where on a later change is worse. And it is the third one: "nobody over 2.5 s" stood here in between, and these seeds broke that too. The owner has accepted the step with these numbers. `races lapping` has a leader with all the grip against six of the slowest, 54 times somebody a lap down for each car, all of which could be compared with free laps. The seeds, from 1700 on, set nothing in the drivers:

| | Goal | Roadster, rules off | Rules on | GT3 car, rules off | Rules on |
|---|---|---|---|---|---|
| Past after, by half | | 769 m | 120 m | 798 m | 143 m |
| Past after, at most | 1,000 m | 1,781 m | **339 m** | 2,090 m | **270 m** |
| Took more than 1,000 m | 0 | 17 of 54 | **0** | 19 of 54 | **0** |
| The leader lost, by half | 1 s | 1.96 s | 0.73 s | 2.13 s | 0.89 s |
| Lost, in 90% | 2 s | 3.49 s | 1.76 s | 2.90 s | 1.59 s |
| Lost, at most | First 1 s | 6.04 s | **4.19 s, missed** | 4.08 s | **2.96 s, missed** |
| Lost more than 1 s | First 0 | 52 of 54 | **19, missed** | 54 of 54 | **21, missed** |

"Past after" counts from where the leader is 1.5 s behind. By then the slow car has begun to make way, so a part of the gain is that it starts earlier. The loss counts from 4 s behind until 300 m after the pass. With the rules on, nobody touched and nobody was passed back.

- **They make way before the flag.** A slow car leaves the line once the leader is less than 3 s behind, and lifts until it is at 0.6 of the leader's speed or of its own plan. Between 3 and 1.5 s it lifts only for somebody quicker than its own plan is at their place. The flag comes out 1.5 s before, which is too late to get off the line.
- **The plan was wrong here.** It said to keep the lane, and to lift only for a car beside. In the first short trials that cost the leader more than no rule at all. Lifting from the flag on, still on the line, came next and was about half as good as now. The numbers come from about 35 variants, tried with seeds 40 to 43 and from 500 on. The last ones hardly differed, so more of the same won't help.
- **Three sets of seeds were spent on judging.** Those from 900 on judged the first form. Those from 1300 on judged one whose loss was only counted from 1.5 s, which hid about 0.3 s. Those from 1500 on found two leaders held up for more than 1,000 m, by a mistake that is mended.
- **What is left** is lost mostly in slow bends, where there is hardly room to pass before the next straight: from 4,000 m to the line, and from 500 to 1,000 m. The worst of all, 4.19 s, was at 440 m.
- **A slow car may cross the track in front of the leader,** where the line changes sides. Keeping its lane for the last second didn't help in trials, so that isn't in it.
- **A leader who stays behind on purpose,** as a person could, holds the slow car near 0.6 of its plan for as long as they are within 1.5 s. Up to 3 s it stays off the line and doesn't defend.
- **Whoever lifts has to say so.** The computer's drivers know what the others are up to. As long as the slow one said that it goes on at full speed, the leader stayed behind it, and once both slowed down to 8 m/s.
- **They drive through a see-through car only while it has a reason.** Once that is over it may be solid again in any tick, so they look out for it. Before, it could turn solid 8 m ahead of somebody who hadn't seen it. **For people that is still so:** a car that has waited for 5 s only needs 8 m of room.
- **If two are lapped together,** each counts for an equal share of what they cost. So the numbers are about cars that were lapped, and a leader who loses 4.5 s behind three at once is three times 1.5 s.
- **`races lapping` has no limit for the worst case,** and runs only by hand, so it wouldn't notice every change for the worse.
- **Not shown:** a person as the leader. The leader here is a driver of the computer, who knows what the slow one is up to. Nor is it measured what making way costs the slow car.
- **`check_races` gives the same numbers with the rules on,** for both cars and all its seeds: `starts 100`, `chase 50`, `limits 50 5` from seeds 101, 201 and 501, and `limits 1 20 301`. So no limit is worse. The roadster's 1.70 s off the road, where 1 s is allowed, is broken with them on as with them off. **But this shows only that the rules do no harm:** nobody is lapped or see-through in these races. How drivers behave then is shown by `races lapping` and the tests.
- **With the rules off** nothing changes: the same 405 lines from `races hashes`, and the same `RULES`.
- **`check_races --rules` leaves `rude` out,** since the others drive through most of its cars then, so it couldn't fail.
- **Two tests ask for less than in the first form of this step,** since the drivers do something else now. A car about to be lapped may leave its lane again, also to pass somebody, and it lifts in 3/4 of the ticks under a blue flag instead of 9/10, since it stops at 0.6. After a review, two tests ask for the reasons: whenever it doesn't lift it has to be that slow already, and it never moves over into somebody beside it or ahead.
- **Planted mistakes:** all 17 were noticed by the tests of `sim/racecraft`.

### What step 4 found

**The rules are in the game for races alone, as messages only.** "Rules" on the race page has "Warnings", the usual choice, and "Off". Nothing changes with "Off", and the opponents drive as before.

- **What one sees:** a band in the flag's colour with a word below the mirror, a ruling as a notice for 5 s, and "Others can't touch you" below one's place. Of these there are pictures from a real race, but none of a yellow flag, and none of somebody else's see-through car: no script brings them up. For these there are only unit tests.
- **What one hears:** one tone for a new flag and for a ruling. Nobody has listened to it yet. The tests only say that it is there, ends, and is never too loud.
- **A see-through car is half clear,** and down to 0.2 within 6 m of the player's own car, which hides nothing then.
- **Older recordings still play.** The plan said that they couldn't. The judge has a number of its own now, `racecraft::JUDGE`, and `RULES` stays what it was. A recording from before says nothing of a judge, and is read as one with the rules off.
- **"Wrong way" stays while one stands still.** It ends only when the car drives the right way, as planned. So whoever goes backwards a little and then stops is told so until they drive on, and sees no blue flag meanwhile. Other notices wait too, but not the one that says how to get up from the roof.
- **The blue flag comes once for each leader,** and rings each time, if they are more than about 1.5 s apart. If a higher flag comes in between, it comes and rings again after that.
- **Some flags last 0.1 s,** such as "Wrong way" while one cuts across. A flag stays for at least 1 s now, so that one can read it, unless one that comes before it takes its place.
- **A cut has to be large to count in the first lap.** None is known on the Falkenbruchring, so there a message about time gained needs a clean lap first, and the first 1,000 m after the start aren't clean. In a race of 3 laps, only cuts in the second and third one can bring a message.
- **`simlab/race/narrow.track`** is new, for the checks alone: two long straights 30 m apart. One of the two reference races for `JUDGE`, and `game/check.sh rules`, drive on it, since on the real track nobody is lapped within a minute. In the other one, on the oval, a very slow driver of the computer is lapped. Without it, a change of how they make way went unnoticed.

**To try in the first test version,** three races with "Warnings": turn round and drive back. Stop on the road. Get lapped by going slowly. In the second lap, cut every bend that you think is worth it. Is the tone right? Was any message wrong, and was one missing? Nothing is said when you drive into somebody, as decided.

### What step 5 found

**A server has the rules now, as messages only,** and they are on unless `server.txt` says `rules = off`. The server judges, and the players' games show what it ruled. So nobody's own picture of the race counts, which is up to 235 ms old.

- **A player gets the same as alone:** flags, "Wrong way", the message about time gained, the tone, and "Others can't touch you".
- **The reference lap is the server's.** It takes the setups that the players have when the race begins, and works for races of people alone too. It needs the practised line, so the server reads that now also without the computer's drivers. On a track of one's own there is none. Then the server says so when it starts, and judges a player only where they have driven cleanly before.
- **A see-through car looks half clear from any distance in a race.** Before, on a server, it looked solid until it was within 8 m. In practice that stays.
- **Nothing had to be left out.** The rules take at most 12 bytes of the news, and the longest still fits into a packet.
- **The log is enough to look at an evening,** since nothing on a server is recorded. It also has the stretches that were compared and had no ruling, and those that couldn't be compared.

What changed since the plan:

| Planned | Built | Why |
|---|---|---|
| The board has the last 4 rulings, with names | Each player's own row has their last one | Only time gained is told, and only to the player whom it is about. It is shorter, and names nobody. If contact ever gets a message, that needs more. |
| Flags in the news | "Off the track" as well | It came with step 4b |
| A line in the log for each ruling | One for each stretch off the road | One can't check a judge by its rulings alone |
| From the third stall on, the car is off the road | Nothing. The server's log counts each player's stalls. | It was built and measured, and taken out again. See below. |

**What counts as a stall:** after 250 ms without an input, nobody steers the car, and it becomes see-through. That is one stall, however long it lasts. After the start and after being put back, the first input may take 2 s before that counts, since it has to go there and back first.

**How often an honest player stalls,** with four players on the made-up net for 67 minutes on each connection, in races of 3 minutes and 20 seconds. All of them also have 25 to 45 ms each way, and 2% of packets lost. An outage stops everything in both directions.

| Connection | Stalls in 10 min | Players with more than two in a race |
|---|---|---|
| Busy Wi-Fi: 20 to 100 ms, every 5 s | 0 | 0 of 20 |
| 5% of all packets lost, one by one | 0 | 0 of 20 |
| Mobile: 50 to 300 ms, every 30 s | 2.0 | 0 of 20 |
| Bad Wi-Fi: 100 ms on average, some much longer, every 10 s | 3.2 | 1 of 20 |
| Mobile while moving: 200 ms on average, every 20 s | 7.1 | **7 of 20** |
| A line that somebody else fills: packets 50 to 400 ms late, every 20 s | 9.0 | **11 of 20** |

These connections are made up, and nobody has measured the players' real ones. The server's log counts stalls from now on, so an evening shows it. **An outage of up to 200 ms never counts,** one of 250 ms does in 1 of 70, and one of 300 ms always does. **If the way to the server gets longer by 50 ms or more at once,** that is one stall as well, although nothing is lost: all inputs are late until the game's clock runs further ahead.


**What a stall wins, and what the rule for the third one does,** by `races stalls`: 12 races of two laps against 11 of the computer's drivers for each row, as in "What step 2 found". Those numbers were higher, since the drivers have changed since then.

| | Stalls in a race | Places won while see-through | Finished on average |
|---|---|---|---|
| Drives as usual | 0 | 0 | 5.7 |
| Fakes a stall of 0.3 s behind others, as often as it likes | 5.5 | 2.4 | **4.4** |
| The same, off the road from the third one on | 2.9 | 0.7 | 8.6 |
| The same, but stops after two | 1.4 | 2.2 | **4.3** |
| Honest, and stalls for 0.3 s every 20 s, wherever it is | 12.5 | 0.6 | 5.7 |
| The same, off the road from the third one on | 15.3 | 0.2 | **12.0, always last** |

**Decided on 2026-12-27: there is no such rule,** and its code is gone, so `races stalls` no longer has the two rows with it. It ruins the race of an honest player with a bad connection, and doesn't stop a cheat, since two free stalls win as much as five. A stall costs an honest player nothing. Faked ones show in the log, by name. If an evening on a server shows that something is needed, another rule gets designed from these numbers. 12 races are few, but the differences that matter here are large.

**Found by the review of an agent that hadn't worked on it:** at the end of a race, a see-through car got solid in the same tick, also with another car inside it. Now it waits for room, as in practice. Two more things stay as they are:

- **After a jump in the way to the server,** a car is see-through for up to 0.6 s although its driver steers. Nobody loses anything by it.
- **To begin a race takes 13 to 19 ms more with twelve different setups,** since each needs its reference lap. The cars stand on the grid then. With one setup for all, no difference could be measured beside the 75 ms that it takes anyway.

## 5. Tests

| Check | Finds | Takes |
|---|---|---|
| Unit tests of `sim/stewards` with made-up cars: each condition just met and just missed | A condition that was turned round or forgotten | Under a second, besides the proof |
| Tests of `sim/race`: what the race does with reasons, flags, rulings and special cases | What the judge isn't told, or the race doesn't do. See "What step 2 found" for the rows without one. | About a second |
| `races lapping`, by hand and in `tools/check_races --rules`: 54 passes of slow opponents. | Opponents who hold up whoever laps them | About a minute on a quiet PC |
| `races rules check`, in `ci.sh` with both compilers: two races with the rules on as well, against `racecraft::JUDGE` | A race with rules that isn't the same everywhere, and a change of the judge that nobody wanted | 31 to 43 s beside other steps on a busy PC. The two races with the rules on are 11 s of its 75 s of work. The comparison that `same-rules` made before is gone. |
| `races judge --few` in `ci.sh`: 10 short trials, half of them traps. It asks for all goals but the third of the hits, for which it is too small. | A judge that got blind or careless after a change of physics, a car or a number | 9 s on a busy PC, and 70 s of work, beside other steps. The two that 4c added are 2 s of work. |
| `races judge`, by hand: all 232 trials, with any car: `races car gt3 judge`. **It fails, by the goal that contact misses.** So it isn't in `tools/check_races` yet, which would then fail for the opponents too. | The same, with numbers that mean something | Some minutes, only after a change to the judge or the drivers |
| `races clean`, by hand: whole races, whose clean stretches are judged as if they had been off the road | A reference or a limit that blames clean drivers, after a change of cars, drivers or numbers | 1 to 2 minutes for 8 races |
| Six tests in `net/host` with real guests on the made-up net, where one packet in five gets lost, and one of which times off the road get a line in the log | A ruling or a flag that doesn't arrive or goes to somebody else, a car that others don't see through, `rules = off` that is ignored, a reference that is missing, stalls that are counted wrongly, a line in the log for each time that a computer driver is off the road, and anything of a race that goes over into the next one | About 35 s of work in all, spread over the 12 parts of that test, so a few seconds more in `ci.sh`. `server/check.sh` can't do it: it plays for 20 s, and the first ruling can come after 24. |
| Tests in `game/session` with a made-up board | A ruling that is told again with each board, or to somebody who has joined since | None that one could measure |
| Tests of `sim/race` in `penalties.rs`, and one each in the recording, the panel and the results | Seconds that are added twice, with "Warnings" or not at the line, an order that leaves them out or puts them before the laps, a recording that forgets the level, and a sum that isn't shown | Under a second |
| `game/check.sh rules`, with `--fast` and `rules = penalties`: goes backwards, is lapped, cuts across over the grass, and plays the recording back | A flag, a ruling or its penalty that doesn't reach the driver, and a recording that leaves the rules out | 27 s, beside three other parts. So about 7 s more in all. |

**Bugs to plant:** the two cars of a blow exchanged, a reason that never ends, "in the way" counted from the lights coming on, the reference taken from cars off the road, a level that is ignored on a server, a blue flag for whoever fights for a place, a ruling shown again with each board.

These times are estimates from the trials for this plan. Whoever builds a check measures it. If `ci.sh` or `game/check.sh` gets more than about 10 s longer, room is made or the owner is asked.

## 6. Shared changes

| Where | What | Who else is there |
|---|---|---|
| `sim/race` | The judge | Step 3 of the second track, which lets a track's file say on which side the first car starts. It changes `begin`, and should land before step 2 here. |
| `simlab/race` | `races judge`, in a file of its own | GT3 step 4: the choice of a car. One line in `main.rs`. |
| `sim/racecraft`, `sim/race/tape` | Steps 3 and 4 | GT3 step 4, and a touring car with its numbers |
| `net/wire`, `net/host`, `net/guest`, `server` | Step 5 | GT3 step 4: `car =`, and a refusal that names the car |
| `game/src/racing.rs`, `race_page.rs`, `game/settings`, `game/session` | Step 4 | GT3 step 4. A second track adds a choice of track to the same page. |
| `game/hud`, `game/audio` | Flags, tone | Nobody |
| `ci.sh`, `sim/stock.sh`, `tools/check_packages.py` | The new crate. Its rule stands above the one for all of `sim/`. | GT3 step 4, single lines |
| `types`, `backend`, car and track files | Nothing | |

**For the second track** ([TRACK-2.md](TRACK-2.md), on branch `night`): its step 3 comes first in `sim/race`, and its new packets and step 5 here come one after the other. The judge needs nothing of it. If one can cross its infield, the rule finds that. It has steep descents, where all brake earlier, and the judge compares with what others do at the same place. `races judge` runs on it as soon as it has a practised line.

**For the touring car** ([TOURING-CAR.md](TOURING-CAR.md), on the same branch): nothing but its own trials in `races judge`.

## 7. Risks

| Risk | Response |
|---|---|
| A wrong ruling | It is only a message until the owner says otherwise, and it can be switched off |
| The judge misses so much that nobody notices it | Flags and see-through don't depend on it. Step 1 shows it before anything else is built. |
| The numbers fit the trials and not people | New seeds, light brake tests and the owner's own races in step 1. Then the owner judges the judge. |
| Somebody uses see-through to their advantage | It is short, and ends only with room around. Step 2 counts places won with it. |
| A car turns solid in front of somebody | The rule for cars that are put back, which looks 4 s ahead |
| Online, the one who hits sees something else than the server | Condition 1 leaves room for it, and step 1 tries it with 150 ms |
| Two threads change the same files | Steps 3 to 5 wait for GT3 step 4 |
| Too many notices | One at a time, with a fixed order |

## 8. Decided overnight, for the owner to confirm

On 2026-12-27 the owner was asleep and had asked for the recommended choice to be taken. None of these is hard to turn round before step 4.

| | Decided | Instead |
|---|---|---|
| 1 | **Messages first.** Seconds are step 6, and need your word after both test versions. | Seconds from the first test version on |
| 2 | **"Warnings" is the usual level,** alone and on servers. Since 2026-12-28 "Penalties" is, alone | Off, until somebody switches it on |
| 3 | **After the second judged hit a car is see-through for 30 s,** then for 60 s each time | For the rest of the race, or never for hits |
| 4 | **Blue and yellow flags only inform** | Seconds for whoever holds up a leader |
| 5 | **Qualifying alone waits** for race weekends | A step of its own after step 4 |
| 6 | **Broadcasters' graphics wait** for step 6 and your word | Right after the server |
| 7 | **Out for good reasons, not for now:** false starts, damage, pit stops, a safety car | Name the one that you miss |

While step 1 was built, these came up:

| | Decided | Instead |
|---|---|---|
| 8 | **Turned round on 2026-12-28 by [PENALTIES.md](PENALTIES.md):** the points of a contact are told, without saying whose fault it was. Before: **No message "you hit somebody", and nobody becomes see-through for it,** since contact misses its goals | The loose limits, which find 4 in 10 and blame the wrong car in 1 of 20 traps. Or another try with the drivers' pedals. |
| 9 | **The careful limits stay in the code,** so that `races judged` can list clear cases of an evening | The loose ones |
| 10 | **A known failure keeps the full `races judge` out of `tools/check_races`** | Lower goals, which would hide what is open |
| 11 | **Flags and see-through are in the crate already,** with tests, but no race uses them. Its hash comes with step 2, which needs it first. | |
| 12 | **The slow connection is made up in `races judge`,** by a follower who sees others 235 ms late, and not with `simlab/net` | The made-up net, in step 5 |
| 13 | **A race of two has no judge for contact,** since nothing tells a trick from a habit there | The lap before, which lets the same trick through in each lap |

While step 2 was built, these came up:

| | Decided | Instead |
|---|---|---|
| 14 | **"Nobody steers it" is a wish, `Wish::Unsteered`,** beside being put back and leaving. So only the recording's format had to name it, which leaves it out. | A field of its own in `Order`. Then a car could be stalled and be put back in one tick, which no server needs. |
| 15 | **The hash of a race has the judge only with the rules on.** So old recordings and `RULES` stay. | |
| 16 | **Races don't tell the judge how hard a car brakes,** since only who drove into whom goes by it | |
| 17 | **Faked stalls are left for step 5,** and written down in "What step 2 found" | A limit now, before any server uses the rules |

While step 3 was built, these came up:

| | Decided | Instead |
|---|---|---|
| 18 | **Accepted by you on 2026-12-27.** **The computer's drivers lift and leave the line 3 s before a leader is there,** so before the blue flag, and not only for a car beside them | As planned, which holds the leader up more than today |
| 19 | **The goal for the lost time was lowered to what was found:** at most 1 s at half of the lapped cars, and at most 2 s at 90%. It replaces "nobody over 2.5 s", which stood here for a while and was missed as well. 40 of 108 lose more than 1 s, where it is 106 with the rules off. You accepted the numbers, but not this wording of the goal, nor that it has no limit for the worst one, which was 4.19 s. | The first goal, which `races lapping` would go on failing. Or a limit for the worst one too. You ruled out driving through cars under a blue flag. |
| 20 | **`tools/check_races --rules` isn't in `ci.sh`,** since it takes many minutes, and fails by the 1.70 s that the roadster is off the road, with the rules on as with them off | |
| 21 | **After 5 s of waiting, 8 m of room are enough for a car to be solid again,** as before. The computer's drivers look out for it now. A person sees it only by how it is drawn, in step 4. | To wait for as long as it takes. Then somebody could stay see-through in a crowd. |

While step 4 was built, these came up:

| | Decided | Instead |
|---|---|---|
| 22 | **The judge has its own number, `JUDGE`,** so older recordings can still be played, also those of the format before | One number for both, as planned. Then every older race is lost now, and with each change of the judge. |
| 23 | **"Wrong way" stays until one drives the right way,** as planned, also while one stands, and hides a blue flag and other notices then, but not on the roof | It goes after some seconds of standing |
| 24 | **A flag shows for at least 1 s,** also if its reason is over before. "Wrong way" comes before yellow, and yellow before blue, and these take the place of a lesser one at once. A lesser one that comes and goes while a higher one shows isn't shown at all. | As short as it is, which can be 0.1 s |
| 25 | **A flag comes before a ruling, and that before all other notices.** A ruling waits for up to 5 s for its turn, and is dropped after that. What the driver has just switched is dropped as well. | Both at once, one below the other |
| 26 | **In a pause none of them shows,** and a ruling waits | |
| 27 | **After one's finish there are no more flags,** but "Others can't touch you" can still come | |
| 28 | **How far to a yellow is said in steps of 50 m,** since a number that runs down draws the eye | Steps of 10 m |
| 29 | **The tone:** 880 Hz with 1320 above it, for 0.4 s, a little louder than one's own engine. It goes by the overall volume. | Another one, or none for blue flags |
| 30 | **A see-through car is drawn at 0.5, and at 0.2 next to one's own.** | The numbers of cars that were put back on a server |
| 31 | **The game may drive races with `--fast`,** so without a clock, if a script drives. Before, only drives alone could. | A check in real time, of over a minute and a half |
| 32 | **`ci.sh same-rules` no longer compares the race with rules second by second** between the compilers, since `races rules check` holds both to the same `JUDGE` | Both, for some seconds more |

**Whether seconds come at all** was still open here. Decision 37 below answers it.

## 9. Decided after the owner's first two races

**The owner decided 33 to 38 as recommended,** on 2026-12-27. Steps 4b and 4c are built. 6a waits until the owner has tried 4c. They had driven two races with the touring car that day and seen no warning and no penalty, and had asked for a ready reference lap, so that time gained off the road counts from the first lap on and costs seconds. Where this section differs from section 3, this one holds.

### Overview

1. **"Off the track" comes first,** a line each time all wheels have left the road. It is small, and the only thing here that the owner would have seen in these races.
2. **A reference lap for each car, worked out when the race loads.** It judges time gained off the road from the start on, where there is no clean lap to compare with, and together with the clean laps later. First as messages, then with seconds.
3. **On the Falkenbruchring it will hardly ever speak up.** The owner was off the road 12 times. Nine of these could be compared, and all nine lost time. No bend is known there in which leaving the road is worth it.
4. **Places won off the road are the other half.** In the crowd of the first lap somebody can cut a bend, win three places and still be slower than any reference. The judge notes such cases first, and says nothing. Seconds for them come once it has shown that it is right.
5. **Contact costs nothing,** and has no message. Turned round on 2026-12-28: it gives points, see [PENALTIES.md](PENALTIES.md).

### Why they saw nothing

| | |
|---|---|
| Off the road with all wheels | 4 times in 82 s, and 8 times in 289 s. All but the last one were in the first lap, where there is no clean lap to compare with. The last one, for 0.2 s, was at the very end. |
| Contact | They were in contacts of 4.7 and 2.4 m/s. **The game says nothing about any contact today,** also not about a hard one, since the judge misses its goals there (decision 8). |
| Flags | They came into no situation that has one |

### "Off the track" [Decision 33]

**Both lines, "Off the track" and "No penalty", are gone again,** by the owner's word on 2026-12-28. Of being off the road, the game tells only a ruling, with its penalty. The judge still knows each state below, and a server still sends them. The rest of this section is as it was built then.

| State | Shown | Becomes |
|---|---|---|
| All wheels off for less than 0.3 s | Nothing | On the road again, and nothing more is said, unless there is a ruling |
| Off for 0.3 s or more | "Off the track" | Back, with a wheel on the road |
| Back, for up to 100 m | "Off the track" for 1 s more, then nothing | Off again, as the same time off the road. Or judged. |
| Judged, with a ruling | "You gained 1.2 s off the road" | |
| Judged, no ruling | "No penalty", for 2 s | |
| Not judged: excused, nothing to compare with, put back, the race over | Nothing | |

- **Pushed off, or in a spin,** it is the same line, since it is true and blames nobody.
- **In the place of notices,** without a tone. After flags and rulings, and before all others but the hint how to get up from the roof.
- **"No penalty" and not "No time gained":** a gain within the limit is still one.
- **The judge says how each time off ended,** with `Stewards::outing`. Before, it only kept the last one that it could compare, which may have been an older one.
- **When does it annoy?** The owner was off 12 times in six minutes, 4 of these for 0.3 s or less. So they would have seen it about 8 times. Each was a mistake that they made. With "Rules: Off" it isn't there.
- **It isn't counted.** See "A count" below.

### What step 4b found

- **Until 4c, "No penalty" needed a clean lap first,** as a ruling on time did. Since then it comes in the first lap too.
- **The 0.3 s count without a break.** Two times of 0.2 s off are nothing, also within the same 100 m. Once the line has shown, it comes back at once if the car leaves the road again before it is judged.
- **It doesn't wait behind a flag or a ruling.** "No penalty" is gone if one of them shows for all of its 2 s, since it is old news then.
- **With all wheels in the air** a car counts as on the road, and the 0.3 s begin again. The review drove all three cars off both tracks on purpose, and in 114 times off that lasted 0.3 s or more, that never happened.
- **Other notices wait below it,** and still have their time afterwards. Only what the driver has just switched, such as ABS, is gone by then.
- **Whoever stays beside the road is told so for as long,** as the table says, also while they stand there.
- **On the roof nothing is said of the road,** so that the hint how to get up can be read.
- **The script brings up "Off the track" and the ruling after it,** without taking longer. "No penalty" has unit tests only: it would need a second lap, which is a minute more of the script's race.

### The reference lap [Decisions 34 and 35]

| | |
|---|---|
| What it is | How long the car needs for each piece of 20 m of the track, on the line that the opponents have practised, with all of its own grip and power |
| For whom | One for each kind of car in the race. Cars that differ only in their setup are of one kind. **For each piece of 20 m the quickest of them counts,** each with its own setup, and the opponents' car as it comes with the game. |
| Where from | **Worked out when the race loads,** in about 1.5 ms for each kind of car, and for each other setup. Every race alone in the game has such a line, since the opponents need it. The car needs none of its own: the touring car takes that of the GT3 car or the roadster. |
| On a track without a practised line | A smooth line, which is worked out in 10 to 22 ms, and 3 ms on the oval. So it works on the narrow test track too, and on the Rabenkamm until somebody has practised there. |
| Files | None that are new, and nothing to renew when a car changes |
| Who makes it | `sim/racecraft`, and later the server. **`sim/race` and `sim/stewards` may not know `sim/driver`,** by `tools/check_packages.py`, so they get plain numbers: the times, and which car has which. |
| Without one | The race judges by the clean laps alone, with 0.5 s and 2% free, and nothing but a jump in the first lap. If the numbers make no sense, such as a time of 0, the race doesn't load. |
| Before the line | The grid is at distances below 0. They count as the end of the lap before. |
| The same everywhere | It is made of the same sums as the opponents' plans. Its times go into the hash of a race with rules, so `races rules check` compares all of them between both compilers. |

| Lap of the reference | Roadster | GT3 car | Touring car |
|---|---|---|---|
| Falkenbruchring, practised line | 116.0 s | 92.9 s | 100.4 s, on the line of the GT3 car |
| Falkenbruchring, smooth line | 117.8 s | 94.4 s | 101.2 s |
| Rabenkamm, smooth line | 122.7 s | 98.2 s | 105.4 s |
| Oval, smooth line | 30.1 s | 24.5 s | 25.9 s |
| Narrow test track, smooth line | 62.0 s | 49.7 s | 55.3 s |

### When it counts

| The car has driven this stretch cleanly in an earlier lap | Compared with | Free |
|---|---|---|
| Yes | Whichever is quicker: the reference, or the sum of the least clean times for each piece of 20 m, **only of the same kind of car,** or a quicker kind would excuse a cut | 0.5 s, and at least 2% of that time |
| No, so always in the first lap | The reference | 0.5 s, and at least 5% of the reference's time for the stretch |

All else stays as it is built: 100 m after coming back, what is excused, and that a jump always counts.

**Slower drivers.** The reference isn't scaled to somebody's pace so far. That was the idea, and the trials speak against it. Whoever was held up in a queue looks slow, and then seems to gain time as soon as the road is free:

| Compared with | Greatest wrong gain in clean driving, 400 m of the first lap, roadster / GT3 car | Gains of 1 s found over 200 m there, if 0.5 s are free |
|---|---|---|
| The reference as it is | 0.28 / 0.23 s | 51 / 53% |
| The reference, scaled to the quickest tenth of the driver's own pace so far | 1.04 / 0.94 s | 57 / 57% |

So scaling finds little more and is wrong by four times as much. The price is that a slow driver can win up to what they are slower than the reference, plus 0.5 s, **in any lap**. After step 4c that was different for later laps: they were compared with real laps alone, which blamed quick drivers. One's own last lap alone would be a bad measure for the same reason: in the trials, clean driving "gained" up to 5 s on it.

**Quicker drivers.** Nobody is judged who stays on the road. In clean driving the owner was at most 0.47 s quicker than the reference over 100 to 400 m, once, with the GT3 car in a later lap. In the first lap it was 0.39 s.

### How large the gain has to be

Measured with 40 races of 12 cars and 3 laps for each car, half of them on cold tyres, with tows and queues as in any race: the computer's drivers from the weakest to the strongest, a careful stranger, and three who look at nobody. **Every stretch that somebody drove without leaving the road was judged as if they had been off it,** so each ruling in it is wrong.

| Clean stretches of 100, 200 and 400 m | How many | Greatest gain | Wrong if 0.3 s are free | 0.5 s |
|---|---|---|---|---|
| **First lap, against the practised line:** roadster | 156,877 | 0.28 s | 0 | **0** |
| GT3 car | 156,533 | 0.23 s | 0 | **0** |
| Touring car, on the line of the GT3 car | 156,810 | 0.40 s | 2 | **0** |
| The owner, touring and GT3 car, all laps | 2,617 | 0.47 s | 5 | **0** |
| **First lap, against the smooth line:** all three cars | 470,220 | 0.53 s | 18 | 2 |
| Rabenkamm, roadster, 16 races | 69,092 | 0.40 s | 0 | **0** |
| Narrow test track, roadster, 16 races | 34,444 | 0.16 s | 0 | **0** |
| **Later laps, today's rule:** all three cars | 804,243 | 0.58 s | 84 | 4 |

Against the reference it is always at least 5% of its time for the stretch, too. Stretches overlap, since one begins every 40 m, so there are fewer independent ones than it looks.

**The same stretches with a gain put on top,** which should be found. Over 200 m, roadster / GT3 car / touring car:

| Gain | 1 s | 2 s | 3 s |
|---|---|---|---|
| Reference, first 500 m | 3 / 4 / 5% | 63 / 67 / 69% | 96 / 97 / 98% |
| 500 to 1,000 m | 22 / 24 / 19% | 62 / 59 / 59% | 87 / 84 / 84% |
| Rest of the first lap | 51 / 52 / 47% | 86 / 85 / 82% | 97 / 97 / 96% |
| Reference, if it were used in later laps too | 59 / 60 / 57% | 93 / 93 / 91% | 99 / 99 / 99% |
| **Today's rule in later laps** | **85 / 87 / 87%** | **99 / 99 / 99%** | **100%** |

- **So in the first lap it finds large gains and misses small ones.** After the first kilometre it misses half of those of 1 s, 1 in 6 of those of 2 s, and 1 in 30 of those of 3 s. Before that it misses more, since all come from a standstill. Over 400 m it still misses 1 in 4 or 5 of those of 3 s.
- **Today's rule was to stay for later laps,** since it finds more there. "After step 4c" says why it didn't.
- **What this doesn't show:** real cuts, which the Falkenbruchring doesn't have, people other than the owner, the quickest setups, and stretches of more than 400 m. So it begins as a message, and step 4c has to try these.

### The owner's 12 times off the road

**No penalty for any of them:** those that could be compared were all slower than the reference, so no limit would have made a difference.

| Race | Where | Off for | Against the reference |
|---|---|---|---|
| 1 | 919 m | 1.7 s | 0.4 s slower |
| 1 | 2,135 m | 11.3 s | 9.4 s slower |
| 1 | 2,768 and 2,821 m, as one | 0.1 and 2.6 s | Not judged: the race ended within the 100 m |
| 2 | 822 m | 0.8 s | 0.7 s slower |
| 2 | 2,126 m | 8.4 s | 6.6 s slower |
| 2 | 2,352 m | 3.9 s | 1.8 s slower |
| 2 | 2,716 m | 1.6 s | 1.3 s slower |
| 2 | 2,998 m | 0.3 s | 0.3 s slower |
| 2 | 3,225 m | 1.0 s | 0.2 s slower |
| 2 | 4,282 m | 0.2 s | 0.2 s slower |
| 2 | 11,561 m, third lap | 0.2 s | Not judged: the race ended within the 100 m |

Against their own later laps, the best of these gained 0.05 s. Ten more times off the road in four older races with the GT3 car were 0.3 to 6.7 s slower too.

### Places won off the road [Decision 36]

**The answer to "you can always abuse this in the first lap",** which time alone can't give. It counts only if all of this holds:

| | |
|---|---|
| Before | In the last tick on the road, the other car's middle was more than a car's length ahead, in the same lap |
| Coming back | In the first tick back on the road, it is more than a length behind. **So a pass on the road after coming back is none of this.** |
| 100 m later | It is still more than a length behind |
| The other car | Was on the road all the time, raced, was solid, and drove at half of its reference's speed or more. So a jam or a crash doesn't count. |
| Contact and yellow | None of the two was hit, and none saw a yellow flag, from 2 s before until coming back |
| Off again within the 100 m | It is still the same time off, but whoever is ahead then can be passed too |
| At the line | It is judged there, as time is |

In 19 times off the road in the owner's six races that could be compared, this holds once: with the GT3 car in the first lap, from 2,660 m on, past a car in the queue. They went from 0.4 s behind to 0.3 s ahead while off the road. In a second case they were beside the other car and came by after they were back, so it doesn't count. In 36 times off by the drivers in the trials, nobody won a place from somebody who stayed on the road.

**That is one case, so the judge only lists them at first,** in `races judged` and not in the game. A message comes with the seconds, once the list was right in the owner's races and in trials with crowds in the first lap and cuts made on purpose.

**What such a penalty then needs,** so that nobody begins with it too early:

| State | Becomes |
|---|---|
| Owed, to each car that was passed. "Give the place back to Anna", as a line of its own that stays, also under a flag. One time off is one debt, however many were passed. | Given back, once each of them is a length ahead for 1 s, or is out, was put back or left the road |
| | Not given back: after 20 s of driving, or when the player or one of those who are owed finishes. A pause doesn't count. |
| | Dropped, if the player is put back, since that costs more than the place |
| Not given back | 5 s, once |

If the same time off gained time as well, only the higher one of the two counts. **Alone in the game each place is owed to a driver of the computer,** and in step 3 one of them stayed behind a car that slowed down, until both crept along. So they have to learn to come by, and a trial has to show that they do within the 20 s. If they win a place that way themselves, they don't give it back, and pay.

### The seconds [Decision 37]

**Step 6 at its simplest has one rule:** time gained off the road, alone in the game.

| Gain | Seconds: twice the gain, rounded up, but at most the gain and 5 s, rounded up |
|---|---|
| 0.6 s | 2 |
| 1.2 s | 3 |
| 7.3 s | 13, since 12.3 is less than 14.6 |

- **The whole gain counts,** also what would have been free.
- **It can't be given back by lifting.** All are slower than the reference most of the time, so nobody can tell "gave it back" from "drove on".
- **What a player sees:** "You gained 1.2 s off the road: 3 s penalty". From then on "+3 s" stands beside their place in the panel. **Alone in the game there is no list of all cars during a race.** The results say "1:42.310, with 3 s penalty".
- **The results open 3 s after one's finish, as today,** and go by the time with the seconds. As long as somebody on the road can still get by, they say "Your place can still change". So nobody waits, and nothing about the race's end changes.
- **At the line** an open time off the road is judged, as today. So no seconds come after one's finish.
- **"Rules" gets a third choice, "Penalties".** "Warnings" says the same without seconds, and stayed the usual one until the owner had tried both. The recording has to keep which it was, as a third value where today there are two.

### A count [Decision 38]

**The only one of these rules that the owner would have felt** is one that real series have: three times off are free, and each further one costs 5 s. It would have cost them 10 to 15 s in the second race, counted from 0.3 s on: one of the times lasted just about that. It needs no reference, and works on every track.

It isn't recommended. Each time off had cost them 0.2 to 9.4 s already, and it punishes mistakes and not gains. But on a track with wide asphalt beside the road it is the only one that stops somebody who gains 0.3 s in each bend. **If the owner wants penalties that one feels, this is the simplest way,** and it could come right after the notice.

### The limit for a hit from behind [Decision 39]

**A hit at 4.7 m/s isn't soft:** it is 17 km/h. "Soft" is only the judge's name for "below its limit". In `races judge` that limit goes by how hard a car brakes: 3 m/s for the roadster, 4.9 for the touring and the GT3 car. A race itself doesn't tell the judge about brakes yet (decision 16), so there it is 3 m/s for all, which matters to nobody as long as contact has no message. It was made for online races, where others are shown up to 235 ms late. **But with the touring car it is needed alone as well,** since a car that brakes that hard for nothing is hit harder by somebody who did nothing wrong.

**In these two races it made no difference.** Both contacts were corner to corner, where nobody is to blame at any speed.

`races judge` with the limit at 1 m/s, counted from each speed on. "Wrong" are hits on a car that braked or lifted for nothing. "Found" are those by drivers who look at nobody, after the first lap:

| From | Roadster, wrong | Found | GT3 car, wrong | Found | Touring car, wrong | Found |
|---|---|---|---|---|---|---|
| 1 m/s | 13 of 429 | 50 of 182 | 20 of 423 | 65 of 173 | 31 of 315 | 70 of 137 |
| 1.5 m/s | 12 of 418 | 40 of 160 | 15 of 413 | 56 of 163 | 29 of 299 | 68 of 133 |
| 2 m/s | 3 of 394 | 28 of 133 | 8 of 392 | 47 of 143 | 25 of 286 | 66 of 127 |
| 2.5 m/s | 0 of 366 | 20 of 101 | 4 of 374 | 26 of 104 | 16 of 260 | 53 of 100 |
| 3 m/s | 0 of 338 | 4 of 72 | 2 of 355 | 24 of 93 | 10 of 236 | 11 of 46 |
| 4 m/s | 0 of 291 | 1 of 24 | 0 of 288 | 4 of 44 | 5 of 197 | 0 of 20 |
| 4.9 m/s | 0 of 262 | 1 of 18 | 0 of 241 | 4 of 27 | 0 of 173 | 0 of 4 |

- **At 3 m/s the touring car would have 10 wrong rulings in 236,** and the GT3 car 2 in 355, where the goal is none. Even at 4 m/s it is still 5 in 197. At today's 4.9 there is none.
- **The roadster has 3 m/s already,** without a wrong one.
- **Proposed: 4.9 m/s stays, and before contact ever gets a message, a race has to tell the judge about the brakes.** It finds little: 4 of 27 hits with the GT3 car, none of 4 with the touring car. A lower limit isn't the way to find more. What the drivers did with their pedals may be ("What step 1 found").

### Steps, and tests

| Step | Work | Done when |
|---|---|---|
| 4b. "Off the track" | `sim/stewards` says how each time off ended. `game` shows it. | Each row of its table has a test, and a script brings it up in the game. The owner has tried it, and took both lines out again. |
| 4c. The reference, as messages. Cases of places in `races judged`. | `sim/racecraft` makes it, `sim/race` passes it on, `sim/stewards` uses it. Least times for each kind of car. | The tables above come out again with new seeds: no wrong ruling in clean driving. A cut in the first lap that is slower than a jump gets its message, and one that wins nothing doesn't. The same on the Rabenkamm, with the quickest setup of each car, and over up to 800 m. The owner's two races give the list above. |
| 6a. Seconds for time gained, alone in the game | The third choice, results, panel, recording | Each has a test: overtaken by the clock, lapped, tied, two penalties, a time off that is open at the line. A race plays back the same with "Warnings" and with "Penalties". |
| 6b. Places | The table of states above, and the computer's drivers | Its list was right in the owner's races and in the trials. **Before anybody is told of a hit,** in this step or a later one, braking for nothing has to excuse the car behind also if the one ahead was slower a lap earlier: see "Two findings before 6b". |
| With step 5 | The server makes the references too | As step 5 says |

- **4b came at once,** since it touches nothing of the opponents. 4c came with their repairs.
- **`JUDGE` changes with 4b, 4c, the limits after it and 6a,** and recordings with the rules on from before can't be played then, also the owner's two. Those with the rules off stay. The switch that was planned for the owner's list can't work: see "What step 4c found".
- **Checks:** unit tests with a made-up reference: just below and above both limits, a grid before the line, over the line, two kinds of car. `races judge --few` gets a cut in the first lap **that is no jump, since the 18 cuts of today would be found without any reference,** and one that wins nothing: about 2 s more. With 6a it drives with "Penalties".
- **Bugs to plant:** the reference of another car, one that is shifted by a piece, the 5% left out, a quicker kind of car that excuses, an older ending shown for this time off, seconds added twice.

### What step 4c found

**It works from the first lap on, and in clean driving it hasn't been wrong there.** `races clean` asks the judge itself about every stretch that somebody drove without leaving the road, as if they had been off it.

**The numbers, with the opponents as they are since their repair.** Races of 12, 16 for each row and 8 for the one with touring cars among roadsters. Stretches of 100, 200, 400 and 800 m:

| Cars | First lap, wrong | Greatest gain | Later laps, wrong | Greatest gain |
|---|---|---|---|---|
| Falkenbruchring, roadster | 0 of 83,273 | 0.34 s | 168 of 157,424 | 1.15 s |
| GT3 car | 0 of 82,931 | 0.25 s | 640 of 156,817 | 1.82 s |
| Touring car on the GT3 car's line | 0 of 83,215 | 0.30 s | 616 of 156,494 | 1.67 s |
| Three people in touring cars among roadsters, all cars | 0 of 41,550 | 0.23 s | 211 of 69,500 | 0.75 s |
| Only those three people | 0 of 10,436 | | 170 of 19,878 | |
| Rabenkamm, roadster | 0 of 91,434 | 0.11 s | 69 of 173,737 | 0.74 s |
| GT3 car | 0 of 91,124 | 0.19 s | 450 of 171,420 | 1.39 s |
| Touring car | 0 of 91,386 | 0.09 s | 721 of 171,284 | 2.38 s |

So in the first lap none of 564,913 was wrong, and at least 0.5 s are free there. The Rabenkamm was driven on the practised lines that come with the races there.

- **A race never sees a car without its setup.** Neither does a recording: both have only the car as it is driven. So two cars are of one kind if they differ at most in the eight values of a setup, and the opponents' car stands for its kind as it comes with the game. Only a kind that no opponent drives, today the touring car among roadsters, has the reference of the first such car with its setup. **Settled since then:** see "After step 4c".
- **A cut in the first lap gets its message.** In `races judge`, somebody drives straight on over a meadow where the road goes round. At the speed that should gain 2 s against the reference, the judge says 2.0 s. At the speed that should gain nothing, it says 0.0 s, and there is no ruling. The first one also wins a place, and is listed for it, but not with each car: see "Two findings before 6b".
- **The owner's races: no ruling and no place won.** In the two of section 9, the judge gives the list above, to the last tenth of a second but for two that differ by 0.1 s. In a third one, of the same afternoon, they were off four times and 0.2 to 2.1 s slower each time.
- **There is no switch for recordings of another `JUDGE`.** Its idea was to play for as long as the hashes agree. But the hash of a race has all in it that the judge remembers, so they part in the first second whenever that changes, as in 4b and 4c. The two races also have older opponents. So their list was made once, with the new judge in a copy of the program that recorded them. The cars were the same there in every second.
- **"No penalty" comes in the first lap now.** The owner would have seen it in place of a line that only goes away.
- **The rule for later laps that 4c left as it was,** the least clean times with 0.3 s free, **is wrong more often than the table above says,** over long stretches and when somebody quick was held up before, or drives among weak opponents. **No player sees any of it who stays on the road:** the judge compares only somebody who had all wheels off it, and in the trial every clean stretch is judged as if they had been. Whoever really goes off could read "You gained 0.4 s off the road" in place of "No penalty", but only if they were quicker over the whole stretch than all clean laps so far.

**The first proposal for later laps: a car has to be quicker than both,** the least clean times and the reference, by 0.3 s and at least 2% of the time. The same clean stretches of later laps, where the car has a clean lap, in 96 races with the three cars on both tracks:

| Later laps, compared with | Wrong of 871,141 | Greatest gain | Of 1 s it finds, over 200 m | Of 2 s, over 200 m | Of 2 s, over 800 m |
|---|---|---|---|---|---|
| The least clean times, 0.3 s free, as today | 2,671 | 2.38 s | 85 to 90% | 99 to 100% | 71 to 81% |
| The same, with at least 5% free | 628 | 2.38 s | 84 to 89% | 99 to 100% | 48 to 63% |
| The reference, 0.5 s and 5% free | 0 | 0.35 s | 52 to 62% | 89 to 95% | 19 to 34% |
| Whichever of the two is quicker, 0.3 s free | 8 | 0.33 s | 63 to 71% | 92 to 97% | 37 to 48% |
| **The same, with at least 2% free** | **0** | **0.33 s** | **63 to 71%** | **92 to 97%** | **35 to 47%** |

So the reference is the safer measure in later laps too, but alone it finds less. The 8 wrong ones are all of the roadster on the Rabenkamm, over 800 m. The 2% were chosen after seeing them, so they had to be tried on races of other seeds.

### After step 4c: later laps, and setups [Decisions 40 and 41]

Both are built while there are only messages, so that the owner tries what later costs seconds. Measured on `main` after 4c, with new seeds: 296 races of 12 with the three cars on both tracks, on the practised lines, but the touring car on the GT3 car's on the Falkenbruchring. Every clean stretch of 100, 200, 400 and 800 m is judged as if the car had been off the road, so each ruling is wrong.

**Later laps: quicker than both, by 0.5 s and at least 2%.** 176 races, 1,588,194 stretches where the car has a clean lap:

| Quicker than both by | Wrong | Closest to a ruling | Of 1 s it finds, over 200 m | Of 2 s, over 200 m | Of 2 s, over 800 m |
|---|---|---|---|---|---|
| The least clean times alone, 0.3 s, as before | 5,973 | 1.74 s over | 85 to 88% | 99 to 100% | 71 to 78% |
| 0.3 s | 7 | 0.08 s over | 62 to 69% | 93 to 97% | 33 to 47% |
| 0.3 s and at least 2% | 0 | 0.02 s short | 62 to 69% | 93 to 97% | 31 to 46% |
| 0.4 s and at least 2% | 0 | 0.11 s short | 56 to 65% | 91 to 96% | 30 to 45% |
| **0.5 s and at least 2%** | **0** | **0.12 s short** | **49 to 60%** | **89 to 95%** | **26 to 42%** |

- **The table has the reference as it was before,** without other people's setups. With the one below, the rule is a little milder still.
- **What it misses:** about half of the gains of 1 s over 200 m, where the rule before missed 1 in 7. Of 2 s over 800 m it misses more than half. Weaker drivers can win the most, since they are slower than both anyway.
- **Why that is worth it:** a gain that is missed costs others little. A wrong one costs somebody at least 2 s for driving well.

**The owner's races decided for 0.5 s.** 11 of them, all of 27 December, were judged like that by today's judge, each in the program that recorded it:

| | Clean stretches | Greatest gain | More than 0.3 s | 0.4 s | 0.5 s |
|---|---|---|---|---|---|
| No clean lap yet | 4,347 | 0.37 s | 6 | 0 | **0** |
| Later laps | 1,733 | 0.41 s, over 100 m | 3 | 1 | **0** |

- **They left the road 23 times in a way that could be compared, and were slower each time.** So no limit here would have made a difference to them.
- **0.09 s are left.** That isn't much, since others may be quicker. Before it costs seconds, races of several evenings should be looked at like this. Races on a server don't help with that yet: they have no judge, and the game doesn't record them.

**Setups: the quickest of its kind in the race.**

- **By calculation,** with 2,259 setups for each car and track, the best lap is 1.0 to 1.4 s quicker than the car's as it comes, and 0.1 s for the touring car on the Rabenkamm. Over one stretch a setup gains at most 0.23 s (100 m), 0.27 s (200 m), 0.31 s (400 m) and 0.53 s (800 m).
- **In 120 races** three people drove at 93, 97 and 101% of the calculated grip, 72 with the quickest setups and 48 with random ones. No reference was wrong for them, but the one before came within 0.01 s of it: a touring car gained 0.49 s in the first lap.

Where these people had no clean lap yet, with the quickest setups, 118,313 stretches:

| Reference | Free | Wrong | Closest to a ruling | Of 1 s it finds, over 200 m | Of 2 s, over 800 m |
|---|---|---|---|---|---|
| The car as it comes, as before | 0.5 s, 5% | 0 | 0.01 s short | 89 to 94% | 81 to 93% |
| The same | 0.6 s, 5% | 0 | 0.11 s short | 87 to 92% | 81 to 93% |
| **The quickest of its kind in the race** | **0.5 s, 5%** | **0** | **0.11 s short** | **88 to 92%** | **69 to 89%** |

- **0.6 s for everybody would be as safe in these races, and find more of the long gains:** 81 to 93% in place of 69 to 89% of 2 s over 800 m, where people drive the quickest setups. In the 176 ordinary races the chosen one finds at most 1 or 2 points less than before.
- **Why it was chosen all the same:** it follows the setup, so it also holds where setups gain more, as with another car or on another track. And 0.6 s would excuse everybody a little more, also those without a setup.
- **Its price: a very quick setup of one player makes the measure a little milder for all others with this kind of car.** So a gain of theirs may be missed, but nobody is blamed for it.
- **A slow setup wins nothing** beside the opponents' car. If no opponent drives this kind and all have slow setups, the reference is as slow as they are.
- **The format of recordings stays,** since the race knows each car as it is driven. But `JUDGE` changes, so races with the rules on from before can't be played. It did so only once `races rules check` asked for the limits themselves. Planted, each of these four changes the number now: 0.4 s free, 3% free, the least clean times alone, and a setup that the reference leaves out. Before, none of them did.
- **What this doesn't show:** these people are programs. The owner's races, above, are the only ones of a person.

**Both together, as built, on new seeds: none of 1,732,243 clean stretches in 112 races would be ruled.** In 64 of these races everybody drives as in the 176 above, and in 48 three people of twelve drive the quickest setups, in the same way as above. The trials ran with 0.4 s in later laps, and the table is worked out for 0.5 s from their times:

| | Clean stretches | Wrong | Closest to a ruling | Of 1 s it finds, over 200 m | Of 2 s, over 200 m | Of 2 s, over 800 m |
|---|---|---|---|---|---|---|
| No clean lap yet, ordinary races | 430,303 | 0 | 0.29 s short | 38 to 45% | 76 to 83% | 11 to 26% |
| Later laps, ordinary races | 589,457 | 0 | 0.38 s short | 49 to 59% | 88 to 94% | 27 to 41% |
| No clean lap yet, people with the quickest setups | 78,843 | 0 | 0.37 s short | 86 to 93% | 97 to 99% | 61 to 90% |
| **Later laps, people with the quickest setups** | **108,255** | **0** | **0.48 s short** | **93 to 99%** | **99 to 100%** | **91 to 100%** |
| No clean lap yet, their opponents | 239,494 | 0 | 0.13 s short | 36 to 43% | 74 to 81% | 10 to 21% |
| Later laps, their opponents | 285,891 | 0 | 0.36 s short | 53 to 63% | 89 to 94% | 32 to 42% |

- **A quick setup isn't blamed in later laps either.** These people hardly gained on both measures, 0.02 s at most.
- **0.4 s in later laps would have been right here, too.** Only the owner's races speak for 0.5 s.

### What step 6a found

**"Penalties" is the third choice of "Rules", alone in the game,** and since 2026-12-29 on servers too, see [PENALTIES.md](PENALTIES.md). **The owner tried it on 2026-12-28, found that it feels right, and made it the usual choice.** Whoever has a file of settings with `rules = warnings` keeps that: the file has all settings, so nobody can tell whether it was chosen.

- **The seconds go by the tenths that the driver is shown.** A gain of 1.54 s is shown as 1.5 and costs 3 s, not 4. So everybody can work the sum out from the message.
- **All times in the results have the penalty in them:** "1:42.310, with 3 s penalty" for the winner, and "+0.310, with 3 s penalty" for others. The captions for whoever watches a race use the same sums, but don't name the penalty. The panel shows "+3 s" beside "PLACE".
- **One's place at the finish is only "for now"** as long as somebody on the way can still get ahead: "You are 2nd for now", and in the results "Your place can still change." Without that, the game would say "You came 2nd" and then "You came 3rd". It looks at each car that will have as many laps, and at the soonest that it can be home.
- **Nobody loses a place to a car that they lapped,** whatever the penalty.
- **The computer's drivers get penalties like people,** and drive on as before.
- **A race with "Warnings" has the same hash as before,** and the same race with "Penalties" differs only from the first penalty on. Races recorded with the rules on before this step can't be played, since `JUDGE` is another.
- **What came after this section was planned changes nothing here.** The rule for walls makes a lap of the time trial invalid and isn't part of a race. The third track has a reference lap like the others.
- **Clean drivers aren't blamed, also with the new opponents and on the third track.** `races clean` with the three cars on the three tracks, 8 races each on the Möwenkai and 4 each on the others: 0 of 641,562 stretches wrong, in the first lap and later. The greatest gain was 0.10 s, where at least 0.3 s are free. The Möwenkai had never been measured before.
- **No bend of the tracks in the game is known to be worth a penalty** (see "Overview" of this plan), so a player who tries it on the Falkenbruchring gets no message. On a made-up track whose road goes 60 m round a meadow, driving straight on with full throttle costs 8 to 10 s with each car. With half a heart it costs 2 s or nothing, since the grass is slow.

### Two findings before 6b, and before anybody is told of a hit

Both came up with the touring car in `races judge`, and neither shows in the game, which tells of no places and no hits yet. The first one was the trial's fault, and is mended. The second one is open. The judge is as it was.

- **`Cut` expected a place that wasn't won.** It took a gain of 2 s and a won place for the same thing. The touring car is quicker on the straight than the roadster, so the computer's driver brakes for the way round long before the person, who simply goes straight on. So the person is by on the road before the grass begins. The list of places is right to have none. In the slow trials the place can really be won over the grass, although no time was gained: the computer's driver needed longer than the reference. So now the trial goes by who was ahead before the grass, and who after it, and the time is checked apart from that. All three cars have 12 of 12. With the touring car only one of the 12 wins a place, since the opponent is slow there. At least one has to, or the trial fails: otherwise an empty list would pass without a word.
- **Braking for nothing excuses the car behind only if the one ahead gets slower than it was there a lap earlier.** In trial `Dabs 9018` on the Rabenkamm the car ahead was 4.9% quicker than a lap earlier, braked for 0.48 s to the speed of that lap, and was still 1.9% quicker than then when it was hit 1.2 s after that, at 6.2 m/s. Condition 6 of "Contact from behind" counts only what is lost below the own lap, so it found no excuse. Without that limit, the same race has no wrong ruling. The rule is meant so, since a car that merely loses a tow or its quicker line hasn't braked. What is missing is a way to tell the two apart, such as how quickly the speed was lost. A test of the judge has each side of it: `whoever_was_slower_a_lap_earlier_can_brake_for_nothing`, and `quicker` in `braking_for_nothing_is_no_ones_fault_behind`, which loses its speed at once and would need another look too.

### Decided

33 to 38 by the owner, on 2026-12-27. 39 to 41 are as recommended, but **they weren't asked about them**. They try 40 and 41 as messages.

| | Decided | Instead |
|---|---|---|
| 33 | **"Off the track" from 0.3 s on, and "No penalty" after it,** without a tone. As the next step, before all others. On 2026-12-28 the owner took both out again. | No line, or only one with a ruling |
| 34 | **The reference is worked out when the race loads, from the opponents' line, and judges where there is no clean lap yet,** with 0.5 s and 5% free. Later laps go by today's rule, until decision 40. | The reference in all laps, which finds less in later ones |
| 35 | **It isn't scaled to slower drivers,** so small gains in the first lap go unpunished | Scaled, with more than 1 s free |
| 36 | **Places won off the road are only listed at first,** and cost 5 s later unless one gives them back | A message in the game at once. Or only time counts, and the crowd of the first lap stays open to abuse. |
| 37 | **Seconds for time gained come alone in the game, before the server's step,** once 4c was right in your races. Contact costs no seconds. **Turned round on 2026-12-28 by [PENALTIES.md](PENALTIES.md):** it gives points. | Seconds only after the second test version, as planned until now |
| 38 | **No penalty for being off often**. **Turned round on 2026-12-28 by [PENALTIES.md](PENALTIES.md):** each time gives a point. | Three times free, then 5 s each: 10 to 15 s in your second race |
| 39 | **The limit for a hit from behind stays,** and contact has no message. **Turned round on 2026-12-28 by [PENALTIES.md](PENALTIES.md):** it has one, which blames nobody. | A line that blames nobody, "Contact with Anna", as the one for being off the road. Or 3 m/s for all, which blames 10 of 236 wrongly with the touring car. |
| 40 | **In later laps a car has to be quicker than both,** the least clean times and the reference, by 0.5 s and at least 2% | The least clean times alone, which blame quick drivers among slow ones. Or 0.4 s, which finds more small gains, and would have been wrong once in the owner's races. |
| 41 | **The reference is the quickest of its kind in the race,** each with its own setup | The car as it comes, with 0.6 s free for everybody. As safe in the trials, and it finds more gains over 800 m. |
