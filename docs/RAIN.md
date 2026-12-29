# Rain

Status: a plan of 2026-12-28, which the owner asked for. Steps 1 to 3 are in `main`, which the owner approved on 2026-12-29, and step 4 is built. It rests on a throwaway trial that drove laps, races, stops and the steering help on a wet road, and drew and measured the picture. One independent reviewer has read it, and their findings are worked in. The owner took the first three decisions in section 8 on 2026-12-28 and the next two a day later. The others stand as recommended.

## Overview

One chooses the weather like the track: dry, damp or rain. The road is then as slippery as it looks, for everybody.

1. **It can be done, and much of the game copes already.** With nothing changed but the grip, which the computer's drivers knew, the test driver finished all 18 laps in damp and rain, the opponents raced without leaving a car behind, and ABS stopped the cars well.
2. **Rain makes a lap 17 to 26% longer, damp 9 to 14%.** Heavier rain would be 35 to 55%, which I would leave out.
3. **The GT3 and the touring car get rain tyres.** Today they only have slicks. The roadster keeps its road tyres.
4. **In the dry nothing changes, not by a bit.** Best laps, recordings and the opponents' lines stay valid.
5. **The picture is quick enough.** On the owner's PC the slowest view takes 2.0 ms in the rain with the spray of twelve cars, and 2.3 ms in the dry. Without a sun, nothing has to look its shadow up.
6. **The most work is in two places:** the steering help for gamepad, keyboard and mouse, which gets much worse in the wet, and rain and spray that move.
7. **Six steps.** After the second one there is a wet track to drive on. At first the weather stays the same for a whole drive. Rain that begins in the middle of a race comes later, with pit stops.

## 1. Where things stand

Read in the code at 864f42f.

| | Now |
|---|---|
| Grip | Each surface has one number, the same at every speed: asphalt 1.0, kerb 0.95, gravel 0.6, grass 0.4. A real wet road loses more grip the faster one drives. |
| Tyres | The roadster has road tyres. The other two have slicks, and there is neither a second set nor a pit lane. |
| Heat of the tyres | The air is always 20 °C and the road 30 °C, two constants in `sim/tyre` |
| Opponents | They plan each lap from the car's grip for every m/s of speed, so grip that changes with speed fits in |
| Steering help | Knows the grip that the car has in the dry |
| Picture | One sunny afternoon. There is no smoke, dust or spray. |
| Pools | [TRACK-LOOKS.md](TRACK-LOOKS.md) allows none that a wheel doesn't feel |
| Best laps | Compared only if car, track and physics are the same. They know no weather. |

## 2. What the trial showed

### How much grip is left

