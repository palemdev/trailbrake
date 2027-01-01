# Race weekends: practice, qualifying and a race

Status: a plan of 2026-12-28, reviewed by one independent reviewer, whose findings are worked in. Steps 1 and 2 are in `main` since 2026-12-29, after the owner had tried them: see "What step 1 found" and "What step 2 found" in section 5. Step 3, practice, is there too since the same day, after the owner had approved it: see "What step 3 found". Step 4, qualifying on servers, is there too since 2026-12-29, after the owner had approved it, and an evening with friends is still to come: see "What step 4 found". The owner took three of the decisions in section 7 that day. The other four stand as recommended, and they haven't spoken about them yet.

## Overview

One chooses a race weekend instead of a single race. It has practice, qualifying and the race, and the place at the start is what one drove in qualifying.

1. **Three parts and a page between them.** The page "Race weekend" shows what is done, what comes next and the times so far. Practice can be left out, and so can qualifying, but then one starts last.
2. **Practice and qualifying are drives alone,** as in the time trial. So the ghost, best laps, setups and recordings work in them as they are.
3. **Two laps count in qualifying.** Whoever gives one up doesn't get it back.
4. **The opponents really drive their laps,** each alone, out of sight and faster than real time. Calculated times would be up to 2.4 s too quick (section 1).
5. **The race stays the race of today.** It only gets another grid. So race recordings, the judge and the computer's drivers don't change.
6. **First alone, then on servers.** There, the best lap of practice sets the grid already. A qualifying of its own is a later step.
7. **Championships get a plan of their own,** once somebody has driven weekends. This one leaves room for them.

## 1. Where things stand

Read in the code at 493237a.

| | Now |
|---|---|
| Place at the start | A setting: at the back, in the middle or at the front |
| Grid | `Race` and its recording take the cars in any order. Only `grid_of` in `game/content` knows the three choices. |
| Opponents | `field_of` gives each a share of the tyres' grip, from the strength and a seed. The race keeps the shares in its recording. |
| Sessions | A drive alone, a race, a race to watch, or a server. Each ends before the next one begins, and nothing links two of them. |
| Laps | A drive alone tells the game of each lap that got a time, valid or not. One that lost its time, such as after a cut across a sector, leaves no trace. A race tells of none, since a tow would make its laps quicker. |
| First lap | On all three tracks the car stands 250 m before the line, so it crosses it at speed and the first lap can count |
| Table of times | The display has one for practice on servers: up to 12 rows, a title, the time left and a line below |
| Servers | Practice (10 minutes), countdown, race, results. The best valid lap of practice sets the grid, and the computer's drivers stand behind the people. |
| "Practice" | Is the part before a race on servers. The same corner again and again is called an exercise on the screen, though its button says "Practise from here". |

### Measured for this plan

[RACE-RULES.md](RACE-RULES.md) wanted to take the opponents' times from the plan of a lap that each driver calculates, since that costs less than 1 ms. A scratch program outside the repository compared that time with laps that they really drive alone: all three cars on all three tracks, eight strengths, four seeds each, and 1,152 laps in all. Every lap was finished.

| Opponents of strength | Calculated lap against the driven one | First to last of 11: calculated | Driven |
|---|---|---|---|
| 100 | 0.9 to 2.4 s too quick | 1.1 to 1.5 s | 0.5 to 1.0 s |
| 70, the usual one | 0.4 to 1.5 s too quick | 2.9 to 3.8 s | 2.5 to 3.2 s |
| About 0 to 25 | Between 0.7 s too quick and 0.8 s too slow | not compared | not compared |

- **Calculated times would be unfair.** At the usual strength the quickest ones would be 0.7 to 1.5 s quicker in qualifying than they can drive in the race. That is up to half of the gap between the first and the last of them.
- **A correction would have to be measured again** for each car, each track and each change of the drivers, and new drivers are being built.
- **A driven lap takes 0.40 to 0.58 s of one core** on the owner's PC, with three at a time. Eleven opponents with one lap to get going and two that count take 13 to 19 s, and the usual seven take 8 to 12 s. The player needs three to four and a half minutes for theirs.
- **The same driver's laps differ by 0.1 to 0.3 s** from strength 60 up, and at the usual strength neighbours in a field of 11 are about 0.3 s apart. So these can change places from one weekend to the next, without any made-up luck.
- **Not measured then:** whether the picture stays smooth meanwhile, cold tyres, and whether all these laps would be valid. Step 1 did that. A really slower PC is still open.

