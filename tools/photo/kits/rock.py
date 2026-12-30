"""The cut at the Hohlweg: rock faces before the bank, with turf and roots at their top, a net of ropes, scree, ledges and boulders.

A face can't be bent when it is placed, and the bank behind it is ragged. So each of `BANKS` is a piece of the bank as the land has
it, 6 m long, and the rock lies up to 0.8 m before that. `tools/photo/places/rabenkamm/rock.py` finds the one that fits best and
refuses a gap. In a face y is m behind the wall, and z is above the ground at the wall.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, shape, together, unit
from lib.solids import Solids

ALONG, BEHIND = np.linspace(-3, 3, 5), np.arange(0.5, 8.01, 0.5)
# For each piece the height of the land in cm: a row for each place of ALONG, with a number for each of BEHIND.
BANKS = """
19 38 116 199 280 353 414 461 496 517 514 518 526 536 546 551 9 32 120 214 305 387 453 504 538 557 556 559 564 574 583 595 -1 25 118 219 317 407 479 537 577 599 599 602 612 627 643 662 -11 18 118 226 330 424 502 566 611 637 636 636 644 661 681 698 -21 11 121 241 355 460 544 609 655 680 678 679 680 683 685 685
16 52 159 267 370 464 547 615 667 700 707 711 712 706 698 686 7 40 145 256 361 461 546 617 670 703 710 715 714 707 692 675 -2 31 139 254 362 463 552 623 671 699 701 701 702 698 691 678 -10 26 143 265 382 491 579 642 679 694 685 676 675 676 683 688 -19 20 135 254 371 481 577 634 671 681 670 662 659 661 668 676
18 47 143 263 374 471 554 625 670 699 715 708 698 685 670 649 9 37 132 255 371 471 558 628 670 695 704 692 673 652 630 604 0 26 115 232 341 431 511 580 623 656 667 657 637 609 577 548 -9 15 98 204 297 370 434 491 533 569 594 592 585 568 538 516 -18 4 81 180 263 329 384 428 468 503 531 543 552 555 547 538
16 42 132 246 358 457 549 629 681 720 744 745 748 752 754 755 8 37 134 254 368 466 551 623 665 692 706 698 699 711 725 749 0 31 133 260 378 479 564 633 674 698 707 698 707 720 746 776 -8 24 126 255 373 473 559 628 673 704 718 720 732 749 774 793 -16 16 117 245 358 452 536 605 656 696 721 732 744 757 773 775
11 55 181 311 439 566 688 794 864 891 890 883 867 848 820 794 6 47 166 293 419 536 643 736 818 863 869 859 841 820 807 793 2 43 169 305 431 549 669 779 852 880 875 860 842 826 809 794 -3 41 176 318 457 600 731 817 874 905 905 892 872 844 820 800 -7 39 178 325 471 605 720 811 873 898 894 883 868 854 838 819
8 68 149 228 308 388 464 537 600 637 667 690 707 717 717 715 5 31 109 178 244 311 382 450 505 544 575 606 634 658 676 686 2 14 80 148 212 274 333 387 434 475 503 527 552 579 603 623 0 7 67 126 181 235 287 339 387 424 446 469 494 519 541 559 -3 9 66 112 158 205 253 298 339 375 399 422 442 460 476 486
9 23 91 151 209 267 321 371 414 445 465 488 510 531 550 565 5 8 55 112 163 210 257 302 345 382 408 429 449 465 476 486 2 4 36 86 127 168 209 252 295 330 354 371 385 393 401 407 -1 1 23 66 101 133 167 203 239 267 287 301 311 317 323 325 -4 -2 17 50 76 98 121 144 167 188 206 219 230 240 248 254
-17 11 100 209 310 398 479 552 615 672 721 762 789 818 850 877 -7 23 118 234 341 438 524 601 672 727 774 809 826 847 871 889 2 31 127 248 360 468 566 656 730 784 825 849 853 866 882 894 12 39 131 249 363 475 580 679 760 819 858 877 878 881 889 894 22 49 140 255 369 485 598 706 803 878 927 952 947 941 939 931
-17 8 97 210 325 430 523 602 656 695 723 742 757 781 812 847 -7 17 103 212 320 417 505 581 639 686 725 755 779 807 841 877 2 27 113 219 319 409 490 564 625 680 728 770 800 832 867 903 12 40 131 244 345 435 515 587 650 707 758 800 826 852 880 905 21 52 148 268 378 477 568 652 724 782 827 857 872 888 906 922
-16 6 86 184 280 372 456 533 598 657 704 738 756 769 772 776 -7 16 102 206 310 409 497 575 638 691 741 782 805 830 850 867 2 27 115 226 339 443 535 615 672 715 752 780 798 824 851 879 11 36 122 235 347 448 540 618 674 719 750 772 792 817 848 884 21 45 131 238 343 436 522 598 658 711 752 786 813 842 876 912
-16 10 101 218 334 446 549 646 727 792 844 869 864 859 854 850 -7 15 98 209 323 436 544 642 721 780 822 839 830 822 815 813 2 23 104 208 318 426 529 625 693 746 782 796 790 784 781 785 11 34 113 214 316 413 511 597 662 709 740 752 749 751 757 776 20 42 115 207 294 379 469 551 620 675 711 730 734 742 757 787
-13 10 88 187 280 373 467 556 628 692 742 774 790 801 812 816 -5 13 85 174 260 342 422 497 556 608 650 678 707 738 770 804 2 17 86 171 254 335 411 481 539 583 622 653 686 724 769 814 9 27 95 180 263 343 420 491 547 592 629 659 680 708 743 772 17 40 116 207 292 369 442 510 565 612 648 673 681 693 709 721
-10 19 111 226 331 426 512 588 648 695 729 744 738 730 724 718 -4 23 111 218 313 396 473 544 613 672 720 751 751 745 736 729 2 27 110 211 301 384 464 542 619 687 743 778 777 766 749 729 8 31 109 204 292 375 454 530 600 661 710 738 738 731 719 703 14 35 109 201 288 369 444 513 568 612 645 665 674 682 688 692
-7 24 131 273 411 536 648 744 814 864 896 908 902 892 884 877 -2 31 138 276 407 531 643 742 818 873 909 924 914 905 899 896 3 36 143 279 411 535 650 754 836 896 933 939 915 892 873 860 8 38 137 265 392 513 627 734 822 887 928 933 905 876 848 829 12 39 131 249 363 469 569 664 744 811 864 887 885 877 865 856
1 18 88 148 209 268 319 359 386 402 420 437 454 469 482 498 1 22 98 166 235 301 357 402 431 448 459 474 493 514 532 548 1 23 102 174 249 322 389 430 449 457 474 492 511 533 559 584 1 26 105 181 265 343 402 437 459 469 476 488 517 553 581 600 2 36 125 214 301 383 448 492 504 499 509 535 563 590 622 650
"""

BED = 0.72  # m from one bed to the next, about
WIDE = 4.0  # m of rock in the sheet
# The parts of the second sheet, in shares of it: left, top, right, bottom.
NET, ROOTS, TURF = (0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 1.0, 0.70), (0.5, 0.72, 1.0, 1.0)
STONES = ("vineyard_stone", "sandstone", "stone_rubble", "limestone", "vineyard_stone", "smithy_stone", "stone_dry")


def banks():
    """The pieces of the bank, each a grid by ALONG and BEHIND in m."""
    return [np.array(line.split(), float).reshape(len(ALONG), len(BEHIND)) / 100 for line in BANKS.strip().splitlines()]


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def wave(x, seed, size):
    """Smooth chance along a line, about from -1 to 1."""
    rng = np.random.default_rng(seed)
    return sum(a * np.sin(np.asarray(x) / size * f + p) for a, f, p in zip((0.6, 0.4, 0.25), (1.0, 2.3, 4.9), rng.uniform(0, 6.28, 3)))


def linear(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def soft(a, r):
    """Blurred, over the edges of the sheet."""
    f = np.fft.fft2(a, axes=(0, 1))
    y, x = np.fft.fftfreq(a.shape[0])[:, None], np.fft.fftfreq(a.shape[1])[None]
    g = np.exp(-2 * (np.pi * r) ** 2 * (x * x + y * y))
    return np.fft.ifft2(f * (g[..., None] if a.ndim == 3 else g), axes=(0, 1)).real


def rock_sheet(k):
    """Two scans in one, without their orange, with the shade of their relief, and on average as bright as paint needs it."""
    beds, grain = (linear(k.squared(name, "Diffuse.jpg")[..., :3].astype(float)) for name in ("cliff_side", "worn_rock_natural_01"))
    relief = k.squared("cliff_side", "Displacement.jpg")[..., 0].astype(float)
    fine = k.squared("worn_rock_natural_01", "Displacement.jpg")[..., 0].astype(float)
    out = []
    for seen, pale in ((beds, 0.42), (grain, 0.6)):
        # Large bright and dark places would show how the sheet repeats.
        seen = seen / soft(seen, 150) * seen.mean((0, 1))
        seen = seen / seen.mean((0, 1))
        grey = seen.mean(-1, keepdims=True)
        out.append(grey + (seen - grey) * pale)
    hollow = np.clip(1 + 2.6 * (relief - soft(relief, 14)) / (relief.std() * 3) + 0.5 * (fine - soft(fine, 5)) / (fine.std() * 3), 0.35, 1.5)
    both = out[0] ** 0.62 * out[1] ** 0.6 * hollow[..., None]
    return k.add_sheet(coded(np.clip(both / both.mean((0, 1)) * 0.2, 0.004, 0.9)))


class Drawn:
    """A picture made of lines, each darker at its edges."""

    def __init__(self, high, wide):
        self.colour, self.alpha = np.zeros((high, wide, 3)), np.zeros((high, wide))

    def line(self, places, thick, colour, over=False):
        high, wide = self.alpha.shape
        for (x0, y0), (x1, y1), r0, r1 in zip(places[:-1], places[1:], thick[:-1], thick[1:]):
            r = max(r0, r1) + 1.5
            left, right, top, bottom = int(max(min(x0, x1) - r, 0)), int(min(max(x0, x1) + r + 1, wide)), int(max(min(y0, y1) - r, 0)), int(min(max(y0, y1) + r + 1, high))
            if left >= right or top >= bottom:
                continue
            y, x = np.mgrid[top:bottom, left:right]
            dx, dy = x1 - x0, y1 - y0
            t = np.clip(((x - x0) * dx + (y - y0) * dy) / max(dx * dx + dy * dy, 1e-6), 0, 1)
            aside = x - x0 - t * dx if abs(dx) < abs(dy) else y - y0 - t * dy
            radius = r0 + (r1 - r0) * t
            away = np.hypot(x - x0 - t * dx, y - y0 - t * dy)
            alpha = np.clip(radius - away + 0.5, 0, 1)
            # Light comes from above and from the left.
            shade = np.clip(1.0 - 0.55 * aside / np.maximum(radius, 1), 0.35, 1.5)
            old, seen = self.alpha[top:bottom, left:right], self.colour[top:bottom, left:right]
            seen[:] = np.where((alpha >= 0.5)[..., None] | (old < alpha)[..., None], np.array(colour) * shade[..., None], seen)
            np.maximum(old, alpha, out=old)


def second_sheet(k):
    """A net of steel ropes, roots, and the edge of the turf. What is cut away has the colour of what is beside it."""
    rng, side = k.rng, SIDE
    whole = Drawn(side, side)
    half = side // 2
    # Ropes, 4.4 m wide and high: meshes of 55 cm that stand on a corner, as thick as still shows from the road. They go on over all four edges.
    net = Drawn(side, half)
    cell = half / 8
    for i in range(-10, 20):
        for sign in (1, -1):
            y = np.linspace(-20, side + 20, 60)
            x = i * cell + sign * y / 2
            net.line(np.column_stack([x, y]), np.full(60, 2.3), np.array((0.20, 0.195, 0.18)) * rng.uniform(0.85, 1.1))
    whole.colour[:, :half], whole.alpha[:, :half] = net.colour, net.alpha
    # Roots, 1.6 m wide and 2.3 m long, from the top down, thinner on the way.
    low = int(ROOTS[3] * side)
    roots = Drawn(low, half)

    def root(x, y, radius, way, forks):
        places, thick = [(x, y)], [radius]
        while y < low - 8 and radius > 0.7 and len(places) < 80:
            way = 0.90 * way + rng.normal(0, 0.16)
            x, y, radius = x + 11 * way, y + 11, radius * 0.972 - 0.028
            if not 6 < x < half - 6:
                break
            places.append((x, y)), thick.append(radius)
            if forks and rng.random() < 0.085:
                root(x, y, radius * 0.7, way + rng.choice((-1, 1)) * rng.uniform(0.4, 0.9), forks - 1)
        brown = np.array((0.105, 0.080, 0.058)) * rng.uniform(0.65, 1.25)
        roots.line(np.array(places), np.array(thick), brown)

    for _ in range(17):
        root(rng.uniform(30, half - 30), rng.uniform(-10, 24), rng.uniform(1.6, 3.0), rng.normal(0, 0.3), 1)
    for _ in range(6):
        root(rng.uniform(60, half - 60), -4, rng.uniform(4.0, 7.0), rng.normal(0, 0.25), 2)
    whole.colour[:low, half:], whole.alpha[:low, half:] = roots.colour, roots.alpha
    # Turf seen from its side, 1.8 m wide and 1 m high: blades that stand, and dry ones that hang over the edge.
    top = int(TURF[1] * side)
    turf = Drawn(side - top, half)
    ground = 0.60 * (side - top)
    dry, green = np.array((0.23, 0.185, 0.095)), np.array((0.125, 0.130, 0.040))
    for i in range(1500):
        hangs = rng.random() < 0.42
        x, y = rng.uniform(0, half), ground + rng.uniform(-6, 14)
        long, lean = (rng.uniform(25, 100) if hangs else rng.uniform(35, 160)) * (0.75 + 0.25 * np.sin(x / half * 12.566 + 1)), rng.normal(0, 0.35)
        t = np.linspace(0, 1, 6)
        up = -np.sin(t * 1.35) * 0.98 if not hangs else t**1.4 - 0.25 * np.sin(t * 3.1)
        share = rng.beta(1.3, 1.5) if not hangs else rng.beta(2.5, 1.1)
        for by in (-half, 0, half):
            turf.line(np.column_stack([x + by + long * lean * t**1.6, y + long * up]), 1.9 * (1 - 0.75 * t) + 0.2, (green + (dry - green) * share) * rng.uniform(0.6, 1.15))
    whole.colour[top:, half:], whole.alpha[top:, half:] = turf.colour, turf.alpha
    colour, alpha = whole.colour, whole.alpha
    # The colour goes on beyond the edges, or they would be black from afar.
    for part in (np.s_[:, :half], np.s_[:low, half:], np.s_[top:, half:]):
        c, a = colour[part], alpha[part]
        near = np.stack([soft(c[..., i] * a, 3) for i in range(3)], -1) / np.maximum(soft(a, 3), 1e-3)[..., None]
        mean = (c * a[..., None]).sum((0, 1)) / a.sum()
        share = np.clip(soft(a, 3) * 20, 0, 1)[..., None]
        colour[part] = np.where(a[..., None] > 0.5, c, near * share + mean * (1 - share))
    return k.add_sheet(coded(np.clip(colour, 0.002, 0.9)), alpha[..., None])


class Rock(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.rock, self.thin = rock_sheet(k), second_sheet(k)
        self.stones = [np.array(k.colour(name)) for name in STONES]
        self.moss, self.earth, self.grass = (np.array(k.colour(name)) for name in ("moss", "earth", "blades_dry"))

    # ---- A face

    def plan(self, bank, seed):
        """What is the same from near and from afar: its beds, its joints and how far each part stands out."""
        rng = np.random.default_rng(1000 + seed)
        plan = {"bank": bank, "seed": seed, "beds": [], "shift": rng.uniform(0, 1, 2)}
        z = -1.1
        while z < 13:
            thick = BED * rng.choice((0.35, 0.6, 1.0, 1.5, 2.2), p=(0.2, 0.27, 0.25, 0.18, 0.1))
            joints = np.sort(rng.uniform(-3.4, 3.4, rng.integers(2, 6)))
            stone = self.stones[rng.integers(len(self.stones))] * rng.uniform(0.72, 1.0)
            # Some beds hang over the one below, others go on from it. The last three: how deep that hollow is, and where its lip and its worn top are.
            plan["beds"].append((z, thick, rng.uniform(-0.18, 0.28), joints, rng.normal(0, 0.10, len(joints) + 1), stone, rng.choice((0.0, 0.04, 0.10, 0.18), p=(0.38, 0.22, 0.25, 0.15)), rng.uniform(0.05, 0.2), rng.uniform(0.68, 0.96)))
            z += thick
        return plan

    def warp(self, plan, x):
        """Beds dip a little, all the same way."""
        return 0.055 * x + 0.10 * wave(x, plan["seed"], 1.7)

    def column(self, plan, x):
        """The land at x: how far behind the wall it reaches each height, up to where it gets level, which is the edge."""
        bank = np.array([np.interp(x, ALONG, plan["bank"][:, j]) for j in range(len(BEHIND))])
        b = np.linspace(BEHIND[0], BEHIND[-1], 200)
        z = np.maximum.accumulate(np.interp(b, BEHIND, bank))
        # The edge is where less than 0.75 m rise in the next metre.
        rise = np.interp(b + 0.7, b, z) - z
        steep = np.flatnonzero((rise > 0.52) & (b < 7))
        edge = steep[-1] if len(steep) else np.argmin(np.abs(b - 1.6))
        rim = max(z[edge] - 0.05, 0.30) + 0.16 * wave(x, plan["seed"] + 50, 0.9)
        return b, z + np.arange(200) * 1e-6, min(rim, z[-1] + 0.05)

    def pushed(self, plan, x, z, bed, u, rim):
        """How far the rock stands before the land, in m along its slope's normal."""
        _, _, own, joints, blocks, *_ = plan["beds"][bed]
        block = blocks[np.searchsorted(joints, x)]
        crack = np.abs(joints - x).min()
        seed = plan["seed"]
        large = 0.20 * wave(x + 0.3 * z, seed + 7, 1.5) + 0.10 * wave(z - 0.4 * x, seed + 8, 1.1)
        out = 0.40 + own + block + large - 0.07 * smooth(0.5, 1, u) - 0.15 * (1 - smooth(0.0, 0.2, crack))
        out = np.clip(out, 0.13, 0.80)
        # Lower at the edge, and at both ends it goes into the bank, behind its neighbour.
        out *= 1 - 0.55 * smooth(rim - 0.8, rim, z)
        begin = 2.12 + 0.28 * wave(z, seed + (9 if x > 0 else 10), 0.5)
        end = smooth(begin, begin + 0.85, abs(x))
        return out * (1 - end) - 0.45 * end

    def face_of(self, plan, columns, rows, fringe, roots, inward=0.0):
        """`rows` are the places inside a bed: 0 the hollow below it, 1 its lip and 2 its worn top. `inward` is
        how much further back it lies."""
        x_all = np.linspace(-3, 3, columns)
        if columns > 8:
            x_all[1:-1] += np.random.default_rng(plan["seed"]).uniform(-0.09, 0.09, columns - 2)
        beds = plan["beds"]
        grid, sees, colour, edge = [], [], [], []
        for x in x_all:
            b, z_land, rim = self.column(plan, x)
            place, light, paint, top = [], [], [], False
            for number, (z0, thick, _, _, _, stone, hollow, lip, worn) in enumerate(beds):
                for row in rows:
                    u = {0: 0.0, 1: lip, 2: worn}[row]
                    z = z0 + thick * u + self.warp(plan, x)
                    # Above the edge all is in one place, and those triangles are left out.
                    z = min(z, rim)
                    out = self.pushed(plan, x, z, number, u, rim)
                    if u == 0 and number:
                        out = min(out, self.pushed(plan, x, z, number - 1, 1.0, rim)) - hollow * (out > 0)
                    out = max(out - inward, min(out, 0.05))
                    y = np.interp(z, z_land, b) if z > z_land[0] else b[0] + 0.45
                    y = max(y - 0.80 * out, 0.38)
                    place.append((x, y, z + 0.45 * out * (z > 0.5)) if not top else place[-1])
                    top = top or z >= rim
                    # Dark in the hollows and at the foot, and brighter towards the sky.
                    light.append(np.clip((0.86 - 2.5 * hollow if u == 0 else 0.90 if u < 0.5 else 0.97) * (0.78 + 0.22 * smooth(0, 3, z)) * (1 - 0.25 * smooth(2.2, 2.7, abs(x))), 0.2, 0.95))
                    paint.append(self.painted(plan, x, z, u, stone, rim))
            # Turf from the edge back to the land, and down into it.
            x1, y1, z1 = place[-1]
            back = np.minimum(np.interp(np.array([0.55, 1.5, 2.0]) + y1, b, z_land), z1 + 0.12)
            down = 0.5 * smooth(2.2, 3.0, abs(x))
            for by, up, colour_, seen in ((0.10, z1 + 0.06, self.earth * 0.8, 0.7), (0.55, back[0] + 0.06 - down, self.grass * 0.62, 0.9), (1.5, back[1] - 0.10 - down, self.grass * 0.62, 0.9), (2.0, back[2] - 1.1, self.grass * 0.62, 0.9)):
                place.append((x, y1 + by, up)), light.append(seen), paint.append(colour_)
            grid.append(place), sees.append(light), colour.append(paint), edge.append((x1, y1, z1))
        p, sees, colour, edge = map(np.array, (grid, sees, colour, edge))
        # The picture follows the beds, and is as long as the face is on average, so that it is drawn out neither below ledges nor at the ends.
        if "long" not in plan:
            up, along = np.linalg.norm(np.diff(p, axis=1), axis=2), np.linalg.norm(np.diff(p, axis=0), axis=2)
            up = (up * (up > 0.02)).sum(0) / np.maximum((up > 0.02).sum(0), 1)
            plan["long"] = x_all, np.r_[0, np.cumsum(np.median(along, 1))], np.r_[0, np.cumsum(up)]
        # From further away it is where the finest shape has it, or one would see it jump.
        across, far = np.interp(x_all, *plan["long"][:2]), plan["long"][2]
        far = np.r_[far[:-4].reshape(len(beds), 3)[:, rows].ravel(), far[-4:]]
        uv = np.stack(np.meshgrid(across, -far, indexing="ij"), -1) / WIDE
        parts = [self.skin(p, uv + plan["shift"], sees, colour, len(rows))]
        if fringe:
            parts += self.turf(edge, plan["seed"], fringe)
        for i in range(roots):
            parts += self.hanging(p, plan["seed"] * 10 + i)
        return together(parts)

    def painted(self, plan, x, z, u, stone, rim):
        seed = plan["seed"]
        c = stone * (1 + 0.16 * wave(x * 1.3 + z, seed + 21, 0.7))
        # Warmer and cooler parts, water that runs down from the edge, moss where it stays, and earth just below the turf.
        c = c * (1 + 0.07 * wave(x - z, seed + 22, 1.6) * np.array((1, 0.2, -1.2)))
        wet = smooth(0.25, 0.75, wave(x + 0.12 * wave(z, seed + 24, 0.8), seed + 23, 0.55)) * (0.35 + 0.65 * smooth(rim - 5, rim, z))
        c = c * (1 - 0.52 * wet)
        green = smooth(0.15, 0.7, 0.8 * wave(x + 0.8 * z, seed + 25, 0.8) + 0.45 * wet + 0.25 * (u > 0.5) - 0.12) * 0.72
        c = c + (self.moss * 0.85 - c) * green
        soil = smooth(rim - 0.65 - 0.25 * wave(x, seed + 26, 0.6), rim - 0.15, z) * 0.85
        return c + (self.earth * 0.9 - c) * soil

    def skin(self, p, uv, sees, colour, steps):
        """The grid as a shape. Below each bed is a sharp edge, elsewhere it is round."""
        n, rows = p.shape[:2]
        flat = np.cross(np.roll(p, -1, 0)[:-1, :-1] - p[:-1, :-1], p[:-1, 1:] - p[:-1, :-1]) + np.cross(p[1:, 1:] - p[:-1, 1:], p[1:, 1:] - p[1:, :-1])
        around = np.zeros((n, rows, 3))
        for i in (0, 1):
            for j in (0, 1):
                around[i : n - 1 + i, j : rows - 1 + j] += flat
        corner, t, at = [], [], 0
        for r in range(rows - 1):
            low, high = p[:, r], p[:, r + 1]
            here = np.linalg.norm(high - low, axis=1)
            if here.max() < 0.02:
                continue
            strip = np.zeros((n, 3))
            strip[:-1] += flat[:, r]
            strip[1:] += flat[:, r]
            for row in (r, r + 1):
                sharp = 0.75 if r % steps == 0 or row % steps in (0, 1) else 0.35
                normal = unit(unit(around[:, row]) * (1 - sharp) + unit(strip) * sharp)
                corner.append(shape(p[:, row], uv[:, row], normal, sees[:, row, None], colour[:, row], self.rock, 1, np.zeros((0, 3)))[0])
            for i in range(n - 1):
                a, b, c, d = at + i, at + i + 1, at + n + i + 1, at + n + i
                if here[i] + here[i + 1] > 0.02:
                    t += [[a, b, c]] if here[i] < 0.01 else [[a, b, c], [a, c, d]] if here[i + 1] > 0.01 else [[a, b, d]]
            at += 2 * n
        c = np.concatenate(corner)
        c[:, 3:5] -= np.floor(c[:, 3:5].min(0))
        return c, np.array(t)

    def turf(self, edge, seed, count):
        """The edge of the turf along the top, which also hides the rock's edge against the sky."""
        rng, out = np.random.default_rng(seed + 500), []
        left, top, right, bottom = TURF
        for row in range(count):
            x = np.linspace(-2.4, 2.4, 5)
            y, z = np.interp(x, edge[:, 0], edge[:, 1]), np.interp(x, edge[:, 0], edge[:, 2])
            high, shift, back = rng.uniform(0.85, 1.15), rng.integers(0, 2) * 0.5, 0.42 * row
            for i in range(4):
                # Half of the picture is on each part, and the next part goes on with it.
                begin = ((i * 0.5 + shift) % 1) * (right - left) + left
                end = begin + 0.5 * (right - left)
                p, uv, n = [], [], []
                for share, up, off in ((0.0, -0.34, -0.17), (0.40, 0.03, -0.09), (1.0, 0.60, 0.07)):
                    for j, u in ((i, begin), (i + 1, end)):
                        # Lower at both ends, where the next piece's goes on.
                        p.append((x[j], y[j] + off + back, z[j] + 0.10 + up * high * (0.55 if j in (0, 4) and up > 0.1 else 1) + 0.05 * row))
                        uv.append((np.clip(u, left + 0.002, right - 0.002), bottom - 0.004 + (top - bottom + 0.008) * share))
                        n.append((0, -0.5, 0.75))
                out.append(shape(p, uv, unit(np.array(n)), [[0.6], [0.6], [0.75], [0.75], [0.95], [0.95]], np.ones(3) * rng.uniform(0.85, 1.1), self.thin, 0, [[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4]]))
        return out

    def hanging(self, p, seed):
        """Roots that come out below the turf and lie on the rock, as a strip with their picture."""
        rng = np.random.default_rng(seed)
        middle, wide = rng.uniform(-1.6, 1.6), rng.uniform(1.4, 2.3)
        x_of = p[:, 0, 0]
        columns = [middle + wide * q for q in (-0.5, 0, 0.5)]
        lines = []
        for x in columns:
            i = np.clip(np.searchsorted(x_of, x) - 1, 0, len(x_of) - 2)
            s = np.clip((x - x_of[i]) / (x_of[i + 1] - x_of[i]), 0, 1)
            line = (p[i] * (1 - s) + p[i + 1] * s)[:-4][::-1]
            far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            lines.append((line, far + np.arange(len(far)) * 1e-7))
        long = min(rng.uniform(1.8, 4.2), min(far[-1] for _, far in lines) * 0.75)
        if long < 0.7:
            return []
        out, uv, left, right = [], [], ROOTS[0], ROOTS[2]
        steps = np.linspace(-0.05, long, 7)
        for step in steps:
            for q, (line, far) in zip((0, 0.5, 1), lines):
                # Over the ledges, and from there straight down before the hollows, as what hangs does.
                near = [[np.interp(max(step + by, 0), far, line[:, j]) for j in (1, 2)] for by in (-0.2, 0, 0.2, 0.4)]
                x, y, z = np.interp(max(step, 0), far, line[:, 0]), min(one[0] for one in near) - 0.05 - 0.04 * np.sin(q * 3.14), near[1][1] + 0.05
                if len(out) >= 3:
                    y = min(y, out[-3][1] + 0.10)
                out.append((x, y, z))
                uv.append((left + 0.004 + (right - left - 0.008) * q, 0.004 + (ROOTS[3] - 0.01) * max(step, 0) / long))
        t = [f for r in range(6) for c in range(2) for f in ((3 * r + c, 3 * r + 3 + c, 3 * r + 4 + c), (3 * r + c, 3 * r + 4 + c, 3 * r + 1 + c))]
        return [shape(out, uv, unit(np.array((0, -0.8, 0.5))), 0.7, np.ones(3) * rng.uniform(0.85, 1.2), self.thin, 1, t)]

    def rock_face(self, number, bank):
        plan = self.plan(bank, number)
        # The game takes the last one for most shadows too, so it lies behind the others, or it would throw its own ones on them.
        return [self.face_of(plan, 15, (0, 1, 2), 2, 3), self.face_of(plan, 9, (0, 1, 2), 2, 3), self.face_of(plan, 5, (0, 1), 1, 2, 0.2)]

    # ---- The net, which lies over the same piece

    def net(self, number, bank):
        plan, out = self.plan(bank, number), []
        for columns, steps in ((7, 12), (5, 7), (3, 4)):
            x_all, lines = np.linspace(-2.2, 2.2, columns), []
            for x in x_all:
                b, z_land, rim = self.column(plan, x)
                z = np.linspace(rim - 0.45, 0.25, steps)
                # It is tight, so it touches only what stands out the most.
                y = np.array([np.interp(one, z_land, b) for one in z]) - 0.72
                lines.append(np.column_stack([np.full(steps, x), np.maximum(y, 0.30), z + 0.36]))
            p = np.array(lines)
            # Counted from the foot at each corner, so that the meshes go on from strip to strip.
            far = np.cumsum(np.linalg.norm(np.diff(p[:, ::-1], axis=1, prepend=p[:, -1:]), axis=2), axis=1)[:, ::-1]
            parts = []
            for i in range(columns - 1):
                q = p[i : i + 2].transpose(1, 0, 2).reshape(-1, 3)
                # All of its width is half of the sheet.
                u = np.array([i, i + 1]) / (columns - 1) / 2
                uv = np.column_stack([np.tile(np.clip(u, 0.001, 0.499), steps), far[i : i + 2].T.ravel() / 4.4])
                t = [f for r in range(steps - 1) for f in ((2 * r, 2 * r + 2, 2 * r + 3), (2 * r, 2 * r + 3, 2 * r + 1))]
                parts.append(shape(q, uv, unit(np.array((0, -0.8, 0.6))), 0.85, 1.0, self.thin, 1, t))
            steel = self.k.colour("galvanised", 0.75)
            sides = 5 if columns == 7 else 3
            sheet = self.k.surface("steel_painted")
            for row in ((0, steps - 1) if columns == 7 else ()):
                for i in range(columns - 1):
                    parts += self.log(p[i, row], p[i + 1, row], 0.014, sides, sheet, None, steel)
            if columns > 3:
                # Plates that hold it to the rock.
                for i in range(1, columns, 2):
                    for r in (steps // 4, 2 * steps // 3):
                        x, y, z = p[i, r]
                        parts += self.box((x - 0.10, x + 0.10), (y - 0.03, y + 0.02), (z - 0.10, z + 0.10), sheet, self.k.colour("iron"), sees=0.8)
                        parts += self.box((x - 0.02, x + 0.02), (y - 0.10, y), (z - 0.02, z + 0.02), sheet, steel, sees=0.8)
            out.append(together(parts))
        return out

    # ---- Loose stone

    def stone(self, size, rough, seed, sides, rings, foot=0.0, moss=0.35, flat=0.0):
        """A block with worn edges: a ball that some planes cut."""
        rng = np.random.default_rng(seed)
        size = np.asarray(size, float)
        planes = unit(rng.normal(0, 1, (11, 3)) * (1, 1, 0.8 + flat))
        far = rng.uniform(0.62, 0.92, 11)
        v = [(0, 0, 1.0)]
        for r in range(1, rings):
            q = np.pi * r / rings
            v += [(np.sin(q) * np.cos(a), np.sin(q) * np.sin(a), np.cos(q)) for a in (np.arange(sides) + 0.5 * (r % 2)) / sides * 2 * np.pi]
        v = np.array([*v, (0, 0, -1.0)])
        reach = np.min(np.where(v @ planes.T > 0.05, far / np.maximum(v @ planes.T, 0.05), 9), 1)
        # From afar the same corners are where they are from near.
        ripple = 1 + rough * (np.sin(v @ planes[0] * 9) + np.sin(v @ planes[1] * 13 + 1)) / 2
        p = v * np.minimum(reach, 1.15)[:, None] * ripple[:, None] * size / 2
        t = [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)]
        for r in range(rings - 2):
            for i in range(sides):
                a, b = 1 + r * sides + i, 1 + r * sides + (i + 1) % sides
                t += [[a, a + sides, b + sides], [a, b + sides, b]]
        last, a = len(v) - 1, 1 + (rings - 2) * sides
        t += [[last, a + (i + 1) % sides, a + i] for i in range(sides)]
        t = np.array(t)
        normal = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        around = np.zeros_like(p)
        for i in range(3):
            np.add.at(around, t[:, i], normal)
        n = unit(around)
        p[:, 2] += size[2] * 0.38 + foot
        colour = self.stones[rng.integers(len(self.stones))] * rng.uniform(0.85, 1.1) * (1 + 0.12 * np.sin(v @ planes[2] * 5))[:, None]
        green = np.clip(n[:, 2:3] * 1.4 - 0.35, 0, 1) * moss * (0.5 + 0.5 * np.sin(v @ planes[3] * 4))[:, None]
        colour = colour + (self.moss - colour) * green
        uv = np.column_stack([np.arctan2(v[:, 1], v[:, 0]) / 6.283 * 2.6 * max(size[:2]) / WIDE, -p[:, 2] / WIDE - 0.2 * np.hypot(p[:, 0], p[:, 1]) / WIDE]) + rng.uniform(1, 2, 2)
        return shape(p, uv, n, np.clip(0.45 + 0.45 * p[:, 2:3] / max(p[:, 2].max(), 0.1) + 0.1 * n[:, 2:3], 0.3, 0.95), colour, self.rock, 1, t)

    def boulder(self, size, seed):
        return [self.stone(size, 0.05, seed, 13, 9), self.stone(size, 0.05, seed, 8, 5), self.stone(size, 0.0, seed, 6, 4)]

    def scree(self, seed, wide, deep, high, count):
        """What has fallen from the face, as a heap against it: it rises away from the track, and its large stones lie at the foot."""
        out = []
        for share, sides, rings in ((1.0, 6, 4), (0.45, 5, 3), (0.2, 4, 3)):
            rng = np.random.default_rng(seed)
            parts = [self.fan(seed, wide, deep, high)]
            for i in range(count):
                x, y = rng.uniform(-0.47, 0.47) * wide, deep * rng.beta(1.1, 1.3)
                size = rng.uniform(0.10, 0.24) + 0.34 * rng.random() ** 3 * (1 - y / deep)
                size = size * np.array((rng.uniform(0.9, 1.5), rng.uniform(0.8, 1.2), rng.uniform(0.5, 0.85)))
                up = high * (y / deep) * (1 - (2 * x / wide) ** 2) - 0.05
                if i >= count * share and max(size) < 0.42:
                    continue
                c, t = self.stone(size * (1.2 if share < 1 else 1), 0.03, seed * 100 + i, sides, rings, moss=0.12)
                c[:, :3] += (x, y, up)
                parts.append((c, t))
            out.append(together(parts))
        return out

    def fan(self, seed, wide, deep, high):
        p, uv, sees = [], [], []
        for y in np.linspace(-0.12, 1.15, 5):
            for x in np.linspace(-0.55, 0.55, 7):
                z = high * y * (1 - (1.95 * x) ** 2) + 0.05 * np.sin(9 * x + 7 * y + seed) - 0.10 * (abs(x) > 0.5 or y < 0)
                p.append((x * wide, y * deep, z)), uv.append((x * wide / WIDE * 1.7 + 1, y * deep / WIDE * 2.2 + 1)), sees.append([0.6 + 0.2 * max(y, 0)])
        t = [f for r in range(4) for i in range(6) for f in ((7 * r + i, 7 * r + i + 1, 7 * r + i + 8), (7 * r + i, 7 * r + i + 8, 7 * r + i + 7))]
        return shape(p, uv, unit(np.array((0, -high, deep))), sees, (self.earth + self.stones[2]) / 2, self.rock, 1, t)

    def ledge(self, seed, wide, high):
        """Beds that come out of a meadow: flat blocks beside and above each other, each a little further back."""
        out = []
        for sides, rings in ((11, 6), (7, 4), (6, 3)):
            rng, parts = np.random.default_rng(seed), []
            for level in range(2):
                x = -wide / 2 * (1 - 0.18 * level)
                while x < wide / 2 * (1 - 0.18 * level) - 0.4:
                    long = rng.uniform(0.9, 1.9)
                    thick = high * rng.uniform(0.62, 0.85)
                    c, t = self.stone((long * 1.45, rng.uniform(1.3, 1.9), thick * 1.5), 0.04, seed * 50 + len(parts), sides, rings, moss=0.6, flat=1.6)
                    c[:, :3] += (x + long / 2, 0.45 * level + rng.uniform(-0.15, 0.15), high * 0.42 * level - 0.30 - 0.25 * abs(2 * x / wide))
                    parts.append((c, t))
                    x += long * 0.9
            out.append(together(parts))
        return out


def make(k):
    k.dice(61)
    r, kinds = Rock(k), {}
    for number, bank in enumerate(banks()):
        kinds[f"face_{number:02}"] = r.rock_face(number, bank)
        kinds[f"net_{number:02}"] = r.net(number, bank)
    for letter, size, seed in (("a", (1.5, 1.2, 1.1), 1), ("c", (2.3, 1.7, 1.5), 3), ("d", (0.6, 0.5, 0.42), 4)):
        kinds["boulder_" + letter] = r.boulder(size, seed)
    for letter, wide, deep, high in (("a", 3.6, 1.5, 1.35), ("c", 4.4, 1.7, 1.6)):
        kinds["scree_" + letter] = r.scree(ord(letter), wide, deep, high, int(wide * 9))
    for letter, wide, high in (("a", 5.0, 0.95), ("c", 6.2, 1.15)):
        kinds["ledge_" + letter] = r.ledge(ord(letter), wide, high)
    return kinds
