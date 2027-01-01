# Broadcasting: showing a race to others

Status: the owner decided the open questions on 2026-12-26, see section 7. **Steps 1 to 4 are done, and the owner has approved them:** sections 8 to 10 say what they showed, and section 11 how to go on. Nothing of the second part is agreed.

## Overview

One person can show a race so that others like to watch it: with cameras round the track, graphics as on television, replays of what just happened, and a director's desk on a second screen. Whoever has nobody to help lets the automatic director do it.

1. **Live is a replay that is a few seconds old.** The game keeps the paths of all cars, and the picture always comes out of them. So live pictures, instant replays and films of whole races are one thing with one reader. With 5 s of delay, the director knows of a pass before it happens, and a short break in the connection doesn't show.
2. **A place on the server that isn't a driver's.** Whoever broadcasts takes none of the 12 places and never has a car.
3. **The game's window is the clean picture.** OBS or any other program films it. All control is elsewhere: on keys, a gamepad, or the desk, which is a page that the game serves to a browser on a second screen or a tablet.
4. **The same door is open to others.** What the desk reads and says is a small documented feed, so that leagues can have graphics of their own.
5. **It comes in two parts.** The first has cameras, graphics and the place on the server, which is what a league can't do without. The second has delay, replays, desk, director, sound and films, and begins only if the owner says so.

## 1. Where things stand

Read in the code at eeb95cc.

| | Now |
|---|---|
| Watching a race on a server | Since step 3 for up to four broadcasters, and for drivers who come during a race |
| Cameras | Chase, cockpit, bonnet and from above, each fixed to one car. The camera beside the track, with 25 places on the Falkenbruchring that are worked out by lines of sight, works only for a lap that is watched again. |
| Other cars' data | All there. Each game gets speed, gear, pedals, tyres and place of every car, 31 times a second. |
| Gaps | `Trail` in `game/src/standings.rs` can give the seconds between any two cars. The display shows two of them. |
| Graphics | All for a driver: place, lap, gaps, map, radar, a table on servers. None for viewers. |
| Paths | `sim/trace` keeps one car for up to an hour in 13 MB, survives changes of the physics, and can be read at any moment. |
| Films | A page plays one car alone. Races against the computer are recorded as inputs, which only the same version can play, and no page does. |
| Races without a person | `sim/racecraft` can drive them, as `simlab` does. The session refuses them. |
| Sound | Mono. It sounds as if one sat in the followed car, also from a camera far away. Three other engines are heard, within 200 m. |
| Output | One window. `--film` writes frames for ffmpeg, without sound. |
| Sector times of others | On the board of the server since step 3 |

**How others do it**

