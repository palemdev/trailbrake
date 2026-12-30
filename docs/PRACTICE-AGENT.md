# Exercises from an AI agent

Status: a plan of 2026-12-28, checked against the code by a fresh reviewer, whose findings are worked in. It is the closer plan for the second part of [PRACTICE.md](PRACTICE.md), whose decisions in section 7 hold here too. The owner agreed to it on 2026-12-28, with the decisions in section 7. Steps 5 to 8 are built, and sections 8 to 11 say how, and what was measured. [AGENT.md](AGENT.md) is for players, and [COACH-PAGES.md](COACH-PAGES.md) has the pages and charts that the agent can show since then.

## Overview

The player tells an agent of their own, such as Claude, "I keep losing time in Köhlerkehre". It looks at their laps, sets up an exercise there, and the game begins it. Afterwards the agent reads how the attempts went and makes the next one.

1. **A small program beside the game** is the MCP server. The agent's app starts it. It reads kept laps, writes exercises and reads results.
2. **The two meet only in the player's folder.** The game opens no port, and works the same if that program isn't there.
3. **Every start is driven, never made up.** Either it is a piece of a drive that was recorded, or the computer's driver drives there first. Both end in the `Lesson` that step 4 has built, so the attempts and the list stay as they are.
4. **The computer's driver comes first,** since the player gets something from it without any agent: buttons for "faster" and "slower".
5. **Opponents come last,** after the new drivers.

## 1. An exercise

A text in the format of the other data files, of 128 KB at most. A name of a section may occur only once there, so each has the number of its exercise:

```text
[practice]
version = 1
track = falkenbruch
car = roadster

[exercise 1]
title = Köhlerkehre, 5 km/h faster
# What the player reads before the first attempt.
note = Brake at the same place as before and turn in later.

[start 1]
place = 2010        # m along the track from the start line
offset = 3.5        # m to the left of the middle
speed = 51.4        # m/s
gear = 4            # may be left out

[end 1]
place = 2260

[goal 1]
time = 9.8          # s
times = 3           # so many attempts in a row
then = faster       # or next, or stay
by = 1.4            # m/s
```

- **`[start 1]` is a wish,** as above, or **a piece of a kept lap**: the lap's name with two times. The second is exact, but needs the lap's recording, of which the game keeps the last 100. If that is gone, the exercise is refused with that reason, and the agent can make a wish from what the lap shows at that place.
- **The file never holds a car's state.** That would be exact only with the same physics, and a made-up one could be a car that can't exist. This leaves out the "moment" of the first outline.
- **Also possible:** a setup by its name or with values within the car's limits, new or warm tyres, the aids, and the automatic. What is left out is as the player has it.
- **The player's own car, setup and aids are back** once the exercise is over, as in step 4.
- **A file has up to 20 exercises,** a set for "next". So a set is there as a whole or not at all. It is for one track and one car.

## 2. A wish

1. The computer's driver drives without a picture, on its practised line for that car and track, or on a calculated one.
2. From some way before the start on, its line bends over to the wished offset, and its speed goes to the wished one. Both are reached before the 2.5 s of the lead-in begin, as far as the track allows.
3. As the lead-in begins, the car gets the tyres that are wanted: new or warm ones, or those of the exercise that this one is a change of.
4. From the start on, it drives to the end point as fast as it can.
5. All its inputs are kept in memory as a recording, and `Lesson` presses the button of the exercise at the two places.

**What has to be built for it,** besides the driving itself:

- **A wished gear.** The driver chooses gears by itself, so something around it shifts from before the lead-in until the start. `sim/driver` belongs to the racecraft thread, and this doesn't change it.
- **"After the present attempt".** Today a lesson begins at once and cuts the attempt off, and the search for it is dropped as soon as the player leaves the film. So the session gets a place for a lesson that waits until the next attempt would begin, without "The exercise is over".
- **The first ghost stays.** The computer's drive through the piece is the first ghost, and its time the first to beat, until an attempt is quicker. Today the first attempt that is done always takes that place, which is right only for a drive of the player's own.

**What counts as "got there":** 0.5 m, 0.5 m/s, 3 degrees between the car and its line, hardly any sliding, the right gear, and a clean drive through the piece. These were a first guess, and section 8 has what became of them. All else is refused with the best that it can do: "The car gets there at 187 km/h at most."

