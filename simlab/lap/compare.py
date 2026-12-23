#!/usr/bin/python3 -I
"""Compares the driver's last lap of the Falkenbruchring with the estimate of tools/track, corner by corner.

    bazel-bin/simlab/lap/lap content/tracks/falkenbruch.track out FOLDER
    simlab/lap/compare.py FOLDER

The estimate shares no code with the simulation, so where both agree, neither is likely to be wrong. A corner that
differs by more than 5% is marked.
"""
import csv
import sys
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(TOP / "tools/track"))
sys.dont_write_bytecode = True

import track
from circuit import Circuit
from lap import KMH, Car, read_car

MOST_DIFFERENCE = 0.05


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with open(Path(sys.argv[1]) / "laps.csv") as file:
        rows = [{name: float(value) if value else None for name, value in row.items()} for row in csv.DictReader(file)]
    # The last whole lap. The drive ends with the first tick of another one.
    last = max(row["lap"] for row in rows)
    own = [row for row in rows if row["lap"] == last]
    if own[-1]["distance [m]"] - own[0]["distance [m]"] < 4000:
        own = [row for row in rows if row["lap"] == last - 1]
    circuit = Circuit()
    lap = track.estimate(circuit, Car(read_car(track.CAR)))
    print(f"the driver {own[-1]['lap_time [s]']:.1f} s, the estimate {lap.total:.1f} s")
    print(" No  corner         driver  estimate           at m    offset m        most g   s behind at the end")
    print("                      km/h      km/h        driver est  driver est     driver est")
    begin = own[0]["lap_time [s]"]
    for number, name, start, end in parts(circuit):
        inside = [row for row in own if start <= row["distance [m]"] <= end]
        slowest = min(inside, key=lambda row: row["speed [m/s]"])
        most = max(abs(row["acceleration_left [g]"]) for row in inside)
        places = [i for i, s in enumerate(lap.stations) if start <= s <= end]
        low = min(places, key=lambda i: lap.speed[i])
        across = max(abs(lap.across[i]) for i in places)
        speed, other = slowest["speed [m/s]"] * KMH, lap.speed[low] * KMH
        change = speed / other - 1
        behind = inside[-1]["lap_time [s]"] - begin - lap.time[places[-1]]
        print(f" {number:2}  {name:13} {speed:7.1f} {other:9.1f} {change * 100:+6.1f}%"
              f" {slowest['distance [m]']:6.0f} {lap.stations[low]:4.0f} {slowest['offset [m]']:+6.1f} {lap.offsets[low]:+5.1f}"
              f" {most:7.2f} {across:5.2f} {behind:+6.2f}{'   differs' if abs(change) > MOST_DIFFERENCE else ''}")


def parts(circuit):
    """Number, name, and from and to in m, as tools/track/track.py counts them."""
    for corner in circuit.corners:
        first, turned = corner.start, 0.0
        for k, (_, angle) in enumerate(corner.arcs):
            turned += angle
            end = corner.start + (corner.end - corner.start) * turned / corner.angle
            yield corner.number + k, corner.name, first, end
            first = end


if __name__ == "__main__":
    main()
