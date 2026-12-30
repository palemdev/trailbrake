# Racecraft: opponents that fight

Status: a plan of 2026-12-27. The owner made the decisions in section 9 on the same day. Steps 1 and 2 are built, and their opponents go to the players on all three tracks. What they miss on the Rabenkamm and the Möwenkai is a known limitation until the next drivers: see "Step 4 so far" in [TRACK-2.md](TRACK-2.md) and "What step 3 found" in [TRACK-3.md](TRACK-3.md). No limit was changed for that. The owner also decided that the first release with all three tracks goes out without a full run of `tools/check_races`: that is an exception for this one release. The owner still finds the opponents easy to pass: "After step 2" in section 1 says why. Steps 3 to 6 were revised by it on 2026-12-28, and reviewed by four agents. **Step 3 is built** since the owner's yes of the same day: "What step 3 built" in section 1 has its numbers, also where it misses its goals. The owner drove against it on 2026-12-29: they brake much less, and it can go into the next release, but they still aren't as good as people, and the owner overtook them at once. Long races, a review and the full checks are still to come before the merge. The later steps wait for their answer. The opponents as they are today are described in [M4-OPPONENTS.md](M4-OPPONENTS.md).

## Overview

The opponents are quick alone and harmless in a fight. In trials an opponent of full strength never got past a person who was almost 3 s a lap slower. This plan makes them attack, defend and stay beside somebody through a bend, without making them rude.

1. **The pace is there already.** What is missing is what they believe about others: that a person never accelerates, that the road beside the line has up to 12% less grip, and that being near somebody is dangerous in itself. None of that is true, and each belief costs them the fight.
2. **First a yardstick, then the plain faults.** A new program lets two cars fight from hundreds of close starts and counts. The first repairs already bring an opponent from 3 s behind to right behind you.
3. **Then the judgement.** They compare ways by metres made in 6 s, which rewards a late dive and doesn't see its bad exit. They get a score in seconds that knows what the exit is worth on the next straight.
4. **Right of way is the heart of it.** Today whoever is behind always gives way. Real drivers go by who is beside whom when they turn in. In one study the same planner went from 29% to 96% successful passes with that rule alone.
5. **New ways to drive:** inside or outside of a rival and back to the line, a late apex to pass on the exit, and waiting in the tow. The best one is then kept, where today they choose another way up to 22 times a minute.
6. **They defend once, early and only where it pays,** and pass back when they are beaten.
7. **They stay honest and fair:** the same car and physics as you, no help from behind, a car's width for whoever has earned it. All limits of `tools/check_races` keep holding.

## 1. Where things stand

Read in the code at 914bc5b. Measured in a copy outside the repository, with stock Rust.

### Duels

Two cars, 2 laps, and an opponent of strength 100 that starts behind. The person is a program that drives the practised line with less grip, and looks at nobody. The percentage is the share of the grip that it uses.

| In front | How much slower alone, for each lap | The opponent gets past |
|---|---|---|
| A person at 98, 96, 93 or 90% | 0.3 to 2.9 s | **0 of 16** |
| An opponent at 98 or 96% | 0.3 to 0.9 s | 0 of 8 |
| An opponent at 93% | 1.7 to 1.8 s | 2 of 4 |
| An opponent at 90% | 2.6 to 2.9 s | 4 of 4 |

- **It doesn't even press.** Behind a person it is within 1 s for 7 to 11 s of a race of over 3 minutes, loses 4 to 8 s against driving alone, and finishes 2 to 3 s behind.
- **It dithers:** 25 to 70 changes of way in 2 laps, which is 8 to 22 a minute. The limit of 4 a minute for races can't be compared with that, since it counts only changes there and back within 3 s. `races duel` counts both.
- **It can't hold a place either.** An attacker of about equal pace, 4 tries each:

| The opponent in front | GT3: passed, ahead at the end | Roadster: passed, ahead at the end |
|---|---|---|
| 100% | 3 of 4, 1 of 4 | 2 of 4, 4 of 4 |
| 98% | 4 of 4, 0 of 4 | 4 of 4, 1 of 4 |
| 95% | 4 of 4, 0 of 4 | 3 of 4, 1 of 4 |

- **No check sees any of this.** `races chase` asks whether a quicker opponent passes a slower *opponent*. There both tell each other what they are about to do. Nothing races one against one with a person.

These are few tries with simple programs as people. They are enough to find causes, but not to judge a repair. That is what step 1 is for.

### What the yardstick says

`races duel` of 2026-12-27, for the drivers as they are before step 2: 192 starts for each car, 90 s each. The first number is the GT3's, the second the roadster's. "Near" is the share of the time within 1 s of the other car.

| The other car | Slower alone, a lap | The opponent gets past | Near | Brakes for nothing, a minute | Changes of way, a minute | There and back, a minute |
|---|---|---|---|---|---|---|
| A person at 90% | 2.8 / 3.3 s | **0 / 0 of 12** | 12 / 16% | 2.3 / 2.6 | 21 / 22 | 3.7 / 6.2 |
| At 93% | 1.8 / 2.2 s | **0 / 0 of 12** | 11 / 14% | 2.1 / 2.2 | 18 / 20 | 3.0 / 5.9 |
| At 96% | 1.0 / 1.1 s | **0 / 0 of 12** | 11 / 12% | 1.8 / 1.4 | 17 / 16 | 3.2 / 4.7 |
| At 98% | 0.4 / 0.5 s | **0 / 0 of 12** | 10 / 11% | 1.6 / 1.3 | 15 / 14 | 2.8 / 3.9 |
| Covers the inside, 90% | 2.8 / 3.3 s | 2 / 1 of 12 | 16 / 21% | 2.8 / 3.3 | 22 / 22 | 4.5 / 5.8 |
| Covers the inside, 96% | 1.0 / 1.1 s | 1 / 1 of 12 | 15 / 14% | 2.2 / 2.2 | 17 / 16 | 3.2 / 4.2 |
| Another opponent, 90% | 2.8 / 3.3 s | 6 / 10 of 12 | 91 / 78% | 2.2 / 2.4 | 12 / 15 | 3.8 / 4.6 |
| Another opponent, 96% | 1.0 / 1.1 s | 3 / 2 of 12 | 92 / 97% | 1.5 / 1.6 | 9 / 6 | 3.2 / 1.5 |

- **Behind a person the opponent loses 3 to 6 s a lap against driving alone,** even behind one who is only 0.5 s slower. It stays near other opponents, since those tell it what they will do.
- **Nothing here had a contact above 1 m/s.** So there is room to be braver.
- **A person who leaves room and one who looks at nobody give the same numbers today,** to the last digit, since the opponent never gets beside either. They will differ once it does.
- **An attacker from behind** passes in 14 / 11 of 48 starts, and the place is won back 0 / 4 times. The GT3 ends 50 to 180 m behind after some of these passes. Blows above 1 m/s: 3 / 8, the hardest 2.8 / 7.4 m/s, mostly by the attacker from behind.
- **This attacker is too tame to judge defending.** Alone it is up to 0.2 / 0.5 s a lap slower than the opponent when it keeps planning new ways. It presses for the first bends, then loses touch, and is near for only 2 to 4% of the time. It has to follow closer before step 6.

**After the drivers' repair of 2026-12-27,** with the mended ABS, the same starts give these numbers, again GT3 / roadster. This is what step 2 begins from:

| The other car | The opponent gets past | Near | Loses against driving alone, a lap | Brakes for nothing, a minute | Changes of way, a minute | There and back, a minute |
|---|---|---|---|---|---|---|
| A person at 90% | **0 / 0 of 12** | 13 / 14% | 5.4 / 5.9 s | 1.9 / 2.2 | 16 / 15 | 1.8 / 2.3 |
| At 93% | **0 / 0 of 12** | 11 / 13% | 4.5 / 5.1 s | 1.7 / 1.8 | 15 / 12 | 1.6 / 2.6 |
| At 96% | **0 / 0 of 12** | 11 / 12% | 4.0 / 4.3 s | 1.5 / 1.9 | 13 / 11 | 1.2 / 1.8 |
| At 98% | **0 / 0 of 12** | 10 / 12% | 3.4 / 3.9 s | 1.6 / 1.6 | 13 / 9 | 1.7 / 1.2 |
| Covers the inside, 90% | 0 / 0 of 12 | 19 / 28% | 5.8 / 7.5 s | 2.0 / 3.1 | 17 / 17 | 2.3 / 2.8 |
| Covers the inside, 96% | 1 / 0 of 12 | 14 / 13% | 4.2 / 5.0 s | 1.7 / 2.2 | 14 / 11 | 1.7 / 1.4 |
| Another opponent, 90% | 10 / 11 of 12 | 79 / 75% | 4.6 / 4.6 s | 2.8 / 2.9 | 13 / 10 | 3.8 / 2.0 |
| Another opponent, 96% | 1 / 2 of 12 | 91 / 97% | 2.2 / 2.5 s | 1.3 / 1.6 | 6 / 5 | 0.9 / 0.5 |

- **Better:** behind a person there are 15 to 40% fewer changes of way, and 40 to 70% fewer there and back. The attacker from behind passes in 12 / 3 of 48 starts, and blows above 1 m/s went from 3 / 8 to 0 / 2, the hardest 4.1 m/s.
- **Worse:** behind a person, an opponent loses 0.2 to 0.5 s a lap more than the old drivers did with the mended ABS, and up to 1.0 s behind one who covers the inside. It passes one who covers the inside in 1 of 48 starts, where it was 5. It now changes its way less readily, counts on having to brake for a person who turns in, stays on its side of them from 2.5 s before it gets there, and gives way to one who comes across.