The one full table I found is from the Bosch Automotive Handbook (4th edition, 1996), as [a website quotes it](https://hpwizard.com/tire-friction-coefficient.html). Its data are from the 1970s and 80s, so today's tyres are probably better. It is for road tyres and says nothing about rain tyres. This is the share of its dry grip that a new tyre keeps:

| Water | 50 km/h | 90 km/h | 130 km/h |
|---|---|---|---|
| 0.2 mm | 0.76 | 0.75 | 0.73 |
| 1 mm | 0.65 | 0.38 | 0.27 |
| 2 mm | 0.59 | 0.06 | 0 |

The trial took the first row as **damp**, the second as **heavy**, and something between them as **rain**: 0.70, 0.62 and 0.50. That is my estimate, not a measurement.

### Laps

The test driver's second lap, practised for each kind of wet, on tyres held warm. The range is over the three tracks:

| | Dry | Damp | Rain | Heavy |
|---|---|---|---|---|
| Roadster | 106 to 120 s | +9 to 10% | +17 to 20% | +35 to 41% |
| GT3 car | 85 to 96 s | +13 to 14% | +25 to 26% | +48 to 55% |
| Touring car | 93 to 105 s | +10 to 11% | +20 to 22% | +39 to 47% |

- **In three of the 18 cases** in damp and rain a wheel was on the grass, for 0.3 to 0.6 s over two laps.
- **This fits real racing.** [Pirelli says](https://www.pirelli.com/global/en-ww/race/racingspot/formula-1/when-it-s-time-to-change-from-slick-to-wet-tyres-in-formula-1-52943/) that Formula 1 changes to the lighter rain tyre when laps get 10 to 12% longer, and to the full one after about as much again.
- **Slicks would be poor in the wet.** The trial used the values of a worn tyre in 0.2 mm of water for them. The GT3 car then left the road on two of three tracks, and the touring car's laps were 64 to 73% longer.
- **Above 130 km/h** the table ends, and the trial kept the grip of 130 km/h. If it goes on falling, to 0.24 at 200 km/h, laps in the rain get another 2 to 8% longer, and all of them still finish.

### Races

Twelve cars, two laps, six races for each car and weather, on the Falkenbruchring only.

- **All limits that so few races can judge hold in damp and rain, with one exception:** the touring car is off the road for 1.7 s in the damp and 2.4 s in the rain. 1 s is allowed.
- **No car was left behind,** and there were 18 to 24 passes a race instead of 15 to 18.
- **The driver who doesn't look,** whom each test race has, hit others 21 times in the 18 races in the rain, and 4 times in the 18 in the dry.
- **The practised lines of the dry still work.** The drivers only have to know the grip.
- **Few races on one track prove little.** Rare faults show only in the long races.

### Gamepad, keyboard and mouse

`game/input/lab` drives lane changes, swerves, slides and bends with all of them, 285 to 288 checks for each car. In the dry all pass. In the wet these fail:

| | Damp, help as today | Damp, help knows the grip | Rain, help as today | Rain, help knows the grip |
|---|---|---|---|---|
| Roadster | 37 | 30 | 66 | 42 |
| GT3 car | 24 | 18 | 44 | 36 |
| Touring car | 9 | 1 | 19 | 12 |

- **"Knows the grip" was only half true:** the trial gave the help the wet grip of 90 km/h for all speeds. Part of the rest may come from that.
- **Swerves and lane changes come right by themselves then.** What stays is catching a slide, braking into a bend, and full throttle out of a corner with a key.
- **Some failures are only values made for the dry,** such as the time to 100 km/h.

### Brakes

| In the rain, from 100 km/h | With ABS | With locked wheels |
|---|---|---|
| Roadster | 51.8 m | 74.0 m |
| GT3 car | 35.7 m | 52.9 m |
| Touring car | 40.0 m | 58.7 m |

For comparison, the test in the dry allows 35.5 m with ABS.

**Two things need a look** in the roadster. If ABS is switched on while the wheels are locked, they roll again after 0.51 s, and 0.2 s are allowed. Downhill its estimate of the speed is off by 1.25 m/s, and 1 m/s is allowed. ABS still had the dry grip in the trial. Traction control ran in the same tests, but I haven't judged it.

### Heat

On live tyres the third lap in the rain has the roadster's at 36 to 43 °C, the GT3 car's at 60 to 74 °C and the touring car's at 52 to 79 °C. **The model doesn't have the cooling by water.** With it, slicks and road tyres would fall below their range and lose grip twice. So wet tyres need a range of their own.

### The picture

A grey sky, more haze, no sun and a road that mirrors, on all three tracks. Then rain and the spray of twelve cars, on the Falkenbruchring.

- **It looks like rain,** and kerbs, boards and the road's edge stay clear.
- **The pools make the difference.** With the same thin film everywhere, it only looks like a cloudy day. The trial's pools lay just anywhere. In the game a wheel has to feel them.
- **The mirror on the screen shows no spray** yet.
- **The colours are still too dull,** and everything is a little too dark.

RTX 3080, 1920x1080, Medium, `--measure`, two rounds, in ms:

| | Dry | Wet road and grey sky | With rain | With rain and spray of twelve cars |
|---|---|---|---|---|
| Slowest view, twelve cars beside the forest | 2.34 and 2.31 | 1.69 and 1.66 | 1.68 and 1.67 | 2.04 and 2.03 |
| Replay camera behind two cars that fight | 2.00 and 1.79 | 1.28 and 1.29 | 1.29 and 1.31 | 1.58 and 1.58 |
| At the start, behind the others | 1.25 and 1.25 | 1.01 and 0.98 | 0.99 and 1.00 | 1.35 and 1.35 |
| Cockpit, alone | 0.77 and 0.77 | 0.58 and 0.62 | 0.59 and 0.59 | 0.59 and 0.59 |
| Usual image of a lap | 0.76 and 0.76 | 0.60 and 0.75 | 0.53 and 0.63 | 0.54 and 0.56 |

Only the view at the start, right in the spray of all others, takes longer than in the dry. The trial also still made the maps of shadows that nobody sees, 0.5 ms at the slowest view. Leaving them out makes more room.

## 3. What the player gets

### Weather

On the start page, below "Track", and below "Time of day" once that is there. The picture behind the page shows it at once.

| Choice | Road | Air |
|---|---|---|
| **Dry,** the usual one | As today | As today |
| Damp | A thin film, faint pools, little spray | Grey. The rain has just stopped. |
| Rain | Clearly slippery, more so at speed, with pools | Rain, haze, much spray |

- **It stays the same** for the whole drive, race or weekend.
- **It goes with every hour** of the plan for day and night, so it can rain at noon and at night.

### How it drives

- **More speed, less grip.** In the rain a slow corner has a third less, a fast one half. So one brakes earlier and is gentler on the throttle.
- **Pools lie at fixed places,** about ten on each track, where a real road would collect water. Most are beside the usual line and a few on it, so one learns them. In a pool a wheel has clearly less grip than beside it, but never none.
- **Kerbs and grass are more slippery** than the wet asphalt. Gravel stays as it is.
- **The wheel gets lighter** by itself, since its force comes from the tyres.
- **ABS and traction control** stay as they are set.
- **The help for gamepad, keyboard and mouse** knows the wet.
- **Setups are the same in all weathers.** Nothing chooses another one by itself.

### Rain tyres

The GT3 and the touring car have them on in damp and rain, without asking. They have grooves that one sees, and their own temperature range. One can't choose slicks: as long as nobody can change them in a race, they would only be a trap.

### Best laps, ghosts and recordings

- **Each weather has its own** best laps and ghosts. A dry ghost never drives in the rain, also not as the "earlier" one that the game shows if there is no other.
- **Old ones count as dry** and stay valid.
- **Recordings hold the weather,** and are played and drawn with it.
- **The AI agent, its exercises and the comparison of laps** know the weather, and compare only laps of the same one.

### Opponents

They brake earlier, as people do, and "Strength" means the same as in the dry. Spray doesn't hide anything from them.

### Sight

- **Spray rises behind each car,** more with speed and water. Right behind another car one sees little, and beside it a lot.
- **It is equally thick for everybody,** on every quality and on servers. Otherwise whoever sets "Low" would see more. Weak graphics cards get fewer but larger pieces.
- **A red light at the back** shines in damp and rain, so that one sees a car in the spray.

### Sound

Rain on the road and on the car, the hiss of the tyres in the water that rises with speed, and less squeal.

### On servers

One line in `server.txt`: `weather = rain`. A missing line means dry. The game shows the weather before one joins.

### Out, for now

| | Why | When |
|---|---|---|
| **Weather that changes,** a road that gets wet or dries | The two cars with slicks need a pit stop for it, which the game doesn't have | After pit stops ([IDEAS.md](IDEAS.md), item 4). For the roadster it could come sooner. |
| A dry line where cars drive | All programs on a server would have to know the same one | With changing weather |
| Heavier rain | Laps a third to a half longer, mostly slow and careful | If drivers ask for it |
| Snow, thunderstorms, wind | | Not planned |
| Rain in the browser demo | It stays dry | |

## 4. How it is built

| Part | Where |
|---|---|
| Water | `types` gets `Weather`, and `Surface` a depth of water in mm. The track gives it for each place, from the weather and its pools. The weather belongs to the road and not to `sim::State`, and a recording names it at its beginning. |
| Pools | A new section `[water]` in the track file: place along the lap, place across, length, width and depth. Real water collects where the banking changes sides and where the road dips. The physics and the picture use the same function. The picture gets the eight pools nearest to the eye as the same ellipses, and needs no map: one was planned until step 2 tried this. |
| Wet grip | `sim/tyre`: a smooth formula of water, speed and tyre, with four numbers for each tyre. It comes within 0.08 of the table above. **Without water it gives exactly 1,** so the dry stays the same to the last bit. It never falls below a floor, or cars would leave a straight without warning. |
| Rain tyres | A new section in the car's file with those four numbers, the grip and the range of temperature. The roadster gets it for its road tyres. **It may be missing,** since recordings hold the car's file as it was. |
| What tells laps apart | `[water]` and the new section are left out of the numbers of car and track for dry laps, in `game/laps/head` and in `sim/driver`, so best laps and lines stay valid. Wet laps have both in their numbers. By the same rule, recordings of drives and races, and servers, tell tracks and cars in the dry apart by their files without these sections. That is byte for byte what the files were before the rain, so the rain alone ends no recording and parts no game from its server. The bumps in the road, which came into `main` just before, do both, since they change every lap. |
| Numbers of the wet physics and wet races | `WET_PHYSICS` beside `PHYSICS`, from reference drives of their own in the wet, with rain tyres (`physics wet`). Step 5 adds the same beside `RULES` and `JUDGE`, from a race in the wet. So tuning the wet later ends the wet best laps and recordings, and never the dry ones. |
| Heat | Air and road temperature become values of the weather, and water cools the tread |
| What the car tells others | The dry grip in `CarInfo` stays as it is, since sound and body tell racing cars by it. Wet values come beside it, for several speeds. The steering help, ABS, traction control and `Observer`, on which squeal, rumble and gauges depend, take those. |
| The drivers' plan | `Limits` in `sim/driver` takes the wet grip, row by row, already in step 1: the lap checks and the exercises need it too |
| Files | A lap's file gets a line `weather`. Recordings of drives go from version 4 to 5 in step 1, and those of races from 3 to 4 in step 5. The game still reads the older ones, which for drives is new: today it reads only one version. |
| Light | `Light` gets the water and how much the clouds cover. The grey is worked out from the light of the hour, so that both plans go together. |
| Rain and spray | `game/effects`, one new package for this and for the smoke and dust of the plan for a richer picture. It works from what the game knows of each car already, and draws through today's pipeline for glass, as the trial did. |
| Sound | Three new sources in `game/audio` |
| Servers | `weather` in the settings of `net/host`, and in `Proof`, the answer that a game gets before it joins. It has to know the weather from the first tick. |

### Other work that it meets

| Work | What it means |
|---|---|
| **Bumps in the road,** in `main` | Merged into step 1, which measured ABS on wet bumps |
| **Day and night,** step 1 being built (`docs/DAY-NIGHT.md` on `day-night`) | It changes `Light` in `types` and the same shaders. The wet look begins after its step 1. |
| **A richer picture,** a plan (`docs/RICHER-LOOKS.md` on `richer-looks`) | Whichever of the two is built first makes `game/effects`, and the other adds its own. Its smoke is equally thick for everybody too, as spray is here (decision 4). |
| **New drivers,** being built | The racecraft thread owns the opponents. Wet races come after the new drivers, and with that thread. |
| **Race weekends,** being built | A weekend has one weather. The opponents really drive their qualifying laps, so those fit by themselves. |
| **Packets** | Weekends, day and night, and rain each change them for servers. If all three are released together, players and servers update once. |
| **`game/src`** | It has 9,998 of 10,000 lines. Rain needs a few there, after `practice-goals` or `day-night` has made room. |

## 5. Steps

Each lands alone, on a branch of its own.

| Step | Work | Done when |
|---|---|---|
| **1. Grip in the wet** | Water, pools, wet grip, rain tyres, heat, the drivers' plan, ABS and traction control, laps and recordings with a weather, ghosts and the AI agent by weather. Only with an option at the start, `--weather`. | Every number of the dry is as before. Each car finishes a valid lap on each track in damp and rain, at most 30% slower. On asphalt, kerbs and grass, a stop with ABS takes at most 0.8 of one with locked wheels. |
| **2. A wet track, first test version** | The look with pools, grooves in the rain tyres, "Weather" on the start page, exercises. Alone only: the race page says that races are dry for now. | The owner has driven all three cars in the rain, and says whether it is too slippery, and whether they feel the pools where they see them |
| **3. Gamepad, keyboard, mouse** | The help for the wet. `check_setups` runs once in the rain, to see whether a setup is dangerous there. | The input lab passes in damp and rain. Where a value for the dry makes no sense, the owner gets one for the wet to decide on. They have driven with a gamepad. |
| **4. Rain, spray, sound, second test version** | `game/effects`, the red light, spray in the mirror, sounds | The slowest view takes no longer than in the dry. No rain falls inside a closed car. The owner has followed another car. |
| **5. Races, third test version** | What the opponents need in pools and in a pack, the touring car's time off the road, the comparison times of the rules, weekends | A quick check, then the owner races. Then the long races once, with every limit as in the dry. |
| **6. Servers** | `server.txt`, packets, the list of servers, `SERVER.md` | On the made-up net all have the same weather, also who joins late. Then an evening with friends. |

- **The racing line** goes by the grip of the weather, since what it said about the dry would be far too fast. Its way is still that of the dry, and it knows no pools.
- **At dusk and at night** clouds hide the stars, and headlamps and the lamps beside the track are as in the dry. The wet road doesn't mirror them yet. In the shaders and `Light`, water on the road is called puddles, since `pools` there are the lamps' pools of light.
- **What step 2 came to.** An overcast light for each hour of the day, without a sun and so without its shadows. Over a lap of the Falkenbruchring at 1920x1080, an image took the RTX 3080 0.57 ms in the rain and 0.78 ms in the dry. Pools mirror the sky and the trees, but not cars or walls. Another weather needs no new track on the card, so it is there at once.
- **Step 1 waits for nothing.** Step 2 waits for step 1 of day and night, and step 5 for the new drivers.
- **Steps 3 and 4 can go side by side.**
- **Step 4 begins with the cost** of spray that moves, on a weak graphics card too, before anything is built on it.
- **Step 6 needs the owner's word again,** and so does its release.

### What step 1 has come to

The racing cars had other rain tyres then, so step 3 has newer numbers for them.

The best of three laps from rest, on tyres that warm and wear, against the same in the dry:

| | Damp | Rain |
|---|---|---|
| Roadster | +8.7 to 9.0% | +18.4 to 20.8% |
| GT3 car | +13.0 to 14.4% | +24.3 to 24.7% |
| Touring car | +10.3 to 10.6% | +18.2 to 20.3% |

| Stop in the rain from 100 km/h with ABS, as a share of one with locked wheels | Asphalt | Kerb | Grass |
|---|---|---|---|
| Roadster | 0.70 | 0.72 | 0.75 |
| GT3 car | 0.67 | 0.68 | 0.72 |
| Touring car | 0.68 | 0.70 | 0.73 |

- **The formula** for the share of its grip that a tyre keeps at speed `v` on a depth `d` is `least + (1 - film * d / (d + 0.02) - least) / (1 + (d * v / float_speed)^2)`. It has only arithmetic in it, so all systems give the same bits.
- **The racing cars' rain tyres** clear more water than the roadster's road tyres (`float_speed` 27 instead of 21 m/s). With 21, the GT3 car's laps in the rain were 29 to 30% longer. Step 3 made it 48.
- **Bumps** make stops with ABS in the rain longer by at most 4.1% (`wheel_lab stops rain`, from up to 124 places around each track) and by at most 0.6% on average. In the dry it was 4.4% at most.
- **The driver leaves the asphalt** with a wheel for 0.1 to 0.2 s a lap on the Rabenkamm: the GT3 car in the damp and in the rain, the touring car in the damp.
- **Races stay dry,** alone and on servers, until steps 5 and 6. The game says so if one starts them in the wet.
- **Laps are listed by weather:** the list shows only those of the present one.
- **Which ghost the player has picked** is kept once and not for each weather. Another pick in the rain takes the place of the one in the dry.

### What step 3 has come to

- **The help knows the wet.** `CarInfo` has `grip_left`: the share of the dry grip that is left, every 10 m/s. The steering, the brake of a key and how fast a key's pedals go down take it. In the dry it is exactly 1, so nothing changes there. Pools aren't in it.
- **The input lab has a weather,** as in `lab all content/cars/gt3.car rain`. There it drives slides, hairpins and the way out of corners as much slower as the grip asks for, and opens the throttle by the grip. What is about steering alone keeps its speeds. With the help as before, 29, 5 and 3 checks failed in the rain for the roadster, the GT3 and the touring car, and with the new one 9, 3 and 2.
- **Those that were left** are limits for the dry. For the wet they are, until the owner says otherwise:

| | Dry | Wet |
|---|---|---|
| The whole stick, of the best turn | 0.80, racing cars 0.77 | 0.75 |
| A key's brake on grass, the furthest slip in front | 0.4 | 0.7 |
| Wheels locked after ABS is switched off | 0 s, racing cars 0.25 s | 0.25 s |
| The heavy motor out of a corner with traction control | 0 | 0.1 |
| The gear that full throttle on grass reaches without traction control, and the time to 100 km/h | 2nd gear, 5.7 s | Not asked for |
| ABS switched on with locked wheels: all roll again | 0.2 s | 1.5 times as long as after the foot leaves the pedal |
| Greatest error of the control unit's speed downhill | 1.0 m/s | 1.5 m/s |

- **Full throttle at once, without traction control,** still spins a car out of a bend in the rain. The help doesn't touch that. With traction control, none slides.
- **The lab passes in damp and rain** with all three cars, but for one check: in the damp, the GT3 car's change of lane with a key takes 4.9 s until it stays within 0.4 m of its line, where 4 s are allowed. It overshoots by 0.45 m and doesn't slide. `conditions.sh` drives the rain, which takes 7 s more side by side (41 s instead of 34), and not the damp.
- **No setup is dangerous in the rain.** Instead of `check_setups`, whose programs know only the dry, the lab drove 39 setups of each car. None spun while braking into a bend. 33 checks failed in all, mostly slides out of a corner that are caught too late, and stops with a key that are a little too long.
- **ABS is as it was.** Locked wheels take longer to roll again in the rain because the road spins them up more slowly: with ABS it is 1.06 to 1.13 times as long as with the foot off the pedal. Downhill the roadster's control unit is wrong by 1.3 m/s, and the car stops well within the limit.
- **The racing cars' rain tyres hold better at speed** (`float_speed` 48). A player reported the GT3 car sideways in fourth gear on a straight. By calculation, full throttle took 95% of its rear tyres' grip there at 170 km/h, and now takes 76%, against 62% in the damp. Second gear still spins the wheels. The driver's second lap in the rain against the dry:

| | Before | Now |
|---|---|---|
| GT3 car | +24.3 to 24.7% | +18.4 to 19.2% |
| Touring car | +18.2 to 20.3% | +14.3 to 15.2% |

The touring car is below the 17 to 26% of decision 1. The owner agreed to it on 2026-12-29.

### What step 4 has come to

- **Spray** comes from the rear wheels and lies behind the whole car. It begins at about 20 km/h and is full at 180, with a quarter as much in the damp as in deep water, half as much on grass, and a little more in a pool. In the wet there is no smoke, no dust and no rubber.
- **Its cost was measured first.** RTX 3080, 1920x1080, Medium, roadsters, in ms:

| | Dry | In the rain, with spray at 180 km/h |
|---|---|---|
| Twelve cars beside the forest | 1.92 | 1.23 |
| Replay camera behind two cars that fight | 1.65 | 1.34 |
| Cockpit behind eleven others | 1.39, with eleven beside and behind | 1.24 |

The right column was measured again with the splashes, the finer rain and the wet glass, while the PC had other work.

- **No weak card was measured,** since there is none here. The rain needs less than the dry on each view that has both, and the area that spray covers is limited as that of smoke. So weak cards got no pieces of their own.
- **Rain** is 12,000 drops round the camera, most of them small, drawn as lines that come towards it as fast as it goes, and three tubes of finer rain 16, 25 and 40 m away. None comes within 1.75 m of the line on which they pass the eye, so none falls in a closed cabin. They hang in the air in a pause, and there are none in long lenses and in the mirror. In the damp none falls.
- **On the road** drops splash up to 34 m away, and make rings in the water near the camera. Both are only in the shader.
- **The glass** of the car that one sits in has beads, and water that runs down while it stands and back with the wind when it is fast. Each bead shows the world upside down. The closed cars have a wiper, which goes there and back in 1.6 s and leaves the corners wet. This was planned for after step 6. It came first because the owner found the rain not realistic enough, and drives from the cockpit of a closed car. One doesn't see drops on glass from outside.
- **The red light** is in the middle of the tail, as high as the brake lamps, and shines in the damp and in the rain, also by night. The game finds the place by the car's model.
- **Sound:** rain on the road and drops on the car go by the volume of "wind and all else", the hiss of the tyres and the rush of a pool by that of the tyres. A tyre that slides in the rain squeals at a fifth of its strength.
- **Not tried:** a headset, a weak card, and how it sounds through speakers, which only the owner can say.

## 6. Checks

| Check | The mistake that it finds | Takes |
|---|---|---|
| The numbers of the dry, unchanged | A dry lap, race or verdict that rain has changed | Nothing more |
| Unit tests in `sim/tyre` and `sim/track` | Grip that rises with speed or water, that isn't exactly 1 in the dry, or that falls below the floor; a pool in the wrong place | Under 1 s, a guess |
| Reference drives and a race in the wet | Wet physics or drivers that change unnoticed, so that old wet laps are compared with new ones | About as long as those in the dry |
| One lap of each car on each track in the rain | A car that can't be driven in the wet after a change to it or to a track | In the trial about 24 s for the nine on eight threads, with practice. That is too long for `ci.sh`, so nothing repeats it by itself yet. Step 1 drove all 18 by hand, and `ci.sh` drives one car and one track in the wet as reference drives. |
| The input lab in the rain, all three cars | A change to the help that makes the wet undrivable | 7 s more in `conditions` |
| Tests in `game/laps`, `sim/replay` and the tape | A dry ghost in the rain, an old file that is refused or counts as wet | Under 1 s, a guess |
| Unit tests in `game/effects` and `game/view` | Spray in the dry or from a car that stands, a list that grows without end, rain inside the cabin | Under 1 s, a guess |
| A place in `tools/looks`, `spray`: the cockpit behind eleven others in the rain. Step 2 has `wet` and `pool`. | A shader or effect that is wrong only in the wet | Under 1 s |
| `--measure` in the rain, by hand before the merges of steps 2 and 4 | A wet picture slower than the dry one | About 10 s |
| Long races in the rain | Rare faults of the opponents | As long as in the dry, so it doubles them (decision 7) |

Each gets its mistake planted once. If they add more than 10 s to `ci.sh`, the owner is asked.

## 7. Risks, and what is not measured

| Risk | Response |
|---|---|
| Rain is no fun: too slippery, too slow or too random | Grip is a few numbers in the car files. The owner drives in step 2, before races, spray and sound cost any work. |
| The steering help doesn't get good enough, most of all in the roadster | It has a step of its own. If it fails, the owner decides whether the help may do more in the wet than in the dry, or whether the limits change. |
| Spray in many layers is slow on weak cards | The number of pieces and their size on the screen are limited. If that is too little, spray gets thinner for everybody. |
| Opponents have it too easy in the spray, or come to grief in pools | Step 5 measures pools. More distance in spray is work for the racecraft thread, if the owner finds it unfair. |
| Rain in VR is unpleasant, with streaks close to the eyes | No drop falls within 1.75 m of the eye. A tester with a headset tries it in step 4. |
| Somebody drives in the rain without knowing it, and takes it for a fault | Rain is never the usual choice, and the start page and the table of best laps name the weather |

**Not measured:** real rain tyres of a GT3 or touring car, grip above 130 km/h, tyres that water cools, pools under the wheels, races on the other two tracks, long races, a weak graphics card, the RTX 2070, a Mac, VR, High, spray that moves, and how any of it feels to drive. The trial's driver knows the grip exactly, and a person has to find it.

The pictures are in `~/.local/share/trailbrake-rain/out`: `sheet1.jpg` compares dry and wet, `sheet2.jpg` has the other tracks, and `sheet4.jpg` rain and spray. The code is in the same folder and can go once this plan is settled.

## 8. Decisions

The owner decided 1 to 3 as recommended on 2026-12-28, and 4 and 5 on 2026-12-29. The others stand as recommended unless the owner says otherwise, and each is asked again before its step.

| | Recommended | Instead | Needed for |
|---|---|---|---|
| 1 | **Rain makes laps about 17 to 26% longer,** and nothing heavier is on offer | Also "Heavy rain", with laps a third to a half longer | Step 1 |
| 2 | **The weather stays the same for a whole drive or race.** Changing weather comes after pit stops. | It changes from the start on, but only for the roadster, which needs no other tyres | Step 1 |
| 3 | **The game puts rain tyres on by itself** | The player chooses, and can be wrong | Step 1 |
| 4 | **Spray is equally thick for everybody,** without a setting to turn it down | A setting. Then whoever turns it down sees more in a race. | Step 4 |
| 5 | **Rain comes out for driving alone first,** after step 4, and for races later | Only when races have it too | Step 4 |
| 6 | **Opponents aren't hindered by spray** at first | They keep more distance in it, which is more work on the drivers | Step 5 |
| 7 | **Long races before a release also in the rain,** but not in the damp. That doubles their computing. | Only one track for each car in the rain, which finds less | Step 5 |
