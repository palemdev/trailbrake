#!/bin/bash
# Writes a small track for the checks of laps: a circle of 214 m, whose drive begins 20 m before the line.
awk 'BEGIN {
    print "[track]\nname = Ring\nsector_starts = 75, 150\nstart = -20\n\n[centreline]\ncolumns = x, y, z"
    for (i = 0; i < 24; i++) printf "%.3f, %.3f, 0\n", 34 * sin(i * 0.2617993878), 34 - 34 * cos(i * 0.2617993878)
    print "\n[profile]\ncolumns = distance, left, right, banking\n0, 5, 5, 0"
}'