**"Faster" and "slower"** are the same place with 5 km/h more or less. This also works in an exercise that the player made with the button. `Practice` keeps the snapshot of its start for that, which has the place, offset, speed and gear.

**The time:** a lap takes about 100,000 ticks of 5 to 10 microseconds, so up to a second, and the line some more. Section 8 has the measured times. It runs on a thread of its own during the attempts before. If that is too slow, one lap is driven beforehand, the car and driver are kept every few seconds of it, and each wish goes on from the nearest one.

**The risk is here.** Nobody has tried whether the driver gets to a place, offset and speed well enough, above all in the middle of a corner. So step 5 begins with a measurement, and goes on only if it is good:

- **The wishes are fixed beforehand:** every 200 m on each of the three tracks with each of the three cars, at the driver's own speed and 5 and 10 km/h above and below, on its line and 1.5 m to each side. That is 63 places, and some 2,800 drives.
- **Above the driver's own speed,** only places count where the car could be 10 km/h quicker at full throttle.
- **They go on from kept states** of one lap for each car and track, so that it takes minutes.
- **If fewer than nine of ten succeed, the owner hears of it** before anything else is built, with the misses by kind.
- **It is repeated once the racecraft thread's new drivers are in `main`.**

## 3. The folder

| File | Written by | Holds |
|---|---|---|
| `practice/NAME.exercise` | The agent's program | One exercise or a set |
| `practice/NAME.result` | The game | For each exercise: whether it could be done, and if not, why; the computer's time; the last 200 attempts, each with its time, whether it was done, why not, and the key speeds |
| `practice/game.txt` | The game | The time of writing, its version, track, car, whether the switch "AI agent" is on, and the present exercise |

- **Both programs use `game/store`:** a file is written under another name and then renamed, names have only letters, digits and hyphens, and each kind has a largest size.
- **`NAME` is the time and the program's process number,** such as `2026-12-28-141502z-4711`. A plain number would be taken twice as soon as two agents run at once, since the store replaces files without asking. The game deletes an exercise together with its result once there are more than 100.
- **The game looks once a second,** and only at the list of names. If several wait, the newest counts, and the others get the result "replaced". Since 2026-12-30, a message no longer takes the place of an exercise.
- **What waited while the game didn't run** gets the result "missed" at its next start, so that last week's exercise doesn't begin.
- **`game.txt` is written anew every 10 s.** If it is older than 30 s, the game counts as not running, also after a crash.
- **A refused one never takes the place of the one that runs.** One for another track or car than the game has now is refused, and the agent reads which it has.
- **When it begins:** during an exercise, after the present attempt, with its title and note on the display. That is decided. At any other time, see section 7.

## 4. The agent's program

`TrailbrakeAgent` is in the download beside the game, for Linux and Windows, written in Rattle as the rest is. It speaks MCP over its standard input and output, by hand, since there is no library for it in Rattle.

- **It has no simulation in it.** It checks the form and the ranges of an exercise. Whether the car can do it is found out by the game, which has to drive it anyway, and stands in the result. So there is no tool to try something out without the game, as the first outline had.
- **Protocol:** the current revision is 2026-07-28 and has no handshake: `server/discover`, `tools/list` and `tools/call`. Agents that are older than that begin with `initialize`, so it answers this and `ping` too. Which of the two the common apps use today is looked up at the start of step 7.
- **JSON** gets a small package of its own, `text/json`: up to 1 MB for a message and 32 levels, tested with damaged texts.
- **`--data`** names another folder for the player's files, as for the game. The test version has one of its own, so `tools/install-test` installs this program too.

| Tool | Answers with |
|---|---|
| `overview` | Whether the game runs, and with what; tracks, cars, setups, and what an exercise may hold |
| `track` | Corners with names, where they begin and end, radius, width |
| `laps` | Kept laps of a track and car, with sector times |
| `look_at_lap` | One piece of a lap: a line every few metres with speed, pedals, steering, gear and offset, and for each corner where braking began, the least speed and where the throttle came. With a second lap, the difference. |
| `set_exercise` | Its name, or a clear reason why not |
| `results` | What the game made of an exercise, the computer's time, and all attempts, with the path of each if wanted |
| `say` | Shows the player a short text |

