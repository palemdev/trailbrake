"""Shapes as numbers: corners (place 3, uv 2, normal 3, sees 1, colour 3, sheet 1, is bark 1) and triangles."""
import numpy as np

from lib.files import AS_IT_IS


def shape(place, uv, normal, sees, colour, sheet, bark, triangles):
    """`sees` is how much of the sky a corner sees, `bark` is 0 only for leaves and grass, which light shines through."""
    n = len(place)
    full = lambda a, w: np.broadcast_to(np.asarray(a, float).reshape(-1, w) if np.ndim(a) else np.full((1, w), float(a)), (n, w))
    return np.concatenate([full(place, 3), full(uv, 2), full(normal, 3), full(sees, 1), full(np.array(colour) * AS_IT_IS, 3), full(float(sheet), 1), full(float(bark), 1)], 1), np.asarray(triangles, int).reshape(-1, 3)


def together(parts):
    corners, triangles, at = [], [], 0
    for c, t in parts:
        corners.append(c)
        triangles.append(t + at)
        at += len(c)
    return np.concatenate(corners), np.concatenate(triangles)


def moved(one, by=(0, 0, 0), turn=0.0, size=1.0):
    """The same shape elsewhere, turned about the vertical by `turn` in rad."""
    c, (cos, sin) = one[0].copy(), (np.cos(turn), np.sin(turn))
    for at, scale in ((0, size), (5, 1.0)):
        x, y = one[0][:, at], one[0][:, at + 1]
        c[:, at], c[:, at + 1], c[:, at + 2] = scale * (cos * x - sin * y), scale * (sin * x + cos * y), scale * one[0][:, at + 2]
    c[:, :3] += by
    return c, one[1]


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def coded(light):
    """As the screen's numbers."""
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


def dice(seed, thrown=0, half=None):
    """Chance that is the same each time. `thrown` and `half` start it where a longer script once was, so that nothing changes."""
    rng = np.random.default_rng(seed)
    if thrown:
        rng.bit_generator.advance(thrown)
    if half is not None:
        rng.bit_generator.state = {**rng.bit_generator.state, "has_uint32": 1, "uinteger": half}
    return rng
