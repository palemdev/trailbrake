# The first ten minutes

Status: a plan of 2026-12-29. The owner took all seven decisions of section 6 on the same day, and asked for the racing line. No question is open. Steps 1 and 2, the rubber and the racing line, are built, and the owner approved both on 2026-12-29. They are in the release of that day. Step 4, the first three minutes, is built on the branch `onboarding` and has changed after the owner's first test. They drove the second version too: good, but the first takeover was still too quick. So the lap now begins at a standstill, and they liked that in their third test. Section 4 says where it differs from the plan.

## Overview

What makes this game fun is small: drive a piece, see how close it was, and want to try once more. A new player gets there only after a clean lap, so after two and a half minutes at best, and probably much later. The plan brings that moment into the first minute.

1. **Drive first, menu later.** At the first start, one press leads to three short cards and a car that waits on the straight. (Planned as a rolling start, which left the player too little time.)
2. **One easy lap that explains everything, then one corner.** (Planned the other way round, until the owner's first test.) An attempt takes 15 to 20 seconds, and the next one begins by itself. The game can do that already, as an exercise.
3. **Always somebody just ahead.** The computer drives ghosts of nine speeds, and one gets the next one that is a little quicker.
4. **A race after about six minutes:** one lap, with opponents at the player's own pace.
5. **A racing line on the road,** for everybody: off, only the braking zones, or the whole line. It goes by the player's own pace, so its braking points move as one gets quicker.
6. **Afterwards there is always one next thing to do,** such as "You lose the most in the Köhlerkehre: 1.8 s. Practise it?" That keeps the loop going after the first evening, for everybody.

Whoever knows sims skips all of it with one press, and never sees it again. Physics, track files, recordings and network stay as they are.

## 1. Where things stand

Tried and read at 6ded9274, with an empty player's folder. The mock-ups that the owner got with this plan are in `~/.cache/trailbrake/onboarding`.

| | Now |
|---|---|
| First picture | The start screen: eleven rows, "Drive" as the fifth, and seven lines of controls. Nothing says where to begin. |
| "Drive" | The car stands **in a bend,** 250 m before the line. That place was chosen so that the first lap can count. |
| Holding only the throttle | After about 5 s the car hits a wall, 63 m from the start |
| Still only the throttle | The car scrapes along to the line, where the first lap begins. Within 5 s its clock says "INVALID". |
| On the screen | Lap times with only dashes, "OUT LAP", "GHOST NONE", a map, four tyre temperatures, load, acceleration. No word about what to do. |
| First thing to beat | A ghost, after the first valid lap. One corner off the road, and there is none. |
| First race | Seven opponents of strength 70, from the back, three laps. Their laps take about 2:00. |
| Practice | The shortest loop in the game. Only a line among the controls and a text in the pause mention it. |

**Why the first ghost takes so long.** The Falkenbruchring has 14 corners. If somebody gets through each one with a chance of 90%, a whole clean lap comes off in 23 of 100 tries, so after about four laps, or ten minutes. With 80% it is 4 of 100. This is only arithmetic, but the shape is right: a lap is a bad first goal, and a corner is a good one.

**What is there already** and only has to be put together:

- **Exercises** begin in a moving car, begin anew by themselves, and have a ghost, times and key speeds ([PRACTICE.md](PRACTICE.md)).
- **Sets with goals** ("three clean ones, then faster") are in `main` since cbda5465, for the exercises of agents.
- **The computer drives to any start.** Tried for this plan, 116 m before the hairpin Köhlerkehre: all 15 wishes worked, from its own speed down to 90 km/h slower, on its own line and 1 m to each side.
- **It drives a clean lap at any pace.** All 81 laps that I had it drive were valid: three tracks, three cars, and nine shares of the tyres' grip. A lap took about 2 s of computing.
- **The computer's racing line** is there for all three cars on all three tracks, as files beside the tracks. From one of them the game works out the speeds and braking points for any share of the grip. Only the drawing is missing.
- **The time lost in each corner** against another lap is worked out in the AI agent's program (`agent/src/drive.rs`).

| Share of the grip | 30% | 40% | 50% | 60% | 70% | 80% | 88% | 94% | 100% |
|---|---|---|---|---|---|---|---|---|---|
| Roadster, Falkenbruchring, first lap | 3:04 | 2:41 | 2:27 | 2:17 | 2:09 | 2:04 | 2:00 | 1:58 | 1:56 |

The steps get finer the quicker one is, which is what a ladder needs. An opponent of strength 0 has about 60%, and one of strength 70 has 88%.

**The road shows a line already, and it isn't the computer's.** The dark band of rubber comes from a rough sum of its own (`game/scenery`, `speed.rs`). In the pictures of three corners it lies near the middle of the road where the computer brakes 2 to 6 m further to one side. Beside a painted line one would notice, so the rubber moves (decision 7).

**Not known:** how a real newcomer drives here. By the documents, nobody who is new to it has been watched. So the numbers of this plan are first guesses, and step 6 is a test with people.

## 2. What matters, in this order

| | Rule | Why |
|---|---|---|
| 1 | **At the wheel within seconds** | Nobody comes for a menu. Of the players that Steam counts, 36% never reached 100 km/h in Assetto Corsa, and 25% never did in practice in rFactor 2. Steam doesn't say whether that includes people who never started the game. |
| 2 | **A first success within a minute** | A clean corner is one. A lap isn't, see above. In Assetto Corsa, 23% ever drove five laps without damage. |
| 3 | **A mistake costs seconds** | Off the road, and two seconds later one is back before the corner. [Reviewers of Trackmania](https://godisageek.com/reviews/trackmania-review/) name quick restarts and short tracks for its feeling of "one more go". |
| 4 | **One thing at a time, when it is needed** | In [a study with 45,000 players](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/chi2012.pdf), help at the moment it was needed made people play 29% longer in the most complex of three games, and a manual at the start 12%. In the two simple ones it did nothing. So few words, and never a page to read. |
| 5 | **Say what to do, not what was wrong** | "Brake a little earlier" and not "INVALID" |
| 6 | **A rival just ahead** | A ghost that is 20 s quicker is gone after two corners. One that is 2 s quicker stays in sight and shows where to brake. |
| 7 | **A race soon** | It is what most came for. In Forza Motorsport 4 the very first race is one lap that explains the controls ([study with 200,000 players](https://www.microsoft.com/en-us/research/wp-content/uploads/2016/02/debeauvais-fdg-2014.pdf)). |
| 8 | **One next step at the end** | A list of eleven rows leaves it to the player to find out what is fun |
| 9 | **Never in the way** | [Another study](https://thomas-zimmermann.com/publications/files/cheung-chiplay-2014.pdf) of 200 reviews and interviews has a player who quit a game over scenes that couldn't be skipped |

The shares are from Steam's [public counts](https://steamcommunity.com/stats/244210/achievements) of 2026-12-29. The studies are about other games, so they say what is worth trying here and prove nothing.

## 3. What it is like

### Minute by minute

This is the plan from before the first test. Section 4 has what was built, with the lap first.

| Time | What happens | What one learns |
|---|---|---|
| 0:00 | **"Your first drive"** over the car on the track. Two buttons: "Let's go", and "I know my way". The device that pressed is the one whose buttons show from now on. | |
| 0:10 | **Rolling.** The car already drives over the line, and the countdown hands it over. A slow ghost goes ahead. Three short hints, each at its place: throttle, steering, and the brake before the second corner. | The controls |
| 0:40 | **One corner,** the hairpin Köhlerkehre, slowly at first. The braking zone is painted on the road, see below. Goal: get round. | Brake first, then turn |
| 1:20 | **The same, against a ghost.** Whoever beats it gets the next one and a quicker start. After five tries at most it goes on, beaten or not. | How it feels to get quicker |
| 3:00 | **A lap,** with the ghost that fits best and the whole racing line, since nobody knows the way yet. Off the road, the lap still goes on to the end, and shows which corners were good. | The track |
| 5:30 | **A race over one lap,** five opponents around the player's own pace, from the middle of the grid. Only the braking zones are left on the road. | What it is all for |
| 8:30 | **The end:** the place, the best corner time, and one large button with what comes next | That there is more |

- **Each part can be left** with one button, to the next one or to the start screen. Nothing is locked, and nobody has to pass anything.
- **Whoever stops halfway** finds "Go on with your first drive" at the top of the start screen, until it is done or dismissed.
- **Everybody can open it** under Settings, Driving: for a friend, or to try it again. The owner needs that too, since their folder isn't empty.
- **Aids:** ABS, traction control and automatic shifting are on, as now. "Tyres at the start" is warm. On the lap, whoever has chosen a setup or cold tyres before keeps them, and the corner after it has the standard ones.
- **Fixed:** the roadster, the Falkenbruchring, the afternoon, dry. One choice less, and one place to tune. The roadster is said to be easy to catch.

### The display

Only speed, gear and pedals, the hint, and the gap to the ghost. No map, tyres, frame rate or lap table. The switches for that are in `main` since 2026-12-29 ([DISPLAY.md](DISPLAY.md)). They are only set for the first drive, and the player's own settings don't change.

### One sentence after each attempt

The most important one alone, from what the exercise measures anyway:

| What happened | What it says |
|---|---|
| Off the road, braked later than the ghost | "Brake at the start of the orange." |
| Off the road, braked early enough | "Brake harder: pull the trigger all the way." |
| Round, but much slower than the ghost at the slowest point | "You can carry more speed through the middle." |
| Round, but late on the throttle | "On the throttle as soon as you see the exit." |
| Quicker than before | "0.6 s quicker." and nothing else |

If an attempt fails for the third time, the next one begins 20 km/h slower, without a word about it.

### The racing line on the road

Dashes on the asphalt where the computer drives, only for the player's eyes, like the ghost. Their colour says whether one is too fast: a pale green means that the speed is fine, orange that it's time to brake, and dark red that one is far too fast. One setting, "Racing line", has three values:

| | Shows | For whom |
|---|---|---|
| **Off** | Nothing | Whoever knows sims. It is off for all who skip the first drive, and for everybody who plays today. |
| **Braking zones** | The line only where one has to slow down | The corner of the first drive. It answers the one question that they can't: where to brake. |
| **Whole line** | All of it | A track that one doesn't know. In the first drive it is on for the lap, and for a new player it stays on afterwards. |

**It goes by the player's own pace.** This matters most. The line for the best lap would send a newcomer off the road, since they can't brake that late. So the speeds are those of the ghost that one chases, or of the one that is just quicker than one's best lap. Calculated for the roadster before the hairpin:

| Ghost | 3:04 | 2:41 | 2:27 | 2:17 | 2:09 | 2:04 | 2:00 | 1:58 | 1:56 |
|---|---|---|---|---|---|---|---|---|---|
| At its own speed, orange begins before the corner | 301 m | 291 m | 264 m | 223 m | 188 m | 168 m | 154 m | 147 m | 140 m |

So each new ghost moves the orange closer to the hairpin, and the line shows progress. Before easier corners it moves less, and between the slowest paces it can even move back by a few metres. It only changes between laps. The way round is the same for all speeds.

**The dark rubber on the road moves to the same place** (decision 7), for everybody and with the line off too. So whoever drives without a line still sees on the road where cars go.

- **The colours follow the car's speed,** as in most games, by the owner's wish of 2026-12-29. At first they stayed at their places, which explained itself less. For each dash the game compares the braking that one needs from here on, to be slow enough there, with what the pace's own braking can do. So the colour turns while there is still time to brake.
- **Without a lap it goes by a pace in the middle,** the 2:09 of the table. The slowest pace is for the first drive.
- **Pale green, orange and dark red, not pure green and red,** which many people can't tell apart. These differ in brightness too, and the line gets wider as it turns orange.
- **It begins about 15 m ahead of the car and fades out after about 150 m,** so that one looks ahead and not at the bonnet. Dashes and not a band, since a band covers the road. I tried both on pictures of the track.
- **It isn't shown in recordings, nor to whoever watches a race.** In races and on servers everybody may use it. The server doesn't need to know.
- **Without a line of the computer** for the car on this track, the setting says so and shows nothing.

**Why not the whole line all the time.** It gets followed in place of the road and the ghost. In Forza Motorsport 4 around 70% had the full line on in their first race of the career. It was among the aids that players switched off soonest, but after a thousand races online 20% still had the full one, and 50% the braking part. So I'd show it where somebody is lost, and leave the rest to the setting.

**Later, if the test shows that people stare at it:** the line goes away corner by corner, wherever one was as quick as the ghost three times.

### The ladder of ghosts

- **Nine ghosts** for each track and car, by the shares in section 1. The game drives them itself, in the background, once for each version, car and track. So there is nothing to download, and they always fit the physics.
- **One gets the slowest one that is quicker than one's best lap.** Whoever has no lap yet gets the one that fits the hairpin.
- **They have names, not medals:** "Next: 2:09, 1.4 s ahead". There is nothing to collect. [M2-TIME-TRIAL.md](M2-TIME-TRIAL.md) left medals out on purpose.
- **Once all are beaten,** one's own best lap is the ghost, as now. In the list of laps one can choose between the two at any time.

### After that: the loop for every day

This is the part that brings people back, and testers who have driven for weeks get it as well.

1. **After a valid lap** the display says in one line where most time went: "Most time lost: Köhlerkehre, 1.8 s".
2. **One press practises that corner,** from the lap that was just driven, against the ghost.
3. **Another press goes back to the lap.**

And the start screen has one line at the top with the next thing: a corner, a ghost that is close, a race, and later the other tracks and cars. One line, never a list, and a switch turns it off.

### What it isn't

- No story, no money, no unlocking, no points for coming back every day.
- No voice. The text is short, and a voice would be one more download. If the test shows that nobody reads the hints, this is the first thing to try.

## 4. How it is built

| Where | Change |
|---|---|
| `game/firstdrive`, new | Which part comes next, when a part is over, the hints and the sentence after an attempt. It knows no window and no file, so everything in it is tested without one. |
| `content/first-drive.exercise`, new | The corner, the speeds and the goals, in the form that agents' exercises have. So they can be tuned without building the game. |
| `game/training` | Takes such a set from the content too, and not only from the agent's folder |
| `game/content/ladder.rs`, new | Drives the ghosts on a thread. Most of it is in `game/content/ghost`, which makes the ghost for the website. |
| `game/laps` | A ghost of the ladder is another source beside "best" and "picked" |
| `game/laps/corners`, new | The time lost in each corner, moved out of the agent's program, which then uses it from there |
| `game/roadline`, new | From the computer's line and a pace to the dashes: where, which colour, how solid. `Circuit::plan_beside` gives the line with its speeds, so nothing in `sim/racecraft` changes. It doesn't need the ghosts of the ladder: the lap times that come with the line are at most 2.3 s quicker than the ghosts' with the roadster on the first track. So it's off by one of the nine paces at most. It knows no window either. |
| `game/view` | Draws the dashes, close above the road. The way that ghosts are drawn is there on Vulkan and on the website. Whether it looks right on bumps, in shade, against the low sun and in a headset is open, and step 2 begins with it. The rubber marks of [RICHER-LOOKS.md](RICHER-LOOKS.md) need strips on the road too, so whoever comes second uses the same part. |
| `game/scenery`, `game/content/files.rs` | The dark rubber lies where the roadster's line for the track is, in place of the rough sum. `game/content` reads the line and hands over the places, so the scenery needs to know nothing of the drivers. One line does for all three cars: along 95% of each track, the GT3's is at most 0.8 m beside it and the touring car's 1.6 m, and the rubber fades out over 3 m. Without a line, the rough sum stays. The boards before the corners and how dark the rubber is stay as they are. |
| `game/content/racing.rs` | A field around a pace. `RaceOptions` only knows strengths, but a race already takes a list of shares. |
| `game/settings` | "First drive": not yet, begun, done. "Racing line": off, braking zones, whole line. "Next step" as a switch. |
| `game/src` | The page, the row on the start screen, and joining all this. As little as possible, since it has 9,161 of 10,000 lines. |
| `tools/install-test` | A second entry for a new player: it starts with an empty folder each time, and keeps the recording. All test versions share one folder, and with the owner's laps in it the first drive would never open. |

**After the owner's first test, 2026-12-29.** They liked how it starts. But it broke everything up, was too quick, explained too little, and the ghost was never to be seen. So the order of section 3 has changed, with their yes: the lap comes before the corner, and everything new is explained before it happens.

| | What happens |
|---|---|
| 1. Three cards | The controls, the line on the road, its colours. One thing on each, and the car waits until a button is pressed. |
| 2. A whole lap | The car stands on the straight until the player presses the throttle, however long that takes. The whole line is on the road. Nothing puts the car back: whoever leaves the road drives on, and the display says what helps. Eight short hints, each at its place. |
| 3. Two cards | The time of the lap, and what comes now: one corner alone, with the car put back after each try |
| 4. The hairpin | Until the player got round once, at most eight tries. The sentence stays 1.5 s longer than in other exercises. |
| 5. Two cards | What a ghost is, with the ghost in the picture, and how to beat it |
| 6. Ghosts | Five tries. The ghost sets off 0.6 s before the player, some 20 m ahead, waits at the start until then, and loses that again until the end. So one sees it, and whoever is in front at the end has beaten its time. |

**As built in step 4,** where it differs from the table:

- **The corner, speeds and goals are constants in `game/firstdrive`,** not a file `content/first-drive.exercise`. The rules around them (slower after three failures, the next ghost) had to be code anyway. So tuning them needs a build, and `game/training` takes no set from the content.
- **The lap is no exercise,** but a drive that begins 30 m after the line (`Session::begin_at`), with both aids and automatic shifting whatever is set. So the lap can't fail.
- **The ghosts are pieces and no laps.** `Ground::at_pace` in `game/content/starts.rs` has the computer drive up to the start and on through the corner, with a share of the tyres' grip. The ladder of whole laps comes with step 7.
- **There are 30 starts,** all before the hairpin, at different speeds and paces. `game/firstdrive/lab` makes each one and compares it with what the rules expect.
- **A steering wheel** that isn't set up yet gets no offer on the first page, against section 7. That is open.
- **The end, for now:** after the ghosts, a page offers to drive on alone, more ghosts, or the start screen. Step 7 puts the race there.

**Who is new?** `settings.txt` is only written once something is changed, so its absence says too little. New is whoever has no laps, no recordings and no settings that say they have driven. So no tester of today gets the first drive by surprise.

**Touches the work of others,** but waits for none of it. The goals and sets that the first corner needs are in `main`. The branch takes in `main` before step 1.

- **`menu-polish`** shows the controls on the start screen until the first drive is over. Both have to mean the same by that, so the setting "First drive" decides it. The line for the next step belongs on its new start screen.
- **`rain`** changes the grip and the best way round. The braking points can follow the grip. The way can't, until there is a practised line for the wet.
- **`racecraft-2`** makes the opponents better. The first race works with those of today, but strength 0 may be too quick for a newcomer, and I found no race with slower ones. That is a question to its thread, not a change here.

**Checks,** each with the mistake that it finds:

| Mistake | Found by |
|---|---|
| A part never ends, or comes twice | Unit tests of `game/firstdrive`: always failing, always quick, leaving at every point |
| A corner of the set can't be begun after a change of physics, track or drivers | One run of the set without a window, as the agent's plans are checked. I expect about 2 s. |
| A ghost of the ladder isn't valid, or isn't quicker than the one before | The same program, for one track and car in `ci.sh`, and for all of them before a release. All 81 laps took 26 s here, six at a time. |
| The line leads off the road, floats above it, or brakes after the corner | Unit tests of `game/roadline`, over the roadster's three files and all nine paces: each dash on the asphalt and close to it, the colour for a car that is slow enough, has to brake or is far too fast, and the pace of the right ghost. I expect about 1 s. |
| The rubber lies beside the line again | A unit test in `game/scenery`: the rubber is where the scene says that cars drive, and nowhere else. That the scene gets the roadster's line shows in nearly all pictures of `tools/looks`. |
| The line can't be seen, or shows while it's off | One more picture in `tools/looks`, before the hairpin. The others have it off, so none of them may change. |
| It opens for somebody who has driven before, or doesn't for somebody new | One run in `game/check.sh` with an empty folder, and one with a lap in it. With `--fast`, I expect under 5 s. |
| Scripts and tests get stuck on the new page | The checks that are there. With `--script`, `--go` or `--demo` it never shows. |

## 5. Steps

One agent, on the branch `onboarding`. The times are an agent's and rough, from how long the steps of practice took on 2026-12-28. Waiting for the owner, for testers and for the graphics card comes on top.

| Step | Work | Done when | About |
|---|---|---|---|
| 1. **The dark rubber** | It moves to the computer's line, on all three tracks. First, so that the line is judged on the right road. | The owner has seen it in "Trailbrake Test Line", together with step 2 | 30 min |
| 2. **The racing line** | Section 3, with its setting, for all cars and tracks. It waits for nothing and is worth having alone. | The owner has driven with all three values as "Trailbrake Test Line" | 1.5 h |
| 3. Two merges | Review, `tools/full-checks`, `NEWS.md`. The rubber by itself first, with its new pictures in `game/looks`, and then the line. | Both in `main`, after the owner's yes for each | 1 h |
| 4. The first three minutes | First start, rolling start, the hairpin with goals, the hints and the sentence, the quiet display. | It runs as "Trailbrake Test Onboarding", with an entry for a new player | 1.5 h |
| 5. **The owner tests it** | They start it as a new player, as often as they like. Then I change what they don't like. | They want others to see it | 30 min, and their time |
| 6. **Watch newcomers** | The owner finds three to five people who don't know the game, see below. Then change what didn't work, and watch two more. | The numbers below are reached, or we know why not | 1 h, and the people's time |
| 7. Lap, ladder and first race | Section 3, from minute 3 on | The owner has played it from the start to the end | 2 h |
| 8. Merge | Review, `tools/full-checks`, `NEWS.md` | In `main`, after the owner's yes | 30 min |
| 9. The loop for every day | Weakest corner, one press to practise it, the next step on the start screen | The owner uses it by themselves on a second evening | 1.5 h |
| 10. Merge | As step 8 | In `main`, after the owner's yes | 30 min |
| 11. The website's demo | The rolling start and the hairpin there too. For many it is the first contact, and it begins in the same bend. | The owner has tried it, and gives the go-ahead for the site | 1 h |

Together that is 11 to 12 hours of an agent's work. Step 9 doesn't need steps 4 to 8. If newcomers are hard to find, it can come first.

### How we know that it works

The game sends nothing home, and that stays so: at its start it only asks which versions are out. But a recording has the whole drive, so a tester only has to send theirs. Watching somebody is better still. **Nobody helps them,** and nobody says what the game is about.

| | Aim, a first guess |
|---|---|
| Driving, after the first picture | Within 15 s |
| First clean corner | Within 60 s of driving |
| Beaten a ghost | Within 3 minutes |
| Finished the race, once step 7 is there | 4 of 5 people |
| **Starts something else without being asked** | **4 of 5 people.** This is the one that counts. |
| Says after a day that they want to drive again | Ask them |

With so few people, this finds what is broken and proves no percentages. At least one should have only a keyboard, and one should never have played a racing game. Two questions to look at: is the view from the cockpit right for them, or should the first drive begin behind the car? And do they look at the road and the ghost, or only at the line?

## 6. Decisions

Of the owner, on 2026-12-29:

| | Decision |
|---|---|
| 1. The first start | The first drive opens by itself, and one press skips it |
| 2. What comes first | One corner, then a lap, then a race. Changed after the first test: the lap comes before the corner. |
| 3. Braking zones on the road | Yes, with a switch for everybody. The racing line makes that a setting with three values. |
| 4. The ladder of ghosts | Yes, by times, without medals or rewards |
| 5. Who finds the newcomers | The owner, after testing it themselves. So there is no post on Discord. |
| 6. The whole line in the first drive | On for the one lap, where nobody knows the way. The corner has only the braking zones. Since the owner's third test, the whole line stays on afterwards, until the player changes it. |
| 7. The dark rubber on the road | It follows the computer's line, in a merge of its own, since it changes many pictures in `game/looks` |

## 7. Risks

| Risk | Response |
|---|---|
| The hairpin is too hard for a first corner: one brakes from 211 to 52 km/h | It begins slower, and each third failure slows it further. If the test shows it's still too hard, the Weiher is next: 188 to 140 km/h. |
| People stare at the line and learn nothing | The corner of the first drive shows only the braking zones, and the setting has them too. If people stare all the same: the line that goes away corner by corner. |
| The line suits the standard setup and warm tyres, and one drives something else | Not measured. Step 2 tries a lap on cold tyres and two very different setups. If the orange comes too late then, it goes by a slower pace there. |
| The rubber's place changes the road for everybody, and testers know it well | The owner sees it before the merge, and `NEWS.md` says it. No board and no kerb moves. |
| Pictures in `game/looks` change again whenever the roadster's line is practised anew | That only happens after a change to the roadster or a track. New pictures are about 3 MB each time. |
| It bores people who know sims | "I know my way" is on the first page. They get the ladder and the weakest corner all the same, and no line. |
| A steering wheel isn't set up yet, and has no force until then | The first page sees the wheel and offers its setup first. Here, only the made-up wheel can check this. |
| The ghosts of the ladder are out of date after new physics or drivers | They are driven anew for each version |
| In the wet, the times of the ladder don't fit | It is for a dry track until `rain` is in `main`, which then decides |
| Nine ghosts take computing time while one drives | One thread with low priority, about 2 s for a lap on the owner's PC. Step 7 measures it on Office One. |
| It becomes a second game beside the game | Every part is something that is there anyway: exercise, lap, race. Only the order and the words are new. |

## 8. Out

- **A line of one's own,** drawn from one's best lap. The ghost shows that already.
- **Moving the start of "Drive" out of the bend.** The first drive doesn't use it, and from there the first lap can count. A rolling start for all laps would save the 11 s before the line after each reset, and is worth a plan of its own.
- **Careers, championships, licences, daily goals.** Championships are in [IDEAS.md](IDEAS.md).
- **A coach that speaks,** and an AI in the game. Players can bring their own agent.
- **Shared ghosts of other players.** The best rivals of all, but they need a service ([IDEAS.md](IDEAS.md)).
- **Other languages.** The hints are short enough to translate once the game is.
