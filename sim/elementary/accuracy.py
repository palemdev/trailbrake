#!/usr/bin/python3 -I
"""Checks the elementary functions against values with 100 or more correct digits, computed here with whole numbers.

    accuracy.py measure PROGRAM... [--count N]   the worst error of the first program, and whether the others print
                                                 the same bits; PROGRAM is //sim/elementary/probe, built by any compiler
    accuracy.py coefficients                     the constants in src/all, fitted again
    accuracy.py tests                            the reference values in src/all/tests.rs

An error is in ulps, the distance between neighbouring floats at the true value. A correctly rounded result has at
most 0.5. The C library that Python uses is measured too: its errors are known, so they show that the reference is right.
"""
import math
import random
import struct
import subprocess
import sys
from fractions import Fraction

# No function may be off by more than this.
LIMIT = 1.0
# Bits after the point of a true value, relative to its size.
GUARD = 160


def pi_scaled(bits):
    """Pi times 2^bits, by Machin's formula."""
    one = 1 << (bits + 32)

    def atan_inverse(n):
        term, total, k = one // n, 0, 1
        while term:
            total += term // k if k % 4 == 1 else -(term // k)
            term //= n * n
            k += 2
        return total

    return 4 * (4 * atan_inverse(5) - atan_inverse(239)) >> 32


PI_BITS = 2600
PI = pi_scaled(PI_BITS)


def exponent(x):
    return math.frexp(x)[1]


def series(r, bits, odd):
    """The sine or the cosine of r / 2^bits, times 2^bits."""
    square = r * r >> bits
    term = r if odd else 1 << bits
    total, k = 0, 1 if odd else 0
    while term:
        total += term
        term = -(term * square >> bits) // ((k + 1) * (k + 2))
        if term == -1:
            break
        k += 2
    return total


def true_sin_cos(x):
    """Both, times 2^bits, and bits. The smaller one still has GUARD bits that count."""
    bits = GUARD + 80 + max(0, -exponent(x))
    top, bottom = x.as_integer_ratio()
    work = bits + max(0, exponent(x)) + 8
    scaled = (top << work) // bottom
    half = PI >> (PI_BITS - work + 1)
    turns = (2 * scaled + half) // (2 * half)
    # Pi has to be this exact, since `turns` can be as large as 2^1024.
    exact = (PI * turns) >> (PI_BITS - work + 1)
    rest = (scaled - exact) >> (work - bits)
    sin, cos = series(rest, bits, True), series(rest, bits, False)
    sin, cos = [(sin, cos), (cos, -sin), (-sin, -cos), (-cos, sin)][turns % 4]
    return sin, cos, bits