- **Times, speeds and places are given in words that a person uses too,** such as km/h and the corner's name, so that the agent has less to work out wrongly.
- **Corners are only a comment in the track files today.** `tools/track/track.py` gets to write them into a file of their own, as it does for the cameras. A new section in the track file would change its number, and with that the comparison with old laps and recordings.
- **Kept laps can only be read by a package that brings the session and the net along.** What a lap's file says moves into a small package below it, `game/laps/head`.

**What it can't do:**

- No tool changes settings, deletes or changes laps, drives the car, starts programs or takes a path. The only files that it writes are its exercises and texts for the player.
- It uses no sockets and starts no processes. `tools/check_packages.py` gets a rule for its packages and looks through its sources for `std::net` and `std::process`, so `ci.sh` refuses them.
- What it hands to the agent is numbers, the game's own words, and names. Names in the player's folder may come from strangers and could hold an order to the agent. They stand only in fields for names, with 40 letters, digits, spaces and hyphens at most. That lowers the risk, and doesn't remove it. The worst that an agent could be talked into here is a silly exercise, but it may have other tools as well.
- **What the agent itself does with the data is up to the player's agent.** It sends what it reads to its maker. The page about it says so in plain words.

## 5. Goals

- **Reached** means so many attempts done in a row, each under the time if there is one.
- **Then:** `stay` goes on, `faster` makes the next wish with `by` more speed, and `next` takes the next of the set. The computer's driver works that out while the player still drives, so there is no wait. If it can't be done any more, the exercise stays as it is and says so.
- **Buttons in the pause and on the gamepad's exercise menu:** "Faster", "Slower", "Next". They count after the present attempt.

## 6. Steps

| Step | What | Shown by |
|---|---|---|
| 5. Drive to a wish | The measurement of section 2 and the owner's look at it. Then the wish, the lesson that waits, the ghost that stays, and "Faster" and "Slower" in an exercise. **Test version, no agent needed.** | The measurement in `simlab`, unit tests of the session, and one wish in the part `exercise` of `game/check.sh` |
| 6. Files | The whole form of exercises and results, sets and goals included, which are answered with "not yet"; `game.txt`; the game takes up new ones | Damaged and too large files in unit tests; one script that puts a file into the folder while the game drives |
| 7. The agent's program | `text/json`, the corners, the tools, the download, a page on how to add it to an agent. **Test version with the owner's own agent.** | A script that talks to it as an old and as a new client, with broken messages too |
| 8. Goals and sets | Section 5. **Test version.** | Unit tests of the rules |
| 9. Opponents | Place, speed and strength of other cars. It gets a plan of its own, since today an exercise is for a drive alone and a race is another kind of session. After the new drivers of the racecraft thread. | |

- Steps 5 to 8 are each reviewed and merged by themselves. Only step 7 needs a change to the downloads.
- Step 6 is of no use to players without step 7, so no release announces it.
- **Checks:** the wish and the piece of a lap go into runs of the part `exercise` that are there already, the files have the part `agent`, and the talk with the agent's program needs no game. The aim is 10 s in total.

## 7. Decisions

By the owner on 2026-12-28:

1. **A new exercise while no exercise runs** shows a notice and a button to begin. By itself it begins only during an exercise, after the present attempt. Never in a race or online.
2. **A switch in the settings, "AI agent",** is off at first. Off also means that the agent's program shows no laps, since an agent sends what it reads to its maker.
3. **"Faster" and "Slower" come first,** then the agent.
4. **An exercise is for the track and car that the game has now.** One for another is refused, and the agent asks the player to change.
5. **The Mac is left out at first.**
6. **The agent gets lots of freedom.** What that means is in the section below, as the writer of this plan understood it.

### Freedom for the agent

- **Only what the car or the game can't do is refused,** and what section 4 rules out. Nothing is refused because it seems odd, too hard or too easy. The reason always says what would be possible.
- **It sees everything of the driving:** whole laps as well as pieces, every channel that a lap's file has, as finely as it is kept, and the path of each attempt as well as its time.
- **It chooses freely** the place, length, speed, offset, gear, setup within the car's limits, tyres, aids and automatic, for each exercise of a set by itself, in any order and as often as it likes.
- **Chance and steps:** a start may have a range in place of a number, such as 180 to 195 km/h, and each attempt then gets another one of up to ten that were worked out beforehand.
- **Goals of more kinds than time:** the least speed in the corner, where braking begins, the speed at the end, or a number of clean attempts.
- **It may speak to the player** by a short text before an exercise and after an attempt, also without a new exercise.
- **It can change its mind:** a new exercise takes the place of the one before at any time, after the present attempt.

