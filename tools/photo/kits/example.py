"""A small kit to copy from: a bench of planks and iron. README.md explains it."""
from lib.shapes import together
from lib.solids import FOOT, Solids, low


def bench(s, fine):
    """1.8 m long, with its front to the track. `fine` is false for how it looks from further away."""
    wood, iron = s.k.surface("planks_grey"), s.k.surface("steel_painted")
    brown, dark = s.k.colour("planks_grey"), s.k.colour("steel_painted", 0.4)
    out = []
    for y in (-0.22, -0.02, 0.18) if fine else (-0.02,):
        half = 0.08 if fine else 0.28
        out += s.box((-0.9, 0.9), (y - half, y + half), (0.42, 0.46), wood, brown)
    # The back leans a little.
    out.append(s.face([(-0.9, 0.27, 0.6), (0.9, 0.27, 0.6), (0.9, 0.34, 0.95), (-0.9, 0.34, 0.95)], wood, brown))
    out.append(s.face([(0.9, 0.29, 0.6), (-0.9, 0.29, 0.6), (-0.9, 0.36, 0.95), (0.9, 0.36, 0.95)], wood, brown))
    for x in (-0.7, 0.7):
        out += s.beam((x, -0.2, FOOT), (x, -0.2, 0.42), 0.05, iron, dark)
        out += s.beam((x, 0.2, FOOT), (x, 0.35, 0.95), 0.05, iron, dark)
    return together(out)


def make(k):
    s = Solids(k)
    return {"bench": low(lambda fine: bench(s, fine))}
