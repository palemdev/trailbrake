"""After the comparison: what my model has to be told so that it meets the simulator, one thing at a time.

Unlike predict.py this was written with the crates' code and the simulator's results in view.
"""
import math
import predict as P

G = P.G


def with_pitch(run, height):
    """Repeats `run` with the load that the car's forward acceleration and its drag move between the axles. In a turn
    the nose points inwards, so part of the centripetal acceleration is along the car."""
    front, rear = P.WF, P.WR
    P.HS, P.H = height, (P.MS * height + P.MUF * P.RF + P.MUR * P.RR) / P.M
    moved, s = 0.0, None
    for _ in range(4):
        P.WF, P.WR = front - moved, rear + moved
        s = run()
        # The last part is the moment of rolling resistance on the wheels.
        moved = (-P.M * s['ay'] * math.sin(s['beta']) * P.H + P.CH['drag'] * s['v'] ** 2 * P.HS
                 + P.FT['rolling_resistance'] * P.M * G * P.RF) / P.L
    P.WF, P.WR = front, rear
    return s, moved


def cornering():
    print('PEAK on 50 m, with the pitch that I left out and the body at 0.470 m')
    for name, kw in (('as built', {}), ('open', dict(diff='open')), ('no trail', dict(trail=False)),
                     ('open, no trail', dict(diff='open', trail=False))):
        s, moved = with_pitch(lambda: P.skidpad(**kw), 0.470)
        print(f"  {name:15s} {s['ay']:.2f} m/s^2, front lighter by {moved:.0f} N, loads {[round(w[1]) for w in s['wheels']]}, "
              f"steer {s['delta']:.3f}, sideslip {s['beta']:.3f}")
    print('STEADY TURN, the same')
    for v, angles in ((20.0, (0.011527, 0.02, 0.04)), (30.0, (0.012,))):
        for name, kw in (('as built', {}), ('open', dict(diff='open'))):
            for d in angles:
                s, _ = with_pitch(lambda: P.cornering(d, v=v, **kw)[0], 0.470)
                w = s['wheels']
                print(f"  {name:8s} {v:.0f} m/s {d:.4f} rad: ay {s['ay']:.3f}, gain {s['rate'] / d:.3f} 1/s, shafts differ by "
                      f"{(w[2][3] + 0.013 * w[2][1]) * w[2][6] - (w[3][3] + 0.013 * w[3][1]) * w[3][6]:.1f} N m, "
                      f"moment {s['diff_moment']:.0f} N m, roll {math.degrees(s['phi']):.2f} deg, loads {[round(q[1]) for q in w]}")


def launch(driver, clutch, shift_at, gear_loss=True):
    """Like predict.straight, with a clutch law `clutch(engine, gearbox)` that gives the limit in N m."""
    p, dt = P.PT, 1e-4
    ratios = [g * p['final_ratio'] for g in p['gear_ratios']]
    height = (P.MS * 0.470 + P.MUF * P.RF + P.MUR * P.RR) / P.M
    v = x = t = wf = wr = kf = kr = shift = rate = acc = left = 0.0
    we, gear, passed, log = p['idle_speed'], 1, {}, []
    wn, z = 2 * math.pi * 1.9, 0.6
    peak = P.peak_slip(P.RT, 'forward', 2600)
    while v < 100 / 3.6:
        rate += dt * (wn * wn * (P.M * acc * height / P.L - shift) - 2 * z * wn * rate)
        shift += dt * rate
        nf, nr = P.WF - shift + 0.05 * v * v, P.WR + shift + 0.10 * v * v
        ff, fr = 2 * P.tyre(P.FT, kf, 0, nf / 2)[0], 2 * P.tyre(P.RT, kr, 0, nr / 2)[0]
        roll = min(v / 0.1, 1)
        gas = 1.0
        if driver:
            slip = (wr * P.RR - v) / max(v, 3.0)
            gas = min(max(2 * (1.4 - slip / peak), 0), 1)
        i = ratios[gear - 1]
        if left > 0:
            gas = 0.0
        te = gas * P.lut(p['torque'], we) - (1 - gas) * P.lut(p['engine_braking'], we)
        limit = 0.0 if left > 0 else clutch(we, wr * i, gas)
        # One implicit step of a clutch that either holds or slips.
        lump = 2 * p['wheel_inertia']
        ground = -fr * P.RR - 0.013 * nr * P.RR * roll
        gap = (we + dt * te / 0.12) - i * (wr + dt * ground / lump)
        tc = min(max(gap / dt / (1 / 0.12 + i * i / lump), -limit), limit)
        we += dt * (te - tc) / 0.12
        wr += dt * (tc * i * (p['efficiency'] if tc > 0 else 1 / p['efficiency']) + ground) / lump
        wf += dt * (-ff * P.RF - 0.013 * nf * P.RF * roll) / lump
        kf += dt * (wf * P.RF - v - v * kf) / 0.15
        kr += dt * (wr * P.RR - v - v * kr) / 0.15
        acc = (ff + fr - 0.39 * v * v) / P.M
        v, t = v + dt * acc, t + dt
        x += dt * v
        for mark in (5, 10, 15, 20, 25):
            if v >= mark and mark not in passed:
                passed[mark] = round(t, 2)
        if left > 0:
            left -= dt
            if left <= 0:
                gear += 1
        elif we >= shift_at * p['speed_limit']:
            log.append((gear, round(v * 3.6, 1), round(t, 2)))
            left = p['shift_time']
    return t, passed, log


def their_clutch(we, wg, gas):
    bite, span = 1.1 * 89.0, 785.4 - 89.0
    by_engine = (we - bite) / (span * (0.06 + 0.44 * gas))
    by_gearbox = (wg - bite) / (span * 0.06 * (1 + gas))
    return 320 * min(max(by_engine, by_gearbox, 0), 1)


def only_engine(we, wg, gas):
    bite, span = 1.1 * 89.0, 785.4 - 89.0
    return 320 if we - wg < 5 and wg > 178 else 320 * min(max((we - bite) / (span * 0.5), 0), 1)


def launches():
    print('LAUNCH in my integration, by clutch law and driver')
    print('  their clutch, their driver, shift at 0.97 ', launch(True, their_clutch, 0.97))
    print('  their clutch, full throttle, 0.998        ', launch(False, their_clutch, 0.998))
    print('  clutch by engine speed only, full throttle', launch(False, only_engine, 0.97))


if __name__ == '__main__':
    launches()
    cornering()