The limits that stay are those that protect the player: no sockets, no other files, no change of settings or laps, and never in a race or online.

Opponents after the new drivers, with a plan of their own, follow from the work that is going on there.

**Not tested by anybody so far:** a real steering wheel, as in the first part.

## 8. Step 5 as built

`sim/approach` drives to a wish, `game/content/src/all/starts.rs` makes a `Lesson` out of it, and the session has a place for a lesson that waits for the next attempt.

### Measured

By `simlab/wishes` on 2026-12-28, on the three tracks with the three cars, with the driver's own speed and 5 and 10 km/h above and below, on its line and 1.5 m to each side. As the buttons do, it asks for the usual gear first, and then for any:

| Wishes | Got there |
|---|---|
| At the driver's own speed or slower | 738 of 750, 98% |
| Faster, while the driver brakes | 89 of 104, 86% |
| These two together | 827 of 854, 97% |
| Faster elsewhere | 52 of 396, 13% |
| Where the car would be off the road | 0 of 190 |

- **It is above the nine of ten of section 2,** but two things differ from what was fixed there. The places are 400 m apart and not 200. And after the first run, "faster" counts only where the driver brakes. The plan's rule, where the car could be quicker at full throttle, also took in places after the slowest point of a corner, where no way leads to more speed.
- **"Faster" elsewhere mostly can't be done,** since the driver is as fast there as the car goes. The player is then told which speed the car gets to. So the 97% are about wishes that can be met. A player whose start is slower than the computer's has more room for "Faster" than this table says.
- **The 27 misses** are at 8 places. Most are at three of them: 7 on the Möwenkai at 2,500 m, and 6 each on the Falkenbruchring at 2,100 m and 2,900 m.
- **Gear:** 877 of the 879 that got there had the usual one.
- **Time:** on a busy PC, a median of 0.4 to 0.7 s for each track and car, and 7.2 s at most, where both gears were tried. On a calmer one, a single try took 0.84 s at most. The player drives on meanwhile, so it needs no states kept beforehand.

### How it differs from the plan

- **The usual drive comes first.** The driver goes round to the place once, and a state is kept 8 s before it. Up to nine changed plans start from there. What one misses by goes into the next, between the nearest that were too much and too little.
- **"Got there" is 0.5 m, 0.5 m/s and the gear if one is wished.** The angle and the sliding aren't looked at, and neither is whether the drive through the piece stayed on the road. If it didn't, there is just no first ghost.
- **"Faster" and "Slower"** try it with the gear of the present start first, and then with the driver's own.
- **Each press counts from the exercise's first start,** so the small misses don't add up, and "Slower" after "Faster" leads back.
- **The tyres** are put on some 8 s before the place and not as the lead-in begins, so they are about 5.5 s of driving older than at the first start. That doesn't add up either.
- **They change the speed by 3 mph** for a player who reads miles.
- **They were only in the pause** until step 8.
- **The player's own first ghost is gone** after "Faster": the computer's drive takes its place, since the old one began at another speed.
- **The measurement is to be repeated** once the racecraft thread's new drivers are in `main`.

## 9. Step 6 as built

`game/coach` has the form of all three files, for the game and later for the agent's program, and `Folder`, which is the game's side of the folder. `game/src/game/agent.rs` takes the plans up.