## 2. In and out

**In, alone:** a weekend with practice, qualifying and race on one track with one car, a table of times, and the grid from it.

**In, as step 4:** qualifying on servers.

**Out:**

- **Other cars on the track in practice and qualifying.** The computer's drivers can't yet drive a quick lap and make room for others on theirs. The racecraft thread could teach them, after the drivers that they are building now.
- **Championships,** so points over several weekends. See the end of section 3.
- **Fuel, pit stops, a choice of tyres, rain, a pit lane.** They are ideas of their own in [IDEAS.md](IDEAS.md).
- **A weekend of the computer's drivers to watch,** and one in the browser demo, which can't compute beside the drive.

## 3. What it is like

### The way in

The page "Race" gets a second button, "Start a race weekend", below "Start the race". Opponents, laps, strength and rules count for both. "Your place at the start" counts only for a single race, and its help says so.

**All of that is fixed when the weekend begins,** with the car, the track and "Tyres at the start". Whoever changes the settings later changes the next weekend.

### The page between the parts

| | |
|---|---|
| At the top | Track, car, opponents, laps of the race |
| Buttons | "Practice", "Qualifying" and "Race". The focus is on what comes next. |
| Below | The table of the last part: place, name, best lap, and how far behind the first |
| Also | Setup, settings, and "End the weekend", which asks first |

| State | "Practice" | "Qualifying" | "Race" |
|---|---|---|---|
| New | Open, has the focus | Open | Open: "You start last, without a lap in qualifying." |
| After practice | Open | Open, has the focus | Open, with the same words |
| After qualifying | Closed: "Practice is over." | Closed: "Qualifying is over." | Open, has the focus: "You start 4th." |
| After the race | Closed | Closed | Open: "Another race from the same grid." |

**"Race" is closed until the opponents have driven their laps,** so for the first 8 to 19 s of a weekend: "The opponents are still driving their laps." Only who skips everything sees that.

**Going back from this page** is the same as "End the weekend".

### Practice

It is today's drive alone, for as long as one likes, and with exercises. The pause has "End practice", which leads back to the page, and one can begin it again.

The table shows what the opponents drove in their own practice, so one knows before qualifying how quick they are. They drive those laps only once practice has begun and those for qualifying are done, which takes as long again.

### Qualifying

| | |
|---|---|
| Begin | A new drive, with new tyres. The car stands at the start, 250 m before the line. The way there doesn't count. |
| Laps | Two may begin, each as the car crosses the line. **A lap is used up once it has begun, however it ends:** finished, invalid, without a time, by "Start again", by "Back on the track", or by a fault. |
| The second lap | Begins in the moment in which the first one ends. So whoever goes back to the start after the first has used up both. |
| "Start again" | Asks first while a lap counts, as in a race. On the way to the line it costs nothing and doesn't ask. |
| What counts | The best valid lap, by the rules of the time trial |
| The end | 3 s after the second lap has ended, the page opens with the table. "End qualifying" in the pause does the same and keeps the best lap. It asks first if a lap is left, since nobody comes back into qualifying. |
| No valid lap | Last on the grid, behind all opponents |
| An opponent without a valid lap | Behind those with one, by their number. One who takes more than five minutes for a lap has none. |
| Equal times | The player is ahead, and then the lower number |
| Setup | Can't be changed in qualifying. Before it and between it and the race it can. |
| Cold tyres | The opponents begin on the grid and would have a whole lap to warm theirs, where the player has 250 m. So with cold tyres their lap from the grid counts as the first of their two. Then the second lap decides for all, on tyres that have done one lap. |
| Exercises, and F5 for the car's file | Not in qualifying, whichever way one gets to them. The game says so, as in a race. |
| Pause, or a device that is gone | All stands still and goes on from there, as in any drive |

