# Review of S2's physics

I found no error of sign, unit, frame or force balance. The findings are two modelling choices that matter for feel,
one weak check, and small things. `predict.py` was committed before the simulator was read or run (cb2c28a).
`run.sh` builds and runs `probe.rs`, whose output is `probe.txt`; `explain.py` closes the gaps, output `explain.txt`.

## Findings

1. **Medium. The automatic clutch dumps its full capacity at 2.5 m/s and breaks traction.**
   `s2_powertrain/src/all/gearbox.rs:132-136` closes the clutch by gearbox speed over 84 rad/s, whatever the slip.
   At full throttle the engine is at 285 rad/s and the gearbox at 119; 0.1 s later both are at 277 and the wheels
   slip by 3 m/s. The clutch may pass 320 N m, about 13.6 kN at the road, where the tyres hold 7.6 kN. Plain full
   throttle takes 6.68 s to 100 km/h, against 5.56 s with simlab's traction-controlling driver. In my integration,
   closing by engine speed alone gives 5.37 s at full throttle without wheelspin. Fix: let the gearbox branch close
   the clutch only near the engine's speed, or widen its span to the launch speed.
2. **Medium. The hub's height over the ground is also the rolling radius.** `s2_chassis/src/all/contact.rs:48`, used
   for slip at `s2_sim/src/all/compose.rs:179`. A real tyre's effective radius changes far less with load. Here the
   outer rear wheel shrinks enough to give over half of the slip across the differential in a turn (0.59% of 1.05% at
   1.2 m/s^2). With tyres three times as stiff, which cuts the effect to a third, 0.005 rad at 20 m/s gives 0.510
   instead of 0.436 m/s^2 (+17%), and the 50 m peak rises by 0.9%. `estimate.rs:217` copies the assumption, and so
   does my model, so neither could have found it. Fix: a slip radius that follows about a third of the sink, used in
   the wheel's torque balance too, so that no power appears from nowhere.
3. **Medium. The corner check is one point, where the differential is just at its limit.** `manoeuvres.rs:139`: 93.5
   N m across the shafts, limit 93.2. A 10% margin there could hide a tyre error behind the differential. Fix: run it
   at two angles, and again with preload, ramp and trail at 0. All of those agree with my model within 1.5% today.
   Skidpad and step steer have no check yet. The plan's 10% against a linear bicycle fails for this car unless that
   model has the differential: at 30 m/s the textbook gain is 9.05 1/s, and the simulator gives 5.86.
4. **Low. A "1.5-way" differential that is 2-way.** `driveline.rs:31` takes the size of the torque, so it locks as
   much on a lifted throttle as under power. The car file calls it 1.5-way. Fix: a second ramp for coasting, or the
   comment.
5. **Low. The locking limit lags by one pass.** `driveline.rs:17`. With loaded wheels it is exact. With both rear
   wheels unloaded it is 10% high (215 N m, 196 by the formula). Fix: a third pass, or say so in the comment.
6. **Low. Comments in `roadster.car`.** Top speed is 245 km/h at 7420 rpm, not 248 at 7180. The body rolls 2.7
   degrees per g, not 2.0, since tyres give too and gravity pulls on the leaning body. `estimate.rs:45` puts the hubs
   at the unloaded radius, which is 0.3% on the mass height.

## The two corrected estimates

**Cornering: right in itself.** By hand at 1.218 m/s^2 and 20 m/s, a locked rear axle would need a slip difference of
1.5 * 1.218 / 400 + 363 / 210000 / 0.2936 = 1.05%, so 24 * 2601 * 0.0105 * 0.2936 = 192 N m across the shafts. The
limit is 60 + 0.35 * 94.7 = 93 N m, so it slips at its limit. That is 93.5 / 0.2936 = 318 N, plus 5 N of rolling
resistance, at 0.75 m: 242 N m against the turn, which is what the simulator has. Over the wheelbase that is 103 N more
in front and less behind, 0.0027 rad of steering, or 0.36 m/s^2. With an open differential the simulator gives 1.574,
so 1.21 is due and 1.218 comes out. The sign is right: the inner wheel drives. Trail takes another 4% (1.636 to 1.574).
The change isn't a fit, but see finding 2 for the radius term.

**Launch: right in kind, and its number is a guess.** A clutch has to slip from rest, and the flywheel's surplus has to
go somewhere. But the simulated clutch doesn't slip at twice idle: the engine climbs to 285 rad/s, 3.2 times idle.
Factors of 1, 2 and 3 give 5.53, 5.40 and 5.30 s, so the guess moves the result by 4% in all, and 1 would have fitted
better than the 2 that was chosen. It hides no physics error: with the simulator's clutch law and driver, my own
integration takes 5.572 s and the simulator 5.564. The 3.1% that remain are finding 1. The earlier version isn't in the
history, so I can't say what the 11% was.

