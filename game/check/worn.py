#!/usr/bin/python3 -I
"""Looks at what the made-up headset was shown: worn.py FOLDER, with left.pam, right.pam and pane.pam.

Both eyes see the car and the world, each from its own place, and the pane has the display on clear glass.
"""
import sys
from pathlib import Path


def read(path):
    head, pixels = path.read_bytes().split(b"ENDHDR\n", 1)
    fields = dict(line.split(b" ", 1) for line in head.splitlines()[1:])
    width, height = int(fields[b"WIDTH"]), int(fields[b"HEIGHT"])
    assert len(pixels) == width * height * 4, f"{path.name} is cut off"
    return width, height, pixels


def main():
    folder = Path(sys.argv[1])
    left, right, pane = (read(folder / f"{name}.pam") for name in ("left", "right", "pane"))
    wrong = []

    def pixel(picture, x, y):
        width, height, pixels = picture
        at = (int(y * height) * width + int(x * width)) * 4
        return pixels[at : at + 4]

    for name, eye in (("left", left), ("right", right)):
        red, _, blue, _ = pixel(eye, 0.6, 0.12)
        if blue < 120 or blue < red:
            wrong.append(f"there is no sky above in the {name} eye: {tuple(pixel(eye, 0.6, 0.12))}")
        if sum(pixel(eye, 0.55, 0.97)[:3]) > 200:
            wrong.append(f"it isn't dark below the steering wheel in the {name} eye")
    differ = sum(a != b for a, b in zip(left[2][::4], right[2][::4]))
    if differ < left[0] * left[1] // 5:
        wrong.append(f"both eyes see the same: only {differ} pixels differ")
    if pane[:2] != (1920, 1080):
        wrong.append(f"the pane has {pane[0]} by {pane[1]} pixels")
    if any(pixel(pane, 0.5, 0.5)):
        wrong.append("the pane isn't clear in its middle")
    if pixel(pane, 0.03, 0.12)[3] < 100 or pixel(pane, 0.9, 0.9)[3] < 100:
        wrong.append("the display isn't on the pane")
    for text in wrong:
        print(f"  {text}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
