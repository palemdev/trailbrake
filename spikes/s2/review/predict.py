"""An independent model of the roadster, for the review of S2.

Written from data/roadster.car and the doc comments on the crates' structs only, before the crates' function
bodies, s2_simlab or any simulator output were read. It is not a port: every manoeuvre has the simplest model
that holds its physics, with its own integration. Run: python3 predict.py
"""
import math
import os

G = 9.81
HERE = os.path.dirname(os.path.abspath(__file__))


def read_car(path):
    car, part = {}, None
    for line in open(path):
        line = line.split('#')[0].strip()
        if not line:
            continue
        if line[0] == '[':
            part = car.setdefault(line[1:-1], {})
            continue
        key, text = [s.strip() for s in line.split('=')]
        if ':' in text:
            part[key] = [tuple(float(x) for x in p.split(':')) for p in text.split(',')]
        elif ',' in text:
            part[key] = [float(x) for x in text.split(',')]
        else:
            part[key] = float(text)
    return car


CAR = read_car(os.path.join(HERE, '..', 'data', 'roadster.car'))
CH, FA, RA, PT, FT, RT = (CAR[k] for k in ('chassis', 'front_axle', 'rear_axle', 'powertrain', 'front_tyre', 'rear_tyre'))


def lut(points, x):
    if x <= points[0][0]:
        return points[0][1]
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return points[-1][1]


# ---- masses and geometry -------------------------------------------------------------------------------------
MS = CH['sprung_mass']
MUF, MUR = 2 * FA['unsprung_mass'], 2 * RA['unsprung_mass']
M = MS + MUF + MUR
L = FA['position'] - RA['position']
WF = (MS * -RA['position'] / L + MUF) * G            # front axle load at rest
WR = (MS * FA['position'] / L + MUR) * G
A, B = L * WR / (M * G), L * WF / (M * G)            # whole car's centre of mass to the axles
SINK_F, SINK_R = WF / 2 / FA['tyre_stiffness'], WR / 2 / RA['tyre_stiffness']
SINK = SINK_F + (SINK_R - SINK_F) * FA['position'] / L
RF, RR = FA['tyre_radius'] - SINK_F, RA['tyre_radius'] - SINK_R   # hub heights, taken as rolling radii
HS = CH['mass_height'] - SINK                        # body's centre of mass, tyres loaded
H = (MS * HS + MUF * RF + MUR * RR) / M


# ---- tyre ----------------------------------------------------------------------------------------------------
def mu(t, way, load, form='linear'):
    x = max(load, 1.0) / t['nominal_load']
    s = t['load_sensitivity']
    f = 1 - s * (x - 1) if form == 'linear' else x ** math.log2(1 - s)
    return t['grip_' + way] * f


def magic(t, way, slip, load, form='linear'):
    d = mu(t, way, load, form)
    c, e = t['shape_' + way], t['curvature_' + way]
    u = t['stiffness_' + way] * slip / (c * d)
    return load * d * math.sin(c * math.atan(u - e * (u - math.atan(u))))


def peak_slip(t, way, load, form='linear'):
    c, e = t['shape_' + way], t['curvature_' + way]
    target = math.tan(math.pi / 2 / c)
    lo, hi = 0.0, 20.0
    for _ in range(60):
        u = (lo + hi) / 2
        lo, hi = (u, hi) if u - e * (u - math.atan(u)) < target else (lo, u)
    return lo * c * mu(t, way, load, form) / t['stiffness_' + way]


def tyre(t, kappa, tan_alpha, load, form='linear'):
    """Forces along and to the left of the wheel. Combined slip by similarity: both slips are scaled by the slip
    of their peak, the pure curves are read at the length of that vector, and split by its direction."""
    if load <= 0:
        return 0.0, 0.0
    kp, ap = peak_slip(t, 'forward', load, form), peak_slip(t, 'left', load, form)
    x, y = kappa / kp, tan_alpha / ap
    rho = math.hypot(x, y)
    if rho < 1e-9:
        return t['stiffness_forward'] * load * kappa, t['stiffness_left'] * load * tan_alpha
    return magic(t, 'forward', rho * kp, load, form) * x / rho, magic(t, 'left', rho * ap, load, form) * y / rho