def true_atan2(y, x):
    """As a fraction. It corrects an estimate by the sine and cosine of that estimate."""
    near = math.atan2(y, x)
    if y == 0 or (x > 0 and abs(near) < 1e-60):
        return Fraction(y) / Fraction(x) if x > 0 else Fraction(near)
    sin, cos, bits = true_sin_cos(near)
    (a, b), (c, d) = y.as_integer_ratio(), x.as_integer_ratio()
    rise, run = a * d, c * b
    top, bottom = rise * cos - run * sin, run * cos + rise * sin
    off = Fraction((top << (bits + 1100)) // bottom, 1 << (bits + 1100))
    assert abs(off) < abs(Fraction(near)) / 2**48, (y, x)
    return Fraction(near) + off - off**3 / 3


def true(name, arguments):
    if name == "sin" or name == "cos":
        sin, cos, bits = true_sin_cos(arguments[0])
        return Fraction(sin if name == "sin" else cos, 1 << bits)
    return true_atan2(arguments[0], arguments[1] if name == "atan2" else 1.0)


def ulps(got, wanted):
    if wanted == 0:
        return 0.0 if got == 0 else math.inf
    if not math.isfinite(got):
        return math.inf
    size = abs(wanted)
    power = size.numerator.bit_length() - size.denominator.bit_length()
    if size < Fraction(2) ** power:
        power -= 1
    return float(abs(Fraction(got) - wanted) / Fraction(2) ** max(power - 52, -1074))


def of_bits(bits):
    return struct.unpack("<d", struct.pack("<Q", bits))[0]


def to_bits(x):
    return struct.unpack("<Q", struct.pack("<d", x))[0]


# ---- Measuring


def any_float(rng):
    while True:
        x = of_bits(rng.getrandbits(64))
        if math.isfinite(x):
            return x


def beside(x, rng):
    """One of the floats next to x."""
    return of_bits(to_bits(x) + rng.randint(-3, 3))


def angles(rng, count):
    signed = lambda low, high: rng.choice((-1, 1)) * rng.uniform(low, high)
    yield "up to pi/4", [signed(0, math.pi / 4) for _ in range(count)]
    yield "up to 8", [signed(0, 8) for _ in range(count)]
    yield "up to 1.6e6", [signed(0, 1.6e6) for _ in range(count)]
    yield "beside k pi/2", [beside(rng.randint(1, 1 << rng.randint(1, 20)) * math.pi / 2, rng) for _ in range(count)]
    yield "any float", [any_float(rng) for _ in range(count)]


# The floats that come closest to a multiple of pi/2, and the least and greatest of all.
HARD_ANGLES = [
    6381956970095103.0 * 2.0**797, 5706674932067741.0 * 2.0**4, 6.0221409e23, 1e22, 2.0**1023, 1.7976931348623157e308,
    5e-324, 2.2250738585072014e-308, 1.6e6, math.pi / 4, 7.450580596923828e-9,
]


def slopes(rng, count):
    signed = lambda low, high: rng.choice((-1, 1)) * rng.uniform(low, high)
    yield "up to 7/16", [signed(0, 7 / 16) for _ in range(count)]
    yield "up to 8", [signed(0, 8) for _ in range(count)]
    yield "beside a joint", [beside(signed(1, 1) * rng.choice((7 / 16, 11 / 16, 1, 16 / 11, 16 / 7)), rng) for _ in range(count)]
    yield "any float", [any_float(rng) for _ in range(count)]


def points(rng, count):
    signed = lambda low, high: rng.choice((-1, 1)) * rng.uniform(low, high)
    pairs = lambda make: [make() for _ in range(count)]
    yield "within 8", pairs(lambda: (signed(0, 8), signed(0, 8)))
    yield "a lean", pairs(lambda: (signed(0, 0.2), rng.uniform(0.9, 1)))

    def of_any_size():
        x, ratio = any_float(rng), signed(1, 2) * 2.0 ** rng.randint(-40, 40)
        return (x * ratio, x) if x and 0 < abs(x * ratio) < math.inf else (ratio, 1.0)

    yield "any size", pairs(of_any_size)
    yield "any two floats", pairs(lambda: (any_float(rng), any_float(rng)))


SPECIAL = [0.0, -0.0, math.inf, -math.inf, math.nan, 1.0, -1.0, 5e-324, -5e-324, 1.7976931348623157e308, -1.7976931348623157e308]


def cases(count):
    """Name, what kind, and the arguments. The same on every run."""
    rng = random.Random(20261223)
    for name, make, more in (("sin", angles, HARD_ANGLES), ("cos", angles, HARD_ANGLES), ("atan", slopes, [])):
        for kind, values in make(rng, count):
            yield name, kind, [(x,) for x in values]
        yield name, "special", [(x,) for x in SPECIAL + more + [-x for x in more]]
    for kind, values in points(rng, count):
        yield "atan2", kind, values
    yield "atan2", "special", [(y, x) for y in SPECIAL for x in SPECIAL]


def run(program, all_cases):
    lines = "".join(f"{name} {' '.join(f'{to_bits(x):x}' for x in each)}\n" for name, _, values in all_cases for each in values)
    done = subprocess.run([program], input=lines, text=True, capture_output=True, check=True)
    return done.stdout.split()


def is_same(a, b):
    return to_bits(a) == to_bits(b) or (math.isnan(a) and math.isnan(b))


def measure(programs, count):
    all_cases = list(cases(count))
    results = run(programs[0], all_cases)
    failed = False
    print(f"{'':29}{'ours':>8}{'libm':>8}   worst argument")
    at = 0
    for name, kind, values in all_cases:
        worst, worst_libm, where = 0.0, 0.0, None
        libm = getattr(math, name)
        for each in values:
            got = of_bits(int(results[at], 16))
            at += 1
            if any(not math.isfinite(x) for x in each) or 0.0 in each:
                # For these, C's standard says what the result is.
                wanted = math.nan if name in ("sin", "cos") and math.isinf(each[0]) else libm(*each)
                error = error_libm = 0.0 if is_same(got, wanted) else math.inf
            else:
                wanted = true(name, each)
                error, error_libm = ulps(got, wanted), ulps(libm(*each), wanted)
                # A result that rounds to zero keeps its sign.
                if got == 0 and math.copysign(1, got) != (1 if wanted > 0 else -1):
                    error = math.inf
            if where is None or error > worst:
                worst, where = error, each
            worst_libm = max(worst_libm, error_libm)
        failed |= worst > LIMIT
        mark = f"   more than {LIMIT} ulp" if worst > LIMIT else ""
        print(f"{name:6}{kind:16}{len(values):>7}{worst:8.3f}{worst_libm:8.3f}   {', '.join(map(repr, where))}{mark}")
    for other in programs[1:]:
        theirs = run(other, all_cases)
        differ = sum(a != b for a, b in zip(results, theirs)) + abs(len(results) - len(theirs))
        failed |= differ > 0
        print(f"{differ} of {len(results)} results have other bits in {other}")
    return failed


# ---- Fitting


def fit(f, end, count):
    """The polynomial p of `count` terms for which z (p - f) stays smallest over 0..end, but for a few percent.

    It meets f where a Chebyshev polynomial of one more degree is 0, stretched so that its first zero is at z = 0.
    """
    unit = 1 << 200
    angle = lambda k: math.cos(math.pi * (2 * k + 1) / (2 * count + 2))
    nodes = [Fraction(end * (angle(0) - angle(k)) / (1 + angle(0))) for k in range(1, count + 1)]
    table = [f(z) for z in nodes]
    for gap in range(1, count):
        for k in range(count - 1, gap - 1, -1):
            table[k] = Fraction(int((table[k] - table[k - 1]) / (nodes[k] - nodes[k - gap]) * unit), unit)
    terms = [Fraction(0)]
    for k in range(count - 1, -1, -1):
        shifted = [Fraction(0)] + terms
        terms = [shifted[i] - (nodes[k] * terms[i] if i < len(terms) else 0) for i in range(len(shifted))]
        terms[0] += table[k]
    return [float(t) for t in terms[:count]]


def power_series(z, term, start):
    """The sum of term(k) z^(k - start) for k from start on."""
    unit = 1 << 260
    total, power, k = 0, unit, start
    while power:
        total += int(term(k) * power)
        power = power * z.numerator // z.denominator
        k += 1
    return Fraction(total, unit)


def coefficients():
    sign = lambda k: 1 if k % 2 == 0 else -1
    shapes = [
        ("SIN", lambda k: Fraction(sign(k), math.factorial(2 * k + 1)), 1, (math.pi / 4) ** 2, 6, 1),
        ("COS", lambda k: Fraction(sign(k), math.factorial(2 * k)), 2, (math.pi / 4) ** 2, 6, 2),
        ("ATAN", lambda k: Fraction(-sign(k), 2 * k + 1), 1, (7 / 16) ** 2, 11, 1),
    ]
    for name, term, start, end, count, power in shapes:
        found = fit(lambda z: power_series(z, term, start), end, count)
        worst = 0.0
        for i in range(1, 400):
            z = Fraction(end * i / 400)
            value = sum(Fraction(c) * z**k for k, c in enumerate(found))
            worst = max(worst, abs(float((value - power_series(z, term, start)) * z**power)))
        print(f"const {name}: [f64; {count}] = [")
        print("".join(f"    {c!r},\n" for c in found) + f"];  // off by at most 2^{math.log2(worst):.1f}")
    # 33 bits in the first two parts, so that their products with a whole number up to 2^20 are exact.
    left, parts = Fraction(PI, 2 << PI_BITS), []
    for bits in (33, 33):
        shift = bits - (left.numerator.bit_length() - left.denominator.bit_length() + 1)
        shift += 0 if left * Fraction(2) ** shift < 2**bits else -1
        shift += 1 if left * Fraction(2) ** shift < 2 ** (bits - 1) else 0
        part = Fraction(int(left * Fraction(2) ** shift)) / Fraction(2) ** shift
        parts.append(float(part))
        left -= part
    print("HALF_PI parts:", *map(repr, parts + [float(left)]))
    half = Fraction(PI, 2 << PI_BITS)
    print("half pi:", repr(float(half)), repr(float(half - Fraction(float(half)))), " 2/pi:", repr(float(1 / half)))
    for label, y, x in (("atan 1/2", 1.0, 2.0), ("pi/4", 1.0, 1.0), ("atan 2", 2.0, 1.0), ("pi/2", 1.0, 0.0),
                        ("pi - atan 2", 2.0, -1.0), ("3 pi/4", 1.0, -1.0), ("pi - atan 1/2", 1.0, -2.0), ("pi", None, None)):
        value = true_atan2(y, x) if y else Fraction(PI, 1 << PI_BITS)
        print(f"    ({float(value)!r}, {float(value - Fraction(float(value)))!r}), // {label}")
    digits = (1 << (PI_BITS + 1216)) // (PI >> 1) & ((1 << 1216) - 1)
    words = [digits >> (1216 - 64 * (i + 1)) & (2**64 - 1) for i in range(19)]
    print("2/pi:", ", ".join("0x" + "_".join(f"{w:016x}"[i : i + 4] for i in range(0, 16, 4)) for w in [0] + words))


def tests():
    """Random arguments and hard ones, with the float nearest to the true value."""
    rng = random.Random(1)
    signed = lambda size: round(rng.uniform(-size, size), 6)
    chosen = {
        "sin": [(signed(s),) for s in (0.01, 0.7, 0.7, 3, 8, 8, 1000, 1e6)] + [(x,) for x in HARD_ANGLES[:6]] + [(math.pi,), (math.pi / 2,)],
        "atan": [(signed(s),) for s in (0.01, 0.4, 0.6, 1, 1.4, 2, 3, 8, 100, 1e9)],
        "atan2": [(signed(s), signed(s)) for s in (0.1, 1, 1, 1, 8, 8, 8, 8)] + [(0.03, 0.999), (-1e-200, 3e-200), (1e300, -3e300), (3e-310, 1e-310)],
    }
    chosen["cos"] = chosen["sin"]
    for name in ("sin", "cos", "atan", "atan2"):
        print(f"const {name.upper()}: [({'f64, ' * len(chosen[name][0])}f64); {len(chosen[name])}] = [")
        for each in chosen[name]:
            print(f"    ({', '.join(map(repr, each))}, {float(true(name, each))!r}),")
        print("];")


def main():
    words = sys.argv[1:]
    if words[:1] == ["measure"] and len(words) > 1:
        count = 20_000
        if "--count" in words:
            at = words.index("--count")
            count = int(words[at + 1])
            del words[at : at + 2]
        return measure(words[1:], count)
    if words == ["coefficients"]:
        return coefficients()
    if words == ["tests"]:
        return tests()
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