**On the screen** the table of the servers' practice shows place, name and best lap, and "Lap 1 of 2" at the right. The opponents' times come up one by one, as if the first lap that counts had begun for them when it did for the player. The lap that gets them going is left out. At the end all of them are in the table.

**These laps count as best laps** and make ghosts, since one drives alone.

### The race

The grid is the table of qualifying. The opponents are the same ones, with the same names and the same strength as in it. All else is as today. "Start again" and "Race again" begin another race from the same grid.

"End the race" in the pause, which asks first, and "Back to the weekend" on the results lead to the page. So one can change the setup and race again.

### Leaving

- **"Start screen" and "Quit" end the weekend,** after a question, also on the page that comes after three faults. Once the race has a result, they don't ask. Nothing is kept of it but recordings and best laps (decision 6).
- **Another car or track** can only be chosen on the start screen, so that ends it too.

### Later: championships

They would be a list of tracks, points for each race and a table over all of them. For that they need the result of a weekend, so who came where. The weekend gives it as one plain value and knows nothing of points. Two things wait for that plan: saving between the races, without which nobody could drive five of them, and whether "Race again" is allowed when points count.

## 4. How it is built

| Part | Where |
|---|---|
| The weekend's rules: what is open, laps used up, the order of the table, the grid | `game/weekend`, a new crate without a window, files or threads. It hears of laps and says what comes next. |
| The opponents' laps | `Ring` in `game/content`, which has all they need. Each drives in a `Contest` of its own, with a grid of one. The clock of `sim/timing` times them, so they keep the rules for laps that the player keeps. |
| Computing them beside the drive | `making` in `game/content`, one thread. It begins as the weekend does, and stops early if that ends. The thread has a copy of the `Circuit`, so `Ring` stays with `Game`. |
| When a lap begins | A new `Note` of the drive's session. The notes tell only of laps that got a time. Samples hold the running lap too, but they are the first to be dropped if nobody fetches them. |
| Grid and field | `Ring::prepare` takes a whole order and the opponents' shares. Now it makes both itself, from the setting and the race's seed. `Header` holds both already. Each race of a weekend takes the weekend's values, and not the settings of that moment. |
| Seeds | One seed for the weekend gives the shares. Practice, qualifying and each race get their own from it, **and in the first two also each opponent.** Otherwise those with the same share would drive the same lap, and at strength 100 six of 11 have the same. |
| Sessions | Practice and qualifying are one session of the drive alone. Each begins as "Drive" does, with a new clock, new tyres and the start, and the weekend counts only notes after that. Only the race goes through `Game::change_session`. `Game` keeps the weekend beside the session, since it outlives each of them. |
| Pages | `game/src/screens/weekend.rs`, and small changes to `race_page.rs`, `pause.rs`, `results.rs`, `end_race.rs`, `stopped.rs`, `quit.rs` and `screens.rs`. Today the way out only asks during a race. |

**What stays as it is:** `sim/race`, `sim/racecraft`, `sim/driver` and `sim/stewards`. So `RULES`, `JUDGE` and `PHYSICS` keep their numbers, old recordings still play, and no long races are needed.

**Other threads:** the new drivers in `racecraft-2` change the opponents' laps, and qualifying follows by itself. `practice-goals` changes `game/session` and the pages too, so whoever lands second merges.

### On servers (step 4)

| Phase | What changes |
|---|---|
| Practice | As today. If qualifying is on, its laps no longer set the grid. |
| **Qualifying,** new | Everybody goes to the start, and laps and "Ready" are forgotten. All cars are see-through and give no tow, as cars that are put back in practice are now. It ends once the time is up and every lap that had begun by then is finished, at most three minutes later, or as soon as all press "Ready". With too few people left, it becomes practice. |
| Countdown | As today, but the times are fixed. A lap that ends in it counts for nothing. |
| Race, results | As today. People without a valid lap in qualifying stand behind those with one. |

