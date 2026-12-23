#!/usr/bin/python3 -I
"""Joins PNG images of one icon in several sizes into a Windows icon.

    icon.py OUT.ico IMAGE.png...
"""
import struct
import sys
from pathlib import Path


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    images = [Path(name).read_bytes() for name in sys.argv[2:]]
    entries, at = b"", 6 + 16 * len(images)
    for image in images:
        width, height = struct.unpack(">II", image[16:24])
        # 256 is written as 0.
        entries += struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(image), at)
        at += len(image)
    Path(sys.argv[1]).write_bytes(struct.pack("<HHH", 0, 1, len(images)) + entries + b"".join(images))


main()
