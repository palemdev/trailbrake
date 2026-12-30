"""Tyre walls exactly where the track has them, and plates at the ends of its rails. `lay` of the kit says how. No door: its
only fences on level land are behind a braking board or a rail."""
from kits.barriers import lay, remember

KITS = ("barriers",)


def clear(land):
    remember(land)


def place(land):
    return lay(land)
