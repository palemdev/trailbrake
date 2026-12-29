# What is new for the players

Each release has a section here, the newest first, written for the people who test the game. `tools/publish` posts the top one to the Discord channel for releases, and stops if it is still the one of the last release.

## Race weekends, bumps in the road, and driving at night

- **Race weekends against the computer:** practice, qualifying and the race, on the start screen under "Race". Practise for as long as you like. Then two laps count, and the better one decides where you start. A lap that you give up is gone.
- **Your opponents really drive their laps too,** out of your sight, and you see their times come in. You can skip practice and qualifying, but without a lap you start last.
- **Change the setup** between qualifying and the race if you like, and race again from the same grid.
- **Qualifying on servers:** `qualifying_minutes` in `server.txt` adds it between practice and the race. All drive at once, but nobody can hit another car, and the best lap sets the grid. Without that line, a server stays as it was.
- **Tracks from other players:** put a track's files into the folder `tracks` beside your settings, and the start screen offers it after the game's own ones. `README.txt` says where that is. A later version may change how tracks work, so one may have to be made again then.
- **The road isn't smooth any more.** Each track has small bumps in its asphalt, and they differ from place to place: the Falkenbruchring is rough in the forest and smooth in the stadium, the Rabenkamm is a worn mountain road, and the Möwenkai goes from a smooth quay into a rough old town.
- **A steering wheel lets you feel them.** If it's too much, turn down the strength of the wheel in the settings. Everybody else hears them: the tyres sound rougher on a rougher road.
- **Choose the time of day** on the start screen: morning, midday, afternoon, evening, dusk or night. After dark, headlamps light your way, and so do the street lamps on the Möwenkai. Only the light changes, not the grip or the opponents. On a server it is always afternoon.
- **A wet track,** when you drive alone: "Weather" on the start screen has dry, damp and rain. The road is slippery then, most of all in its pools, which mirror the sky, and the GT3 and the touring car get rain tyres. Each weather has best times of its own. No drops fall yet, and races stay dry for now.
- **Tyres smoke when they lock or spin,** grass and gravel throw up dust, and rubber marks stay on the road, so you see on the next lap where you braked too late. Clean driving leaves nothing.
- **Make the display larger or smaller, and switch off what you don't need:** Settings, Display, "On the screen". The size goes from 60 to 125%, and times, map, gauges, tyres and the gap to the ghost each have a switch now. Radar, mirror and frame rate have moved there, and keep what you had set. In VR, the display has a size of its own.
- **Put each part of the display where you want it:** "Arrange the display", on the same page. Pull times, map, gauges, tyres, radar, mirror and the list on a server with the mouse, or use the sliders, and give each its own size. A right click puts a part back. VR keeps places of its own, by the sliders.
- **Practising a corner tells you more:** the map shows the piece and its corners, a line after each attempt says how it went, and after five attempts the car waits for a review of where the time went. Press X, or A on the gamepad, for one at any time. An AI agent can follow along and add its advice there.
- **The dark rubber on the road shows where cars drive.** It used to lie a little beside the best line. Now it is where the computer drives the roadster.
- **A racing line on the road,** if you want one: Settings, Display, "Racing line". Choose only the braking zones, or the whole line. Pale green means that your speed is fine, orange means brake now, and dark red that you are far too fast. It goes by your own best lap, so it moves with you as you get quicker, and in the wet it tells you to brake earlier. It works wherever the computer has practised with your car, so on all tracks of the game.
- **A new start screen.** Your car stands behind it, and what you want most is large and on top: Drive, Race and Multiplayer. A card beside it shows the track with your best lap. The controls are there only until you have driven once. After that you find them in the pause.
- **While a track loads, its outline fills with orange.** Another track no longer leaves you with a dark screen for a moment.
- **The menu moves a little,** and all its pages follow the same order. It never makes you wait: each press counts at once.
- **Your best times and ghosts start again,** since every lap is a little different now.
- Everybody needs the new version to play together, servers too.

I'd like to know: how does it feel in your steering wheel, and what kind of wheel is it? Is any place too rough or too smooth? In a race weekend, does your place at the start fit how you do in the race? Do you see your braking points against the evening sun, and at night? And does the racing line tell you to brake at the right moment?

## Practise a corner, points for contact, and VR as an experiment

