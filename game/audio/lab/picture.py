"""Pictures of numbers, written with numpy and the standard library alone."""
import struct
import zlib

import numpy as np

# Five rows of three pixels for each letter.
GLYPHS = {
    "0": "111101101101111", "1": "010110010010111", "2": "111001111100111", "3": "111001111001111",
    "4": "101101111001001", "5": "111100111001111", "6": "111100111101111", "7": "111001001001001",
    "8": "111101111101111", "9": "111101111001111", "-": "000000111000000", ".": "000000000000010",
    " ": "000000000000000", "a": "111101111101101", "b": "110101110101110", "c": "111100100100111",
    "d": "110101101101110", "e": "111100111100111", "f": "111100111100100", "g": "111100101101111",
    "h": "101101111101101", "i": "111010010010111", "j": "001001001101111", "k": "101101110101101",
    "l": "100100100100111", "m": "101111111101101", "n": "110101101101101", "o": "111101101101111",
    "p": "111101111100100", "q": "111101101111001", "r": "110101110101101", "s": "111100111001111",
    "t": "111010010010010", "u": "101101101101111", "v": "101101101101010", "w": "101101111111101",
    "x": "101101010101101", "y": "101101010010010", "z": "111001010100111", ":": "000010000010000",
    "/": "001001010100100", "%": "101001010100101", "_": "000000000000111", "(": "010100100100010",
    ")": "010001001001010", "+": "000010111010000",
}
# Dark blue through purple and orange to pale yellow, brighter all the way.
STOPS = np.array([[0, 0, 8], [40, 12, 90], [120, 28, 110], [190, 55, 82], [240, 110, 35], [252, 180, 40], [252, 255, 190]])


def heat(share):
    """Colours for an array of numbers from 0 to 1."""
    place = np.clip(np.nan_to_num(share), 0, 1) * (len(STOPS) - 1)
    low = np.minimum(place.astype(int), len(STOPS) - 2)
    rest = (place - low)[..., None]
    return (STOPS[low] * (1 - rest) + STOPS[low + 1] * rest).astype(np.uint8)


class Canvas:
    def __init__(self, width, height, colour=(250, 250, 250)):
        self.pixels = np.empty((height, width, 3), np.uint8)
        self.pixels[:] = colour

    def text(self, x, y, words, colour=(20, 20, 20), size=2):
        for letter in str(words).lower():
            glyph = GLYPHS.get(letter, GLYPHS["-"])
            for i, bit in enumerate(glyph):
                if bit == "1":
                    row, column = y + i // 3 * size, x + i % 3 * size
                    if row >= 0 and column >= 0:
                        self.pixels[row : row + size, column : column + size] = colour
            x += 4 * size

    def box(self, x, y, width, height, colour):
        self.pixels[max(y, 0) : max(y + height, 0), max(x, 0) : max(x + width, 0)] = colour

    def image(self, x, y, colours):
        height, width = colours.shape[:2]
        self.pixels[y : y + height, x : x + width] = colours

    def curve(self, xs, ys, colour, thick=2):
        """Through points given in pixels. A point that isn't finite is a gap."""
        for (x0, y0), (x1, y1) in zip(zip(xs[:-1], ys[:-1]), zip(xs[1:], ys[1:])):
            if not np.isfinite([x0, y0, x1, y1]).all():
                continue
            count = int(max(abs(x1 - x0), abs(y1 - y0))) + 1
            for x, y in zip(np.linspace(x0, x1, count + 1).astype(int), np.linspace(y0, y1, count + 1).astype(int)):
                self.box(x, y, thick, thick, colour)

    def save(self, path):
        height, width, _ = self.pixels.shape
        rows = np.hstack([np.zeros((height, 1), np.uint8), self.pixels.reshape(height, -1)]).tobytes()

        def chunk(kind, data):
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

        with open(path, "wb") as file:
            file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)))
            file.write(chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b""))