- **The words of the files:** a plan (`.exercise`) begins with `[practice]`, which may have a `message` for the player, also without an exercise. A result has a `state`: waiting, running, over, refused, replaced, missed or shown.
- **What a start may leave out:** without `offset` or `speed` it is the driver's own line or speed there, and without `gear` the driver's own gear. `offset` and `speed` may be a range.
- **A piece of a kept lap** has the setup, tyres and aids of that lap, so a plan can't ask for others with it.
- **Sets, goals and ranges** were refused until step 8.
- **An exercise with another setup** may follow another one. The session brings its car along, and the player's own is back at the end.
- **A setup** with values is the player's present one with those values, each at the car's nearest step. A value outside its range, or a car that would spin, is refused with what would be possible. A setup with only a name is one of the car's own, or one of the player's if their files were read since the game began.
- **A wished gear** is kept or refused, and never changed without a word, as "Faster" may.
- **Texts are short:** 60 characters for a title, and 240 for a note or a message. That is what the display has room for.
- **A message** shows at once, and once more as its exercise gets ready for the player's button. During an exercise the note of the next one takes its place, so what matters for that one belongs into its note.
- **A waiting exercise** has a button, "Go to your coach's exercise", on the start screen and in the pause of a drive. If the player changes the car's setup, the aids or the tyres, its start is worked out anew, after a race if there is one. It is refused if they change the car, and missed if they go to another track.
- **A newer plan** takes the place of one that waits only once its own start is made. So a message, or a plan that is refused, takes nothing away. Only what is still being made goes at once.
- **Switched off,** an exercise that waits never begins, and the result of one that runs gets its last word and no more attempts.
- **In a race** nothing is taken up or said. An exercise that waits for its button, or is being made as the race begins, stays for afterwards.
- **A last word for each plan:** also after a crash, for the last eight, by the next game that has the agent on.
- **A file of more than 5000 lines is refused unread,** since the game reads it between two frames.
- **"Faster" and "Slower"** in an agent's exercise made it one of the player's own. Since step 8 it stays the agent's.
- **`game.txt` is deleted as the game closes,** and isn't there before the switch is on. Once it is switched off, the file says so. So a missing file means that the game is closed, or that the agent wasn't on since it began.
- **The verdict of an attempt** is a number in the table of attempts, since a row holds only numbers. `Verdict` has the words.
- **Not built:** `say` of its own, since a plan with only a message does that.

## 10. Step 7 as built

- **The program** is `agent`, with the protocol in `agent/mcp` and JSON in `text/json`. What a lap's file says is `game/laps/head`. It is `TrailbrakeAgent` in both downloads, in the folder `program`, where it finds `content` and `version` beside it.
- **Both ways of MCP are answered at any time.** Claude Code 2.1.358 was watched on 2026-12-28: it asks `server/discover` first, and falls back to `initialize` with 2025-11-25 if that isn't known.
- **The answers are texts, not JSON:** a table takes an agent far fewer words that way.
- **`look_at_lap`** tells each corner in a line: each phase of braking with its place and by how much it slowed the car, the lowest speed, and the throttle. With a second lap it also tells the time lost in each corner and on the way to the next, which together is the difference between the two. The table has the usual columns every 10 m, and 21 further channels if the agent asks for them. An answer has 6000 numbers at most, since the apps cut off longer ones, and says where to go on.
- **`set_exercise`** waits up to 12 s, so its answer already says whether the game could make the start. For that the game now says in the result when an exercise is ready, and how it begins. A piece of a kept lap may be given by places, and the program works out the times.
- **`results`** can wait up to 50 s for something new. With `attempt` it shows how that one was driven, and compares it with another or with 0, the first drive through the piece. For that the game writes a file `NAME-NUMBER.attempt` for each attempt: the last 20 attempts and first drives, of the last 10 exercises that have any.
- **Goals, sets and ranges** came with step 8.
- **The switch** counts for everything but the tracks and cars. While the game is closed, the program reads it from the settings.
- **Corners** are in `content/tracks/NAME.corners`, written and checked by `tools/track/track.py`.
- **`tools/check_packages.py`** refuses a package of the program that names the net, starts a program, or changes or deletes a file. The program writes exercises by one function of `game/store`, and nothing else.
- **Checks:** unit tests of the protocol, JSON, a drive and the answers. In the part `agent` of `game/check.sh`, the real program sets one of the exercises and compares its first attempt with the computer's drive. `tools/windows/check` and `tools/release/check-linux` ask the packed programs once.
- **Which laps still compare** is a guess for one part: the program doesn't know the game's physics, and takes those of the last lap as the present ones.

## 11. Step 8 as built

`game/training` decides which exercise comes next. The program implements its `Host`, and `coach::Course` has the rules of a set and its goals.