# ---- straight line -------------------------------------------------------------------------------------------
def straight(v0, control, stop, start_gear=1, slip_at=None, brakes=0.0, dt=1e-4, form='linear', in_gear=True,
             shift_at=0.998):
    """Speed, front and rear wheel pairs, engine and clutch, with load transfer through a pitch mode of 1.9 Hz
    and 0.6 of critical damping. `slip_at` is the engine speed the launch clutch settles at."""
    v, x, t = v0, 0.0, 0.0
    wf, wr = v0 / RF, v0 / RR
    ratios = [g * PT['final_ratio'] for g in PT['gear_ratios']]
    gear, left = start_gear, 0.0
    we = max(PT['idle_speed'], wr * ratios[gear - 1]) if in_gear else PT['idle_speed']
    cap, idle = PT['clutch_capacity'], PT['idle_speed']
    kf = kr = 0.0
    shift, shift_rate, acc = 0.0, 0.0, 0.0
    wn, z = 2 * math.pi * 1.9, 0.6
    log = []
    while not stop(v, x, t) and t < 200:
        shift_rate += dt * (wn * wn * (M * acc * H / L - shift) - 2 * z * wn * shift_rate)
        shift += dt * shift_rate
        nf = max(WF - shift + CH['downforce_front'] * v * v, 0)
        nr = max(WR + shift + CH['downforce_rear'] * v * v, 0)
        for_f = 2 * tyre(FT, kf, 0, nf / 2, form)[0]
        for_r = 2 * tyre(RT, kr, 0, nr / 2, form)[0]
        roll = math.tanh(v / 0.1)
        rrf, rrr = FT['rolling_resistance'] * nf * RF * roll, RT['rolling_resistance'] * nr * RR * roll
        gas = control(v, t) if left <= 0 else 0.0
        te = gas * lut(PT['torque'], we) - (1 - gas) * lut(PT['engine_braking'], we)
        if we >= PT['speed_limit']:
            te = -lut(PT['engine_braking'], we)
        tc = 0.0
        if in_gear and left <= 0:
            i = ratios[gear - 1]
            limit = cap
            if gear == 1 and slip_at:
                full = idle + (slip_at - idle) * cap / lut(PT['torque'], slip_at)
                limit = cap * min(max((we - idle) / (full - idle), 0), 1)
            tc = min(max(60 * (we - wr * i), -limit), limit)
        we = max(we + dt * (te - tc) / PT['engine_inertia'], 0.6 * idle)
        drive = 0.0
        if in_gear and left <= 0:
            drive = tc * i * (PT['efficiency'] if tc > 0 else 1.0)
        pedal = brakes(t, nf) if callable(brakes) else brakes
        bf, br = pedal * PT['brake_torque'] * PT['brake_bias'], pedal * PT['brake_torque'] * (1 - PT['brake_bias'])
        wf = max(wf + dt * (-for_f * RF - rrf - bf) / (2 * PT['wheel_inertia']), 0.0)
        wr = max(wr + dt * (drive - for_r * RR - rrr - br) / (2 * PT['wheel_inertia']), 0.0)
        kf += dt * (wf * RF - v - abs(v) * kf) / FT['relaxation_forward']
        kr += dt * (wr * RR - v - abs(v) * kr) / RT['relaxation_forward']
        acc = (for_f + for_r - CH['drag'] * v * v) / M
        v += dt * acc
        x += dt * v
        t += dt
        if left > 0:
            left -= dt
        elif in_gear and not brakes and we >= shift_at * PT['speed_limit'] and gear < len(ratios) and wr * i > 0.95 * we:
            log.append((gear, round(v * 3.6, 1), round(t, 2)))
            gear += 1
            left = PT['shift_time']
    return dict(v=v, x=x, t=t, gear=gear, we=we, wr=wr, kr=kr, shifts=log)