## Predictions against the simulator

"Explained" is my model with what I had left out: the body at 0.470 m, and the load that drag, rolling resistance and
the forward part of the centripetal acceleration move to the rear.

| Quantity | Predicted | Simulator | Off | Explained |
|---|---|---|---|---|
| Wheel loads | 2304.3, 2600.7 N | 2304.3, 2600.7 N | 0 | |
| Body's centre of mass | 0.4580 m (0.470 if the design height counts the tyre's sink) | 0.4702 m | 12 mm | The second reading holds. 0.16 mm is jacking from static camber thrust |
| 0 to 100 km/h | 5.45 s (5.3 to 5.7) | 5.56 s; 6.68 s at plain full throttle | +2%; +23% | 5.57 and 6.79 s |
| Shifts | 57.6 and 86.2 km/h | 55.3 and 83.2 km/h | -4% | 55.9 and 83.9: simlab shifts at 97% of the limit |
| Top speed | 68.1 m/s, 7400 rpm | 68.17 m/s, 7422 rpm | 0 | |
| 100 to 0 km/h | 38.3 m | 37.8 m, same driver; 37.06 m in simlab | -1%, -3% | simlab's car has pitched before the timing starts |
| 20 m/s, 0.02 rad | 2.41 m/s^2 | 2.349 | -3% | 2.369 |
| 20 m/s, 0.04 rad | 5.03 m/s^2 | 4.875 | -3% | 4.916 |
| Same, open differential | 2.79, 5.50 | 2.721, 5.322 | -2%, -3% | 2.732, 5.352 |
| Understeer, 0.02 to 0.03 rad | 0.80 deg/g (open 0.73) | 1.03 (open 0.93) | +0.2 | Over my 0.15; the lateral accelerations agree within 1% once explained |
| Peak on 50 m | 9.64 m/s^2 | 9.25 | -4% | 9.34 |
| Same, open; no trail | 10.18; 9.73 | 9.70; 9.36 | -5%; -4% | 9.75; 9.42 |
| Yaw rise, 20 m/s | 187 ms | 181 ms | -3% | |
| Yaw rise, 30 m/s | 187 ms | 177 ms | -5% | |
| Yaw gain, 20 m/s | 6.0 to 6.3 1/s | 5.93 | -1% | 5.92 |
| Yaw gain, 30 m/s | 7.3 1/s, linear | 5.86 | -20% | 5.90. The linear model lacks camber, toe and the load that moves rearwards |

## Right, and how I know

- **Newton and Euler.** Momentum and angular momentum of the five bodies match the outside forces for 2000 random
  states, attitudes and slopes, to 0.03 N and 0.02 N m. Both shrink with the step.
- **The inside of the suspension.** The power into the bodies matches the contact speeds, struts, dampers, bars and
  roll-centre links within 1 W, which also shrinks with the step.
- **Heading.** The same drive from another heading ends 3e-13 m apart.
- **By reading.** Signs of toe, camber, camber thrust, trail and rack force; reaction of brakes and shafts on the body;
  reverse; efficiency on drive and overrun; solver for clutch, lock and brakes.
- **Coast-down.** 465 N at 29.3 m/s, 464.5 N by hand.
- A front bar twice as stiff lowers the peak. Reverse steers the right way and stops. A 20 cm drop settles.

## Not checked

- Rattle's own compiler, the proofs, and `s2_simlab`'s replay, thread and timing code beyond seeing its checks pass.
- Creep at rest, which someone else is fixing.
- Halving the timestep, since `DT` is a constant. Bumps, kerbs, driving on banks, grip other than 1.
- Behaviour far past the limit: spins, long slides, a locked wheel while steering.
- Shared assumptions. My model also has linear load sensitivity, combined slip by similarity and the loaded radius as
  rolling radius, as the simulator does, so agreement says nothing about whether real tyres behave that way.

## After the fixes

Findings 1 to 6 were fixed on 2026-12-23. `probe.txt` is this probe's output before them, and `probe_after.txt` after. The probe itself only gained the new field `rolling_limit`. Plain full throttle to 100 km/h went from 6.68 s to 5.52 s, and lateral acceleration at 0.005 rad and 20 m/s from 0.436 to 0.509 m/s^2, where finding 2 predicted 0.510.
