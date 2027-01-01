# Ideas

Things that the owner wants to keep in mind. None of them is decided or planned. [PLAN.md](PLAN.md) has what is.

## After the second track, the race rules and the touring car

Noted on 2026-12-26, in the order that was proposed. Those three were being planned that day. What testers say may change the order.

1. **Shared best laps and ghosts.** A table for each track and car, and the ghost of somebody just ahead to race against.
   - A server could drive each lap again and refuse a made-up time, since the same version gives the same result from the same inputs. But a kept lap holds the car's path and not its inputs ([M2-TIME-TRIAL.md](M2-TIME-TRIAL.md)), so a lap that is sent in would need its recording too.
   - It needs a service that always runs, and rules for names, personal data and what happens to times when the physics changes. [ONLINE.md](ONLINE.md) plans accounts and such a service, and leaves the laps for later.
2. **Championships.** Points over several race weekends, alone or on a server. The weekends themselves are there, alone and as qualifying on servers, by the plan in [RACE-WEEKENDS.md](RACE-WEEKENDS.md), which says what championships need.
3. **Races with several classes.** Faster and slower cars together. The opponents have to learn to pass and to let by, and blue flags matter more.
4. **Longer races with strategy.** Fuel, pit stops and a choice of tyres. It needs pit lanes, so a new track should leave room for one.
5. **Rain and other times of day.** A big step for grip, tyres, opponents and graphics. Best after the new look of the tracks is finished. Both have a plan: [RAIN.md](RAIN.md), and since 2026-12-28 [DAY-NIGHT.md](DAY-NIGHT.md) for the times of day, without a change to grip.

**Smaller pieces in between:** the GT3 car's wing as a setup value, and downforce that is lost behind another car, which makes following and passing more realistic.

**Later:** damage, which can frustrate online while it is hard to judge who is to blame for a touch. A bumpy road, below, changes every lap time, so it should come before the shared laps, or together with a planned new start of the times.

## More of the car's setup

Left out of [M2-SETUP.md](M2-SETUP.md) on 2026-12-23, where the measurements behind the first two are.

- **Dampers and ride height,** once the road is rough enough that they do something.
- **Camber, toe and tyre pressure,** once the tyre's grip depends on them.
- **Brake balance on a button while driving.** Not in M3: it needs a new format for recordings.
- **Setups per track,** names that are typed, and taking over the setup of an old lap or of a ghost.
- **A calmer Standard.** It spins if one brakes halfway into a bend from 110 km/h with ABS, or from 90 without, at nearly full stick and never answers the slide. Steady does so from 105, and with ABS not at all up to 120.

## Telemetry for players

Noted on 2026-12-27. The display shows live values, but nothing shows a whole lap. Only the developers' `simlab/lap` makes plots and tables, and only of the test driver.

- **First, a page that compares two laps,** such as the last one with the best: speed, throttle, brake and steering along the track, and where the time was lost.
- **Then perhaps more channels,** such as each tyre's grip and temperature, and a CSV file to take along. `simlab/telemetry` already has the channels and writes CSV.
- **The kept laps have what the first page needs:** 50 times a second they hold what the display shows ([M2-TIME-TRIAL.md](M2-TIME-TRIAL.md)), and they survive changes of the physics. A recording gives every channel, since it drives again, but only with the same physics and track file.
- **Live data for other programs,** such as SimHub, dashboards and motion rigs, would be a piece of its own.

## The hour after sunset, with headlamps that light the road

Tried on 2026-12-27 and put off by the owner that day. They asked for a plan of day and night on 2026-12-28, which has taken in what stood here: [DAY-NIGHT.md](DAY-NIGHT.md). The first measurements are in [GT3-EXTRAS.md](GT3-EXTRAS.md), section 2.

## Sharp only where the eye looks, in VR

Noted on 2026-12-28, after a tester with a Bigscreen Beyond 2e, which has eye tracking, brought it up. [VR.md](VR.md) leaves it out, and VR itself comes first.

