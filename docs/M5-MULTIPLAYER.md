# M5: multiplayer

Status: approved by the owner on 2026-12-24. Steps 1 to 8 are built, and section 9 says what each showed and what is still open. Everything was compiled and tested only with stock Rust on a Mac, and since 2026-12-26 it is also proved and tested on Linux. Section 10 lists what is still open. Nobody but programs has played it yet.

## Overview

Up to 12 people drive on one track over the internet. Anybody can run the server: one program without a window that needs one open UDP port. Players give its address and a name. There are no accounts and no passwords. The owner will run one of their own.

1. **The server decides everything that counts.** It drives all cars from what the players do, and only the server knows laps, places and faults.
2. **Your own car answers at once.** The game doesn't wait for the server. While your inputs arrive in time and nobody is near, the server gets the same car to the last bit, so nothing is ever corrected.
3. **Other cars are shown where they are now, not where they were.** The server sends about 80 bytes for each car, 31 times a second, and the game carries them on with the real physics. In recorded drives, 99% were within 1 cm after 100 ms.
4. **Driving together comes first, racing second.** The first test version has no contact and needs nothing from M4, so both milestones are built at the same time. The second one has contact and races, which come from M4.

**Two assumptions:**

- **The owner's first server is built without proofs,** by stock Rust on the Mac, since the owner can't reach the Linux PC for now. Rust's own checks still hold. The verdict and `ci.sh` are owed, as in M4.
- **Game and server have to be the same version,** to the commit. So the server is updated along with the game.

## 1. Where things stand

Read in the code at d288238, and on branch `m4-plan` at 472b51c.

| | Now |
|---|---|
| Simulation | `sim::step` is a pure function of state, input, car and road. `ci.sh` compares its bits between Rattle, stock Rust and Windows, and `tools/macos/check` does so on a Mac. |
| Bytes | `sim/codec` is proved to read any bytes without panicking. `sim/replay` turns a whole `State` into about 660 bytes and back. |
| Input | The steering filter and the automatic gearbox need the car's speed and have a memory. They run on the car's thread and give one `ControlInput` a tick. |
| Session | One car on one thread. The lap clock, the last safe place and the count of faults are kept beside `State`, not in it. |
| Several cars, races | M4 is at its step 3, contact and tow. Its step 4, the race itself, isn't begun. |
| Typing | None. The backend reports keys by their place on the keyboard, and the font has only ASCII and umlauts. |
| Sockets | Rattle's library has UDP and name lookup, at the commit that we use. Only an `#[unconfined]` function may use a socket. Spike S2 built one with a proof. |

**Measured** with scratch programs on an Apple M1 Pro with stock Rust, while other work ran, from two drives of 209 and 292 s that were recorded in the game.

How far a car is from its true place if one goes on with its last known input, in 99% of about 13,000 starting points above 5 m/s:

| After | Exact state | **About 80 bytes, as planned** | Worst with these | An arc instead of physics | A straight line |
|---|---|---|---|---|---|
| 50 ms | 0.1 cm | **0.2 cm** | 0.6 cm | 3 to 8 cm | 2 cm |
| 100 ms | 0.7 cm | **1.0 cm** | 2.6 cm | 10 to 33 cm | 7 cm |
| 150 ms | 2.4 cm | **2.5 cm** | 6.3 cm | 23 to 77 cm | 15 cm |
| 200 ms | 5.5 cm | **5.2 cm** | 11 cm | | 26 cm |
| 250 ms | | **9.1 cm** | 21 cm | | |

| Other numbers | |
|---|---|
| A car's inputs, steering in 16 bits and pedals in 12, in blocks of 16 ticks | About 20 bytes a block, 46 at worst |
| One step of a car | 2.3 to 2.6 µs |
| 12 cars over 100 ticks | 2.8 ms in the median, 8 ms in 99% |

These drivers were alone. People who fight for a corner steer more abruptly, and cars that touch are harder to predict. Steps 1 and 6 and the test versions have to show how much that matters.

## 2. In and out

**In:** a server program for Linux and Windows, 1 to 12 players, joining and leaving at any time, free practice with lap times, races with grid, lights, places and results, contact and tow, own setups, coming back into a race, names, and a list of the last servers. Since 2026-12-26 also the computer's drivers on the places in a race that nobody has, see [below](#the-computers-drivers).

**Out:** accounts, passwords and encryption, a public list of servers, chat, a server started from the game's menu, kicking and banning, recordings by the server, saved ghosts and best laps from online drives, more than one race on a server, and cars or tracks that players bring along.

## 3. How it works

