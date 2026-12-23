# Predictions, written before the simulator

From `predict.py`, whose raw output is in `predictions.txt`. Read so far: `roadster.car`, the doc comments on the
crates' structs, the plan and the M0 notes. Not read: any function body, `s2_simlab`, or simulator output. Two things
could bias me: the comments in the car file state some of its author's results (0.45 deg/g, 248 km/h), and the review
brief says that the author's launch and cornering estimates were 11% and 28% off, that a clutch slip at twice idle
fixed the first, and that differential and trail fixed the second.

| Quantity | Prediction | Uncertainty | Where the uncertainty comes from |
|---|---|---|---|
| Wheel loads at rest | 2304.3 N front, 2600.7 N rear, sum 9810 N | 0.1% | |
| Body's centre of mass at rest | 0.4580 m, nose up 0.37 mrad, travel 0 | 0.1 mm | If the design height already counts the tyre's sink: 0.470 m |
| 0 to 100 km/h, full throttle | 5.45 s | 5.3 to 5.7 s | The clutch law isn't documented. 5.51, 5.44 and 5.34 s for slip at 120, 178 and 300 rad/s |
| Shifts at the limiter | 57.6 and 86.2 km/h, after 2.7 and 4.3 s | 2 km/h, 0.2 s | Wheel slip and radius. The limiter is the best shift point in every gear |
| Top speed | 68.1 m/s = 245 km/h at 7400 rpm in sixth | 1.5% | Rolling radius: 0.30 m loaded, or nearer 0.306 |
| 100 to 0 km/h, best | 38.3 m | 37 to 40 m | Driver. Pedal in proportion to the front load; 33.7 m is the bound for any balance |
| Lateral acceleration, 20 m/s, 0.02 rad | 2.41 m/s^2 (open differential: 2.79) | 5% | Coast or drive torque at the axle, and how the lock builds up near zero |
| Lateral acceleration, 20 m/s, 0.04 rad | 5.03 m/s^2 (open: 5.50) | 5% | Same |
| Understeer gradient | 0.80 deg/g from 0.02 to 0.03 rad (open: 0.73) | 0.15 deg/g | Tyre trail adds 0.15 to the car file's 0.45, camber and toe the rest |
| Understeer near zero | Much higher: 3 deg/g at 0.4 m/s^2 | Factor 1.5 | A locked axle resists yaw until its friction gives, at about 1 m/s^2 |
| Peak, 50 m radius | 9.64 m/s^2 = 0.98 g at 22 m/s, front axle first | 3% | Tyre load law 1%, combined slip and camber 2% |
| Same, open differential | 10.2 m/s^2 | 3% | The differential costs 5%, with 530 N m against the turn |
| Same, no tyre trail | 9.73 m/s^2 | 3% | Trail costs 1% |
| Yaw rise 10 to 90%, 20 m/s | 187 ms (223 ms without relaxation) | 15% | Relaxation and lock |
| Yaw gain, 20 m/s, 2.5 m/s^2 | 6.0 to 6.3 1/s (open: 7.0 to 7.2) | 5% | Linear 6.30, two-track 6.03 |
| Yaw rise and gain, 30 m/s | 187 ms, 7.3 1/s (open: 217 ms, 9.0 1/s) | 15%, 8% | Same |

Assumptions:

- Quasi-static loads. Pitch follows the acceleration as a mode of 1.9 Hz with 0.6 of critical damping.
- Suspension and tyre springs act in series in roll. Roll centres carry their share of the side force straight across.
- Grip falls linearly with load, 8% from 2500 to 5000 N. A power law is the alternative run.
- Combined slip by similarity: both slips are normalised by their peaks.
- Camber acts as an extra slip angle, so it doesn't raise the peak.
- Tyre trail falls to zero a little past the peak.
- Hub height is both the rolling radius and the lever of the forward force.
- The differential's lock works against the difference in wheel speed, so in a turn it takes torque from the outer
  wheel until that wheel slips more than the inner one.
- During a shift the engine turns freely. Afterwards the clutch passes 320 N m until the speeds meet.
- The brakes work with the engine disengaged.