**After the changes for the Rabenkamm,** also of 2026-12-27, an opponent loses 0 to 0.2 s a lap more behind a person: 5.5 / 6.1 s at 90%, 4.7 / 5.2 s at 93%, 4.0 / 4.3 s at 96% and 3.6 / 3.9 s at 98%, and 5.9 / 7.6 s and 4.2 / 5.1 s behind one who covers the inside. It gets past as often as before, and so does the attacker from behind.

**What the repair cost has to be won back.** Loss against driving alone, a lap, GT3 / roadster, both with the mended ABS:

| The other car | Old drivers | Repaired drivers | Who wins it back |
|---|---|---|---|
| A person at 90% | 5.1 / 5.5 s | 5.4 / 5.9 s | Step 2, with a person who accelerates and following by braking distance |
| At 96% | 3.5 / 4.0 s | 4.0 / 4.3 s | The same |
| Covers the inside, 90% | 5.5 / 6.5 s, past in 2 / 1 of 12 | 5.8 / 7.5 s, past in 0 / 0 of 12 | Step 3, with the score. The changes in `ways.rs` cost it, not the earlier giving way in `pilot.rs`: with the old `ways.rs` alone, the passes come back. `CHANGE_MOVING` makes up most of the time |
| Covers the inside, 96% | 3.8 / 4.6 s, past in 1 / 1 of 12 | 4.2 / 5.0 s, past in 1 / 0 of 12 | The same |

**After step 2,** of 2026-12-28, GT3 / roadster:

| The other car | The opponent gets past | Near | Loses against driving alone, a lap | Brakes for nothing, a minute | Changes of way, a minute | There and back, a minute |
|---|---|---|---|---|---|---|
| A person at 90% | **0 / 0 of 12** | 52 / 89% | 3.8 / 3.8 s | 0.7 / 1.2 | 10 / 9 | 1.6 / 2.9 |
| At 93% | **0 / 0 of 12** | 32 / 88% | 3.4 / 2.9 s | 0.4 / 0.9 | 9 / 9 | 1.1 / 2.3 |
| At 96% | **0 / 0 of 12** | 23 / 54% | 3.1 / 2.4 s | 0.6 / 0.4 | 9 / 6 | 1.4 / 1.6 |
| At 98% | **0 / 0 of 12** | 16 / 44% | 3.0 / 2.1 s | 0.8 / 0.5 | 8 / 6 | 0.8 / 1.7 |
| Covers the inside, 90% | 1 / 1 of 12 | 74 / 89% | 6.0 / 6.9 s | 3.5 / 4.5 | 12 / 11 | 2.3 / 3.8 |
| Covers the inside, 96% | 0 / 0 of 12 | 29 / 71% | 3.6 / 4.3 s | 0.9 / 2.0 | 10 / 7 | 1.8 / 2.1 |
| Another opponent, 90% | 8 / 12 of 12 | 82 / 73% | 4.9 / 5.1 s | 2.6 / 2.7 | 10 / 10 | 2.1 / 1.9 |
| Another opponent, 96% | 1 / 1 of 12 | 93 / 96% | 2.1 / 2.8 s | 1.3 / 1.9 | 5 / 4 | 0.4 / 0.2 |

- **They stay with a person now,** the roadster much better than the GT3. No blow above 1 m/s in any of these duels.
- **They still get past nobody who gives nothing away.** That is for steps 3 to 5.
- **Braking for nothing** is down to between a fifth and a little over half of what it was behind a person. Four of six cases of the GT3 and six of 17 of the roadster at 96% come from the way that the yardstick starts, with a car put 10 m behind another one at full speed. Most of the others come from a lane that is chosen and dropped again within 0.6 s, which is step 3.
- **The attacker from behind** passes in 12 / 4 of 48 starts, as before.

**It notices changes.** Opponents who don't brake for a car ahead were planted: behind covering drivers, blows above 1 m/s went from 0 to 3 of 24, up to 6.6 m/s. With cause 1 below mended, the GT3 was near a person for 40 to 87% of the time instead of 10 to 12%, and still never got past.

### Two real races

Two of the owner's GT3 races of 2026-12-27 replay exactly, with 11 opponents at strength 100.

- **The safety brake drives for 12 to 13% of the time.** That is the rule that overrides the chosen way when somebody is near. Nearly all of it is following.
- **They brake where nobody brakes,** 47 to 61 times a race, more than 60 m before any braking zone: about twice a minute for each car, for 5 to 7 m/s on average and up to 19 m/s. One car starts it and those behind brake in turn.
- **Most of the owner's passes come from that.** One example at 1734 m, on the straight: an opponent changes its lane five times in 1.2 s, its bends add up, and so it brakes from 70 to 51 m/s where the road allows full speed. The one behind it brakes too, and the owner drives past both.

### Why

| | Cause | What shows it | Step |
|---|---|---|---|
| 1 | **A person is expected never to accelerate** (`Future::guess`). At the exit of each bend the opponent sees a car that will stay slow, and backs off. | With that alone mended, it is within 1 s of the person for 111 to 172 s instead of 8 to 11 s | 2 |
| 2 | **Off the line it counts on up to 12% less grip** (`Circuit::grip`). The practised line finds more than 1.0 nearly everywhere, and that is cut to 1.0 a metre beside it. The physics has no such difference. | Each bend on the inside looks 0.2 to 0.3 s worse than it is. With the full grip, and 1 and 3 mended, it got beside the person for the first time. | 2 |
| 3 | **It follows by a fixed time gap,** 0.3 s and more behind a person, with 47% of its brakes, and doesn't count on its own coming braking. That is 17.6 m at 200 km/h. | A median of 16 to 17 m between opponents in the owner's races | 2 |
| 4 | **Changes of way add up to kinks,** and the car brakes for its own kink | The example above | 2 |
| 5 | **A possible touch in 5 s still weighs more than half as much as one now.** Together that takes up to 440 m off a score in which the ways themselves differ by some tens of m, and it jumps by hundreds from one decision to the next. | The decisions around that example | 3 |
| 6 | **The end of a way is worth too little.** 1 m/s at the end counts 1.2 m, whether a straight follows or a hairpin. | In a trial it got clear ahead at the hairpin, by 1.7 m from tail to nose. It then stayed on the inside at 15 m/s instead of using the whole exit, and the person drove past again. | 3, 5 |
| 7 | **"Whoever is behind gives way"** holds up to the last centimetre, also with the inside and level at the apex | It cuts the throttle for about 1.5 s there, and the pass is gone. Passed itself, it brakes fully twice at the exit and is 10 to 14 m behind. | 4 |
| 8 | **It only knows fixed lanes,** and none relates to the line or to the rival. There is no late apex and no waiting in the tow. | `Circuit::targets` | 5 |
| 9 | **The rival never reacts** in its forecast | `Future::guess` | 6 |
| 10 | **It defends only against somebody within 22 m,** for a bonus of 6 m, and hardly sees farther back than 25 m | In the race that was looked at tick by tick, the attacker was 25 to 32 m behind on the straight. So it never defended, and left the whole inside open. | 6 |

**No single number mends it.** Seven changes were tried alone and together. Following got much better and getting beside became possible, but the pass was never kept. Some of the trials also had contacts of 4.7 to 8.2 m/s, with a program that turns in on whoever is there. So right of way and better ways have to come too.

### After step 2: why they are still easy

Findings of 2026-12-28, from two more of the owner's GT3 races on the Falkenbruchring against the drivers of step 2. **The changes below exist only in a trial copy outside the repository,** and nothing about the drivers has changed. "The mended trial" has the newest numbers, and section 5 the steps that follow from them.

The owner found them still very easy to pass, since they brake all the time. They started last of 12 in both races, and were second after about a minute. The first was at strength 70, only the second at 100. Both replay exactly.

- **It isn't the pace.** Where nobody was near, the owner and an opponent of full strength alone took the same time to within 0.01 s, on three stretches of the second race.
- **It is the time that they lose to each other.** With the owner's recorded drive repeated exactly against other fields of strength 100, it ends in place 3.5 on average. Against opponents who see nobody, it stays last.
- **The rules about a person cost little.** They cause about 7% of the loss. Following a person more closely (0.1 s, 0.85 of the brakes) took it from 4.94 to 4.81 s and won no place back. So looser safety limits there wouldn't bring a fight. Looser limits for contacts weren't tried.

What an opponent lost against itself alone in the 62 s of the second race, on average over 4 fields:

| Cause | Lost |
|---|---|
| Brakes too early behind an opponent, or for one whose way will meet its own. It counts on them braking to a stop, although they have told where they will be. | 2.13 s |
| Its own way is slow while it moves across the road | 1.24 s |
| Its own way is slow on a lane. Lanes keep a constant distance from the edge: a GT3 lap on one takes about 101 s, and 91.2 s on the line. | 0.38 s |
| The rest, with the braking that is needed | 1.19 s |
| **All** | **4.94 s** |

**Two changes remove most of it in the trial copy:** following opponents by the future that they have told (0.85 of the brakes, 0.08 s), and ways that bend as evenly as the room allows from where the car is, as the racing line is calculated. The third is the practised grip off the line too.

| 4 fields each, the owner's drive repeated | An opponent loses | The owner's place after 62 s |
|---|---|---|
| Drivers of step 2 | 4.94 s | 3.5 |
| Follow by the told future | 3.36 s | 5.0 |
| Even ways | 3.69 s | 6.0 |
| Both | 1.91 s | 9.8 |
| Both, and the grip off the line | 1.66 s | 10.8 |

The repeated drive reacts to nobody, and at times goes through a car. So the places compare drivers, and don't say where the owner would finish.

**What the three together did in short trials with the GT3:**