### Who knows what

| | Works it out | How the game gets it |
|---|---|---|
| Own car | Both. The game drives it at once, and the server's result counts. | A hash each time, and the exact state when it's needed |
| Other cars | The server | About 80 bytes for each, carried on by the game |
| Laps, faults, putting back, phases, places | The server alone | As results: "lap 3 began at tick 48,210", "you are 4th" |

So a game that joins needs no history: the next packets show it everything. A lost packet needs no repair either, since the next one replaces it.

### Packets

UDP, with at most 1200 bytes in a packet, since larger ones get lost on some connections.

| | From the player | From the server |
|---|---|---|
| How often | 62 a second | 31 a second |
| Has | The newest block of 16 ticks and the two before it, the car's epoch, and which version of the board has arrived | The tick, the compact state and last input of up to 11 other cars, the hash of the player's own car, how early the inputs came, and when the present lap began |
| Sometimes | A wish for the exact state, to be put back, or for another setup | The exact state (660 bytes) in a packet of its own. The board, if the player hasn't the latest. |
| Rate with 12 cars, estimated | About 8 kB/s | About 33 kB/s, and up to 55 with the exact state each time |

- **The compact state** has position (2 mm), velocity (4 mm/s), orientation, turn rate, wheel travel, wheel spin, tyre slip, wear and temperature, engine speed, gear and shift, and the last input. The memory of the driving aids is left out, which cost less than 1 cm at 150 ms.
- **The board** has what changes rarely: names, liveries, setups, lap and sector times, phase, results. For the lap that somebody is on it says when that began, so it needn't change while the time runs. It has a version number, the latest one counts, and it is repeated until the player confirms it. A large one goes in several packets.
- **The server sends the exact state without being asked** if an input came too late, after putting back, or if another car is within 50 m, since tow and contact then depend on both.
- **A full server sends 3 to 5 Mbit/s.** Every rented server manages that, and many home connections. [IDEAS.md](IDEAS.md#24-players-on-a-server) has what 24 players would take, and how many servers fit on one machine.

### Own car

- **Each input is made once.** Filter and gearbox give a `ControlInput`, the game rounds it to what is sent, uses that number itself and keeps it by its tick. If the car has to be worked out again, the kept inputs are used and never made anew.
- **A correction:** the hash of a tick doesn't fit, so the game asks for the exact state, sets it, and drives on from there with its kept inputs up to now.
- **In the picture** a correction takes 200 ms, by a decaying offset. Beyond 3 m the car jumps. `Observer`, which turns the wheels, runs once for each tick that is shown.
- **Being put back** gives the car a new epoch and always jumps. The server ignores inputs of an old epoch, and until the first one of the new epoch the car is hands off. The game does the same when it works that out again. Filter and gearbox start afresh, as in `Runner::begin` today.
- **Hands off** means steering and pedals at zero, while the counts of shifts and the settings of the aids stay as they were. `ControlInput::NONE` would shift gears.

### Time

- **The game's clock runs ahead of the server's,** by the way there plus 16 ms for the block, 16 ms for one lost packet, and the measured jitter. The server says how early inputs came, and the clock runs up to 1% faster or slower until that fits. A larger difference is made up by a jump forward, never back. If the clock is far ahead, it runs up to 90% slower instead. Of the packets, the latest tenth doesn't count, so one that stalled doesn't push the clock ahead.
- **The ping** on the display needs nothing more in the packets. The server says which block it means and how many ticks before its turn that came, so the game knows when the block was there by the server's clock, and by the same clock when the news left. What is left of the time between sending the block and hearing of it is the way there and back, to about 2 ms. `net/guest/src/all/ping.rs` shows the middle one of the last two seconds. Of two blocks the server tells of the later one, so on a connection with much jitter it is a few ms more. Casters send no blocks and so have none.
- **Others are carried on** by the way there and back plus 45 to 85 ms. At 50 ms there and back that is up to 135 ms, and at 150 ms up to 235.
- **An input that isn't there in time:** the server never waits. The car keeps its last one, and after 250 ms it is hands off.
- **If nothing arrives for 300 ms,** the other cars fade out, since nobody knows where they are.
- **If the server's computer stalls,** it first reads what has arrived and then catches up. After more than 1 s its clock starts afresh from there, and the games follow.
- **Online the game catches up missed ticks too,** instead of dropping them as it does alone.

**Threads.** The car's thread does the network too, and carries the others on, up to six steps of them in one turn. So nothing has to be handed over between threads, and a second one wasn't needed. Only the lookup of the server's name has a thread of its own, since it can take seconds.

### Joining

| Step | |
|---|---|
| 1. Hello | The game sends its version. The packet is filled up to 1200 bytes, and shorter ones are ignored, so the server never sends more than it got. |
| 2. Proof of address | The server answers with a number made from the address, the time and a secret key, valid for 10 s, and keeps nothing. So made-up addresses can't fill it, and it can't be used to flood others. |
| 3. Join | The game sends that number, the name, the wanted livery and the setup's eight values, or in place of these two the code of whoever broadcasts |
| 4. Accepted | It gets a place and a random 64-bit connection number, which is in every packet from then on |

- **Versions:** the first bytes of a hello never change their layout. If the versions differ, the player sees both: "This server has version X, and your game has Y."
- **The setup is eight numbers and never a car file.** `Garage::fit` brings them within the limits, so nobody can bring a faster car.
- **Names** have 1 to 16 printable ASCII characters. A second "Anna" becomes "Anna 2", within the 16.

### States

**The connection, in the game:**

| State | Becomes |
|---|---|
| Offline | Asking, once the player chooses a server |
| Asking: looks the name up, says hello, joins | Online, or Offline with a reason: no such address, no answer within 5 s, server full, other version |
| Online | Lost after 2 s without a packet. Offline if the player leaves. |
| Lost: the car is hands off, and a notice says so | Online if packets come again. After 5 s, or at once if the server doesn't know the connection number, it asks anew, for up to 60 s. Then Offline. |

The player can cancel in every state. The server says no goodbye when it ends, since stock Rust can't catch a stop signal, so its end looks like a lost connection. After a restart the games come back by themselves.

**A player's place, on the server:**

| State | Becomes |
|---|---|
| Free | Accepted, with a valid proof of address |
| Accepted: a place and no car yet | Present with the first input, or Watching if a race is on. Free after 5 s without a packet. |
| Present | Free if they leave. After 5 s without a packet, Free in practice and Away in a race. |
| Away, in races only: the car is off the road, and place, laps and progress are kept | Present with the right connection number. Free after 60 s, and then out of the race. |
| Watching: sees another car | Present when the next practice begins. Free as above. |

An Away place counts as taken. If a player comes back while the old connection still counts, the right number takes the old place over.

**The server's phases:**

| Phase | What happens | Becomes |
|---|---|---|
| Empty | No tick runs, so it takes hardly any computing time | Practice, with the first player |
| Practice | Everybody drives as they like, and a table shows the best laps | Qualifying if the server has one, or else Countdown, once two are present, or one with `opponents`, and either the time is up or all have pressed "Ready" |
| Qualifying | Everybody begins at the start without a lap. All cars are see-through and give no tow, and setups are fixed. | Countdown, once all have pressed "Ready" again, or the time is up and all valid laps that had begun by then are over, at most 3 minutes later. Practice, if fewer than two are left. |
| Countdown | 10 s. Setups are fixed. Whoever joins now still gets a place on the grid. | Race. Practice, if fewer than two are left. |
| Race | As in M4: lights, racing, over. Whoever joins now watches. | Results, once all are finished or out, 60 s after the first has finished, or at the latest after 5 minutes for each lap |
| Results | 30 s | Practice |

- **Without a Present or Away player,** each phase becomes Empty. If only one is left during a race, that one drives on to the end.
- **If all are Away,** the race goes on until their 60 s are over.
- **With one player whose time is up,** practice goes on, and qualifying or the countdown begins when a second one comes.
- **With `practice_minutes = 0`** there are no races, also if all are ready.
- **With qualifying,** laps that end in the countdown, or begin after the time is up, count for nothing.
- **"Ready" is for one phase.** The server takes it only from a game that has the board of the present phase. Otherwise a late packet from practice would end qualifying at once.
- **Who falls silent in qualifying or the countdown** loses the place as in practice. But the server keeps their best lap and setup until the race begins, for whoever comes back with the old connection number. For a minute they also count as present, so that a race of two doesn't fall back to practice at once. The countdown then waits for them.
- **All these times count in ticks,** except those of a silent connection, which go by the clock.

**Within a tick** the order is: leave, join, setup, put back, each by the number of the place. Then come the inputs, the step, and the change of phase.

### Broadcasters

They see the race and never drive. In the code they are casters, and [BROADCASTING.md](BROADCASTING.md) has their rules. The server keeps them in a list of their own, so nothing of the above changes with them, and the drivers' cars are the same to the last bit.

- **They send** 16 times a second which version of the board they have, and get the same news as a player at the same rate, in turns 24 to 30 of the 32 ms. While the server rests, that is one packet a second.
- **They are forgotten** after 5 s without a packet, or when they leave.
- **Everything else that comes from them** is ignored and counted as strange.
- **Wrong codes:** five from one household in 10 s, and then none from there is looked at until the 10 s are over.

### The computer's drivers

Asked for by the owner on 2026-12-26, for evenings with too few people. They are off unless `server.txt` says `opponents = yes`.

- **They exist from the start of a race to the end of its results.** `Host::begin_race` gives them places until there are `most_players`, whoever has just joined included. They stand behind the people on the grid.
- **They are those of M4,** by `racecraft::Contest`, which the server steps instead of a bare `race::Race`. A server without them uses the race alone and needs no practised line, so any track will do. With them, `NAME.line` has to be beside `NAME.track`.
- **Nothing is new in the packets.** To a game they are players with a name, "Computer 1" and so on, whose cars and last inputs arrive as those of others do.
- **They keep nobody out.** They don't count as players. If no place is free, the last of them in the race is out, and the new player watches from its place.
- **A race waits only for people,** as in M4, and without people it ends at once.
- **Their cars leave the road when the results are shown,** since `sim/racecraft` drives only in a race. The table still has them, and one that hadn't finished stands there with how far it was behind.

### What differs from driving alone

- **There is no pause.** The menu opens over the running game, and the car is hands off meanwhile. Lost focus or a lost gamepad does the same.
- **Being put back** is a wish to the server and takes the way there and back. In practice, the car is then see-through and without contact until it is clear of all others. In a race, M4's rules hold.
- **The setup** can be changed in practice only, and puts the car back at the start. A wish outside of practice waits for the next one.
- **A steering wheel** pushes only while the player's own car drives and the server is heard.
- **F5 is refused.** The car is the server's.
- **Nothing is kept on the player's PC,** neither best laps nor ghosts. The files of the local time trial are the same bytes after an online drive.

### Safety without accounts

Whoever knows the address can join. So the server trusts nothing that arrives:

- **Players send inputs and wishes only.** Nobody can claim a place, a speed or a lap time. A program can drive in a person's stead, and that can't be prevented.
- **Any bytes are fine.** Bad packets are counted and dropped. Ticks, counts and lengths are checked before anything is calculated with them.
- **Everything has a limit:** 200 packets a second for each player, places for each address (an IPv6 one counts by its first 64 bits), twice as many entries in ten seconds, and memory that is reserved at the start.
- **Strangers get 50 answers a second for each household and kind of packet, and 5000 for all.** So one that floods the server keeps nobody else out. Only packets with the right connection number count towards a player's own limit, since anybody can write a player's address on a packet.
- **What isn't prevented:** a flood that fills the line, one from very many addresses, and a player who has many IPv6 households of their own. That takes accounts or the host's own protection.
- **The log can't be flooded,** since dropped packets are counted for each minute and not listed.
- **The game doesn't trust the server either.** It refuses states out of bounds, so a bad server can't crash it.
- **Nothing is encrypted.** Names and inputs can be read on the way. The log has names and addresses, and the README says so.
- **A large flood** can still take a small server down. Guarding against that is the host's job.

**These tests pass before a port is opened on the owner's server:** damaged packets by the million; well-formed ones with wild ticks, repeated and in any order; and an hour of flooding while 12 scripted players drive.

## 4. Running a server

```
trailbrake-server                    reads server.txt beside it
trailbrake-server --port 47800       the same on another port
trailbrake-server --settings FILE    another file than server.txt
trailbrake-server --content FOLDER   another folder with the car and the track
trailbrake-server --check            reads everything, drives for a second, and ends
trailbrake-server --probe ADDRESS    asks a running server for its version and number of players
```

`server.txt` is in our own text format, with a comment above each line:

| Entry | Default |
|---|---|
| `name` | "Trailbrake server" |
| `port` | 47800, on IPv4 and IPv6. If it is taken, the server says so and ends. |
| `most_players` | 12 |
| `most_per_address` | 4, so that a household can play together |
| `most_casters` | 2, from 0 to 4. They count apart from the players. |
| `caster_code` | None. With one, only who knows it can broadcast. |
| `practice_minutes` | 10, and 0 is practice without end |
| `qualifying_minutes` | 0, which is none. The best laps of practice set the grid then. |
| `race_laps` | 5 |
| `contact` | yes. With no, cars pass through each other and give no tow. |
| `opponents` | no. With yes, the computer's drivers fill the grid up to `most_players`, and one player is enough for a race. |
| `strength` | 70, from 0 to 100, as in a race alone |
| `track` | `falkenbruch.track` |

- **At home,** the router has to pass the UDP port on. Some connections have no IPv4 address of their own, and then only IPv6 or a rented server helps. [SERVER.md](SERVER.md), which is also the README of the download, explains both.
- **The log** goes to the standard output: who joined and left, laps, results, the longest tick, and counts of dropped packets.
- **It comes with each release** as a download of its own on itch.io.

**In the game,** the start screen has "Multiplayer", with the official servers and a field for a name. "Other servers" there has the field for an address, the servers of players and the last eight. `--join ADDRESS` and `--player NAME` do the same from outside, and `--broadcast` with `--code CODE` joins as a broadcaster. `--name` is the window's title.

### The owner's server

The owner's server will run on a rented Linux server. What is known about it isn't in this repository, which is public.

- **It is a service of systemd** under a user of its own without rights, with limits for memory, processor and log, and for how often it restarts. So it can't harm anything else on the machine.
- **Since 2027-01-01 the official servers are an exception** to what follows: they are at `trailbrake.gg` and in the game's list, see [ONLINE.md](ONLINE.md). The owner decided so.
- **Its address is never built into the game or the server program,** nor written in this repository: no default address, no entry in the list of servers, no fallback. Players type an address or give it to `--join`, and `tools/server/deploy` gets it from the environment. IPv4 and IPv6 both have to work once the port is open.
- **The build:** stock Rust on the Mac makes one static program for Linux, for any x86-64 processor. **Not for AVX2:** that build drove wrongly in a container on the Mac, and nobody knows yet whether the compiler or Apple's emulation is to blame. So `--check` also compares the simulation's hashes on the machine that it runs on. Once the Linux PC is back, Rattle's build takes its place.
- **`tools/server/deploy`** uses a login that can only write this one folder and restart `trailbrake.target`, which is our servers and their list, which `tools/server/first-time` makes. It says how many players are there, copies program and content as a new folder, runs `--check` there, switches over, restarts and probes from outside. `server.txt` stays as it is there. If the probe fails, it switches back by itself. `--back` does so by hand.
- **The owner's go-ahead is needed** for the first installation, for opening the port, and for each deployment. `AGENTS.md` gets that rule.

## 5. Steps

| | Package | Delivers | Needs | Check |
|---|---|---|---|---|
| 1. Experiment | `simlab/net` | Server and players in one program with a made-up network and recorded drives. Also a small UDP program with both kinds of addresses and name lookup, and the build for Linux. With the owner's go-ahead, it answers from the owner's server for an evening. | Nothing | The limits below. **If one fails, stop and tell the owner.** |
| 2. Other cars, built by M4 | `game/session`, `game/view` | More than one car in `Reading` and in the picture, tried with cars from a recording. A session can be local, a race or online. | Nothing | `tools/looks` unchanged for the player's car |
| 3. Protocol | `net/wire`, `net/host`, `net/guest`, `sim/fields` | Packets, and both sides as plain state machines that get bytes and the time | 1 | Every row of the tables in section 3, also two at once. The hostile tests. |
| 4. Server | `net/link`, `server`, `tools/server` | The program with sockets, `server.txt` and log, practice only. Then it goes to the owner's server. | 3 | 12 scripted players over real UDP for 30 minutes, first on one PC and then against that one |
| 5. Online in the game | `game/session`, `game/hud`, `game/src` | `--join` and `--player`, names above the cars, the table of laps, notices. Cars pass through each other and fade when they are close. | 2, 4 | **First test version:** two PCs over the internet, on the owner's server |
| 6. Contact as an experiment | `simlab/net` | Two and more cars that touch, over the made-up network | 1, M4's step 3 | The limits for contact below |
| 7. Typing | `types`, `backend`, `game/menu` | Typed and pasted text, a text field, the "Multiplayer" page | 5 | Script and pictures, as for other items |
| 8. Races online | `net`, `server`, `game` | Contact and tow, all phases, watching, coming back, places and gaps | 5, 6, M4's step 4, and display and colours of its step 7 | **Second test version:** a race of at least four people |
| 9. Review | all | An agent that hasn't worked on it plants bugs and attacks a server | 8 | Every planted bug is noticed, and no attack ends the server |
| 10. Release | `tools/release`, `tools/windows`, docs | Downloads of the server, README, `NEWS.md` | 9 | Somebody who hasn't worked on it sets up a server with the README alone |

Steps 1 and 2 can start at once and beside each other. Step 6 starts as soon as M4 has contact, also before the first test version.

**Step 1 has to show,** at 20, 50, 100 and 150 ms there and back, with 20 ms of jitter and 2% of packets lost, each by itself. Bursts of loss are tried separately. The recorded steering is also tried with noise added.

| | Limit |
|---|---|
| Own car, while all inputs arrive in time | Not one bit of correction |
| Inputs that arrive too late | At most 1 in 1000 ticks, and none without jitter and loss |
| Other cars at 50 ms, against where they turn out to be | 99% within 5 cm |
| The same at 150 ms | 99% within 20 cm |
| A gap of 500 ms in the connection | Everything fits again within 1 s |
| Work of the second thread, 12 cars at 100 ms | At most a quarter of a core on the Mac. In step 5, at most half a core on a tester's Windows PC. |
| Data for 12 cars | At most 12 kB/s from a player and 60 kB/s to one |
| Hashes of the server's build for Linux | The same as on the Mac |

**Step 6 has to show,** as a first proposal: two cars lean on each other through a bend at 50 ms, and neither player's own car is drawn more than 10 cm from where the server has it. After a blow of 3 m/s it is at most 30 cm, and gone within 200 ms. **If that fails, there is no contact online,** and races go on without it. Softer blows would be other physics than alone.

**What step 1 showed,** by `simlab/net/trials.sh` on the Mac: 48 drives with 12 cars, by the AI driver with calm and with restless hands, and from three recordings. All limits are met. The worst of the three kinds, with 20 ms of jitter and 2% lost:

| There and back | Player ahead of the server | Others carried on, median | Others off by, 99% | Worst | As drawn, 99% |
|---|---|---|---|---|---|
| 20 ms | 63 ms | 99 ms | 1.2 cm | 5 cm | 2.2 cm |
| 50 ms | 77 ms | 129 ms | 2.4 cm | 7 cm | 3.2 cm |
| 100 ms | 102 ms | 179 ms | 5.4 cm | 11 cm | 6.1 cm |
| 150 ms | 126 ms | 229 ms | 9.9 cm | 20 cm | 10.8 cm |

- **The own car** wasn't corrected once while all inputs arrived in time. With 2% lost, 0.11 of 1000 inputs came too late.
- **If all packets of 60 ms are lost** about every 5 s, 8 to 9 of 1000 inputs come too late. Corrections stay small, since the car keeps its last input.
- **Data:** 82 bytes for a car, all tyres included, so nothing has to take turns. 7 to 8 kB/s from a player, 31 to one. The largest packet has under 1000 bytes.
- **Work for the others:** 9 to 22% of a core.
- **Linux:** the static build gives the Mac's hashes in all 240 s of `simlab hashes`, in an emulated container.
- **UDP:** `simlab/net/udp` runs on the Mac and on Linux over IPv4 and IPv6. A name with several addresses gets a hello at each, and the first that answers is taken.
- **What it doesn't show:** nobody reacted to anybody, and no cars touched. Also open are a proof by Rattle, and Windows.
- **The clock gives up the latest tenth of the packets.** In a first look at a real line, over Wi-Fi to a rented server, 1% took nearly twice as long as the median, and the first 0.2 s of a connection stalled by up to 200 ms. One such stall had pushed the clock ahead for many seconds. Without the latest tenth, 99% of the others were off by 1.7 cm on that line instead of 7.0.

**What step 6 showed,** by `net touch`: two players, each steering with restless hands by what their own game shows, lean on each other, hit from behind and swipe each other, from four places on the track. With 20 ms of jitter and 2% lost, all limits are met with much to spare:

| There and back | Leaning, own car off by at most | Up to 200 ms after a blow of 2 to 4 m/s | After that |
|---|---|---|---|
| Limit | 10 cm | 30 cm | 10 cm |
| 20 ms | 0.5 cm | 1.5 cm | 0.8 cm |
| 50 ms | 1.2 cm | 2.3 cm | 1.4 cm |
| 100 ms | 3.0 cm | 4.4 cm | 3.8 cm |
| 150 ms | 6.9 cm | 6.6 cm | 6.7 cm |

- **So contact goes online with full physics.** The other car is drawn less exactly than the own one, by up to about 15 cm at 150 ms.
- **What it doesn't show:** more than two cars, a pile, a car between another one and a wall, and people who fight on purpose. The cars leaned for only about a second in each case, since one of them soon gets ahead.

### Side by side with M4

Each shared part is built once. While both were built, neither was in `main`, so the two branches take each other's finished steps in directly.

| Part | Built by | The other one |
|---|---|---|
| `step_together`, with contact and tow | M4, step 3, under way | Uses it in steps 6 and 8 |
| `sim/race` | M4, step 4 | Uses it on the server in step 8 |
| More than one car in session and picture | M4, in its step 5, as agreed on 2026-12-24 | Takes it in as its step 2, and adds what cars from the network need: coming and going, a setup for each, and fading |
| Colours, shadows, glass, sound, places and gaps | M4, step 7 | The first test version does without: names tell the cars apart |
| `types` and `backend` | Both, for typed text and for the dark patches | One merge for both if possible, since each change there proves everything again |

**M4's race has to fit a server.** Its plan has one player and ends each phase on "the player". This is cheap before its step 4 is written, and expensive after:

- `race::step` takes an order for every car from outside, and knows neither the AI driver nor its line. In M4 the game asks the driver and passes its order on.
- Each car has a setup and a number that stays, and places can be empty.
- A phase ends by a rule that fits several people. A car can leave, be away and come back.
- `step_together` takes empty places, and cars that don't touch others.

The games of online players don't run `sim/race`, so nothing of it has to be sent.

## 6. Shared changes

| Where | What |
|---|---|
| `tools/check_packages.py` | Rules for `net/`, `server` and `sim/fields`, which may use `sim/codec`. `net/wire`, `net/host` and `net/guest` know no socket and no clock. `game/session` may use `net/guest` and `net/link`. |
| `sim/replay` | Its bytes of a `State` move to `sim/fields`. The format stays the same, so old recordings can still be read. |
| `types`, `backend` | An event for typed text, one character in each, and a call to read the clipboard |
| `ci.sh` | `net` and `server` in the check of functions, a verdict for the server, and a Linux server with a Windows player |
| `sim/stock.sh`, `tools/macos/common.sh`, `tools/macos/realtime.py`, `tools/macos/check`, `tools/windows/build`, `tools/windows/check` | The new crates and programs |
| Build scripts for all systems | The commit goes into a file beside the program, so that game and server can compare it |
| `tools/macos/Info.plist` | The text that macOS shows when the game first talks to a server in the same network |
| `tools/release/linux`, `tools/publish`, `docs/ITCH.md` | Two more downloads. Uploading them needs the owner's go-ahead, as ever. |
| `AGENTS.md` | The go-ahead for the owner's server |
| Release | M3, M4 and M5 go out together, as the owner decided. That needs a go-ahead for the exact commit. |
| `docs/M4-OPPONENTS.md` | The four points above |
| `docs/PLAN.md` | M4 and M5 at the same time, before M3, and what is claimed about hostile input |
| Car and track files, `PHYSICS`, kept laps | Nothing |

## 7. Risks

| Risk | Response |
|---|---|
| Contact feels wrong with a slow connection, since each player sees the other a little differently | Step 6 finds out early and without a picture. The fallback is racing without contact. |
| The first server on the internet has no proof | Stock Rust's own checks, a user without rights, the hostile tests before the port is opened, and the verdict once the Linux PC is back |
| A panic ends the server for everybody | The hostile tests, and a restart by systemd after which the games come back. A running race is lost. A proof that the packet reader never panics can follow later, as for the codec. |
| A computer gives other bits than the server, for a reason that nobody knows yet | The hash in each packet notices it, the exact state repairs it, and the log has the tick |
| Players and servers have different versions after a release | A clear message with both versions. The owner's server is updated with each release. |
| Home connections can't be reached from outside | README, IPv6 and rented servers. A relay would need a service that we run, so it isn't in this plan. |
| Rude strangers, since anybody can join | Only those have the address to whom you give it. If that isn't enough, a password for a server is the next step. |
| Two milestones change the same code at once | One builder for each shared part, and M4's race agreed before it is written |

## 8. Decisions

By the owner on 2026-12-24:

1. **Multiplayer comes next.**
2. **Anybody can run a server.** The owner will have one too.
3. **No authentication for now.**
4. **It is built at the same time as M4,** and not after it.
5. **The first test version has no contact.**

None are open.

## 9. What the later steps showed

All on one Mac that other work kept busy, with stock Rust.

- **Step 3:** 47 tests with a real server and real players on a made-up net: both tables of states, two events at once, a hostile player and a hostile server, millions of damaged packets.
- **Step 4:** `server/check.sh` runs twelve scripted players over real UDP beside a flood of rubbish. The build for Linux gives the same reference drives in a container, where a full field takes 5% of a core under emulation. `tools/server/deploy` was tried with a container in place of the machine: a first version, a second one, back, one that doesn't answer and one that isn't fit. Each time the right one ran afterwards.
- **An hour** with twelve players, races of 3 laps and 1000 rubbish packets a second, before the review's changes: the server ran all of it, lost nobody, drove four races, took 5 MB and was busy for 13% of the time, 24% in the worst minute. It sent 42 to 49 kB/s to each player and got 6.5. On a Mac that was far overloaded, 4.5% of the inputs came too late. The scripted players failed, since they caught up too slowly on a busy computer, and were off by up to 1.4 km. They now work as often for each tick as the game does.
- **Thirty minutes** with the changes of the review, on 25 December 2026, in three parts of ten minutes with one server: twelve players, races of 2 laps and 1000 rubbish packets a second, while other work kept the Mac busy. All players stayed to the end of each part and drove both of its races. The server had no fault, took 5 MB and was busy for 7 to 22% of the time. 2% of the inputs came too late, 8% in the worst minute. The Mac didn't sleep.
- **Step 9, the review,** by an agent that hadn't worked on it: ten faults, all fixed, and each has a test.
  - One packet of 43 bytes ended the server.
  - Who was silent for 5 s in a race stayed away for good. Who had finished and then left was missing in the results. A setup right after another one got lost.
  - A small flood kept new players out, packets under a player's address used up that player's limit, and coming and going had none. A restless player could hide the board from new ones.
  - A bad server could show cars with impossible numbers. Answers to link-local IPv6 addresses got lost.
  - While these were fixed, another one came up: without contact, cars still touched each other in races.
  - Of 35 planted bugs only 5 were noticed at first. The others that change anything a player can notice, and 12 more for the new code, make 38. Each of those is noticed now. Four were left out: two change nothing, one heals with the next packet, and one is in code that is only a safeguard now.
- **Steps 5, 7 and 8:** `game/online.py` plays with the whole game, off the screen: by the pages with an address typed wrong at first, in a race with robots, as one who comes late and watches, with another version, and with a name that doesn't exist.
- **Step 8, with M4's steps 6 and 7:** a race on a server looks like one against the computer: starting lights, place, lap, gaps in seconds, arrows for who is beside the car, and the others on the map. Each driver keeps one colour, also for those who watch them. The table with everybody's name stands below, so M4's page of results isn't needed there. In windows narrower than about 3:2, the arrow on the left would have covered that table, so both arrows now stay clear of it.
- **A real line,** over Wi-Fi to a rented server, watched for 15 minutes spread over an evening: 99% of the packets were there and back within 33 to 160 ms, 99.9% within 92 to 425 ms, and at most 0.2% got lost, never more than two in a row. IPv4 and IPv6 were alike. The rare late packets are of the kind that the clock gives up on. The test program, its port and its files were gone from the machine afterwards.

- **The computer's drivers,** on 2026-12-26 with stock Rust on the Mac: a race of one lap over real UDP on the Falkenbruchring, with 3 scripted players and 9 of the computer's. No input came too late, the players' own cars were never off by more than 1 cm, and the server was busy for 7 to 8% of the time. Beginning the race took 49 ms at once, while all stood on the brakes. The players were quicker, so 8 of the 9 hadn't finished when the results opened, 3 s after the last player. Nobody has raced against them on a server by hand yet.

## 10. Owed

**Done on the Linux PC on 2026-12-26:** all six points, except for playing `game/online.py`'s ways by hand on Windows. `net/link` needed `#[unconfined]` in one more place, `Lookup::take`. The list as it was:

1. `ci.sh`, with its new parts: `net` and `server` in the check of functions, the verdict for `//server`, and "The server" with `server/check.sh`. Whether `net/link` and `game/session` pass with `#[unconfined]` only where it's needed.
2. `game/check.sh`, with typed text in `game/hands.c` and "On a server".
3. The same results from Rattle's server and stock Rust's: `--check` of `bazel-bin/server/server`, and a Windows player on a Linux server.
4. `backend/tests/platform.sh` on a real desktop, for pasting. In a container it passes.
5. `tools/windows/check --window`, with `game/online.py`'s ways by hand. The build for Windows is made on the Mac, and nobody has started it.
6. `tools/release/linux` and `tools/publish --local`, for the four downloads.

**With the owner's go-ahead:** the first installation on the owner's server, 30 minutes of 12 scripted players against it, and the release.

**Only people can judge:**

1. Two PCs over the internet: do the others drive smoothly, and does the own car ever twitch?
2. A race of at least four people, with contact: is a touch fair on both sides?
3. Somebody who hasn't worked on it sets up a server with the README alone, at home behind a router.
4. The Windows firewall's question, and that of macOS about the local network.
