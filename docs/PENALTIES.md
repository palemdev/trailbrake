# Incident points, the black flag, and other judges

Status: a plan of 2026-12-28, checked against the code by a fresh reviewer, whose findings are worked in. The owner agreed to it that day, with the decisions in section 8. Step 1 is built: `races points` counts from outside. Step 2 is built too, so a race alone in the game has the points and the black flag. The owner called it fine on 2026-12-28. Step 3 brings them to servers since 2026-12-29, and lacks an evening with friends. It builds on [RACE-RULES.md](RACE-RULES.md), whose judge, flags, see-through cars and seconds stay as they are.

## Overview

Whoever hits others, spins or leaves the road gets incident points. With too many of them they get the black flag, and their race is over.

1. **Points don't say whose fault it was.** They count what happened, which a program can see without a mistake. Who is to blame it can't see: the judge that we have was built for that, and found 4 of 72 hits.
2. **So points cost nothing until there are many.** One contact may be somebody else's fault, and the tenth hardly is. Seconds for a single contact need somebody who decides about blame.
3. **That somebody can be exchanged.** What happened is one part, what it costs is another, and what the race does with it a third. The second part is a table at first. Later it can be an AI, or a person.
4. **The race never waits for an AI.** The table's points count without it. A verdict from outside takes their place if it comes in time.
5. **An AI is measured before it decides.** We have hundreds of trial hits in which we know who was to blame. It has to pass there, then it watches real races, and only then do its verdicts count.

## 1. Where things stand

| | Before step 2 |
|---|---|
| Contact | Each blow of 0.5 m/s or more is known in each tick, with both cars and its speed. The game says nothing about it, and it costs nothing. |
| Blame | `sim/stewards` rules only in clear cases, and no race uses that. 0 of 338 innocent ones were blamed, and 4 of 72 guilty ones found. |
| Time gained off the road | Costs seconds, alone in the game |
| Servers | Flags and warnings, no penalties. Nobody can be thrown out. |
| Disqualification | Doesn't exist. Only a car that faults three times within 10 s is out. |

### Measured for this plan

A throwaway counter, in a copy outside the repository, watched 16 of the owner's recorded races, and 20 races of twelve cars: eleven of today's drivers, and a program that drives like a careful stranger. It used the table of section 2.

| | Races | Driven | Points |
|---|---|---|---|
| The owner, 26 to 28 December, all on the Falkenbruchring | 16, most of them left in the second lap | 38 minutes, 21.5 laps | **81 in all, 17 at most in a race, 0 in four races** |
| Their opponents then | The same | 176 cars | 60 in all, 8 at most, 0 for 161 cars |
| Opponents of today, GT3 car, Falkenbruchring | 8 of 3 laps | 88 cars | 12 in all, 6 at most, 0 for 84 cars |
| Touring car, Möwenkai | 6 of 3 laps | 66 cars | 38 in all, 8 at most, 0 for 58 cars |
| Roadster, Rabenkamm | 6 of 3 laps | 66 cars | 2 in all, 0 for 65 cars |

- **The owner gets about 3.8 points a lap.** 58 of the 81 are for contact, 17 for leaving the road, 4 for spins and 2 for a wall.
- **They were in 18 contacts of 1.5 m/s or more,** up to 14.8 m/s. In 13 the other car was ahead, in 5 it was behind.
- **Today's judge finds nobody to blame in any of the 12** that its tool could look at: 6 were below its speed limit, 3 were in places where nobody had driven often enough, in 2 the car ahead had moved over, and in 1 they were side by side.
- **The opponents get next to nothing.** So a limit that suits people doesn't throw them out.
- **What this doesn't show:** other people, races on a server, and how somebody drives who sees their points. Four more of the owner's recordings couldn't be played with the versions of the game that were rebuilt.

### How iRacing does it