- **`qualifying_minutes` in `server.txt`,** 0 at first. A missing line means 0, so every server stays as it is until its owner wants it. An older server refuses a file with this line, as with `rules`.
- **Time and not laps,** since people come and go. Whoever joins has the rest of it.
- **No change of the setup between qualifying and race.** Servers take one only in practice, and the countdown of 10 s would be too short for it. So decision 3 is for weekends alone.
- **The computer's drivers stay behind the people,** as today. Their laps would take a small server's core for many seconds.
- **A new phase changes the packets,** so game and servers have to be released together.

## 5. Steps

Each can land alone, on a branch of its own.

| Step | Work | Done when |
|---|---|---|
| 1. The opponents' laps | `Ring` drives them on a thread | The same seed gives the same times. From strength 60 up they are within 0.3 s of the driven laps of section 1. It is known how many of them are invalid, and what cold tyres do. A drive beside it stays as smooth as without it, also with the game held to four cores. |
| 2. Qualifying and race, **first test version** | `game/weekend`, the page, qualifying with its table, the grid | The checks below pass. The owner has driven a weekend and says whether their place fits how they do in the race. |
| 3. Practice | Practice as a part of the weekend with the opponents' times, what the first test version showed, and the texts in `README.md`, `NEWS.md` and for the website | The owner has driven a whole weekend |
| 4. Servers, **second test version** | The phase, packets, `server.txt`, table, log, `SERVER.md`, and the phases in [M5-MULTIPLAYER.md](M5-MULTIPLAYER.md) | On the made-up net: people join, leave and lose the connection in qualifying, and the grid is right each time. Then an evening with friends. |

Step 4 needs your word again, and so does its release.

### What step 1 found

`game/content/src/all/qualifying.rs` has the laps, and `Ring::start_qualifying` begins them.

- **All laps are valid:** 1,584 of them, with every car on every track, fields of 11 at strengths 0, 40, 70 and 100, on warm and on cold tyres. On warm ones, 198 laps that could be compared are within 0.23 s of section 1.
- **It takes 13 to 20 s for 11 opponents,** with eight such fields at once.
- **Cold tyres would have been unfair.** At strength 70, the opponents' second flying lap was 1.1 to 1.5 s quicker than their first in the GT3 and the touring car, and 0.1 s in the roadster. The player has no such lap to warm up. So the lap from the grid counts then, as section 3 says.
- **The drive beside it stays smooth.** On the owner's PC, over 24 s and twice each, with all cores, with four and with two: no frame skipped, no tick dropped, no gap in the sound, with the laps and without. The longest frame was 24.9 ms with them, once, and 21.1 ms without. A core of a slower PC wasn't tried, only fewer of them.

### What step 2 found

The rules are in `game/weekend`, the page in `game/src/screens/weekend.rs`, and what joins them to the game in `game/src/game/weekend.rs`.

- **`game/src` was full,** with 9,998 of its 10,000 lines. So the command line and the test scripts moved to `game/starting`, and it has about 9,450 now, with the weekend.
- **Behind the page the car stands at the start,** as on the start screen, also after a race. So a setup that is chosen there is worn at once.
- **Once a race of the weekend has begun, qualifying is over,** also if nobody drove a lap in it. A race that is left without a result doesn't count as the last one, and the page still shows the table of qualifying.
- **The check drives on the ring of 214 m** and not on the track of the `rules` check, so its part by script takes 6 s in place of 25. The key presses are in the same part and not in `race`, since that track saves them the wait for the opponents.
- **The whole of `game/check.sh` takes at most 5 s longer.** The part takes 27 s while seven others run beside it. That is worked out from the times of all parts, with eight and with six at once, and not measured with and without it.

### What step 3 found

- **Practice keeps its table over all its drives,** so whoever comes back still has the best lap from before, and sees all the opponents' times at once. The opponents drive two laps in it, as in qualifying, with other results.
- **The table hides during an exercise,** which has no laps. Practice itself goes on, also with the exercises of an AI agent.
- **The car's file isn't read again in practice either.** The opponents drive the car as it was when the weekend began.
- **The owner found nothing to change in the first test version.**
- **The website waits for the release,** since it tells only of what people can download. [WEBSITE.md](WEBSITE.md) has the sentence.

### What step 4 found

The phase is in `net/host/src/all/phases.rs`, and `net/host/src/all/tests/qualifying.rs` has its tests.