def best_brake(form='linear', driver='threshold'):
    """A constant pedal can't be best: stamped on, it locks the front wheels before the load has moved there. The
    'threshold' driver presses in proportion to the front load, the 'ramp' one reaches a constant pedal in 0.3 s."""
    best = (1e9, 0)
    full = WF + M * 10.8 * H / L
    for step in range(56, 92, 2):
        p = step / 100
        brakes = {'threshold': lambda t, nf: p * nf / full, 'ramp': lambda t, nf: p * min(t / 0.3, 1),
                  'stamp': lambda t, nf: p}[driver]
        r = straight(100 / 3.6, lambda v, t: 0.0, lambda v, x, t: v <= 0.05, brakes=brakes, dt=5e-4, form=form,
                     in_gear=False)
        best = min(best, (r['x'], p))
    return best


def ideal_brake(form='linear'):
    """Both axles at their peak all the way: the bound that no brake balance can beat."""
    v, x, dt = 100 / 3.6, 0.0, 1e-3
    a = 10.0
    while v > 0:
        for _ in range(20):
            nf = WF + M * a * H / L + CH['downforce_front'] * v * v
            nr = WR - M * a * H / L + CH['downforce_rear'] * v * v
            a = (mu(FT, 'forward', nf / 2, form) * nf + mu(RT, 'forward', nr / 2, form) * nr + CH['drag'] * v * v) / M
        x += v * dt
        v -= a * dt
    return x


def top_speed():
    ratio = PT['gear_ratios'][-1] * PT['final_ratio']
    lo, hi = 30.0, 100.0
    for _ in range(60):
        v = (lo + hi) / 2
        nf, nr = WF + CH['downforce_front'] * v * v, WR + CH['downforce_rear'] * v * v
        need = CH['drag'] * v * v + FT['rolling_resistance'] * nf + RT['rolling_resistance'] * nr
        need_r = CH['drag'] * v * v + FT['rolling_resistance'] * nf        # what the rear contact patches push with
        kappa = need_r / (RT['stiffness_forward'] * nr)
        r = RA['tyre_radius'] - nr / 2 / RA['tyre_stiffness']
        w = v * (1 + kappa) / r
        have = lut(PT['torque'], w * ratio) * ratio * PT['efficiency'] / r
        lo, hi = (v, hi) if have > need else (lo, v)
    return lo, w * ratio


# ---- cornering -----------------------------------------------------------------------------------------------
KF = (FA['spring'] / 2 + FA['anti_roll']) * FA['track'] ** 2
KR = (RA['spring'] / 2 + RA['anti_roll']) * RA['track'] ** 2
KTF, KTR = FA['tyre_stiffness'] * FA['track'] ** 2 / 2, RA['tyre_stiffness'] * RA['track'] ** 2 / 2


def roll_state(ay):
    """Body roll (to the outside), each axle's suspension roll and load moved to its outer wheel."""
    hrc = FA['roll_centre'] + (RA['roll_centre'] - FA['roll_centre']) * FA['position'] / L
    arm = HS - hrc
    geo_f = MS * ay * (-RA['position'] / L) * FA['roll_centre'] + MUF * ay * RF
    geo_r = MS * ay * (FA['position'] / L) * RA['roll_centre'] + MUR * ay * RR
    # psi = suspension roll, phi = psi + (K psi + geo) / Kt on each axle; K_f psi_f + K_r psi_r = ms (ay + g phi) arm
    cf, cr = 1 + KF / KTF, 1 + KR / KTR
    top = MS * ay * arm + KF * geo_f / KTF / cf + KR * geo_r / KTR / cr
    phi = top / (KF / cf + KR / cr - MS * G * arm)
    pf, pr = (phi - geo_f / KTF) / cf, (phi - geo_r / KTR) / cr
    return phi, pf, pr, (KF * pf + geo_f) / FA['track'], (KR * pr + geo_r) / RA['track']


