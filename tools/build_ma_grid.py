"""Encode Morocco's elevation grid for the engine (data/ma-srtm-elevation.bin).

Input: a raw uint8 array, 600 x 680 (0.025 deg cells from 21N, 18W), each value the highest SRTM elevation
within 2 km of the cell, divided by 50 m and rounded up (SRTM data courtesy of NASA/USGS).
Encoding per row: byte < 128 repeats the last value (byte + 1) times; otherwise the last value changes by
(byte & 127) - 64 and is emitted once.
Usage: python build_ma_grid.py grid_0.025_2.0.bin data/ma-srtm-elevation.bin
"""
import sys
import numpy as np

q = np.fromfile(sys.argv[1], np.uint8).reshape(600, 680).astype(int)
out = bytearray()
for r in q:
    prev = run = 0
    for x in list(r) + [None]:
        if x is not None and x == prev:
            run += 1
            continue
        while run:
            k = min(run, 128); out.append(k - 1); run -= k
        if x is None:
            break
        d = x - prev; assert -64 <= d <= 63; out.append(128 | (d + 64)); prev = x
open(sys.argv[2], "wb").write(out)
print(len(out), "bytes")