- **"Ready" from practice would have ended qualifying at once,** since packets on their way still said it, and so did the game until its next picture. Now it counts only for the phase that a game has heard of.
- **A lost connection would have cost the lap,** since outside of races a silent player loses the place after 5 s. The server now keeps lap and setup until the race begins. For a minute, whoever is lost also counts as present. The review found that otherwise a gap of 5 s among two players, or of one against the computer, threw all of qualifying away.
- **It waits only for laps that can still count:** valid ones that had begun in time, of players who haven't pressed "Ready". So somebody who stands in the grass holds up nobody.
- **The players see it:** what qualifying is until their first lap begins, the time left in the table, and after that whether their lap still counts.
- **Broadcasters** see it as they see practice, with the time left. Its best sectors begin afresh.

## 6. Checks

| Check | The mistake that it finds | Takes |
|---|---|---|
| Unit tests in `game/weekend` | A lap given up that comes back, an invalid lap that counts, a wrong order with equal or missing times, a button open at the wrong time | 0.1 s |
| Unit tests in `game/content`, with two opponents on a short track | Times that differ between two runs, the same laps for the same share, or a slow first lap that counts | 4.6 s with the others of that package |
| `game/check.sh weekend`, on a ring of 214 m and as fast as it can | A lap that never reaches the table, opponents who are others in the race than in qualifying, a race with the old grid. A script drives a valid lap in qualifying and then the start of the race. The check compares the grid with the table and plays the recording. | 6 s |
| Some key presses in the same part, with one opponent | Buttons that lead nowhere. It begins a weekend on its page, ends practice and then qualifying without a lap, and starts last. The opponent's times in both have to differ. | 13 s |
| Step 4: ten tests of the phase in `net/host`, and one of "Ready" in `game/session` | A phase that never ends, a lap of practice or of the countdown that sets the grid, cars that touch, a lap lost with the connection. Fourteen planted mistakes were all noticed. | 26 s of computing in all, spread over the shards of that test |
| `server/check.sh`, with qualifying on both servers | That it comes about over real UDP too | No longer than before |

Each gets its mistake planted once. The fast check needs an option of the game, such as `--weekend`, with which a script goes on from qualifying to the race by itself, since scripts open no pages. The whole of `game/check.sh` takes at most 5 s longer, as "What step 2 found" says.

### Risks

| Risk | Response |
|---|---|
| The laps beside the drive make a slow PC stutter | Step 1 measures it before anything is built on it. If they do, they are driven before qualifying begins, with a page that says so. That is 13 to 19 s on one core, and less on several. |
| Whoever is quick over one lap starts far ahead and is passed by all, or the other way round | The opponents qualify with the same strength that they race with. The owner's test in step 2 shows whether it fits people. |
| Up to four minutes of qualifying before a race of six feel long | Everything can be left out, and the single race stays as it is |
| "Practice" and "exercise" get mixed up | On the screen the weekend has "Practice", as servers do. In the code its three are called parts, since a session is something else. |

## 7. Decisions

The owner decided on 2026-12-28:

| | Decided | Instead |
|---|---|---|
| 1 | **Two laps count in qualifying,** and one that is given up is gone | One lap, or a number of minutes with as many laps as fit |
| 2 | **Alone first,** servers as step 4 | Servers first, for the evenings with friends |
| 3 | **The setup can be changed between qualifying and race** | It is fixed from qualifying on, as in many real series |

These stand as recommended unless the owner says otherwise. Step 1 builds on decision 4, so that one is best settled before it.

| | Recommended | Instead |
|---|---|---|
| 4 | **The opponents really drive their qualifying laps,** beside the player's drive. It takes 13 to 19 s of one core. | Calculated times at once, which are 0.4 to 1.5 s too quick at the usual strength. RACE-RULES.md had this. |
| 5 | **One is alone on the track in qualifying** | With all others in sight. It needs new skills of the computer's drivers, so it would come much later. |
| 6 | **Leaving the game ends the weekend.** Saving comes with championships. | Saved between the parts from the start, which is a file format more to keep |
| 7 | **Championships later,** with a plan of their own | In this plan, as step 5 |