| Game | What it has |
|---|---|
| Le Mans Ultimate | One joins as a spectator. The graphics are a [page that OBS shows over the picture](https://news.racecontrol.gg/hardware/how-to-setup-the-broadcast-overlay-in-le-mans-ultimate). A control panel in the browser moves the game's camera and chooses the graphics: tower, driver, battle, results. |
| rFactor 2 | [The same](https://docs.studio-397.com/x/OQCYB), and one panel can control several games |
| Assetto Corsa Competizione | A feed over UDP, by [the code of a tool for it](https://github.com/angel-git/acc-broadcasting/blob/master/BroadcastingNetworkProtocol.cs): cars, track and session out, and camera, car and instant replay in. [One password to connect and one for commands](https://github.com/LennysLounge/ACC-Race-Control/wiki). |

All three let programs outside of the game's window control it. We should too.

**What OBS can take**

- **A picture with a see-through background isn't safe to rely on.** OBS has [such a switch for games on Windows](https://obsproject.com/kb/game-capture-source), but its page speaks only of DirectX and OpenGL, and we use Vulkan. For [Linux](https://github.com/nowrep/obs-vkcapture) the plugin's page names none. So our graphics belong into the picture itself.
- **A page in OBS has a [see-through background](https://obsproject.com/kb/browser-source) by itself.** Graphics of others go that way.
- **Windows can be filmed on all three systems,** on [macOS](https://obsproject.com/kb/macos-screen-capture-source) from version 13 on with sound. Nobody has tried it with this game yet.

## 2. In and out

**In:** a race of the computer's drivers to watch, all cameras on any car, new cameras for television, graphics for viewers, a place for broadcasters on the server, delay, instant replays, the desk and its feed, an automatic director, sound from where the camera is, films of whole races, and a film as files for ffmpeg.

**Out:**

- **Sending the stream.** OBS does that well, and an encoder would be third-party code. The same goes for a plugin for OBS, NDI or Spout.
- **Race control:** flags, penalties, kicking, and starting a race again. It needs rules, roles and rights, so it is a plan of its own.
- **A second window** of the game, and small pictures of several cameras at once. The backend has one window and one swapchain, and the desk is a page in the browser instead.
- **Voices, chat and faces of drivers.** OBS mixes them.
- **Recording on the server.** The broadcaster's game does it.
- **Blur, depth of field and rain on the lens.**

## 3. What it is like

### Three ways to use it

| Who | How |
|---|---|
| Alone, for fun | "Watch a race" on the race page: 2 to 12 of the computer's drivers. The automatic director shows it, and any key takes over. |
| A league's evening | A second computer, or a second copy of the game, joins as broadcaster. OBS films its window. The desk is open on another screen. A commentator sees the stream, or joins too. |
| A driver who streams | OBS films the own window as today. The feed gives overlays their data. After the race, its film is there with all cameras. |

### Cameras

| Camera | |
|---|---|
| Beside the track | As now, for any car. It zooms with the car and is the usual one. |
| On the car | Cockpit, bonnet and chase, as now, on any car |
| Two cars | One lens for a fight: from behind, from ahead or from beside the track, zoomed so that both are in it |
| Helicopter | 30 to 60 m up beside the car, turning slowly |
| Fixed | At the start, the finish and the best corners. They don't turn. Set by hand in `content/tracks/falkenbruch.cameras`, which also may correct the places that are worked out. |
| Free | Flown with a gamepad, or with keys and mouse |

- **From one to another is a cut.** Only the free one glides.
- **What is seen decides how much is drawn.** Today a car more than 40 m from the camera has no cabin and no steering wheel. With a lens for 200 m it would fill the picture without them. So the limit becomes the car's size in the picture. The finest shadows now lie around the followed car alone, and have to reach the second one in a fight.

### Graphics for viewers

A set of its own beside the driver's display, in one style with it. Each has a switch, and all can be off for leagues that have their own.

| | |
|---|---|
| Tower | All cars with place, name, colour and the gap to the leader or to the car ahead. Who is fighting, off the road or out is marked. |
| Name | Below, for 6 s after a cut to another car: name, place, last and best lap |
| Fight | Two names with the gap in seconds, and whether it shrinks |
| Car | Speed, gear, pedals, tyres and lap time of the followed car |
| Times | Sectors against the best, in practice above all |
| Race | Laps to go, starting lights, best lap of the race, results |
| Map | The one of today, with names |
| REPLAY | In a corner, for as long as it isn't live |

### The desk

A page in the browser, with nothing to install: the tower, where a click puts the camera on that car, a button for each camera, the switches of the graphics, a line of time with what happened on it, and the director's switch. It also says what viewers must not see, such as a lost connection, which today would stand in the middle of the picture.

**Until it is there,** in the first part, all goes by keys and gamepad: next car, a car by its place, each camera, each graphic. What only the broadcaster must know stands small in a corner, and a switch hides it.

### Replays while it is live

- **"Again"** shows the last 10 s, or what is chosen on the line of time, from any camera at full, half or quarter speed. Then the picture goes back to live. The race goes on being recorded meanwhile.
- **What happened is marked:** passes, fights, cars that spin, leave the road, hit something or stop, best laps, the start and finishes.

### The automatic director

- **It picks a car and a camera** by what is going on: a pass that is about to happen, then a car in trouble, a fight, the lead, and who hasn't been seen for long.
- **It keeps the rules of television:** no shot under 4 s unless something happens, none over 20 s, no cut in the 2 s before a pass, and none that makes the cars suddenly go the other way in the picture.
- **In quiet moments** it shows a pass again from another place, at half speed. Never while there is a fight.
- **A person always wins.** Whatever they choose stays for 20 s, or until they hand back.
- **Until it is there,** the picture stays with the car and the camera that somebody chose. At first that is the leader, from beside the track.

These numbers, and those of the delay, are starting values for the test versions.

## 4. How it is built

### One line of time

```
server's news  ─┐                                  ┌─ picture, graphics, sound
                ├─► paths of all cars ─► moment ───┼─ feed, desk
race's thread  ─┘   and what happened     at t     └─ director, which also sees up to now
```

- **A `Moment`** is all that a frame shows: every car, the order, the clock and the phase at one time. Cameras, graphics, director and feed know only this and never where it comes from. It comes first, so that nothing is built twice. In the first part it comes straight from the session, with no delay, and in the second from the paths.
- **`t` is now less the delay,** or anywhere in a replay. All cars are read at the same `t`.
- **Memory:** about 42 kB/s for 12 cars, which is 150 MB an hour. After an hour the oldest goes, unless a film of the race is being written.
- **Between two packets** of the server lie 32 ms. A game that waits for the second one can fit the way between both, and needn't guess ahead like that of a driver. How exact that is gets measured in step 5.
- **Breaks** as in `sim/trace`: nothing is blended across a car that is put back, a new race or a lost connection.

### A place on the server

- **`Join` says whether one wants to drive or to broadcast.** The server keeps broadcasters in a list of their own, so the rules for places, phases and results don't change for drivers. In the code they are casters, since `Observer` and `Seat` are other things already.
- **The news has room.** It goes out in 16 turns of 2 ms, of which the 12 places use 12. So up to four broadcasters fit without another change. Each packet has 1,091 of the allowed 1,200 bytes with 12 cars, and that is 34 kB/s for each broadcaster.
- **They learn nothing that drivers don't,** since each driver already gets all cars. The table says how many watch.
- **The board gets sector times** of the last, the best and the present lap, so that the graphics show the server's times and not ones that were worked out again.
- **`server.txt`** gets `most_casters`, 0 to 4 and usually 2, and `caster_code`, usually none. They count apart from `most_players` and `most_per_address`.
- **Without a code, strangers can take both places,** so [SERVER.md](SERVER.md) tells leagues to set one. It goes over the net readable, like everything else. It keeps strangers out, but not somebody who listens in on the line.

| Case | Result |
|---|---|
| All drivers leave | The server rests as today. Broadcasters don't keep it awake. They get a sign of life each second, and the picture waits at the start line. |
| A broadcaster sends inputs, readiness or a setup | Ignored, and counted as strange |
| All of their places are taken, or the code is wrong | Refused, with a reason. Too many wrong codes from one household have to wait, as with joining today. |
| Silent for 5 s | The place is free |
| The server starts again, or has another version | As for drivers |
| One wants to drive after all | They leave and join as a driver |

### Special cases in the picture

| Case | Result |
|---|---|
| The followed car leaves, or is out | The next one in the order after 3 s. In a fight for two, the one that is left. |
| The connection breaks | Nothing shows until the delay is used up. Then the picture stands, and the desk says why. In the first part, which has no delay, the cars fade out after 300 ms as for drivers. |
| The delay is changed | A cut to the new time |
| A race ends or begins during a replay | The replay ends as chosen, then it is live |
| A replay reaches back into the race before | It ends at the break |
| Desk and keys at the same moment | The last one counts |
| A camera of the file isn't there any more, or stands in a wall | The usual one beside the track, and the game's log names the line in the file |
| Two broadcasters | Independent of each other |

### The desk and the feed

- **Plain HTTP, written by ourselves,** in the way that `net` is: a package that turns bytes into answers and knows no socket, and the sockets in `net/link`. A page keeps itself up to date with one long answer, which every browser can read without a library. A WebSocket would need more code and gives nothing more here.
- **Out:** the state 10 times a second as JSON, and what happens at once. **In:** car, camera, replay, graphics, director and delay. Never driving, settings, files or quitting.
- **It never holds up a frame:** a thread of its own, copies instead of locks, and who reads too slowly is dropped.

**It is a new way in, so it is closed at first:**

| Danger | Answer |
|---|---|
| Somebody on the net | Off unless switched on, and then only for this computer. A second switch opens it to the home network, and then it needs a code that the game shows. |
| A page on the internet that sends orders to this computer through the owner's browser | Only requests for our own address and from our own page count, and orders need a secret from that page |
| Names with signs that mean something in a page, such as `<` | The desk writes them as text only. The checks have such a driver. |
| Damaged or endless requests | Limits for size, time and number, and the same trial by millions of damaged ones as for `net/wire` |

The desk's page is HTML and JavaScript of our own, without libraries. It is the first code in the game that isn't Rattle, C or a shader.

### Sound

Loudness, dulling and the change of pitch as a car passes go by the camera, and the picture's sides are heard left and right. That needs stereo in the backend. Six engines instead of three are heard. On board, it stays as now.

### Films

- **A film of a race** has the paths of all cars, the order, the names and what happened. Five laps with 12 cars are about 24 MB. It survives changes of the physics, as laps do. The last 10 are kept.
- **It opens in the page for laps,** which learns to show many cars, with all cameras, graphics and the director. Cuts that somebody made can be kept beside it.
- **For ffmpeg,** a film is written frame by frame as today with `--film`, and its sound as a WAV file. It takes as long as it takes, so no frame is ever missing.

### Packages

| Package | What | May use |
|---|---|---|
| `game/moment`, new | `Moment`, gaps between any two cars (moved from `game/src`), what happened | `types`, `sim/math` |
| `game/timeline`, new | Paths of all cars, delay, replays, the film's file | `sim/trace`, `game/moment` |
| `game/caption`, new | Graphics for viewers, from a `Story` that `game/src/captions.rs` tells | `game/canvas`, `types`, `sim/math` |
| `game/director`, new | From moments to a car and a camera. No clock and no random numbers, so that the same race gives the same cuts. | `game/moment` |
| `game/feed`, new | Requests and answers as bytes, and the desk's page | `game/moment` |
| `game/view` | Cameras that don't hang on one car, details by size in the picture | as now |
| `game/session` | Races without a person, samples of all cars, joining as broadcaster | as now |
| `net/wire`, `net/host`, `net/guest`, `net/link`, `server` | The place, sector times, a socket for the feed | as now |
| `game/audio`, `backend` | The camera as ear, stereo | as now |

`tools/check_packages.py` needs rules for these five. Their names in the table may still change.

## 5. Steps

Each step ends with `tools/macos/check` and a test version of its own. "Size" compares them with each other.

### First part

| Step | Work | Size | Done when |
|---|---|---|---|
| 1. **Watch a race** | `Moment`. "Watch a race" with the computer's drivers. All of today's cameras on any car, also while watching on a server. Two cars, helicopter, fixed and free. | Large | Every camera shows its car all round the track, and both in a fight. A car that fills the picture has its cabin and its shadow. Pictures of 12 cars from each camera, and none takes the graphics card longer than the 7.1 ms that an M1 Pro needs for twelve cars close together today, at 1920x1080 and medium quality. **First test version, also tried with OBS.** |
| 2. **Graphics** | `game/caption`, on keys. All but REPLAY. Sector times on a server follow with step 3. | Medium | Tests as for the display: nothing overlaps in any window size, and gaps equal the race's. Pictures of each. Text can be read in a stream of 1280 by 720. |
| 3. **The place on the server** | `net`, `server`, `docs/SERVER.md` | Medium | Every row of the tables with a real server and players on a made-up net, hostile ones too. Twelve scripted drivers and four broadcasters over real UDP, and the drivers' numbers are as before. |
| 4. **Review** | An agent that hasn't worked on it plants bugs, above all in what strangers can send to a server | Small | The checks notice each of them |

**Then a release,** with the owner's go-ahead, and the server with it, since game and server have to match. A league can broadcast by hand from there. **The second part waits until the owner has looked at the first one,** best after a real evening with it.

### Second part, not begun without the owner

| Step | Work | Size | Done when |
|---|---|---|---|
| 5. **Delay and replays** | `game/timeline` | Large | Each moment equals the server's states within 1 cm at 150 ms and 2% lost. 3 s without a packet don't show with 5 s of delay. An hour with 12 cars stays within 200 MB. |
| 6. **Desk and feed** | `game/feed`, `net/link`, `docs/FEED.md` | Medium | Every order works from the desk. Millions of damaged requests, a page from elsewhere, a slow reader and the driver called `<b>` do no harm. Frame times are as without it. |
| 7. **Automatic director** | `game/director`, with a tool in the way of `simlab` | Medium | Over 50 races of the computer's drivers: 9 of 10 passes are in the picture with 5 s of delay, no rule is broken, and each car is shown at least once in 5 laps. The owner likes to watch a race that it directs. |
| 8. **Sound from the camera** | `game/audio`, `backend` | Small | A car that passes goes from left to right and drops in pitch by what its speed says. On board it sounds as before. |
| 9. **Films** | The file, the page, writing for ffmpeg | Medium | A film plays after the physics has changed. Damaged files never panic. Picture and sound are together at the end of an hour. |
| 10. **Review** | As in step 4, above all of the feed | Small | The checks notice each of them |

- **Order:** 1 comes first, then 2 and 3 side by side. In the second part 5 comes first, then 6, 7 and 9. Step 8 needs only step 1.
- **After step 6** it is good for a whole evening. **After step 7** nobody has to direct.
- **Step 1 needs nobody else and no server,** so the owner can judge it alone.
- **Needs the Linux PC,** where it was done for steps 1 and 2 on 2026-12-26: `ci.sh` and the proofs, here for `game/moment` and `game/caption` besides the changed packages, and in the second part for three more.

## 6. Risks

| Risk | What helps |
|---|---|
| Twelve cars with all details in a long lens are slow | Measured in step 1. Then a simpler model of the car, which M4 has in reserve. |
| Trackside cameras look into trees, stands or each other's cars | Pictures from every place in step 1. The file by hand corrects single ones. |
| OBS can't film the window on some system | Tried at step 1, before anything else rests on it. The second way is to film the whole screen. |
| The computer's drivers pass and fight in another way than people, so the director learns the wrong things | Its limits come from their races, but the owner judges it on a server with people |
| The feed gives a driver on a server more than the screen shows | It gives no more than that player's game already has, and never another driver's setup |
| It grows without end | The owner looks again after the first part. What isn't in section 2 goes to [IDEAS.md](IDEAS.md). |

## 7. Decisions

By the owner, on 2026-12-26:

| | Decided | Not taken |
|---|---|---|
| 1. How far to go at first | Steps 1 to 3 with their review, then look again | All of it at once, or only step 1 |
| 2. The desk | A page in the browser. It also works on a tablet, and the feed comes with it. | A second window of the game: a large change in the backend, and no feed |
| 3. Broadcasters on a server | Two places unless `server.txt` says otherwise, without a code unless the server's owner sets one | None unless the server's owner allows them |

Taken from the plan's own reasons, unless the owner says otherwise: the delay is 5 s at first and can be 0 to 60 s, the automatic director is on when one watches a race alone and off on a server, and race control isn't part of this.

None are open for the first part.

## 8. What step 1 showed

Built on 2026-12-26 on a Mac.

- **All cameras are there,** on a race of the computer's drivers and while watching on a server. A test drives two cars round the Falkenbruchring and sees each of them whole from every camera that follows cars, and both from those for two. It leaves out cockpit, bonnet and the free camera. Another test sees to the ten fixed cameras.
- **The time for the graphics card isn't settled.** The Mac was busy whenever it was measured, and "pack", the twelve close cars of today, took 7.9 to 10.0 ms in place of 7.1. The new cameras took from 8% less than "pack" to 16% more in the same runs. So some may lie a little over the limit. `--measure` has them by name, and a quiet Mac has to tell.
- **Seen on the way:** on the long straight, the camera beside the track is so far away that the haze makes the cars pale.
- **Still to do:** filming the window with OBS, by the owner. Done on 2026-12-26: `ci.sh` and the proofs, for `game/moment`, `game/session`, `game/view`, `game/hud` and `game/scenery`.

## 9. What step 2 showed

Built on 2026-12-26 on a Mac.

- **All graphics are there but REPLAY,** and take the place of the driver's display for whoever watches. `F1` to `F8` switch each one, `G` changes the gaps between "to the leader" and "to the car ahead", and `I` hides first what only the one at the keys needs and then everything. The page "Graphics" in the pause has the same switches, for a gamepad and for keyboards whose F keys do something else. The choice lasts until the game ends.
- **Tests:** in seven sizes of windows, no graphic covers another one, with twelve cars and the longest names, before, during and after a race. The gaps are within 2 ms of the times between cars that drive at a known distance. Numbers and names as a hostile server might send them do no harm.
- **Held still to be read:** gaps change twice a second, and "off" stays for 1.5 s. A fight begins below 1.5 s between two neighbours in the order and ends above 2.5 s.
- **Results:** at the end of a race on this computer, the page with the results opens as before and covers the picture. The results for viewers appear on a server, where nothing opens.
- **Text can be read** at 1280 by 720 after compression to 3 Mbit/s with x264, down to the sector times. That was one picture that moved a little, and no real stream.
- **Seen on the way:** a post of the scenery at the start line stands in front of the cars for the camera beside the track. The file with the cameras can correct that.
- **Done on 2026-12-26:** `ci.sh` and the proofs, for `game/caption`, `game/canvas`, `game/moment`, `game/session` and `game/hud`.

## 10. What step 3 showed

Built on 2026-12-26 on the Linux PC. `net/wire`, `net/host`, `net/guest`, `server`, `game/session` and the game are proved there as before.

- **A broadcaster joins** on the page "Broadcast a race", under "Multiplayer" and "Other servers", or with `--broadcast` and `--code`, has no car, and sees everybody's, in practice too. All cameras, graphics and keys of steps 1 and 2 work. While nobody drives, the picture waits at the start line.
- **Every row of the table** in section 4 has a test on a made-up net. The drivers' cars are the same to the last bit with four broadcasters and without, and none of their inputs comes later.
- **The times are the server's:** the board says in which tick a lap began, so the running time needs no packets of its own. It also has the sectors of the present, the last and the best lap. A test compares them with the server's clock in every tick of a race.
- **The code is hidden** in the game's window, since OBS films that, and it is neither saved nor written to a log.
- **What only the broadcaster has to know** stands in the corner that `I` hides: that the connection is lost, or that nobody is there.
- **Seen on the way:** in a server's practice, one sees the best of a car's sectors from before one came only as far as they belong to its best lap.

**The review** (step 4) was made on the same day by an agent that hadn't worked on it. It found no way for a stranger to stop the server, to fill its memory, or to push out a driver or a broadcaster. It found three small faults, which are mended and have tests:

- On a slow line, the game repeated a wrong code until the answer came, and each repeat counted as another wrong one.
- If the last driver went silent at the wrong moment, their car stayed in the broadcaster's picture while the server rested.
- After a server had rested, the sectors of the next practice were compared with those of people who had left.

It also planted 22 bugs, and 14 of them went unnoticed. Each of these was planted again later, and a test notices it now.

**What stays as it is:** somebody behind the same internet address can keep a new broadcaster out by sending wrong codes all the time. And with `--code`, other programs on the same computer can read the code, which the page "Broadcast a race" avoids.

**What it costs the server:** 12 scripted drivers for a minute, twice, on the Linux PC. The server from before, the new one and the new one with 4 broadcasters ran at the same time, so that other work on the PC hit all three alike.

| Server | Processor time in a minute | Longest at once | Inputs too late |
|---|---|---|---|
| Before | 4.9 to 5.0 s | 3.9 ms | 0 |
| New, nobody broadcasts | 4.8 to 5.0 s | 1.8 ms | 0 |
| New, 4 broadcast | 5.0 to 5.3 s | 1.1 ms | 0 |

Each broadcaster gets 34 kB/s and sends 0.22 kB/s. While all were on the track, each broadcaster had every car all the time.

## 11. How to go on

- **Steps 3 and 4 wait for a release.** The game and the server have to be released together, since the packets have changed. Each release and each change to a server needs the owner's go-ahead.
- **The second part,** steps 5 to 10, waits until the owner has agreed to it, best after a real evening with the first one.
- **Viewers see no mirror,** since the graphics are in its place.
- **Still owed:** filming the window with OBS, by the owner, and the times of the graphics card on a quiet Mac, both from section 8.