def solve(f, x, tol=1e-7):
    """Newton with a numerical Jacobian and step halving."""
    n = len(x)
    y = f(x)
    size = max(abs(q) for q in y)
    for _ in range(80):
        if size < tol:
            return x
        jac = []
        for j in range(n):
            h = 1e-6 * max(1.0, abs(x[j]))
            z = list(x)
            z[j] += h
            jac.append([(p - q) / h for p, q in zip(f(z), y)])
        m = [[jac[j][i] for j in range(n)] + [-y[i]] for i in range(n)]
        for i in range(n):
            k = max(range(i, n), key=lambda q: abs(m[q][i]))
            if abs(m[k][i]) < 1e-14:
                return None
            m[i], m[k] = m[k], m[i]
            for q in range(n):
                if q != i:
                    c = m[q][i] / m[i][i]
                    m[q] = [a - c * b for a, b in zip(m[q], m[i])]
        d = [m[i][n] / m[i][i] for i in range(n)]
        s = 1.0
        while s > 1e-4:
            z = [a + s * b for a, b in zip(x, d)]
            try:
                yz = f(z)
                new = max(abs(q) for q in yz)
            except (ValueError, OverflowError, ZeroDivisionError):
                new = float('inf')
            if new < size:
                x, y, size = z, yz, new
                break
            s /= 2
        else:
            return x if size < 1e-3 else None
    return x if size < 1e-3 else None


def cornering(delta, v=None, radius=None, guess=None, diff='limited', trail=True, form='linear', camber=True):
    """Steady left turn of a two-track car. Unknowns: sideslip, speed or yaw rate, shaft torque sum, slip ratios of
    the rear wheels. `diff`: 'limited', 'open' or 'locked'."""
    tf, tr = FA['track'] / 2, RA['track'] / 2

    def forces(u, full=False):
        beta, second, torque, k_in, k_out = u[0], u[1] * 10, u[2] * 100, u[3] / 100, u[4] / 100
        speed, rate = (v, second / 10) if v else (second, second / radius)
        ay = speed * rate
        vx, vy = speed * math.cos(beta), speed * math.sin(beta)
        phi, pf, pr, df, dr = roll_state(ay)
        q = speed * speed
        fx = fy = mz = 0.0
        out = []
        for name, t, ax, x, half, side, load, psi in (
                ('fi', FT, FA, A, tf, 1, WF / 2 - df + CH['downforce_front'] * q / 2, pf),
                ('fo', FT, FA, A, tf, -1, WF / 2 + df + CH['downforce_front'] * q / 2, pf),
                ('ri', RT, RA, -B, tr, 1, WR / 2 - dr + CH['downforce_rear'] * q / 2, pr),
                ('ro', RT, RA, -B, tr, -1, WR / 2 + dr + CH['downforce_rear'] * q / 2, pr)):
            travel = -side * psi * half
            steer = (delta if x > 0 else 0.0) - side * lut(ax['toe'], travel)
            lean = side * lut(ax['camber'], travel) - phi
            wx, wy = vx - rate * side * half, vy + rate * x
            along, across = wx * math.cos(steer) + wy * math.sin(steer), wy * math.cos(steer) - wx * math.sin(steer)
            ta = -across / along + (t['camber_thrust'] * lean / t['stiffness_left'] if camber else 0.0)
            load = max(load, 0.0)
            radius_w = ax['tyre_radius'] - load / ax['tyre_stiffness']
            if x > 0:
                f1, f2 = -t['rolling_resistance'] * load, tyre(t, 0, ta, load, form)[1]
            else:
                f1, f2 = tyre(t, k_in if side > 0 else k_out, ta, load, form)
            arm = t['trail'] * max(1 - abs(ta) / (1.2 * peak_slip(t, 'left', max(load, 1.0), form)), 0) if trail else 0
            cx, cy = f1 * math.cos(steer) - f2 * math.sin(steer), f1 * math.sin(steer) + f2 * math.cos(steer)
            fx, fy = fx + cx, fy + cy
            mz += x * cy - side * half * cx - f2 * arm
            out.append((name, load, ta, f1, f2, along, radius_w))
        fx -= CH['drag'] * q
        if diff == 'limited':
            slack = PT['differential_preload'] + PT['differential_ramp'] * abs(torque)
        else:
            slack = 0.0 if diff == 'open' else 1e9
        # Wheel speeds: v (1 + k) / r. The difference of torques is what a stiff friction would carry, up to `slack`.
        wi, wo = out[2][5] * (1 + k_in) / out[2][6], out[3][5] * (1 + k_out) / out[3][6]
        lock = slack * math.tanh((wo - wi) / 0.01)
        need_i = (out[2][3] + RT['rolling_resistance'] * out[2][1]) * out[2][6]
        need_o = (out[3][3] + RT['rolling_resistance'] * out[3][1]) * out[3][6]
        r = [(fx + M * ay * math.sin(beta)) / 1e4, (fy - M * ay * math.cos(beta)) / 1e4, mz / 1e4,
             ((torque + lock) / 2 - need_i) / 1e3, ((torque - lock) / 2 - need_o) / 1e3]
        if full:
            return dict(beta=beta, v=speed, rate=rate, ay=ay, torque=torque, lock=lock, phi=phi, wheels=out,
                        ta_f=(out[0][2] + out[1][2]) / 2, diff_moment=-(out[2][3] - out[3][3]) * tr, k=(k_in, k_out))
        return r

    x = solve(forces, guess or [0.0, (v * delta / L if v else 1.2 * 1), 0.8, 0.1, 0.05])
    return (None, None) if x is None else (forces(x, True), x)


