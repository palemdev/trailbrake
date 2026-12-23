# The chassis

What `sim/chassis` computes, derived on its own so that the code can be checked against it, and what the tests and the lab found. Units are SI, and angles are in rad unless a unit is given.

## Frames and signs

- World and body: x forward, y left, z up. The body's axes have their origin at the body's centre of mass, and turn with it.
- Wheels: front left, front right, rear left, rear right. `side` is +1 on the left and −1 on the right. `end` is +1 in front and −1 at the rear.
- Contact: `normal` n is the ground's, `forward` is where the wheel rolls in the ground's plane, and `left` = n × forward.
- Turning about +y puts the nose down. A wheel that rolls forwards spins about +y (its axle, to the left).
- Travel q is positive in bump. Steering, lean and rack force are positive to the left.

## Motion

The state has the body's position, orientation and velocities, and each wheel's travel q along the body's z axis. That is ten degrees of freedom. Wheel spin belongs to the powertrain.

A wheel is a point mass m at r = (position, side · track/2, design height + q). Its acceleration in the body's axes is

    a + α × r + ω × (ω × r) + 2 ω × (0, 0, q') + (0, 0, q'')

Along x and y the wheel's mass moves with the body. Along z only the strut and the links hold it. Eliminating the four q'' leaves six linear equations for a and α, which `respond` solves. Gravity acts on all parts alike, so it is added at the end. The step is semi-implicit Euler.

### Forces through the links

A link does no work of its own. So the force along q that some load makes is the work it does per metre of travel. Per metre of bump:

| What moves | By | Parameter |
|---|---|---|
| The contact point, sideways | s = side · 2 · roll_centre / track, to the left | `roll_centre` |
| The wheel's centre, along x | c = end · drive_slope | `drive_slope` |
| The contact point turning with the upright, along x | b = end · brake_slope | `brake_slope` |
| The upright, about the axle | u = (c − b) / hub height | |
| The wheel's top, to the left | λ = side · d(camber)/dq | `camber` |

With the tyre's force (Fx, Fy) in the body's axes, the torque T_u that the upright holds, the wheel's heading f and the gyroscopic moment M (below), the wheel feels along +z

    N + s Fy + c Fx − u T_u − λ (M · f) − strut

and the body feels the opposite of all but N.

- **Outboard brake.** The upright holds all the torque, T_u = Fx · hub height when steady, so the links carry b · Fx. The strut has N − b |Fx| in front: anti-dive.
- **Drive through shafts from a differential on the body, or an inboard brake.** T_u = 0, and the links carry c · Fx.
- **A live axle or a motor in the hub.** T_u is the drive torque, and b counts again.

Which one it is depends only on what the caller puts into `WheelForce::upright_torque`. The roadster has outboard brakes and shafts.

As percentages, with wheelbase L, the whole car's centre of mass at h and the axle's share of the braking force p:

    anti-dive (front) or anti-lift (rear) = p · brake_slope · L / h
    anti-squat = drive_slope · L / h          (rear-wheel drive)

Slopes are the parameters since they are the suspension's own. The percentages change with the brake balance. They change how the load gets to the tyre, and not how much.

| Roadster | brake_slope | drive_slope | Percent |
|---|---|---|---|
| Front | 0.050 | −0.042 | 18% anti-dive |
| Rear | 0.148 | 0.030 | 23% anti-lift, 16% anti-squat |

These are moderate guesses for a double-wishbone sports car. No measured numbers were found, only forum posts, which `roadster.car` names.

### Spinning wheels

A wheel with the angular momentum H = I ω_w along its axle e puts M = e × (ω_body − λ q' f) H on its bearing. It does no work: what the body's turning gives, the leaning takes.

They matter a little. At a lateral acceleration a_y, the yaw rate is a_y / v and H = I v / R, so the roll moment ΣI a_y / R doesn't depend on speed. Here it is about 130 N m per g, 3% of what rolls the body: 2.69 becomes 2.77 degrees per g. The larger effect is at the steering rack, when a front wheel leans quickly over a kerb: some 500 N at 30 m/s.

The engine is left out. Its 0.12 kg m² at 7000 rpm are 88 kg m²/s. A yaw rate of 0.5 rad/s makes that 44 N m of pitch, or 19 N on an axle.

## Contact

Each wheel meets a plane, which may be another one at each step. With d the hub's height over it along n, the tyre is pressed in by x = R − d and pushes with

    N = k x − c · min(x / 5 mm, 1) · d'         and never less than 0

The damping fades in over 5 mm. Without that, a landing at 2 m/s began with a blow of 600 to 1000 N in one step. The contact point is below the hub along n, also when the wheel leans.

A wheel feels the height at one point. It can't roll over an edge as a round tyre does, so a true step presses the tyre in at once: 5 cm add about 10 kN in one step, and lift the car without slowing it. **The road should spread its edges over about the length of the contact patch, 0.10 to 0.15 m.** Slopes do slow the car, through the normal.

## Steering

- **Ackermann.** With the mean angle δ, k = side · ackermann · (track/2) / wheelbase: angle = δ + atan2(k sin²δ, 1 − k sin δ cos δ). This makes the cotangents of the two angles differ by ackermann · track / wheelbase. At 1, both wheels roll about one centre on the rear axle's line. The car had 0, parallel. It now has 0.47, from the angles in the workshop manual of the MX-5 of 2008: 34.5° and 29.8° at full lock.
- **Caster.** The steering axis leans back by trail / R, so a steered wheel leans into the turn by that times sin(angle): 2° at full lock.
- **Bump steer** is the `toe` table. It toes out in bump in front, which adds understeer.
- **Rack force** = Σ over the front wheels of (aligning moment − trail · Fy + M_z) / steering_arm. In a left turn it is negative: it centres.

The roadster's rack force grows by 1800 N per g, and is largest at 0.90 g with 1402 N. Beyond that the tyres' own trail goes, and the steering gets lighter just before the grip ends. By hand, near the centre: the front axle has 4.6 kN per g on 0.021 m of trail and about 0.026 m of the tyre's own, over 0.12 m of arm. **No published measurement was found to compare this with.** The sign, the peak and its place are plausible, and the size is only as good as the trails.

## Air

Drag is −(drag · v_x, side_drag · v_y, drag · v_z) |v| in the body's axes, at `drag_height`, so drag above the centre of mass lifts the nose. Downforce acts at each axle and goes by v_x², only forwards. In a slide the car is braked by its flank and loses downforce.

Drag at 50 m/s is 975 N. On 0.03 m above the body's centre of mass that moves about 12 N to the rear.

## Checks

`tools/rbuild test //sim/chassis:test`. All numbers there are by hand or from another model.

| Check | Result |
|---|---|
| Momentum, angular momentum and energy with changing forces, torques, spins and slopes | Errors go with the step. Of 40 kJ: 10 J at 1 ms, 1.8 J at 0.1 ms, 0.19 J at 0.01 ms |
| A second model, `reference/transient.py` (Kane's method, Runge-Kutta): steering, braking, drive and a bump at once | 9.3 mm apart at 1 ms, 0.93 mm at 0.1 ms and 0.09 mm at 0.01 ms |
| Static loads, load transfer, roll, pitch | Closed forms |
| Anti-dive and anti-squat for all three ways to hold a torque | Struts within 4 N of 376 N. At 100% the axle stays still |
| Valley and crest of 100 m radius | m (g ± v²/r) within 0.5% |
| 10° bank at the speed that needs no grip | m g / cos 10° within 1 N, and the car stays on its circle |
| Drop from 20 cm | 7.6 kN on a wheel, no step above 0.8 kN, no energy gained, still again |

## On rough ground

`bazel-bin/simlab/ride/ride ground content/cars/roadster.car FOLDER`, with the whole car. `simlab/ride/plot.py FOLDER` draws it.

| Case | Load of a wheel, N | Travel, mm | Rack, N | |
|---|---|---|---|---|
| 5 cm step at 30 m/s | 750 to 13,275 | −4 to 42 | 0 | |
| 4 cm kerb under the left wheels, 30 m/s | 0 to 8935 | −24 to 32 | −544 to 414 | 0.27 m off its line |
| Sawtooth of 2.5 cm by 0.4 m, 30 m/s | 0 to 6945 | −11 to 12 | −301 to 190 | 0.34 m off its line |
| 20 cm drop, standing | 0 to 7073 | −54 to 62 | 0 | |
| 20 cm ledge at 30 m/s | 0 to 7461 | −54 to 64 | 0 | |
| 2 m crest at 35 m/s | 0 to 18,041 | −71 to 115 | 0 | Flies for 1 s, then the body goes 173 mm down |
| Foot of an 8% hill at 40 m/s | 354 to 9133 | −8 to 76 | 0 | |
| 10° bank, 100 m, 30 m/s | 1326 to 4273 | −17 to 29 | −1384 | |

In the last half second no load moves by more than 0.4 N. After the crest the body would touch the ground, which is for `sim/sim` to handle.

**The step.** With 0.5 and 2 ms the peaks stay within 3% of those at 1 ms. Up to 3 ms everything is quiet. At 4 and 6 ms a standing car trembles by 16 to 40 N after a landing. By the equations, a front wheel diverges at 9 ms. The game's 1 ms has a margin of 3, or 9 before it breaks.

## On the plane

`ride plane content/cars/roadster.car`, and `simlab` for the last four rows. "Before" is the car without anti-dive, Ackermann, gyroscopic moments, side drag and caster lean.

| | Before | After |
|---|---|---|
| Understeer gradient, 50 m circle | 1.005 deg/g | 1.022 deg/g |
| The same, 150 m | 1.149 deg/g | 1.152 deg/g |
| Roll | 2.69 deg/g | 2.77 deg/g |
| Pitch when braking at 0.6 g | 1.65 deg/g | 1.34 deg/g |
| Front travel when braking at 0.9 g | 29.9 mm | 24.1 mm |
| Pitch when pulling at 0.4 g | −1.84 deg/g | −1.74 deg/g |
| Lateral limit, 50 m circle | 0.952 g | 0.957 g |
| Skidpad in `simlab` | 9.334 m/s² | 9.379 m/s² |
| 0 to 100 km/h | 5.562 s | 5.563 s |
| 100 to 0 km/h | 36.11 m | 36.15 m |
| Yaw response, to 90% | 0.166 s | 0.168 s |

## Values that were questioned and stay

The review of M1b asked about these. The owner likes how the car drives, so each stays until something measured or felt speaks against it.

- **Weight split, 47% in front.** Usual for a light car with rear-wheel drive and its engine behind the front axle, or ahead of the rear one. The car file doesn't say which.
- **Yaw inertia.** The body's 1200 kg m² is m a b. By hand, the wheels add 56 · (1.245² + 0.74²) + 64 · (1.105² + 0.75²) = 232, so the whole car has 1432. For the whole car m a b is 1000 · 1.246 · 1.104 = 1376. At a ratio of 1.04, a push at one axle hardly moves the other one sideways, which makes for a car that answers at once.
- **Rebound, 0.8 of critical** against 0.5 in bump. That is firm, as on a sports car's dampers. A wheel follows the road less well behind a crest, and the body settles in one move.
- **Load sensitivity, 0.08.** 0.12 cost half a second a lap in M1c, and led to no better balance.
- **Caster, 4°.** More would centre the steering harder. Only a wheel with force feedback can show whether that is wanted, so it waits for M3.

## Left out

- The wheel's mass moves only along z. The swing of the links reaches the tyre and the forces, but not the mass.
- Brakes and wheel spin are measured against the body, not against the upright, which turns by 0.3 to 0.4 rad per metre of travel.
- The part of the aligning moment along a leaning axle goes to the body.
- There is no scrub radius, so braking on one side doesn't pull at the wheel. Force feedback will want it. Steering doesn't lift the car either.
- The gyroscopic moment of the steering's own rate, since the state doesn't keep the last angle.
- Yaw moment of the side wind force, and lift that grows as the car slides.
