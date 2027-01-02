# More tuning for gamepads and wheels

Status: 2027-01-02. Agreed by the owner and built that day, on the branch `input-tuning`. Not yet driven by anybody, and not yet felt on a real wheel.

A player asked on Discord for more advanced tuning, and praised today's defaults. So **the defaults stay as they are, to the last bit,** and whoever never opens the new rows notices nothing. Touch controls stay out. No limit of a wheel's force is loosened.

## Gamepad: five settings

On a page of their own, "Gamepad", which a button under Settings, Controls opens, beside "Steering wheel". They hold for every gamepad.

| Setting | What the player reads | Range | Default |
|---|---|---|---|
| Steering near the centre | For small pushes of the stick. Less is finer, more is more direct. Full stick stays the same. | 20 to 70% | 35% |
| Steering speed | On the way into a corner. Less is calmer. Catching a slide is never slower. | 50 to 150% | 100% |
| Stick's dead zone | The first part of the way, which does nothing. More, if the car steers by itself. | 0 to 30% | 12% |
| Triggers' dead zone | The same for throttle and brake. | 0 to 30% | 4% |
| Soft start of the brake | More makes light braking finer. The whole trigger still brakes fully. | 0 to 100% | 0% |

Steering speed changes only the way into a corner. As soon as the tail slides, the wheels turn against it at least as quickly as now. Letting go, and steering straight from one bend into the next, stay as they are.

## Wheel: two settings

On the wheel's page, kept for each wheel as its other settings are.

| Setting | What the player reads | Range | Default |
|---|---|---|---|
| Soft start of the brake | As above, for the pedal. | 0 to 100% | 0% |
| Minimum force | For small wheels with gears or belts. Less, if the wheel swings. It does less the higher the strength, and nothing from 80% on. (The page says the number for the wheel's own settings.) | 0 to 20% of the base, and never over 1.5 N m | 0% |

Both soft starts are `(1 - s) x + s x²`: at 100%, half the way brakes by a quarter.

## Measured

With the constants changed by hand in `game/input/lab` (gt3, roadster, touring) and `simlab/wheel`, and changed back.

- **Steering speed:** all checks pass at 50 and 150%. At 200%, the rumble no longer fits what the front tyres do in two of three cars, so it ends at 150%.
- **Near the centre:** 20 to 70% spins no car in any manoeuvre. At 20% the checks of how the stick feels at 30 km/h fail, as one would expect from a finer stick: they are for the default. At 100%, half the stick already gives up to 0.90 of the best turn.
- **Both at their upper or lower end,** with the finished settings: in the dry, no check fails in any of the three cars. In the rain, the roadster misses the lab's limits at two of the four corners. Most direct and quickest, a slide at 55 km/h is caught, but is over after 5.6 s instead of 5.5 (5.4 by default). Most direct and slowest, the rumble out of a corner comes 0.13 off what the front tyres do instead of 0.10. The limits are those of the defaults, and stay.
- **With the defaults,** the lab prints the same bytes as before for all three cars.
- **A minimum force of a fixed size makes some rims swing by themselves:** with 0.5 N m, 11 of 60 still swing after 8 s at 100% strength, and 8 of 60 on a slow base. Without one it is none. This is for a car's wheel that turns by 900 degrees.

## How the minimum force stays calm

It makes the force near the middle steeper instead of adding a fixed amount, and no steeper than it is at 80% strength without this setting, or at 40% on a slow base. So it does less the higher the strength is set, and from there on it adds nothing. It is for a small wheel at a low strength, where weak forces get lost.

**If the car's wheel turns by less than 900 degrees,** the same force is stronger at the rim and comes after a shorter way, so both numbers fall with the square of the range: at 540 degrees it adds nothing from 29% on, and at 270 from 8% on. A first version without this let up to 49 of 60 rims swing at 360 degrees. The review found it.

It goes in before the limiter, which keeps the last word, and no limit has changed. Tried with 60 rims, three delays and all three cars, with and without the strongest bumps:

- Wherever it adds something, from 5% strength on, none swings, from 270 to 1440 degrees. `wheel_lab check` keeps three of these ranges.
- **At narrow ranges and higher strengths, rims swung without it too.** That was older than this setting: at the start strength of 40%, with normal bumps, 2 to 10 of 60 at 540 degrees and a delay of 5 + 5 ms, 15 to 21 at 10 + 10 ms, and about 31 at 360 degrees and 3 + 3 ms. Since 2027-01-02 the strength itself is held to what a range takes, see "Narrow ranges" in [M3-WHEELS.md](M3-WHEELS.md).
- At 3% strength, up to 5 of 60 do. The page has no strength between 0 and 5%.
- With a motor that turns the sign round, the rim gets no quicker. At 40% strength, 48 of 48 are locked or at rest, as without it. At 20% it is 35 instead of 38, and the review found 17 instead of 34 at 8%. More of them are locked than without it, but fewer stay at rest, since the force now overcomes their friction. The setup has to find the direction, as before.

## Left out, and why

- **Speed sensitivity:** full stick already turns the wheels further than the tyres can use at each speed. More would only scrub the tyres and make the stick coarser.
- **Smoothing of the wheel's force:** it delays the force, and delay is what makes a rim swing. Damping is there for a calmer rim. It would also take away the bumps that another tester misses.
- **A steering curve for the wheel:** the rim is tied to the road wheels, and "The car's wheel turns by" sets how quick it is.
- **The far end of stick and triggers, a curve for the throttle, and profiles for each car:** nobody has asked, and each makes the list longer.

## How it is built

1. **Gamepad.** Five rows in `game/settings/src/all/table.rs` with a tab of their own, as for the monitors, and a page. `Devices` gets the dead zones and the soft start, the filter the other two. Tests: the defaults give the same bits as before, and both ends keep within range. The lab drives both ends too.
2. **Wheel,** on top of the branch `road-feel-wheel`. Two optional fields in `steering-wheel.txt`, written only if they aren't 0, so that files from before stay valid and an older game still reads one that doesn't use them. `simlab/wheel` tries the most minimum force that each strength allows.
3. **Test version "Tuning"** with both, a review by a fresh agent, and the owner's word.

Recordings, best laps and servers are untouched: they hold what the car got, after all this.