It counts without blame. Its [Sporting Code](https://ir-core-sites.iracing.com/members/pdfs/iRacing_Sporting_Code.pdf) of 2026-12-08, section 3.5, says: "The iRacing software does not attempt to determine fault as it would not be possible." On asphalt, light contact is 0, wheels off the road 1, loss of control 2, contact with something else 2, and heavy contact with another car 4. Of several at once only the worst counts. At a limit, 17 for example, one is disqualified. Long races can have a drive-through penalty each time a threshold is met instead.

## 2. The points

| What | Points | Counts from |
|---|---|---|
| Light contact | 0 | Below 1.5 m/s |
| Contact | 2 | 1.5 m/s |
| Hard contact | 4 | 3 m/s |
| Hitting a wall | 2 | 2 m/s towards it |
| Losing the car | 2 | It points more than 60 degrees away from where it goes, at more than 5 m/s |
| All wheels off the road | 1 | 0.3 s. One for each time, however long. |

- **For each car, what happens within 3 s counts once,** by the worst of it. The 3 s run from the first thing that gives points, and after them the next one begins. So a hit that ends in a spin on the grass is 4 and not 7, and nobody can hide a second hit behind the first for long.
- **Each car's points hang on what gave them,** such as the contact with car 7. A verdict from outside is about one contact, and changes only the points that hang on it.
- **Both cars of a contact get the points** [Decision 1].
- **Contacts with one and the same other car bring at most half of the limit.** So nobody can ram somebody else out of the race alone. The owner had 8 at most from one car.
- **A car leaves the road or loses itself anew** only after 1 s in which it didn't. Driving backwards faster than 5 m/s counts as losing it.
- **Nothing counts** before the lights go out, after one's finish, while nobody steers the car since its connection stalls, and for being put back.
- **The computer's drivers get points like people.**
- **The seconds for time gained off the road stay.** A cut can cost both, since they are for different things.

**The limit is 10, and 3 more for each lap of the race** [Decision 4]:

| Laps | Limit | The owner's average | |
|---|---|---|---|
| 3 | 19 | 11 | None of the 16 races reached it, but the last one had 17 after one and a half laps |
| 5, as usual on a server | 25 | 19 | |
| 10 | 40 | 38 | Close. With 2 for each lap it would be 30, which they would reach in the eighth lap. |

### An exception for who was hit from behind

**Open: the owner decides it after step 1.** Until then both cars get the points. The exception would be fairer, but must not spare somebody who had braked for nothing. Today's judge is no help: it names only the first reason that it finds, knows none below 3 m/s, and none in the first lap or in a race of two.

**What the drivers did with their pedals tells it much better.** The rule: who is hit from behind gets no points, unless in the 2.5 s before they had braked, or lifted to below half throttle, for more than 0.1 s in all without a need. There was a need if the bends of the next 300 m asked for at least half of what the car can brake, by the times of the `Reference`. That half was chosen on other seeds than these, on 2026-12-28 (`races points back`):

| Who is hit from behind | Hits | Spared by the rule |
|---|---|---|
| Had braked hard for 1.5 s for nothing | 165 | 2% |
| Had braked for 0.3 to 0.6 s for nothing | 104 | 3% |
| Had lifted for nothing | 78 | 1% |
| Had braked 40 m too early for a bend | 79 | 5% |
| Had waited for others at a fifth of the throttle, where nobody is clearly to blame | 301 | 0% |
| Raced, and the one behind looked at nobody | 371 | **68%** |
| Was a much slower driver, and the one behind looked at nobody | 108 | 12% |

- **Who isn't spared has what both have now,** so a miss is no worse than without the exception.
- **Slow drivers mostly miss it,** since they brake where the quickest car has no need to. So do those who brake for a car ahead of them or for a yellow flag.
- **What this doesn't show:** the tricks were planted, and are just what the rule looks for, so with people it will be wrong more often. How often such hits happen in real races isn't known, so the lines can't be added up. Cars that move over or squeeze aren't in it.

## 3. The black flag

| State | Becomes |
|---|---|
| Below half of the limit | Warned, at half: "10 of 19 points" |
| Warned | Black flag, at the limit |
| Black flag | At once nobody can touch the car, and it tows nobody. It has 10 s to get out of the way, and then it is taken off the road [Decision 3]. |
| Off the road | Watches, as whoever joins late does today. The result says "Disqualified", behind all others. |

- **From the flag on the result is fixed,** whatever the car does in the 10 s. It can't finish, brings out no flag for the winner, can't be put back, and stays "Disqualified" if its driver leaves.
- **Alone in the game** it counts as out from when it is off the road, so the results open 3 s later. If everybody is out or home, the race ends as today.
- **On a server** the place stays theirs until the race is over, and they drive again in the next practice. Coming back under another name doesn't help, since who comes during a race watches.
- **There is no step in between,** such as 5 s at half of the limit. Points may be for what others did, so they shouldn't cost time.

## 4. What one sees

| | |
|---|---|
| Points | "Points 6/19" in the panel, below the place. Amber from half of the limit on. |
| Contact | A notice for 5 s: "Contact with Anna: 4 points". It blames nobody. |
| Off the road, a spin, a wall | Only the number goes up. The owner took the lines about leaving the road out on 2026-12-28, so this brings none back. |
| Half of the limit, and the black flag | A band below the mirror as for other flags, with the tone. The black flag comes before all others. |
| Results | Points of everybody, and "Disqualified" |

**"Rules" stays one setting.** "Warnings" counts and shows the points, without a black flag. "Penalties" has it. "Off" has neither. Since "Penalties" is the usual choice alone, all players get the black flag with the release that brings it, and `NEWS.md` has to say so.

## 5. How it is built, so that the judge can be exchanged

```text
sim/stewards   what happened        Incident: when, where, which cars, how hard, what kind
     |
     v
a judge        what it costs        Verdict: who is to blame, points for each car, more later
     |                              the table, in the same tick  |  later an AI or a person, within a time limit
     v
sim/race       what follows         sums, the black flag, results
```

- **An incident is only facts.** `sim/stewards` finds it, in a file of its own, and gives it a number.
- **The table is a function in the simulation,** from an incident to a verdict. It is the same on every machine, so recordings play as before.
- **A verdict from outside is data that comes in,** like a player's wish to be put back. The race takes it at the beginning of a tick, and it goes into the hash. So the simulation never knows whether an AI, a person or a file has judged.
- **A verdict replaces the table's for this contact,** and never adds to it. The race keeps a sum for each car and only the contacts that are still open, so it needs no more room in a long race.

**What a verdict from outside can say,** in the order in which it is allowed to:

| | |
|---|---|
| Who is to blame | One car, both, or nobody |
| Points | 0 to 8 for each car. With 0 for whoever wasn't to blame, this is the exception that the table can't make. The cap for one and the same car doesn't hold for it. |
| Black flag | At once, also below the limit |
| Later | 5 or 10 s, see-through for 30 s, giving a place back. Each exists in the judge or is planned in [RACE-RULES.md](RACE-RULES.md). |

**Throwing somebody off the server isn't in it.** That stays with a person, and belongs to race control, which has no plan yet.

### When an outside judge is on

| State of a contact | Becomes |
|---|---|
| New | The table's points count at once |
| 5 s old, and too small for the outside judge | Closed |
| 5 s old, and handed over: "Under investigation" | Closed with a verdict, or without one after 60 s. Then the table's points stay. |
| Still open when the last one is home | Closed after 20 s at the latest |

- **Only some are handed over:** those of 3 m/s or more, and any after which one of the two spun, hit a wall or left the road. The owner had 13 of 3 m/s or more in 21 laps. At most 10 are open at once, and 40 are handed over in a race.
- **Open contacts don't bring the black flag** until they are closed, since a car that is off the road can't be put back into its race.
- **If two in a row stay without an answer,** the table alone decides until a verdict comes again. So a judge that is down gives nobody time.
- **A server's race then goes on for up to 20 s after the last one is home,** and says that places are "for now". Today it ends 3 s after them, and only races alone have that line.

## 6. The AI as a judge

### The program

**A small program beside the server,** as with the agent for exercises in [PRACTICE-AGENT.md](PRACTICE-AGENT.md). The two meet only in a folder: the server writes `NAME.case`, and the program answers with `NAME.verdict`. The server opens no port for it, starts no program, and knows no key. It runs the same if nobody answers.

- **So anything can judge** that reads a text and writes one: Claude or another model, a model on the own machine, a script, or a person with an editor.
- **`NAME` has the server's start, the race and the contact in it,** so an old verdict never fits a new case.
- **We ship one such program,** a short Python script with Anthropic's own library. Whoever runs it needs their own key, which stays on their machine and never goes into `server.txt`.
- **The instructions are a text file, `judge.md`,** that the server's owner can change: how strict, what counts as a dive, how much room is due. Ours follows the right of way in [RACECRAFT.md](RACECRAFT.md), so people are judged by the rules that the opponents drive by.
- **The folder is new for the server,** which only reads files today. The unit for systemd gives it no place to write, so it needs one, and putting that on a server needs its owner's go-ahead.

### A case

The two cars, 10 s before the contact and 5 s after it, five times a second:

- **For each car:** place along and across the road, speed, direction, throttle, brake, steering, and how far they overlap.
- **Worked out beforehand,** since a model reads facts better than it calculates them: which corner it was, who was ahead when the braking began, how far they overlapped at the turn-in, whether one braked earlier than on their last lap, whether a third car had pushed one of them, who left the road, and what it cost each in time and places.
- **The table's points,** and those that both have already.

### What it must not be able to do

- **No words of players reach it.** Cars have numbers, never names, since a name can hold an order to the AI. There is nothing to type to the judge.
- **It fills in a form,** and the server checks it: only the cars of the case, only the values of section 5. What is late, damaged, out of range or about a contact that isn't open counts as no answer.
- **None of its own words reach the players.** It picks the reason from a fixed list, such as "braked too late", "left no room" and "racing incident", and the game writes the sentence and puts the names in. What it wrote about the case goes into the server's log only.
- **How far it may go is set by the server's owner:** `judge = table`, `watch`, `points` or `black_flag`.
- **Everybody sees it.** The table of the server says when an AI judges.
- **What it gets to know:** how the cars drove, and no names or addresses. Whoever runs a server with it sends that to the model's maker, who may keep it for a while, and `SERVER.md` has to say so.

### What it costs

By the prices of Anthropic's models on 2026-12-10. The 10,000 tokens for case and instructions and the 2,000 for thinking and answer are guesses, **to measure**.

| Model | A case | A race with 20 cases |
|---|---|---|
| Claude Opus 5.6 | $0.08 | $1.60 |
| Claude Sonnet 5.6 | $0.04 | $0.80 |
| Claude Haiku 5.5 | $0.002 | $0.04 |

**The script has a limit in dollars for each day,** since strangers can cause cases by driving into others. Once it is reached, the table judges. How long an answer takes isn't known either, and step 5 measures it.

### How good it has to be

**The trials of `races judge` are its exam,** with seeds that nobody has looked at while writing `judge.md`. In them, drivers drive into others or brake for nothing on purpose, so we know who was to blame.

| | Careful judge now | Goal for an AI |
|---|---|---|
| Innocent ones blamed, of about 300 hits on a car that braked or lifted for nothing | 0 of 338 | None |
| Guilty ones found, of the hits by a driver who looks at nobody | 4 of 72 | Half |
| 20 cases, each asked five times | Always the same | 19 of 20 get the same answer each time |
| Answers within 60 s | | 99 of 100 |

- **The trials have only hits from behind.** Contact from the side and dives need some planted trials more. Some can't be planted, so the owner's own contacts are the second part, drawn from above. The owner judges them first, without seeing what the AI said.
- **A simple rule gets the same exam first.** Section 2 has a first one that goes by the pedals. If such a rule is as good as an AI, it is quicker, free, and works alone in the game too.
- **If no AI reaches the goals,** nothing is lost. The points work without it, and a person can use the same way in.

## 7. Steps

| Step | Work | Done when |
|---|---|---|
| 1. Count, from outside | Incidents and the table in `sim/stewards`, and `races points`, which watches races as `races judge` does. No race uses it, so `RULES` and `JUDGE` stay. | Each row of section 2 has a test just below and just above its limit. In a fixed set of races, no driver of the computer reaches the limit. The trials say how often the exception for a hit from behind would go to the wrong car. **Done on 2026-12-28:** the 20 races and the owner's last one give the same points as the throwaway counter, 8 at most for an opponent. |
| 2. Alone in the game. **Test version** | The race takes the points in: panel, notices, black flag, results, "Warnings" and "Penalties" | The owner has driven three races, one of them badly on purpose, and says whether the points were right |
| 3. On servers. **Test version** | `rules = penalties` with points, seconds and the black flag; the board; a line in the log for each contact | On the made-up net with 150 ms and lost packets, all players get the same, and two cars that lean on each other in a bend get no points. An evening with friends. **Built on 2026-12-29,** see "What step 3 found". |
| 4. Cases | One number for a contact and both its cars, and what else happened within the 3 s, since a verdict of 0 for the contact has to leave the points of the spin after it. The way in for verdicts, the folder, a case from each trial of `races judge`, some trials with contact from the side, the simple rule with pedals, and a page with the owner's contacts | A verdict written by hand reaches the race. A late one, a damaged one and one for a closed contact change nothing. The rule's result in the table of section 6. |
| 5. The exam | The script, `judge.md`, and the exam with Opus, Sonnet and Haiku. **It costs about $60 once, so it needs the owner's yes.** | The table of section 6 is filled in. The owner decides whether it goes on. |
| 6. An AI on a server | First `watch`: its verdicts go into the log and change nothing. Then `points`, then `black_flag`. | Over a few evenings the owner agrees with it in 9 of 10 cases |
| 7. Later | The player's own agent as the judge alone in the game, which PRACTICE-AGENT.md rules out for races today; recordings that hold verdicts from outside; a person as race director | |

- **Each step is reviewed and merged by itself.** After step 3 all works without any AI, and 4 to 6 can wait for as long as the owner likes.
- **Step 2 changes `JUDGE`,** so races recorded with the rules on before it can't be played. With the rules off nothing changes, and `races hashes` proves it. The racecraft thread is about to change `RULES` and `JUDGE` as well, so whoever merges second writes them again.
- **Who builds it:** the race rules thread, which owns `sim/stewards`, is finished. So the thread of this plan has taken that over.
- **Step 3 brings the seconds for time gained to servers too,** which RACE-RULES.md has as a part of its step 6.

### Tests

| Check | Finds | Takes |
|---|---|---|
| Unit tests of the table, with made-up cars | A limit that is off, points twice for one thing, the two cars exchanged, a cap that doesn't hold | Under a second |
| Tests of `sim/race`: the leader gets the black flag just before the line, everybody gets it, a verdict that replaces the table's | A race that doesn't end, a car that can still be hit, a sum that forgets | Under a second |
| `races rules check`, whose two races get a contact that counts | A change of the points that nobody wanted | Nothing more, as the races are there |
| `game/check.sh rules`, whose script drives into somebody on purpose | Points or a black flag that don't reach the player | A few seconds more, **to measure** |
| `net/host` with guests on the made-up net | A board that shows others' points or old ones | A part of the tests that are there |
| The exam | An AI, or a new model, that judges worse | By hand, since it costs money |

### Risks

| Risk | Response |
|---|---|
| Points for what somebody else did | They cost nothing until the limit, and it grows with the race. One other car can bring at most half of it. |
| Whoever rams only one person isn't stopped by that alone, because of the cap | They mostly spin or leave the road too, which counts in full. An outside judge isn't held by the cap. |
| Two strangers ram somebody together | Not solved by the table. The outside judge or a person has to. |
| Over a slow connection a contact is harder on the server than it looked | Not in step 3's measurement on the made-up net. The log has the speed of each, so an evening with friends shows it. |
| The black flag annoys more than it helps, alone against the computer | "Warnings" counts without it. The owner tries it before anybody else. |
| An AI says something else each time, or judges wrongly | The exam, then watching, then small steps. The table is always there. |
| The maker of a model changes it | The script names one model, and the exam is run again before another |

### What step 3 found

- **`rules = penalties` in `server.txt`** has the points, the seconds and the black flag. `warnings` stays the usual setting, and shows the points.
- **Leaning costs nothing.** On the made-up net, two cars leaned on each other for a minute through the bends, at 15 and 20 m/s, with 20 ms and with 150 ms to the server and back. Neither got a point. When they swerved into each other, the first blow had 1.8 to 2.3 m/s, 2 points for each, and was as hard with 150 ms as with 20. So light contact ends at 1.5 m/s on servers too.
- **The server sends each player's points, seconds and last contact with the board,** and the game works out the limit from the laps. News say whether one's place can still change.
- **The results wait for a driver of the computer who can still win by a player's seconds.** Until then people keep their cars. If all people are out, the race ends after 3 s, wherever the computer's drivers are.
- **Whoever has the black flag watches the others** from when their car is gone, unlike alone in the game.

## 8. Decided by the owner on 2026-12-28

All six as recommended. The exam of step 5 still needs a yes of its own, since it costs money.

| | Decided | Instead |
|---|---|---|
| 1 | **Who gets the points of a contact:** both cars, as in iRacing, with the cap of half the limit from one other car. How well an exception for a hit from behind would work is in section 2, and still to be decided. | None for who was hit from behind, from the start. Fairer when it is right, but by today's judge it would often go to somebody who braked for nothing. |
| 2 | **What else gives points:** leaving the road 1, a spin 2, a wall 2, only as a number in the panel | Contact alone. You had taken out the lines about leaving the road, and decided against a penalty for doing it often. |
| 3 | **The black flag ends one's race:** untouchable at once, off the road after 10 s, then one watches | One may drive on to the end, untouchable and without a result. Kinder alone, but odd on a server. |
| 4 | **The limit is 10, and 3 more for each lap** | A fixed one, such as 17. Hard in long races, and hardly ever reached in short ones. |
| 5 | **The AI judges on servers first,** while the race goes on, run and paid for by whoever runs the server | Only after the race, when it has more time. Or alone in the game first, with the player's own agent. |
| 6 | **First alone in the game, then on servers, then the AI** | The AI earlier, right after step 1 |

**This turns round what stands in RACE-RULES.md:** that contact costs nothing and has no message (decisions 8, 37 and 39), that being off often has no penalty (38), and that points and disqualification are out (section 2). It is noted there since step 2.