| | Step 2 | Trial |
|---|---|---|
| Passes, in 8 races of 3 laps (`races limits`) | 15.5 | 20.2 |
| Pairs side by side into a bend, in the same races | 95 | 195 |
| Contacts above 2 m/s, in the same races | 1 | 0 |
| Places won by an attacker from the back by 942 m, in 24 starts | 0.92 | -0.08 |
| Changes of mind there and back, a minute and car, 4 allowed | 1.6 | **7.7, broken** |
| Hits somebody who comes the wrong way, of 8 (`races rude`) | 0 | **3, at up to 30.8 m/s** |
| Somebody who stays on the grid (`races starts`) | passes | **fails: doesn't get past them, or hits them** |

The next part says how these faults were mended.

- **Why the checks missed it:** `races duel` is one against one, and here a whole queue brakes. The attacker of `races starts` is about 3 s a lap slower than a person like the owner.
- **A measure that would have found it:** the time that each of 12 opponents loses a minute against itself alone, with no person needed. 5.0 s for the GT3 on the Falkenbruchring, and 2.2 s with the trial.
- **Lapping with the rules on:** in the 54 cases of the check the leader loses 1.011 s by half with the roadster, where 1.00 s is allowed, and more than 1 s in 33 of them. The GT3 keeps the limit. The other long races with the rules on were stopped, since these drivers will be replaced.

### The mended trial, and what it can't do

The same day, with all three cars on all three tracks. "Lost" is what each of 12 opponents loses a minute against one of today's drivers alone, over 4 races of 62 s.

| Lost a minute | Falkenbruchring | Rabenkamm | Möwenkai |
|---|---|---|---|
| GT3, today / trial | 5.0 / 2.7 s | 5.9 / 2.9 s | 5.8 / 2.6 s |
| Roadster | 4.0 / 2.3 s | 4.2 / 1.6 s | 5.8 / 2.3 s |
| Touring car | 3.6 / 2.2 s | 4.9 / 2.7 s | 5.3 / 2.4 s |

**What mended the faults,** mostly tried one after the other and not each by itself:

| Fault of the first trial | Cause | What helped |
|---|---|---|
| Hits of up to 11.7 m/s on the Möwenkai | A car that had slid 2 to 5 m wide went on planning from where it should have been. It hit the wall, and the next ones hit it. | With somebody near and off the line, the way begins where the car is and where it is heading, as soon as it is 1 m off |
| Hits in the downhill hairpin at 2110 m of the Falkenbruchring | A follower counted on brakes that the slope and the bend had taken | The slope and half of what the bend takes come off its brakes. And a way costs 10 m for each m/s that the car is already too quick for it. |
| Hits somebody who comes the wrong way or brakes hard | The even way turns out too gently, and the grip off the line was taken for as good as on it | The old quick moves near somebody who stands, comes the wrong way or brakes hard. Today's careful grip off the line stays. |
| Doesn't get past a car on the grid | The same | The same, and the old distance behind whoever has told that they will stop |
| Changes its mind 7.7 times a minute | All ways are now about equally good | Four times the price for a change, and up to 20 m times `Form::vigour` more for going back within 3 s |

**The trial against today's drivers:**

| | Today | Trial |
|---|---|---|
| The owner's place after 62 s, their drive repeated against 4 and 8 fields | 3.5 | 9.4 |
| Passes a race, GT3, 8 races of 3 laps | 15.5 | 23.2 |
| Places lost to an attacker by 942 m, in 24 starts, GT3 / roadster / touring car | 0.92 / 1.21 / 0.75 | 0.04 / 0.29 / 0.25 |
| Changes there and back a minute, 4 allowed, today only measured for the GT3 | 1.6 | 1.3 / 1.6 / 1.5 |
| Hardest hit after the first bend in those races, 5 m/s allowed | | 4.0 / 3.5 / 4.0 m/s |
| Past another opponent who is about 3 s a lap slower, of 12 duels | 8 / 12 / 10 | 12 / 11 / 11 |
| The same, about 1 s slower | 1 / 1 / 5 | 7 / 7 / **1** |
| Still ahead of one attacker of equal pace after 90 s, of 48 duels | 37 / 44 / 39 | 45 / **26 / 24** |
| **Past a person who is 0.3 to 3.3 s a lap slower, of 48** | **0 / 0 / 0** | **0 / 0 / 0** |

**So the trial is much better in a field, and has two faults one against one.**

**First, the roadster and the touring car lose their place more often than today, since they no longer defend.** Two of the changes each do that alone: the roadster is ahead at the end in 20 of 48 duels with only the even ways, and in 23 with only the higher price for a change. The other changes alone leave it at 42 to 44. The log of one start (`races car roadster duel trace Attacks 1.00 5`) shows how, before the hairpin at 2110 m:

- **Today** it goes from 5.1 m at the left to 2.9 m at the right, closes the inside, and stays ahead.
- **With the higher price** it wants to defend and never moves over. Defending is worth 6 m (`GUARD`), and the change now costs 10 m.
- **With the even ways** it says that it is on the inside lane, and stays 6 m at the left. With somebody beside or close, the way is made even over the whole width, so every lane becomes the same way.

The GT3's better number says little: its attacker brakes with 7 m/s² whatever the car, and is seldom near it.

**Second, no car ever gets past a person who holds the line.** One who covers the inside was passed once in 12 duels, today and in the trial. What was tried with the GT3, always 48 duels: following a person as closely as an opponent, relying on them as on an opponent, knowing how slow they are, and quicker lanes. All of it brought 0 passes. Closer following kept it within 1 s for 87 instead of 31% of the time.

**The safety brake breaks off passes that have begun.** In two of three logs, the GT3 goes to the inside of the hairpin by itself, closes in 5 to 7 m/s quicker than the person, and gets to 4.7 and 2.3 m behind, from middle to middle. Then `look` brakes fully, and it falls back 11 m. Two rules do that: a person who would turn in within 1.7 s is let in, and whoever is only 0.1 m behind goes 6 m/s slower. They always hold in a bend, since a person is always expected to come back to the line. The trial that relied on people didn't test this, since it didn't count below 15 m/s, and the hairpin is slower.

**It also arrives too late.** Both attempts were further behind than the 1 m by which section 4 gives a right to the apex.

**What still fails or isn't known:**

- **The roadster on the Möwenkai** changes there and back 4.02 times a minute in `races limits`, and 4 are allowed.
- **The first minute is worse than whole races.** In the pack, 7 of 9 pairs of car and track are above 4 changes a minute, up to 8.7, where it is 3 of 9 today. Opponents touch at more than 1 m/s 13 times in 36 races, 7 of them above 2 m/s and up to 4.9, where it is 0 today. And they pass each other less often on 3 of 9 pairs.
- **Touches with a person in duels** that today's drivers don't have: the roadster at 3.4 m/s, the touring car at 3.9 m/s.
- **The touring car passes a slightly slower opponent less often:** 1 instead of 5 of 12.
- **The computing time isn't measured.** The even ways are worked out up to six times for a decision, and ask for memory each time, which `docs/M4-OPPONENTS.md` rules out.
- **What it remembers** about its last change isn't in the hash of a race yet.
- **One start of the GT3** with a person who stays on the grid: the car behind them is only 44 m away after 30 s, and 150 m are asked.
- **One touch of the roadster** at 2.4 m/s, of 16 trials with somebody who brakes hard.
- **Few races.** 4 or 8 for each number, on seeds that were also used to choose. One or two hits more or less are chance. Fresh seeds have to confirm it.
- **A trap for the next one who measures:** what a car loses has to be compared with *today's* drivers alone. Compared with itself, a version that was 4 s slower alone seemed to lose nothing.

### What step 3 built

Built on 2026-12-28 and 29, and measured on the roads with bumps against the drivers of step 2, both with today's practised lines.

- **Behind an opponent it brakes for what that one has told,** and not for a stop that never comes. Its own brakes count as the slope and the bend leave them. `look` and `judge` go by the same rule. Whoever will stop is still followed from as far away as before.
- **Ways bend evenly** within the part of the road that the lane stands for. They begin where the car is and where it is heading. Near somebody who stands, comes the wrong way or brakes hard, the old quick moves stay.
- **To and fro costs more with others near,** and defending keeps its worth.
- **A decision takes two ticks:** the first looks at four ways and keeps the best, the second at the rest.
- **A parked car is passed from everywhere behind it.** From a quarter of the places behind one, the old way never led past. An opponent now goes back in one go, at least 3 m if there is room, until it can turn out, and lays its way anew from where it stands. With less, a GT3 at the start crept to and fro for more than 20 s.
- **A car across the road is as wide as it looks,** also for those who come quickly. Before, one drove at 11.9 m/s into the gap between two that stood across.
- **A stranger who brakes early at the other side of the road** is followed as if they came across within 3.5 s, instead of 0.9 s. Two touring cars on the Rabenkamm drove into the tail of one who did so, at up to 8.8 m/s.
- **Behind a person who waits, it doesn't wait for good.** After 5 s it goes back as long as 3 m are left to them.
- **Whoever has just been lapped keeps to its way more:** leaving it costs 26 instead of 20 (`CHANGE_LAPPED`). It follows the leader more closely now, and would else have hurried past somebody who is 3 m/s slower again.

**What a car loses in the pack** (`races pack`), in s a minute against one of the drivers of step 2 alone. 8 races of 62 s, on seeds that weren't used to choose. In brackets are the passes in a race.

| Step 2 / step 3 | Falkenbruchring | Rabenkamm | Möwenkai |
|---|---|---|---|
| GT3 | 5.2 / 2.7 (8.2 / 13.4) | 6.2 / **3.8** (6.0 / 8.2) | 7.8 / **3.5** (7.4 / 6.5) |
| Roadster | 4.3 / 2.5 (7.5 / 10.8) | 4.3 / 2.7 (7.0 / 6.6) | 7.7 / 2.7 (7.8 / 6.4) |
| Touring car | 3.8 / 2.4 (9.4 / 12.9) | 5.2 / **3.4** (6.6 / 6.5) | 7.0 / **4.1** (5.5 / 5.8) |