def skidpad(radius=50.0, **kw):
    best, delta = None, L / radius + 0.012
    guess = [0.0, 1.2, 0.8, 0.5, 0.2]
    while delta < 0.5:
        s, x = cornering(delta, radius=radius, guess=guess, **kw)
        if s is None and best is None:
            delta += 0.001
            continue
        if s is None:
            break
        guess = x
        if best is None or s['ay'] > best['ay']:
            best = dict(s, delta=delta)
        elif s['ay'] < best['ay'] - 0.3:
            break
        delta += 0.0025
    return best


# ---- step steer ----------------------------------------------------------------------------------------------
IZ = CH['inertia'][2] + MUF * (A ** 2 + (FA['track'] / 2) ** 2) + MUR * (B ** 2 + (RA['track'] / 2) ** 2)


def bicycle(v, delta, relax=True, diff='open', trail=True, seconds=4.0, dt=1e-4):
    """Linear tyres. The differential, if it isn't open, resists yaw as a locked axle does up to its limit."""
    cf, cr = FT['stiffness_left'] * WF, RT['stiffness_left'] * WR
    t = FT['trail'] if trail else 0.0
    ck = RT['stiffness_forward'] * WR
    straight_force = CH['drag'] * v * v + FT['rolling_resistance'] * WF
    torque = (straight_force + RT['rolling_resistance'] * WR) * RR
    cap = (PT['differential_preload'] + PT['differential_ramp'] * torque) / RR * RA['track'] / 2
    beta = r = af = ar = 0.0
    trace = []
    for k in range(int(seconds / dt)):
        gf, gr = delta - beta - A * r / v, -beta + B * r / v
        if relax:
            af += dt * v / FT['relaxation_left'] * (gf - af)
            ar += dt * v / RT['relaxation_left'] * (gr - ar)
        else:
            af, ar = gf, gr
        ff, fr = cf * af, cr * ar
        md = 0.0
        if diff != 'open':
            md = ck * (RA['track'] / 2) ** 2 * r / v
            if diff == 'limited':
                md = min(max(md, -cap), cap)
        beta += dt * ((ff + fr) / (M * v) - r)
        r += dt * ((A - t) * ff - (B + t) * fr - md) / IZ
        trace.append(r)
    end = trace[-1]
    t10 = next(i for i, q in enumerate(trace) if q >= 0.1 * end) * dt
    t90 = next(i for i, q in enumerate(trace) if q >= 0.9 * end) * dt
    return dict(gain=end / delta, rise=t90 - t10, t90=t90, over=max(trace) / end - 1, ay=v * end)