- **Practise a corner again and again.** When you drive alone, press X, or A on the gamepad, a little before you brake, and again after the corner. Each attempt begins in the moving car, against your best one. You can also pick a piece of a recent lap that you watch.
- **Your own AI agent,** such as Claude, can look at your laps and set you exercises. Switch it on in Settings, Driving. It sends what it reads to its maker. `README.txt` says how to connect it.
- **Contact, spins, wall hits and leaving the road give points** in races against the computer. With too many you get the black flag, and your race ends. The rules are on the start screen under "Race". If they still say "Warnings" there, you only see the points: choose "Penalties". Servers have no points yet.
- **"Off the track" no longer shows in races.** The game speaks up when time gained costs you something.
- **VR, as an experiment.** Start the headset's software, such as SteamVR or WiVRn, and connect the headset. Switch on "VR headset" in Settings, Display, and start the game again. The menus need a gamepad, wheel or keyboard. We only tried a Quest 3 on Linux, and no headset on Windows yet.
- **Three monitors, also as an experiment:** Settings, Display, "Monitors". The window has to lie across all three. We can't try it ourselves, so tell me how it looks.
- **Test the graphics card** in Settings, Display, to see which quality suits it.
- The computer's drivers are the same as before. Better ones come later.
- Everybody needs the new version to play together, servers too. Your best times and ghosts stay.

I'd like to know: does practising help you, are the points fair, and does VR work with your headset?

## Two new tracks, and flags on servers

- **Rabenkamm,** a hilly track: up to a ridge and down again. Some bends show themselves late.
- **Möwenkai,** a street circuit through a harbour town, between walls all the way.
- **Choose the track** on the start screen, below the car. Each has its own best times. Servers can have them too: `track = rabenkamm.track` or `moewenkai.track` in `server.txt`.
- **Known: the computer's drivers brake too much around others,** so they are easy to pass. On the new tracks they are less tested, and on the Möwenkai they make more mistakes. Better ones come later.
- **Penalties against the computer.** Time gained off the road costs about twice as much, added at the finish, for the computer's drivers too. If you have changed settings before, choose "Penalties" in Settings, Race, Rules. "Warnings" is there as well.
- **Flags and warnings on servers,** the same for everybody, without penalties. `rules = off` in `server.txt` leaves them out.
- **Nobody can hit you while you drive the wrong way, stand in the way, or your connection stalls.** Others see your car half transparent then.
- **A hard hit against a wall makes the lap invalid,** from 15 km/h into the wall, on every track. Your best times stay.
- **After your first lap, a warning about time gained comes only from 0.5 s on.** Before, it could be wrong for quick drivers.
- **In the touring car, the computer's drivers race you in touring cars now.**
- Everybody needs the new version to play together, servers too. Older recordings of races against the computer can't be played any more.

I'd like to know: how do you like the new tracks, and does the Möwenkai run smoothly? Was any warning or penalty wrong or missing?

## A display in the car, and your own paint

- **The display in the GT3 and the touring car works.** It shows gear, speed, shift lights, lap times, tyres, ABS and traction control, and in a race your place and the gap to the car ahead. If that is enough for you, hide the gauges on the screen: Settings, Display, "Gauges in the cockpit".
- **Choose the paint of your car** from 13 liveries, on the start screen below the car. In a race no two cars have the same. On a server everybody sees yours, unless somebody there has it already: then you get another one.
- **See your car from the front** on the start screen while you choose it or its paint.
- **The lamps of all cars shine.** They don't light the road, since it is always day.
- **Your game changes to a server's track by itself,** as it does to its car. For a track of your own, everybody needs the same file.
- Everybody needs the new version to play together, servers too. Your best times, laps and recordings stay.

I'd like to know: can you read the display while you drive, and which liveries do you like or not?

## Two new cars, and a track that looks real

- **A GT3 car,** on slicks, with a V8 and a wing that presses it down harder the faster it goes. The computer's drivers race you in the same car. A server can have it too, with `car = gt3` in `server.txt`.
- **A touring car,** whose front wheels do the driving. It isn't finished: in races your opponents drive roadsters for now, and its best times may begin again later.
- **Choose the car** at the top of the start screen. Laps, the ghost and setups are kept for each one.
- **A track that looks real,** with forests, gravel, worn asphalt, guard rails and people on the stands. If the game is slow now, choose the low quality under Settings, Display.
- **Flags and warnings** when you race the computer: yellow and blue flags, the wrong way, "Off the track", and how much time you gained off the road. There are no penalties yet.
- **ABS no longer lets go of the brakes** when you come off the pedal for a moment and press it again.
- **The computer's drivers take more care around you.** They brake earlier when you brake or stand in the way. In return, they pass you less often when you defend.
- **Your best times begin again,** since the car brakes a little differently. Your old laps stay in the list, and the best of them is your ghost until there is a new one.
- **Known:** if you don't start in a race, the car behind you stays there too.
- Everybody needs the new version, servers too. Drives and races recorded with an older version can't be played any more.

I'd like to know: how do the new cars feel, are the warnings fair, and are the opponents too tame now when you defend?

## A mirror, a radar, and the computer fills the grid on a server