No contact in those races was above 1 m/s, and nobody left the road. There and back fell on every pair, at most to 3.2 times a minute from 6.1.

**In the duels** (`races duel`), 192 close starts for each pair on the same roads:

- **Past a slower opponent:** 92 instead of 75 of 108 who are about 3 s slower, and 47 instead of 15 of 108 who are about 1 s slower.
- **Ahead of an attacker of equal pace after 90 s:** 326 instead of 303 of 432.
- **Past a fair person who is slower: still never.** That is step 4.

**What it misses of its goals:**

- **3 s a minute in the pack** on four of nine pairs, in bold above.
- **"No fewer passes"** on four pairs, by up to 1.4 a race. The cars lose less to each other there, so fewer are slow enough to be passed.
- **The quicker of two opponents is held up for a whole lap** on the oval in 10 of 128 races, 8 before.
- **Open: where the road is really closed,** or a car stands in a box too tight to turn out of at the road's edge, an opponent goes to and fro or stands there until it is put back. That was so before.
- **Open: whoever has spun and faces backwards** behind a parked car can take 90 s to get away, since going back a few metres counts as not being stuck. The drivers of step 2 took from 35 s to more than 240 s.
- **Open: the GT3 on the Möwenkai** still hits somebody who comes the wrong way in 2 of 16 trials, at up to 30 m/s.

### The owner's drives against step 3

The owner drove two races on 2026-12-29 and said that the opponents still brake too much and are far too easy to overtake. Those races were looked at tick by tick, and driven again with their car as a ghost that touches nobody.

- **Where the places go:** from 12th to about 7th, most of it from 10 to 20 s into the race, at the fast left-right after the first straight. After that they stay about 7th.
- **What the opponents lose:** about 2.9 s a car and minute against the quickest speed that any of them had there. 1.7 s of that is their own plan on ways beside the racing line, 0.6 s is being held up by another opponent, and 0.4 s by the person.
- **Why there:** on the racing line the bend takes 56 to 58 m/s, but on lanes that follow the edge of the road only 35 to 44. So they brake 40 to 60 m early, and hold up those on the line too.
- **They have to be beside the line.** Of those that are, about nine in ten have a car beside them or close by on the line. So "go back to the line" helps little.

Variants that make the ways beside the line quicker were tried, on the same seeds. "Even" bends the three middle lanes as little as the road allows. "Grip" lets up to 1.12 of the plain grip count beside the line, where practice has found it on the line, and not only 1.0. "Near" takes the least that practice found within so many m. "Careful" goes back to 1.0 while somebody ahead stands or crawls.

| | Lost a minute, three cars on the first track | Stays ahead of an equal attacker, of 144 | The owner's place at the end of the two races | What it breaks |
|---|---|---|---|---|
| **Step 3** | 2.55 s | 117 | 7.0 and 6.6 | |
| **Even** | 2.49 s | 81 | 6.9 and 6.8 | Defending |
| **Grip** | 2.25 s | 129 | 8.0 and 8.0 | Not checked further |
| **Even, grip** | 2.21 s | 133 | 8.5 and 7.9 | Hits a person at 1.7 m/s in a pile-up, a start behind a parked car, up to 3 s off the road |
| **Even, grip, near 40 m, careful** | 2.39 s | 96 | 7.6 and 7.0 | Defending, and hits a person at 3.6 m/s in a pile-up |
| **Grip, near 40 m, careful** | 2.48 s | 121 | 7.2 and 6.5 | Three hits between opponents, up to 6.3 m/s |
| **Grip, near 15 m, careful** | 2.29 s | 128 | 7.6 and 7.5 | Hits a person at 5.0 m/s in a pile-up, hits between opponents up to 8.1 m/s, up to 3.9 s off the road |

None of them went in. What makes the opponents harder to pass comes with the grip that also runs them off the road and into people, and even the best of them costs the owner only 1 to 1.5 places. A ghost doesn't react, so these places only compare variants. The next step has to begin at the pack instead: sort themselves into one row before a fast bend that two can't take side by side, as people do, so that fewer have to brake for a lane.

### The aggressive prototype

Built on 2026-12-30 on the branch `racecraft-aggressive`. The owner approved the second version below the same day. They wanted opponents who don't brake for a person, turn in, and may cause a crash. So a person who races gets no room as a present (`Rival::is_fought`). That is anybody at more than 8 m/s who drives the right way round and doesn't slide. Whoever laps an opponent still gets room. Among themselves the opponents still give each other room and brake for each other, but three things have changed: they dive past each other, don't defend against each other, and may close the door on one who isn't beside them yet, at more than 30 m/s (`DOOR_SPEED`), so neither at the start nor in slow bends.

- **Beside a person it doesn't lift,** and turns in as if nobody were there.
- **Behind a person it brakes only for their bumper,** as late as it can, and in the first version it always pushed a little.
- **It thinks less ill of them.** A tap on the brakes counts for 0.35 s instead of 1 s, and somebody who brakes for a bend is taken to be nearly as quick there as one could be. Before, the ones behind left the line for a slower lane at each bend.
- **A seventh way, the dive:** the inside of a bend that needs hard braking, and the whole road out of it. Close behind somebody it dives before the brakes, and then it goes through with it up to the slowest place. Close ahead of a person it takes the same way to keep the door shut.

**What `races fight` says,** with the GT3 on the Falkenbruchring at strength 100. It drives the way of a recorded race of the owner from the last place, without giving way to those beside it. The way is fixed, so it only compares versions. 60 s a race, 4 races with the old drivers and 8 to 12 with the new ones.

| | Old | New |
|---|---|---|
| Place after 60 s, from 12th, on two recorded ways | 8.2 and 9.0 | 11.4 to 11.5, and 10.9 to 11.5 |
| Opponents near the person are slowed down by them | 2.6% of the time | 0.3 to 1.7% |
| Contacts above 2 m/s with the person, a race | 0.8 to 1.0 | 1.5 to 3.2 |
| Somebody a little slower who begins third, after 60 s | 1.5 | 3.6 to 3.8 |

**What the first version broke:**

- **15 of the 61 tests of `sim/racecraft`,** 14 in the first version: mostly those that want room for a person, braking for them early, the old way to defend, or races without a contact.
- **`races limits`** on the GT3, in 2 races: 6.5 contacts a race after the first bend where 1 is allowed, up to 9.3 m/s where 5 are, and a stranger hit from behind 13 times where that may never happen.
- **`races rude`:** whoever brakes for nothing is hit in all 8 trials, at up to 5.7 m/s. 1 of 8 before.
- **`races strangers`:** 4.9 m/s for each trial with somebody who brakes early, and 0.5 are allowed.
- **Points:** two strangers got 26 incident points in two races, and 6 before. One got 22, and 19 end a race with penalties.

`starts`, `chase` and `check` pass. `pileup` and `lapping` fail in short runs, with the old drivers too. Not run: long races, most pairs of a car and a track, and the judge's trials.

**The second version,** after the owner's drive on 2026-12-30: "way, way better in that direction", especially in front, but maybe too aggressive from behind. Seven of their starts were looked at. Of the 12 hits, 6 came from cars beside them but 1 to 4 m further back, which touched their rear quarter. None was straight into their tail. In the other 6 the opponent was level or ahead.

- **Whoever is beside a person but behind them leaves them room** at the rear wheel, and lifts if it is the one that closes in (`LEADS`, `QUARTER_GAP`). A dive is exempt: it is on the inside already.
- **No more pushing** (`EASES`), 0.4 m instead of 0.15 m to the bumper, and 0.90 instead of 0.93 of the brakes counted on.
- **A dive that isn't beside them soon after the brakes is given up** (`DIVES_LATE`).

In `races fight`, 14 races a kind on fresh seeds, first version / second: hits above 2 m/s by somebody behind the person 2.0 / 0.9 a race for the slower car, 1.4 / 0.6 and 0.9 / 0.9 on the two recorded ways. Opponents get past the slower car 1.3 / 0.9 times. The owner's place after 60 s stays 10.9 and 11.4.

Tried and dropped: reckoning that a person on the brakes goes on with that for 0.8 to 1.5 s, also with cars on their way past left out. It cost nearly all attacks. So whoever brakes hard or early for no reason still gets hit: in `rude` 4 of 8 trials instead of 8, but at up to 7.9 m/s, and `strangers` stays at 5.2 m/s. `limits` breaks the same three limits, with 6 contacts a race, up to 7.2 m/s and 11 hits from behind.

**What the owner allowed for the merge,** on 2026-12-30: the stranger of `races limits` may be hit from behind 6 times a race, and at up to 10 m/s. Between opponents all limits stay. The 15 tests now ask for the new driving: no room for a person who races, but still for whoever slides, crawls or stands. Of two opponents on the oval, the quicker one has two laps to get past instead of one, since in about a third of the races it needs the second. Behind a person who brakes to a stop, an opponent has 15 s to get past instead of 8: after a bump it stands right behind them, and goes back first.

They changed for opponents too where the driving did: closing the door on one 9 m behind is no longer dear, only on one 4.5 m behind, and they don't defend against each other.

**Still open, before the next release:** `rude` (whoever brakes, and in "Stands" whoever is about to stop, 4 of 8 trials each), `strangers` and the 1 contact a race of `limits` break in the full `tools/check_races`. The owner decides on them then, with the numbers of every car on every track. The GT3 on the Möwenkai still hits a person hard from behind, nearly twice a race. The touring car there touches another opponent at 1.5 m/s in one of 12 `starts` behind a car that stands. On 2026-12-30 the owner decided to skip the full `tools/check_races` for the release that brings these drivers, and only for that one. The limits stay as they are, and what they miss counts as known until the next release.