def main():
    print('STATIC')
    print(f'  axle loads {WF:.0f} / {WR:.0f} N; wheels {WF/2:.1f} / {WR/2:.1f} N; sum {WF+WR:.0f} N')
    print(f'  tyres sink {SINK_F*1e3:.2f} / {SINK_R*1e3:.2f} mm; body mass centre at {HS:.4f} m (nose up '
          f'{(SINK_R-SINK_F)/L*1e3:.2f} mrad); whole car {H:.4f} m; a, b = {A:.3f}, {B:.3f}')
    print('LAUNCH: 0 to 100 km/h, full throttle, by the engine speed the clutch slips at')
    for slip in (120, 178, 300, 450, 576):
        r = straight(0, lambda v, t: 1.0, lambda v, x, t: v >= 100 / 3.6, slip_at=slip)
        print(f"  {slip:4d} rad/s: {r['t']:.2f} s, shifts (gear, km/h, s) {r['shifts']}, {r['x']:.0f} m")
    v, w = top_speed()
    print(f'TOP SPEED {v:.2f} m/s = {v*3.6:.1f} km/h at {w*30/math.pi:.0f} rpm')
    r = straight(60, lambda v, t: 1.0, lambda v, x, t: t > 90, start_gear=6, dt=2e-4)
    print(f"  by integration from 60 m/s: {r['v']:.2f} m/s, slip {r['kr']*100:.2f}%")
    print(f'BRAKING 100 to 0: no brake balance can beat {ideal_brake():.1f} m')
    for driver, form in (('threshold', 'linear'), ('threshold', 'power'), ('ramp', 'linear'), ('stamp', 'linear')):
        x, p = best_brake(form, driver)
        print(f'  {driver} driver, {form} load sensitivity: {x:.1f} m at pedal {p:.2f}')
    print('STEADY TURN at 20 m/s')
    for diff in ('limited', 'open'):
        last = None
        guess = None
        for d in (0.005, 0.01, 0.02, 0.03, 0.04, 0.05, 0.06):
            s, guess = cornering(d, v=20.0, guess=guess, diff=diff)
            line = f"  {diff:7s} {d:.3f} rad: ay {s['ay']:.3f}, yaw {s['rate']:.4f}, slip {s['beta']:.4f}, " \
                   f"gain {s['rate']/d:.3f}, roll {math.degrees(s['phi']):.2f} deg, diff {s['diff_moment']:.0f} N m, " \
                   f"K from zero {math.degrees((d - L*s['rate']/20)/s['ay']*G):.2f} deg/g"
            if last:
                k = ((d - L * s['rate'] / 20) - (last[0] - L * last[1]['rate'] / 20)) / (s['ay'] - last[1]['ay']) * G
                line += f', local {math.degrees(k):.2f}'
            last = (d, s)
            print(line)
    print('SKIDPAD 50 m')
    for name, kw in (('all effects', {}), ('open differential', dict(diff='open')), ('no trail', dict(trail=False)),
                     ('open, no trail', dict(diff='open', trail=False)), ('no camber', dict(camber=False)),
                     ('power-law load', dict(form='power'))):
        s = skidpad(**kw)
        if s is None:
            print(f'  {name}: no solution')
            continue
        print(f"  {name:18s} ay {s['ay']:.2f} m/s^2 = {s['ay']/G:.3f} g at {s['v']:.1f} m/s, steer {s['delta']:.3f}, "
              f"sideslip {s['beta']:.3f}, torque {s['torque']:.0f}, lock {s['lock']:.0f}, diff {s['diff_moment']:.0f} "
              f"N m, loads {[round(w[1]) for w in s['wheels']]}, left {[round(w[4]) for w in s['wheels']]}")
    print(f'STEP STEER, linear bicycle, Izz {IZ:.0f}')
    for v in (20.0, 30.0):
        for diff in ('open', 'limited', 'locked'):
            for relax in (True, False):
                s = bicycle(v, 0.02 if v < 25 else 0.012, relax, diff)
                print(f"  {v:.0f} m/s {diff:7s} relaxation {relax!s:5s}: gain {s['gain']:.3f} 1/s, rise 10-90% "
                      f"{s['rise']*1e3:.0f} ms, t90 {s['t90']*1e3:.0f} ms, over {s['over']*100:.1f}%, ay {s['ay']:.2f}")


if __name__ == '__main__':
    main()