- **Four pictures instead of two (quad views):** each eye gets a coarse one of everything and a small sharp one where it looks. The headset's software joins them.
- **It may not gain much.** By calculation, both eyes take an RTX 3080 4.4 ms at Medium, in the median of a lap, of the 11.1 that a frame has at 90 Hz. It saves pixels, but the world is drawn four times instead of twice. Weaker cards and very high resolutions would gain most. So measure normal VR first.
- **What it needs:** two more passes, and trees, haze and reflections that match in both pictures of an eye, or else the edge between them shows.
- **On Windows it may need an add-on,** which the player installs or the game brings along. The second would be one more library for the owner to allow. [Quad-Views-Foveated](https://github.com/mbucchia/Quad-Views-Foveated) says that it takes Vulkan and, [through SteamVR, this headset](https://github.com/mbucchia/Quad-Views-Foveated/wiki/Using-Eye-Tracking). Nobody has tried it with the game.
- **Only a tester can judge it,** since we have no headset with eye tracking.
- **Effort:** roughly 1 to 3 hours for an agent once VR works, which is a guess, and the tester's time.

## 24 players on a server

Noted on 2026-12-28, when the owner asked how many people one machine can hold, and what 24 places instead of 12 would change. Measured that day on a Linux machine with 4 cores, with scripted players in the GT3 on the Rabenkamm and a throwaway patch for 24 places. No input came too late, and nobody was lost.

| Servers | People | Computer's cars | Load |
|---|---|---|---|
| 1 with 12 places | 12 | 0 | 25 to 28% of a core |
| 1 with 24 places | 24 | 0 | 40% of a core |
| 4 with 12 places, all on one core | 48 | 0 | 47% of that core |
| 2 with 24 places, all on one core | 48 | 0 | 45% of that core |
| 19 with 12 places | 19 | 209 | the whole machine about 90%, scripted players included |
| 9 with 24 places | 9 | 207 | the whole machine about 88%, scripted players included |

- **It doesn't get more people onto a machine.** Where servers share a core, a person takes about 1% of it, with 12 places or 24. So 4 cores should hold about 200 people either way and be about half busy. That is worked out from 48 on one core and not tried, and it counts only the processor: 200 people would get about 80 Mbit/s with 12 places, and 130 with 24. The reason for 24 would be larger races.
- **It sends more.** Each player gets 83 kB/s instead of 49, so a full server sends 16 Mbit/s instead of 5.
- **The computer's drivers cost more than twice as much:** 31% of a core for a server with 24 cars, and 14% for one with 12. Beginning such a race holds the server up for about 0.18 s instead of 0.09.
- **What it needs:** the news in two packets, since 23 other cars take 1.9 kB and a packet has at most 1.2; a count of cars with more than 4 bits; a turn for each of 24 players and 4 broadcasters among the 32 ticks, where there are 16 turns now; `MOST_CARS` above 16 in `sim/race` and `sim/stewards`; 24 liveries, where there are 13 now; and room for 24 names in the tables.
- **Not known yet:** the load with a real network card, since the scripted players ran on the same machine; how 24 cars race; whether every start has room for a grid of 192 m; and whether a player's computer keeps up with 23 other cars, both in physics and in drawing.
- **For the next measurement:** the scripted players take more of the processor than the server does. With looks at the socket every 3 ms instead of 0.7, they took less than half as much, and the server's load fell only from 28 to 25% of a core.

## A road that isn't perfectly smooth

Built on 2026-12-29, see [ROAD-BUMPS.md](ROAD-BUMPS.md). Still open: how the opponents race on it, what a tester with a steering wheel says, and a more worn look where it is rougher.

## The game practises on tracks from players by itself

Noted on 2026-12-29, after the track maker in [pull request 6](https://github.com/palemdev/trailbrake/pull/6). The owner doesn't want the track maker in the game for now, and would rather have it as a download of its own. Once the game offers the tracks in the player's folder `tracks` ([pull request 3](https://github.com/palemdev/trailbrake/pull/3), not merged yet), such a program only has to put a finished track there. So it needs no plugin system, and the game runs nobody else's code.

- **What is missing:** opponents race only with a practised line that was made for exactly this track file and this car file. Today only `simlab/lap` makes one, and players don't have that. So a track maker has to bring it along, and after an update that changes a car, a player's track has no opponents in that car.
- **The idea:** if the line of a player's track is missing or out of date, the game makes it, on a thread of its own, and keeps it among the player's data.
- **What it needs:** the practising is in `simlab/lap/src/practice.rs`, and would have to move to where the game can use it. The page has to say that the drivers are practising, or that they find no way round.
- **Not known yet:** how long it takes on a slow PC, and whether it disturbs a drive meanwhile. The track maker's description says up to half a minute for all three cars.
- **Until then,** a track maker can bring `simlab/lap` along, or the game's download can have it.

## On Xbox and PS5

Noted on 2026-12-25. The game would be free there too, and stay open source. Both look possible, after approval by Microsoft and Sony.

- **The source stays public,** except for what uses a console's SDK. That is under NDA and needs a private repository. The MIT License allows this, and [SDL's port to PS5](https://wiki.libsdl.org/SDL3/README-ps5) is kept the same way.
- **Xbox first.** [Microsoft takes no fees](https://developer.microsoft.com/games/publish) to apply, certify, publish or update, but perhaps a small one for the portal. Since December 2026 a normal console [reportedly serves as the dev kit](https://games.gg/news/xbox-developer-updates-retail-console-devkits/). Ask before signing the NDA whether a person without a company may join, and whether the source may stay public.
- **PS5 last.** Sony [reportedly wants a legal entity, or in Europe a sole trader](https://80.lv/articles/sony-loaning-out-ps5-dev-kits-to-developers-free-of-charge). By its [terms of 2022](https://sonyinteractive.com/en/news/blog/complimentary-development-hardware/) it lends a dev kit and a test kit for up to two years, once it has accepted the game. Whether there are fees isn't known.
- **Graphics are the most work.** About 4,000 of the backend's 5,000 lines of C are for Vulkan. Xbox probably needs Direct3D 12 and PS5 Sony's own interface. Neither is confirmed yet.
- **Also to do:** Rust's standard library on PS5, each console's rules for suspending, accounts, saves and lost controllers, and wheels, which need the console's own support. As on Windows, there would be no proofs.
- **Wait for the next Xbox** before writing any Direct3D 12. Microsoft says that it [will play PC games](https://www.tomshardware.com/video-games/xbox/microsoft-confirms-next-gen-xbox-will-play-pc-games-project-helix-teased-as-more-than-just-a-console), which might save much of the port. Which stores it allows is open.
- **A Steam Deck comes before all this,** since the Linux build should need little for it. Nobody has tried it yet.