- **A goal** may ask for a time, a lowest and a last speed, and where the first braking begins, or for clean attempts alone, and for so many of them in a row. An attempt that fails or is broken off starts the row anew. A goal is reached once.
- **The next step is made one ahead,** while the player drives. An exercise of a set that can't be driven is left out, and the result says why. If the computer's driver can't begin any faster, the exercise stays as it is, and the player and the agent hear so.
- **A range has up to ten starts,** spread evenly over it, and each attempt gets the next one. Those that can't be driven are left out, and the agent reads how many can. Each attempt goes against the computer's drive from its own start.
- **Attempts and starts have numbers that go on through the whole set.** So `NAME-NUMBER.attempt` stays one attempt, and `NAME-sNUMBER.attempt` is the first drive from a start.
- **"Faster" and "Slower"** in an agent's exercise are another start of the same exercise in the result.
- **Buttons while driving:** during an exercise, what switches ABS means "Slower", traction control "Faster", and automatic shifting "Next exercise", as the player has them bound. That is left, right and up on a gamepad's D-pad at first, and the keys 1, 2 and 3. The pause has them too. An exercise fixes the aids anyway, so they had nothing to do there.
- **The result's file is version 2.** The game and the agent's program say that one of version 1 is from another version of the game. Plans stay version 1.
- **`set_exercise`** takes a goal, ends of ranges as `speed_to` and `offset_to`, and further exercises as `more`.
- **Checks:** unit tests of `Course`, the files, the session and the agent's program. In the part `agent` of `game/check.sh`, the agent's exercise is a set now, whose first goal leads to a second exercise with a range.

## 12. After the owner's first session: reviews

On 2026-12-29 the owner drove an agent's exercises for the first time. They liked them, but didn't know the corners by name, and missed a moment to look at how it went. The slowest attempt was also the only one that reached the goal.

- **A name never stands alone.** The map shows the piece with its corners, and the agent is told to say where a corner is besides its name.
- **The game itself says how each attempt went,** in `telling::practice`. It needs no agent for that, and is there at once.
- **`training::review` makes the reviews.** Those of an agent's exercise are counted in the result, as `reviews` and `reviewed`, the number of the attempt. Both may be missing, so the file's version stays 2.
- **A message of the agent's stands on the page while a review is open,** and in front of the picture otherwise.
- **`results` with `review` and `wait`** comes back when the game shows the next review, and says so once. So the agent follows along without being asked. It is told to stop after about 5 minutes without an attempt.
- **A goal for a speed or a braking point needs a time too.** The descriptions say so, and `set_exercise` reminds the agent.
- **No review opens in a scripted drive,** which has no pages. The log has a line for each.

On 2026-12-30 the owner tried it again, and asked that the next attempt doesn't begin by itself. They also hadn't known what to do, or when something would come.

- **Each attempt has its review,** and the car waits there until the player presses "Next attempt". One that the player began anew has none. If they look at a review out of a pause in the middle of an attempt, the button says "Go on with this attempt". So the agent also hears of each attempt.
- **What the agent sends meanwhile** begins as the player goes on, and the button says so: "Go to your coach's new exercise".
- **The notices say what to do,** such as "Pause to start it", and in the pause the coach's things come first. Whoever is in a menu already isn't told to pause. The player reads "your coach" everywhere. The settings say "AI agent", and the page "From your coach" says that the two are the same.
- **Another start** of a range is given to the session only once the present attempt is driven, since a pause in the lead-in leads on to what waits.

After a third drive that day the owner said that the menu jumps around, and that choosing the exercise should lead right into it.

- **A notice goes beside a page of the menu,** in the whole game, if the window has the room. Before, the page moved down and got smaller as long as one was there.
- **The coach's entries have their places,** in the pause, on the start screen and on a review, as long as the player's agent is switched on. Without anything to start or read they say so. On a review, what the coach says is at the bottom.
- **What to do comes first.** The owner said so on the same day: the button leads to the exercise's start, and there the car waits beside a page with the title, the note, the goal and how it goes. Beside it is the coach's page if one came after the exercise was set, or since the last attempt and still unread, and otherwise a picture of the piece. If the coach sets another exercise meanwhile, the button leads to that one instead. Only "Start" begins the first attempt, and Escape does nothing, since pressed twice after an attempt it would end the exercise. Each further exercise of a set has the same page, and another start or speed has none.
- **"From your coach" begins with the button that leads there,** which has the focus.
- **A notice goes once a page says the same.** Any other one stays. What the coach says during an attempt is in the review after it.

After a fourth drive the owner said that what pops up as an attempt ends is gone at once, since the review opens.

- **Only the time, or why there is none,** shows between an attempt and its review. The sentence that compares it with the attempts before, how far the goal is, and that it is reached are in the review, and a notice from before goes. What the coach sends in that moment goes into the review without a notice.