- **A radar** appears above the road when a car comes close. Its edge turns red where a car is beside you, and amber when one is behind.
- **A rear-view mirror** shows the road behind you while there are other cars. Both have a switch under Settings, Display. Without the mirror, the game is a little faster.
- **Race on a server even if few people come.** With `opponents = yes` in `server.txt`, the computer's drivers take the free places. `strength` says how quick they are.
- **Watch a race.** "Watch a race" on the page for races lets up to twelve of the computer's drivers race without you. Look on from beside the track, a helicopter or on board, or fly a camera yourself. It works on a server too.
- **Graphics as on television** when you watch: the order, gaps, names, fights, sector times and a map. `F1` to `F8` switch each one off, for your stream.
- **The computer's drivers get away faster** and are harder to pass at the start.
- **Clouds in the sky,** forests on the horizon, and a road that no longer looks like tiles. The dashboard no longer flickers.
- **Better tested than the last version,** and the safety proofs have run again. We tried the Windows version only on Linux, so tell me if it doesn't start.
- Everybody needs the new version, servers too. Races recorded with an older version can't be played any more.

I'd like to know: do the computer's cars drive smoothly on your screen, and is it fun to race them together with others? Do the mirror and the radar warn you early enough?

## Races, driving with others, and steering wheels

Nobody has started this version on a real Windows or Linux PC yet, and its safety proofs haven't run, so tell me if it doesn't start.

**Races**

- **Race up to 11 opponents.** Choose "Race" on the start screen, and how many, how strong and how many laps. They have your car and your physics. Cars touch, and there is a tow.
- There is no damage and no penalty yet.

**Drive with others, as an experiment**

- **Up to twelve people over the internet.** Under "Multiplayer", type the server's address and your name. First you drive freely, and then you race.
- **Anybody can run a server.** It's a download of its own. All need the same version.
- Only programs have played this yet, so expect surprises.

**Steering wheels, as an experiment**

- **Wheel and pedals work, and the wheel pushes back.** Set it up under Settings, Controls, "Steering wheel". Until then there is no force.
- **Nobody has tried this with a real wheel yet.**
- **Please be careful, above all with a direct-drive base.** Set its strength low in its own software first, know where its switch is, and take your hands off for the test of the motor. If the game freezes, the wheel may go on pushing until you switch the base off.
- Separate pedals with their own USB plug work too. The clutch works by itself. There are no handbrakes or H-shifters yet.

I'd like to know:
- Are the opponents fun and fair, and which strength suits you? Does the game run smoothly with 11 of them?
- Do other people drive smoothly on your screen, does your own car twitch, and are touches fair?
- Which wheel do you have, does it pull the right way, does it swing by itself on the straight, and which strength did you keep? Please send `wheel.txt` from the folder with your recordings.

## Ghosts, menus, car setup and a new car

- **Race your own ghost.** Your best lap drives with you as a see-through car. The gap to it is at the top of the screen, and each sector shows how you compare. Your ten quickest laps for each car and track are saved.
- **Watch it again.** Under "Laps" you can watch a saved lap, and in the pause your whole drive, in slow motion or up to four times as fast, also from cameras beside the track.
- **A start screen, a pause and settings** for gamepad, keyboard and mouse. Your settings are kept, and you can choose your own keys and buttons.
- **Car setup:** take Standard, Steady or Lively, or change bars, springs, differential, brakes and gears yourself. The page says what each one does. You can also tell it what bothers you about the car, and it changes the right value.
- **Tyres heat up and wear.** Slide a lot, and they get too hot and lose grip. For more of a challenge, start on cold tyres.
- **Kerbs with ribs** at the exits and in the medium corners, which you hear and feel in the gamepad.
- **A new car and new light:** a proper body, a cockpit with a driver, afternoon sun and shadows. If the game is slow, lower the quality or the resolution under Settings, Display.
- Recordings from older versions can't be played back any more.

I'd like to know: does the ghost help or distract you, did you find everything in the menus, does it run smoothly and on which graphics card, and can you see the braking points well in the shade?

## ABS, traction control and automatic shifting

- **ABS and traction control:** the wheels no longer lock when you brake fully, or spin when you accelerate. Switch them with 1 and 2, or left and right on the D-pad. A lamp beside the speed shows when each one works, and a gamepad rumbles.
- **Automatic shifting** is on at the start. Switch it with 3, or up on the D-pad. You can still shift by hand at any time.
- **Keyboard and mouse:** with ABS on, the brake now goes all the way down.
- Recordings from older versions can't be played back any more.

I'd like to know: does the car feel right, do the aids help or get in the way, and is the rumble too strong or too weak?

## The first test version

- One open sports car and one track, the Falkenbruchring, on Windows and Linux.