### What the inside costs

A rough calculation, for a car that is on another lane from 100 m before the slowest place to 10 m after it. In brackets is what the opponents believe today.

| Bend at | GT3 | Roadster |
|---|---|---|
| 2144 m, the hairpin | 0.38 s (0.60) | 0.55 s (0.84) |
| 2807 m | 0.49 s (0.70) | 0.61 s (0.81) |
| 3566 m | 0.21 s (0.39) | 0.25 s (0.43) |
| 3809 m | 0.48 s (0.70) | 0.73 s (1.02) |
| 868, 2971 and 4133 m, linked bends | 1 to 2 s | 1 to 2 s |

So there are four places to pass by braking or to defend, and three where both only lose time.

## 2. What good racecraft is

Five searches went through coaches, rule books, papers on racing robots, and what the makers of other games say. Section 10 lists the sources that this plan rests on.

### What good drivers do

| | Good drivers | Ours today |
|---|---|---|
| **Following** | Choose the gap by the place. Close it before a big stop. Leave some before the bend onto a straight, so that they are flat out earlier and arrive with a run ([Kanga](http://www.kangamotorsports.com/blog/passing-tips), [Skip Barber](https://www.thedrive.com/accelerator/4151/five-things-i-learned-at-skip-barbers-advanced-racing-school)). | The same time everywhere |
| **On the straight** | Stay in the tow and pull out late ([Blayze](https://blayze.io/blog/timing-the-perfect-overtake)). Who passes too early gives the tow to the other one. | Pull out as soon as a lane is free |
| **Braking for a pass** | Aim to be *beside* the other one at the turn-in, not past them. Brake at their own marker for that line, or with the other one if that comes first. The nose is then at least level with the other driver ([Bentley](https://speedsecrets.com/q-can-you-explain-who-owns-a-corner-when-two-cars-go-into-it-side-by-side/)). | Give way |
| **Deciding** | Decide before their own braking point. Then go through with it, or be back in line before the turn-in. The half move from too far back is the classic mistake ([Driver61](https://driver61.com/uni/how-not-to-overtake/)). | Decide anew ten times a second |
| **When the inside is covered** | Go in wide, turn late, be on the throttle earlier and pass on the exit | Stay behind |
| **The outside** | Seldom works, unless it is the inside of the next bend | Count any free lane as a way past |
| **Defending** | One move, early, before the braking and before anybody is beside them, and only where a pass is possible. Then brake hard, take a late, slow apex and win the exit ([Blayze](https://blayze.io/blog/car-racing/defend-your-position-on-track)). | Hardly ever |
| **Beside somebody** | Keep the lane, leave a car's width and no more, and stay flat until the braking. No source tells either driver to lift there. | Whoever is behind lifts |
| **Beaten** | Let go before the turn-in and not halfway, then use the other one's bad exit to pass back at once ([Beeler](https://vscda.org/wp-content/uploads/2014/10/Racecraft-Steve-Beeler-with-Intro-and-Summary-by-VSCDA-Drivers-Committee-edited-for-2024-Drivers-School-Student-Memo-6.pdf)) | Brake twice and lose touch |

### What others learned about computer drivers

- **Fear of contact makes them timid.** Sony's trained driver became "very timid" when any contact cost more. The cure was a small price for contact, a large one for running into somebody, and a reward for each metre gained on a rival, with the same loss for each metre given up ([Nature](https://www.cs.utexas.edu/~pstone/Papers/bib2html-links/nature22.pdf)).
- **None of the free racing robots that were read keeps a time gap.** They brake only if the braking distance to the other car's speed is longer than the room, and only if the paths really meet. Beside somebody the robot Shadow doesn't lift, unless the other one leads by more than about half a length ([Shadow](https://forge.a-lec.org/speed-dreams/speed-dreams-code/src/branch/main/src/drivers/shadow/src/Opponent.cpp)).
- **Right of way was the largest single gain found:** 96% against 29% successful passes in 100 starts ([2025](https://arxiv.org/pdf/2508.20203)).
- **Keeping to a decision matters as much.** Without it, one planner's success fell from 60 to 10% ([2026](https://arxiv.org/pdf/2607.13348)).
- **Overrating the rival makes timid.** A planner that expected clever blocking passed a simple, slower rival in only about 30% of its races ([2018](https://arxiv.org/pdf/1801.02302)).
- **Aim for the inside of the next braking zone,** and not for wherever there is room: that is what Automobilista 2 changed ([Reiza](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/6341720536503628185)). In rFactor 2 they pass only if they can be beside the other car before the bend, and otherwise prepare the exit ([Studio 397](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/6539831443778294461)).
- **It is easy to overdo.** Le Mans Ultimate had to stop its drivers from braking at the last possible moment and from aiming for gaps that don't exist ([1](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5686430301736398958), [2](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1785321795762365)).

## 3. In and out

**In:** following, passing, defending, side by side and passing back, against people and against each other, with both cars, on any track with a practised line. A program that measures it. Differences in character between opponents.

**Out:**

- **Help from behind the scenes.** Nobody is sped up, slowed down or given more grip because of where you are. That was decided in M4 and stays.
- **A trained network.** It would have to be trained again after each change to a car or tyre, couldn't be explained when it does something silly, and would have to give the same bits on every machine. What such drivers taught is used here instead.
- **More pace.** Strength 100 stays what it is: the practised limit.
- **Tricks that need contact,** such as leaning on somebody or pushing them wide.
- **Team play, fuel and tyre strategy, pit stops.**

## 4. Design

What stays: `Contest` asks each driver in every tick, and each decides ten times a second by comparing ways through the next 6 s. The brake that looks at others in every tick stays too, but it becomes a safety net and no longer drives the car.

### The rules that they race by

There is one definition of right of way, in one place, for the attacker, the defender and the logs. It follows what most rule books for GT and touring cars have in common. Formula 1 differs at the exit: there, whoever has won the inside may use the whole road.

| | Rule |
|---|---|
| **Attacking on the inside** | It has a right to the apex if its front axle is level with the other car's mirror at the turn-in, and its own speed still makes the apex on that lane. In metres that is a middle at most about 1 m behind the other one's. A dive that can't make the bend gives no right. |
| **Attacking on the outside** | It has a right to room at the exit if its front axle is level at the apex |
| **Defending** | It leaves room earlier than it would claim it: as soon as the other front axle is past its own rear axle at the turn-in, or at any overlap on a straight |
| **How much room** | A car's width and 0.3 m. **It is fixed at the moment in which the right begins,** and neither shrinks nor grows until they are clear. |
| **Whoever has no right** | Has to avoid the contact |
| **Whoever has the right** | Keeps lane and throttle. It lifts only for a contact that is about to happen, since being right doesn't mend a car. |
| **One move** | For each straight, before the braking and before anybody is beside it. Going back to the line is allowed with a car's width left. No change of side after the braking has begun, except to follow the line. |
| **A place won by contact** | Is given back at the next straight |

Claiming late and granting early leaves a zone in which both hold back. That is on purpose: it is where people misjudge.

### What a person will do

- **Pace:** the opponent remembers how quick this person is compared with the line, over the last bends, and expects them to go on like that. So they accelerate out of a bend and brake for the next one.
- **Place across the road:** at first the same share of the way between line and edge. Once two cars are beside each other, the same distance from the edge.
- **Trust fades.** The forecast is firm for 1.5 s and then opens up, sideways and along the road.
- **Somebody who breaks the rules** and moves into the room that is due counts as careless for the next 30 s. They get more room, and no right is claimed against them. It is what tells a fair driver from a wild one, and nobody has to set it.

### Following

**What step 2 built is simpler than the plan below.** Behind a person who is quicker than 15 m/s, an opponent keeps 0.25 s and counts on 0.65 of its brakes, instead of 0.3 s and 0.47. That goes over to the old numbers down to 5 m/s, since a slow one may stop. Opponents behind each other followed as before until step 3, which lets them go by what they have told each other. Beside that:

- **Whoever's path meets its own is let in from further away, the quicker they go:** 1.7 s ahead, and within 12 m and the way that they make in 2 s. Before, that held within 13 m only. An opponent went for the inside 7 to 11 m/s quicker than a person who came across to the apex, and needed 30 m when they braked: 7 of 160 trials of the touring car on the Rabenkamm ended in a blow of up to 12 m/s, and now none. At any distance, an opponent braked for whoever crawled along the edge, 80 m before it got there. That cost up to 1 s a lap, and brought nothing in the duels.
- **It tells the others so before it brakes,** and its own choice of a way knows it. By itself, that brought the roadster from 49 to 70% of the time near a person at 96%, and halved its braking for nothing. The next rule took a part of it back, to 54%.
- **In a bend it keeps up to 0.2 s more,** by what the bend takes from its brakes. Both brake as hard as they can there, but the one behind is quicker and has a tenth less left. Without it, 2 of 160 trials with the roadster hit, at up to 6.3 m/s. It costs a part of the time near: 0.15 s left a blow of 4.5 m/s in the duels, and 0.25 s cost more.
- **Tried and left out:** 0.8 of the brakes (hit cars that stopped, and stood behind them for good), 0.2 s (6 of 160 trials with the roadster hit), the first rule only for whoever is clearly quicker (the GT3 hit at 3.7 m/s).
- **Tried and left out: a plan that looks as closely as the safety brake,** every 0.2 s instead of every 0.6 s, at the place where the other one is, and with the rule for bends. An opponent at times brakes for a person without having told those behind it, and that was meant as the cure for the hits from behind. The last room, below, prevents those without it. With it, there was no clear difference in the duels. The roadster hit somebody who came the wrong way on the Rabenkamm in 4 instead of 2 of 80 trials, which can be chance, and one drove into the tail of a stranger who braked early.

**The last room: nobody moves behind an opponent for whom they could no longer brake.** In the first 500 races of step 2, opponents hit each other from behind at up to 8.1 m/s. All seven such hits of the roadster that were looked at went the same way. One was on another lane, at full throttle, while the one ahead braked. Then a third car closed its lane, and it dodged behind the one ahead, for whom it could no longer brake. From there both slowed down equally, so the difference in speed stayed until the hit.

`Form::last_room = length + 0.5 m + 0.2 s × (v − s) + ((v − s)² − (w − s)²) / (2 × 0.9 × b)`

Here `v` and `w` are the speeds of the one behind and the one ahead, `s` is the least speed that the one ahead has told for the next 3 s, looked at after 0.5, 1, 2 and 3 s, and `b` is what the brakes do at the speed `v`. If `v` is less than `s`, `s` counts instead. With less than that to an opponent on another lane, the side towards them is closed (`sides`), whatever way is chosen. Going away from them and leaving their lane stay free, so pulling out of the tow does too: of 1,506 such cases in 250 races before the rule none ended in a hit, and 28% became a pass.

- **"Another lane" counts from the own way at the place where the other one is.** Measured straight across, whoever followed on the same line was on another lane in every bend. Passes fell from 28.5 to 22.1 a race.
- **It doesn't hold for a car that is being lapped,** with the rules on, since that one makes way. Nor if somebody further ahead stands, crawls or comes the wrong way, since the whole road is needed then. That counts for anybody below 5 m/s within the 120 m or more that an opponent sees, also on the grass. No hit from it is known.
- **Down to the told speed and not to a stop.** With a stop, the quicker of two opponents was held up for a whole lap in 11 of 128 races instead of 7. Now it is 8.
- **Tried and left out:** a price for coming in too late (a fifth fewer passes), full braking whenever there is less room (nothing left for it to mend), and no way on which one has to brake harder with somebody close behind (past a slower opponent in 6 of 12 starts instead of 12).

The 600 races below were driven with the plan that looked as closely as the safety brake, which is left out now.

| The same 600 races from seed 1001 on, not looked at before | Without it | With it |
|---|---|---|
| Hits above 3 m/s between opponents | 6, up to 8.7 m/s | 1, 7.1 m/s |
| Groups of 50 races above the 5 m/s that are allowed | 4 of 12 | 1 of 12 |
| Passes a race, roadster / GT3 | 29.5 / 18.7 | 28.5 / 17.9 |
| Hits above 3 m/s by an opponent into the test person | 4 | 7, up to 5.0 m/s |

- **All 500 races keep the nine limits,** with either car and the rules off: seeds 101, 201, 501, 701 and 801, 50 races each. The hardest hit between two opponents was 3.1 m/s, where 8.1 m/s had been. The roadsters pass each other 27.9 times a race, and the GT3 17.9 times.
- **It costs a leader who laps slow roadsters time,** and so `tools/check_races --rules` fails for the roadster, by one limit of `races lapping`: at half of the cars the leader may lose 1 s. The GT3 keeps the limit, with 0.97 s.

| What the leader loses for each roadster it laps | Before | Now |
|---|---|---|
| The 54 cases of the check, by half, 1 s allowed | 0.95 s | **a little over 1.00 s** |
| The same, on average | 0.89 s | 1.12 s |
| 162 other cases, by half | 0.87 s | 0.94 s |
| The same, in 90%, 2 s allowed | 1.51 s | 1.82 s |

- **Somebody who rolls back by a hair doesn't come the wrong way.** Below 4 m/s backwards a car counts as standing (`is_wrong_way`). Before, a car that stood on its brakes at -0.00 m/s was taken for one that comes the wrong way, nobody kept a distance to it, and one hit it at 5.3 m/s at the start on the Möwenkai.
- **A car that hardly moves is seen from further away, the quicker one is** (`sees`): from where one can still stop for it, and go round it with the slowest move across the road. At 52 m/s that is 182 m. It was 120 m for the roadster at any speed, and one went across in front of a standing car and hit it at 27.4 m/s. The same holds for whoever comes the wrong way, at any speed. For cars that drive it stays as it was, since they are further on by then.
- **Nobody is at the start who begins on the lap.** `races strangers` and `races duel` put cars onto the road while they move. An opponent gives full throttle without brakes at the start until it is quick enough, and did so there too. On the narrow Möwenkai the GT3 so drove into the wall, and the next one into it, at up to 22.4 m/s. Races from the grid aren't affected.
- **Open, for step 3: a way that it can't slow down for.** In a tight bend it may choose a lane at the other side, although its plan already asks for less speed than it has. It runs wide then. The touring car did so on the Rabenkamm (`races car touring@rabenkamm limits 1 5 519`): it entered the bend at 2650 m 4.6 m aside at 27 m/s, ran wide to 10.4 m, and was off the road for 1.74 s, once in 300 races.
- **Open: behind a lapped car that brakes,** with the rules on, a dodge as in those seven hits is possible again, since the last room doesn't hold there. No test covers it. In the lapping races the hardest hit was 0.0 m/s.
- **Open, for step 3: the plan misses somebody who comes the wrong way in some of its steps.** It looks every 0.6 s, but counts them as past after what they and it make in 0.2 s. Allowing for 0.6 s changed nothing on the Rabenkamm: 2 of 80 trials hit with either.
- **Open, for step 3: an opponent brakes too long behind somebody who stands or rolls back.** It has gone past them, and its way leads back to their lane. With 40 m to them at the start and 38 m/s, `look` allows only 14 m/s, though it comes over 15 m behind them. `is_near` lets go only of those who come the wrong way.
- **Open, for step 3: somebody slow far ahead lifts the last room for all.** They count from as far as one sees them, 182 m at 52 m/s, also if they aren't in the way (`is_open` in `ways.rs`). No trial went wrong by it.
- **Open, for step 3: the plan squares a speed below 0.** `follow` so takes somebody who comes the wrong way for one who drives off at that speed. The safety brake doesn't.
- **Open: in a hairpin, one turns in on the other.** Race 1163 of the roadster, at 2130 m and 10 m/s: the one ahead goes for the apex, although the other is there already. Distances count along the middle of the road, so on the inside of a narrow bend two cars are nearer than they seem.
- **Open: touches side by side with the test person,** at 3 to 5 m/s, about one in 100 races. 4 before and 7 now is chance. The person comes from the outside to the apex at 4 to 5 m/s, and the opponent beside them gives way only 0.3 to 0.7 s before. `GIVES_WAY_GUESSED` in `pilot.rs` is the place for a mend.
- **Open: somebody who comes the wrong way.** On the Rabenkamm, the roadster hit them in 4 of 80 trials before, all between 3050 and 3090 m, and in 2 of 80 now that ways are no longer compared once the two have passed each other. The likely cause: `judge` brakes for them as soon as both are on one lane, and not only if they are when they meet. The GT3 does it too, on the Falkenbruchring: `races car gt3 rude 64` hits in 2 of 64 trials, at 34.2 and 29.3 m/s near 2960 m, and on the Möwenkai in 2 of 8, at 32.2 and 28.0 m/s near 2200 m. Seeing them from further away changed none of these four. The 8 trials of `tools/check_races` hold on the Falkenbruchring and the Rabenkamm, and not on the Möwenkai with the GT3.

The plan: the gap comes from the braking that is really needed. Both speeds count from that of the next bend, since nobody brakes to a standstill there:

`gap = u × t + u² / (2 b) − w² / (2 c)`

Here `u` and `w` are how much quicker the own car and the other one are than the next bend allows, `b` and `c` are how hard each can brake, and `t` is 0.15 s for reacting. At 200 km/h before a bend of 100 km/h that is 4 m between the bumpers, instead of 17.6 m. The formula is worked out from the one that [self-driving cars](https://arxiv.org/pdf/1708.06374) use.

- **Against surprises:** a car that slides, stands, has left the line or counts as careless is taken to brake to a standstill. `races rude` keeps testing that.
- **Only if the paths meet.** Somebody on another lane is no reason to brake.
- **In a tow the air slows the car behind less,** so its own braking counts a little lower. Downforce stays in our physics, so following closely is easier than in a real GT3 car.

### The score

A way costs seconds, so everything can be compared with the clock:

| Part | |
|---|---|
| Time | To the end of the way, and from there to the next braking point on the line |
| Slow at the end | The time that each missing m/s costs over the straight that follows. A table for each place, worked out when the race loads. **This is what makes a good exit worth more than a late dive.** |
| Off the line at the end | The time to get back to it |
| Places | A gain for each metre won on a rival from 20 m behind to 40 m ahead, and the same loss for each metre given up. So attacking and defending are one thing. |
| Tow | Less for a pass that leaves the other one enough straight to pass back |
| Contact, within 1.5 s | A way that hits somebody who has the right is out, unless all do |
| Contact, later | A price that falls to nothing at 4 s. It is charged to whoever lacks the right. |

### The ways

They relate to the line and to the nearest rival. All begin with the car's present place, direction and curvature, so that changes can't add up to a kink, and never take more grip than there is left.

| Way | For |
|---|---|
| The line | Always. With nobody near it is the only one. |
| Inside of the rival, or outside, up to the exit of the next bend | Braking for a pass, side by side |
| The same, and back to the line after 2 or 4 s | Passing on a straight. **Using the whole road once clear ahead.** |
| In wide, late apex | Passing on the exit when the inside is covered, and passing back |
| In the tow, and out just before the braking | The run |
| Inside half of the road up to the bend | Defending |
| Today's five lanes | Only if nothing else fits: standing cars, spins, someone coming the wrong way |

### Keeping to it

- **What is kept is the rival and the side,** and not the number of a lane.
- **Changing** needs a clear gain, and at least 1 s since the last change.
- **The attack has one moment to be called off:** just before its own braking point. If it won't be level at the turn-in, it goes back in line. After that it is carried through.
- **Safety always wins.** If the kept way would hit somebody within 1.5 s, everything is open again.
- **It ends** when the car is clear, when the rival is gone, or at the exit of the bend.

### The rival's answer

One round, which is enough according to [Prignoli and others](https://research.chalmers.se/publication/555220/file/555220_Fulltext.pdf): the rival answers what this car showed last, and this car answers that. An opponent has told its way already. For a person there are three answers: goes on, covers the inside, leaves room. By the rules above, somebody whose rival has the right leaves room.

### Defending and passing back

- **The question** comes at the exit of the bend before, and once more before the braking: will somebody be close enough by then to get beside? For that it sees as far back as the speed difference asks, and no longer 25 m.
- **Where** comes from the score: the inside costs what section 1 says, and the place is worth so much. That should give the hairpin and three other bends, and never the linked ones. In fast bends the line is the best defence.
- **Then the inside half, once,** with full braking and a late apex.
- **Level at the apex, it isn't beaten.** It keeps its lane and the throttle.
- **Beaten, it looks for the exit at once,** and stays in the tow for the next braking zone.

### Strength and character

- **Everybody sees equally well.** In Automobilista 2 there is one number for aggression, and [its players say](https://forum.reizastudios.com/threads/official-general-ai-comments-discussion-topic.15512/page-99) that high makes drivers give up side by side and low makes them hit people. It seems to mix how much they see with how brave they are.
- **Bravery varies a little** from driver to driver by the race's seed: how early to defend, how small a gain is enough to attack, how long to stay on the outside. The rules on room are the same for all.
- **Strength** stays the pace. Below 100, pressure also brings small mistakes: braking some metres late, or missing an apex. So a slower opponent can be hurried into a fault, as a person can.

### Computing time

A decision takes about 150 to 180 µs today, and 99.9% of the ticks have to stay below 300 µs. More ways would break that in one tick. So a decision may be spread over several ticks, which nobody can notice: with 12 cars there is room for 8 ticks each. **Step 3 takes two.** On a slower PC, 99.9% of the ticks then stay below 367 µs, where the drivers of step 2 had 355, on the slowest pair. The limit of 300 µs is meant for the owner's PC, where it isn't measured yet. Comparing the ways with a rival's costs next to nothing: 2 to 3 µs for six against six, measured in C.

## 5. Steps

Steps 1 and 2 are built. **Steps 3 to 6 were revised on 2026-12-28,** after the owner's races against step 2. Each step is a branch of its own, writes `RULES` anew, and brings its numbers into this file. A step isn't done if passes rise and contacts do too.

**Each goes in this order:** the quick check of section 6 for all three cars on all three tracks, on seeds that weren't used to choose. Then the owner drives. Only for a version that they like come `tools/check_races` in full, the merge and the push.

| Step | What | Done when |
|---|---|---|
| **1. The yardstick** | `races duel`, see section 6. A log that says for each decision why it was taken and for each pedal who pressed it, also for recordings. **Changes nothing about the opponents,** so it can begin now. | It gives the numbers of section 1, notices a planted fault, and a full run takes a minute at most |
| **2. The plain faults** | A person who accelerates. The real grip off the line: `simlab/lap` practises inside and outside as well, instead of a guess. Following by braking distance. Ways without kinks. | Within 1 s of a person at 96% for half of the race. Braking for nothing at most once in 10 minutes for each car. The safety brake drives for at most 4% of the time. |
| **First test version** | "They stay with you, and they stop braking for nothing" | The owner has tried it |
| **3a. They follow what others tell** | `races pack` and the quick check first. Then following by the told future, brakes as slope and bend leave them, and the old distance behind whoever will stop, in `look` and in `judge` alike. It touches nothing about people. | Less lost in the pack on all nine pairs of car and track, with no fewer passes and no contact above 2 m/s |
| **3b. Even ways** | They keep to the half of the road that the lane stands for, begin where the car is, and are worked out without asking for memory. A price against going back and forth that leaves defending its worth. | At most 3 s a minute lost in the pack. The goals of 3a still hold. Ahead of an equal attacker no less often than today. |
| **Both parts of step 3** | | At most 4 changes a minute in `races limits`, and in the pack no more than today. No new contact above 2 m/s in duels. The three known misses are gone: the car behind one that stays on the grid, the roadster behind one that brakes, the roadster's changes on the Möwenkai. `races ticks` within 300 µs. |
| **Second test version** | "They no longer let you by for nothing" | Tried by the owner on 2026-12-29: much less braking, good enough for a release, and still easy to overtake |
| **4a. May they finish a pass?** | A trial outside the repository, before anything is built. The two rules of `look` are lifted for a car on the inside that will be level at the turn-in. And starts with two cars level before each braking zone, to tell "can't finish" from "can't get there". | It is known what stops them, and at least 1 of 12 passes a fair person who is 2.8 s a lap slower. If not, the owner hears why before more is built. |
| **4b. Right of way, and the attack** | One definition of who has the right, worked out once for each pair of cars and told to both. A kept attack, with the states below. Getting close before the braking zone. New ways only where 4a shows that the lanes can't do it. | Past a fair person at 90% in 24 of 48 duels, and at 96% in 8 of 48, each of three laps. No contact above 2 m/s that is the opponent's fault. Two cars level at the braking point: both through the bend without a contact above 1 m/s in 48 of 50, for each big stop of each track. |
| **Third test version** | "They attack you" | The owner has tried it |
| **5. The score in seconds** | Only if 4b shows that metres in 6 s choose wrongly: what a good exit is worth on the next straight | Of all passes, 9 in 10 last for 300 m, and there are no fewer passes than after step 4 |
| **6. Defending and passing back** | The rival's answer, one move, looking back farther. First an attacker that brakes as well as its car can. | Set after step 4, with that attacker |
| **7. Character, and fine tuning** | Bravery, mistakes under pressure. A program that tries out the ten or so numbers of the score over thousands of duels, and proves the result with seeds that it never saw. | No two opponents alike, and all limits hold on the fresh seeds |
| **Last test version** | A race of 12, from the back, the middle and the front | The owner accepts it |

**Why this order:** step 3 is what the owner met: they come from behind, and everybody brakes. 3a comes first since it brings a third of the gain by itself, and can't harm a duel with a person. Most of the trial's switches only mend what the even ways broke, so those come by themselves. Step 4 begins with the smallest trial that can prove its idea wrong.

**What step 2 missed stays open:** near a person, braking for nothing, and how much the safety brake drives. Steps 3 and 4 report all three, and step 4 has to mend the first two.

**What an attack remembers** (4b). It is kept for each driver by the rival's seat and `epoch`, the bend and the side, is part of the race's hash, and is told together with the way.

| State | Ends |
|---|---|
| **None** | When a rival ahead can be reached before the braking zone |
| **Approach:** in the tow, no right yet | Committed, if it will be level at the turn-in. None, if not: that is the moment to call it off. |
| **Committed:** keeps side and lane | Clearing, once ahead. Backing out, if a contact is about to happen. |
| **Backing out:** no longer attacks, and still owes room to whoever is beside it | None, once nobody is beside it. It doesn't attack again in the same bend. |
| **Clearing:** ahead, and leaves room until the other one is free | None, a car's length ahead |

- **The room that is due is a thing of its own.** It begins at the turn-in and lasts until both are clear, also if the attack has ended.
- **What wins:** the safety brake for a contact that is about to happen, then a blue flag, then the room that is due, then the attack.
- **Everything ends** if either car is put back, leaves the road, is out or changes hands. A third car beside them ends the attack, and not the room.
- **Left out for now:** giving a place back after a contact, and people who count as careless. Drivers don't see contacts today. The race rules thread is asked first, so that judge and drivers mean the same by a right.

**The goals of steps 3 to 6 are first guesses.** The owner decides if one has to get looser.

**What step 2 reached,** GT3 / roadster:

| Goal | Before | Now | |
|---|---|---|---|
| Within 1 s of a person at 96% for half of the race | 11 / 12% | 23 / 54% | The roadster does, **the GT3 doesn't** |
| Braking for nothing once in 10 minutes | 15 / 19 times | 6 / 4 times | **Missed** |
| The safety brake drives for 4% of the time | | 10 / 13% behind a person at 96% | **Missed.** Whoever follows closely is held by it nearly all the time, so it says little |

- **The real grip off the line isn't in it.** Tried by itself, it brought the GT3 from 11 to 12% and the roadster from 12 to 15%, and the GT3 hit a slower driver at 3.5 m/s. It is worth something once an opponent gets beside somebody, so it belongs to step 5.
- **Nor are ways without kinks.** A smoother change of lane brought nothing. What makes them brake is the choice that goes there and back, which is step 3.
- **A person is expected to accelerate only if they are ahead.** With one behind as well, every other way looked blocked, and in 59 instead of 10 of 128 races the quicker of two opponents was held up for a whole lap.
- **In 8 of 128 races the quicker of two opponents is held up for the whole lap,** where it was 19 with the drivers' repair and 4 before it.

**The first repairs aren't finished with the trials.** Those had 2 seeds each. Step 2 tries each repair by itself with hundreds of starts, so that one that does harm can't hide behind the others.

## 6. How it is measured

`races duel` lets two cars race for 90 s from close starts, 10 to 25 m apart, at speed and all around the lap. Another opponent can be the one in front, too.

| The person | It finds |
|---|---|
| Drives the line and looks at nobody, at 90, 93, 96 and 98% | Whether the opponent presses and passes. A hit by this one after it has lost its right isn't the opponent's fault, and counts by itself. |
| The same, but leaves a car's width to whoever is beside it, and brakes for whoever is in front | Passes under braking, side by side |
| Covers the inside before each big stop | Passing on the exit, patience |
| Attacks under braking, at equal pace | Defending, passing back |

**Counted:** passes, and those still ahead 300 m later. Places won back within 10 s. The fastest person who is still passed. Time lost against driving alone. Contacts, by speed and by where the cars were. Who had the right comes with step 4. Braking for nothing. Lifting beside somebody. Changes of way, and those there and back within 3 s.

**Time:** 192 duels take 62 s on the 6 cores of the owner's Windows PC, for one car. `races duel KIND` drives only one kind of driver, and `races duel few` 8 duels in some seconds.

- **Nothing in `ci.sh` yet.** A short run would find nothing there today: following with no distance and hardly any brakes was planted, and 8 duels didn't notice, since the cars are seldom close enough. `races rude` finds that. A limit comes with step 3, once the GT3 gets close too.
- **In `tools/check_races`:** 200 starts for each car, as a new limit.
- **`races chase` gets a person in front,** beside the opponent that it has.
- **How people really drive:** RaceRoom compared its drivers with recordings of people, for the gap, the place where they pull out, and the room side by side. Whoever wants to can do the same with their own recordings, at home.

**The owner's recordings stay on their PC.** They are played with each step to see what would have been different, but no recording and no name goes into the repository.

**The quick check, new with step 3:** `races pack`, `limits`, `rude`, `starts`, `chase`, `strangers`, `pileup`, `ticks` and the duels, for all cars and tracks. While somebody works on it, only the parts that a change touches. In full it takes about half an hour, so it goes to Office One.

- **`races pack`** is new: 12 opponents without a person, and what each loses a minute. It takes about 20 s for each car and track, and would have shown the fault of step 2. Beside the loss it gives passes, contacts and changes, since cars in a row lose little too. The pace alone is checked against the practised lap by itself, so that a version that is slow alone doesn't seem to lose nothing.
- **`races duel` has to learn:** a first start, so that seeds can be fresh, three laps, the time within 10 m, passes that didn't last, and whose fault a contact was. Two versions are compared on the same 192 starts, since 2 or 3 of 48 are chance.
- **The old drivers are kept** as a program outside the repository, since new `RULES` can't play older recordings.

## 7. Shared changes

| | |
|---|---|
| `race-rules-4` | Changes the same two files, `ways.rs` and `pilot.rs`, for whoever is lapped. **It should be merged before step 2.** Its price for being in a leader's way moves into the new score, in seconds. |
| The GT3's drivers | They sometimes choose a way whose next bend they can't brake for. The mend changes `ways.rs` and `pilot.rs` and follows `abs-mend`. **Step 2 waits for it too.** |
| `abs-mend` | Mends the brakes that get weak after a short lift. The opponents' braking in pulses sets that fault off. Merge it first, or step 2 measures the wrong brakes. |
| `second-track-4`, `touring-car-2` | Bring a track and a car that need practised lanes too. Whoever comes second practises them. |
| Judge of the races | Decides about contact by its own careful conditions and stays as it is. The logs of `races duel` show where it and the right of way disagree. |
| `racecraft::RULES` | Changes with each step. **Races recorded before can't be played any more,** as with every change to the opponents. |
| `.line` files | Get the grip of the inside and the outside. `ci.sh` and the game check them as before. |
| Server | Uses the same `Contest`, so it gets all of it. People online are seen a little late, so they get 0.2 m more room. |
| M4-OPPONENTS.md | "Racecraft" and "Limits" there are brought up to date at the end |

## 8. Risks

| Risk | Response |
|---|---|
| **They become rude.** Other games went from timid to dive bombs. | Right of way comes before the new ways of attacking. Contacts count in each step, and the limits stay: none above 5 m/s, nobody hit from behind. |
| **Good against programs, bad against people** | Four kinds of person, three test versions, and the owner's own races played again |
| **A person drives into them although they have the right** | They avoid what they can see coming, and remember who does it |
| **The score's numbers fit these seeds and this track only** | Fresh seeds for each judgement, both cars, and the second track once it is in |
| **Closer following brings pile-ups** in a train of cars | The distance counts on the hardest braking of the one ahead. `races rude` and the field of 12 test it before anything is merged. |
| **The first bend of a race** | Keeps its own rules and its own limit |
| **Passing gets so good that nobody can hold a place** | The tow and the worth of a place decide that. Step 6 has a goal for it. |
| **Too slow for a tick** | Decisions over several ticks, fewer ways when nobody is near |
| **Real grip off the line sends them off the road** | It is practised and not assumed. The limit of 1 s off the road holds. |

## 9. Decisions

Made by the owner on 2026-12-27, all as recommended.

| | Question | Decided | Not taken |
|---|---|---|---|
| 1 | **How hard may they fight?** | Firm and clean: rubbing is all right, up to about 2 m/s. They never run into anybody on purpose. | Cleaner, with fewer passes. Or rougher. |
| 2 | **The exit of a bend** | A car's width for somebody beside them, as in GT and touring cars | As in Formula 1: whoever wins the inside may use the whole road |
| 3 | **A setting for aggression?** | No. Each opponent has a character, and strength stays the only number. After the third test version it can still come. | A row "Fights: fair, hard" on the race page |
| 4 | **Do they fight you as they fight each other?** | Yes, with a little more room, since nobody can know what you are about to do | More careful with you |
| 5 | **When does it begin?** | Step 1 now. Step 2 after `race-rules-4`, `abs-mend` and the mend of the GT3's drivers are merged. | All of it after the second track and the touring car |

## 10. Sources

Read on 2026-12-27. Numbers from papers come from simulations or small cars, and none had a person as the rival. So they show what is worth trying, and the duels decide. The full notes, with some 200 links, and the code of the trials are on the owner's Linux PC in `~/.local/share/trailbrake-racecraft-lab`.

**Drivers and coaches**

- [Who owns a corner](https://speedsecrets.com/q-can-you-explain-who-owns-a-corner-when-two-cars-go-into-it-side-by-side/) and [how to pass and be passed](https://speedsecrets.com/racecraft-how-to-pass-be-passed-on-the-race-track/), Ross Bentley
- [Timing the overtake](https://blayze.io/blog/timing-the-perfect-overtake) and [defending](https://blayze.io/blog/car-racing/defend-your-position-on-track), Blayze
- [Racecraft 101](https://vscda.org/wp-content/uploads/2014/10/Racecraft-Steve-Beeler-with-Intro-and-Summary-by-VSCDA-Drivers-Committee-edited-for-2024-Drivers-School-Student-Memo-6.pdf), Steve Beeler
- [Overtaking](https://driver61.com/uni/f1-overtaking-techniques-strategy/) and [how not to](https://driver61.com/uni/how-not-to-overtake/), Driver61

**Rules**

- [Appendix L](https://www.fia.com/system/files/documents/wmsc_appendix_l_2026_publie_le_10_decembre_2026_0.pdf) and [guidelines for Formula 1, 2026](https://www.fia.com/sites/default/files/2026_f1_driving_standards_guidelines.pdf), FIA
- [Passing guidelines 2026](https://www.scca.com/wp-content/uploads/2026/08/RoadRacing_Passing-Guidelines.pdf), SCCA. [Club codes and regulations](https://members.drivenasa.com/rules/ccr.pdf), NASA. [Circuit race regulations](https://motorsport.org.au/wpblob0fe832abcb/wp-content/uploads/2023/12/8.22-2025-Circuit-Race-Standing-Regulations-V1.pdf), Motorsport Australia
- [Sporting code](https://ir-core-sites.iracing.com/members/pdfs/iRacing_Sporting_Code.pdf), iRacing

**Planning**

- Right of way in the plan: [2025](https://arxiv.org/pdf/2508.20203), and one round is enough: [2026](https://research.chalmers.se/publication/555220/file/555220_Fulltext.pdf)
- A table of ways against ways: [Liniger and Lygeros](https://arxiv.org/pdf/1712.03913)
- Keeping to a side: [Topo-Gap](https://arxiv.org/pdf/2603.09188), [Jardali and others](https://arxiv.org/pdf/2607.13348)
- Ways that relate to the line: [TU Munich](https://arxiv.org/pdf/2403.18643). Merging back after 2, 4 or 6 s: [KAIST](https://arxiv.org/pdf/2303.09463)
- Firm near, soft far: [TU Munich](https://arxiv.org/pdf/2205.15979). What the other car will do: [the A2RL winner](https://arxiv.org/pdf/2602.08571)
- The worth of the end: [α-RACER](https://arxiv.org/pdf/2412.08855). The table by place in section 4 is our own proposal, and nobody has tested it.
- Weights that change with the situation: [Langmann and others](https://arxiv.org/pdf/2510.10567). How to measure: [Predictive Spliner](https://arxiv.org/pdf/2410.04868)

**Games**

- [Gran Turismo Sophy](https://www.cs.utexas.edu/~pstone/Papers/bib2html-links/nature22.pdf), and [on its manners](https://ai.sony/blog/dont-cross-that-line-how-our-ai-agent-learned-sportsmanship)
- [RaceRoom](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1851729137133156), which measured 30,000 drives of people and changed one thing at a time
- [Automobilista 2](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/6341720536503628185), [rFactor 2](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/6539831443778294461), [Le Mans Ultimate](https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/5686430301736398958)
- [An architecture for racing AI](https://www.gameaipro.com/GameAIPro/GameAIPro_Chapter38_An_Architecture_Overview_for_AI_in_Racing_Games.pdf), Game AI Pro
