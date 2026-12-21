"""Build Malaysia's JAKIM zone grid and reference longitudes for the calibrated engine.

Inputs (not shipped):
  zones.geojson      district polygons with a `jakim_code` property
                     (github.com/mptwaktusolat/jakim.geojson, malaysia.district-jakim.geojson)
  corrections.json   per-zone fitted reference {"PHG02": {"prayer_lng":..,"sunrise_lng":..,"lat":..,"polygonW":..}}
                     (fitted on JAKIM's own tables, archive canonical-23/MY.json)

Outputs:
  data/my-jakim-zones.bin   run-length grid of zone indices (0 = outside every zone)
  prints the "zones" JSON block for data/calibrated-rules.json

Only derived values ship: a coarse zone index per cell and two longitudes per zone, never the polygons.
Grid: rows south->north from lat0, cols west->east from lng0, step degrees. Row format:
  u16 run count, then runs of (u8 zone index, u16 length), little endian.
Cells within DILATE cells of a zone but outside all polygons (coast, rivers) take the nearest zone.
"""
import json, struct, sys, statistics
import numpy as np
from matplotlib.path import Path

zones_path, corr_path, out_bin = sys.argv[1:4]
LAT0, LAT1, LNG0, LNG1, STEP, DILATE = 0.80, 7.50, 99.50, 119.40, 0.01, 4
rows = int(round((LAT1 - LAT0) / STEP)); cols = int(round((LNG1 - LNG0) / STEP))
g = json.load(open(zones_path, encoding="utf-8"))
# Districts the source file assigns to the wrong JAKIM zone, per JAKIM's e-Solat zone list:
# PRK02 Kuala Kangsar, Sg. Siput, Ipoh, Batu Gajah, Kampar; PRK05 Teluk Intan, Bagan Datuk, Seri Iskandar ...;
# PRK06 Selama, Taiping, Bagan Serai, Parit Buntar.
FIX = {("PRK", "Kinta"): "PRK02", ("PRK", "Kerian"): "PRK06", ("PRK", "Hilir Perak"): "PRK05"}
for f in g["features"]:
    k = (f["properties"]["state"].strip().upper(), f["properties"]["name"].strip().title())
    if k in FIX: f["properties"]["jakim_code"] = FIX[k]
codes = sorted({f["properties"]["jakim_code"] for f in g["features"]})
idx = {c: i + 1 for i, c in enumerate(codes)}
ys = LAT0 + (np.arange(rows) + 0.5) * STEP; xs = LNG0 + (np.arange(cols) + 0.5) * STEP
X, Y = np.meshgrid(xs, ys); pts = np.column_stack([X.ravel(), Y.ravel()])
grid = np.zeros(rows * cols, np.uint8); west = {}
for f in g["features"]:
    k = idx[f["properties"]["jakim_code"]]; geom = f["geometry"]
    polys = geom["coordinates"] if geom["type"] == "MultiPolygon" else [geom["coordinates"]]
    for poly in polys:
        outer = np.array(poly[0]); west[k] = min(west.get(k, 999), outer[:, 0].min())
        bb = (pts[:, 0] >= outer[:, 0].min()) & (pts[:, 0] <= outer[:, 0].max()) & (pts[:, 1] >= outer[:, 1].min()) & (pts[:, 1] <= outer[:, 1].max())
        sel = np.where(bb)[0]
        inside = Path(outer).contains_points(pts[sel])
        for hole in poly[1:]:
            inside &= ~Path(np.array(hole)).contains_points(pts[sel])
        grid[sel[inside]] = k
grid = grid.reshape(rows, cols)
for _ in range(DILATE):  # fill coastal gaps with the neighbouring zone
    g2 = grid.copy()
    for dy, dx in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        sh = np.roll(np.roll(grid, dy, 0), dx, 1)
        g2 = np.where((g2 == 0) & (sh != 0), sh, g2)
    grid = g2
out = bytearray()
for r in grid:
    runs = []; v = r[0]; n = 0
    for x in r:
        if x == v and n < 65535: n += 1
        else: runs.append((v, n)); v, n = x, 1
    runs.append((v, n))
    out += struct.pack("<H", len(runs))
    for v, n in runs: out += struct.pack("<BH", int(v), n)
open(out_bin, "wb").write(out)
corr = json.load(open(corr_path))
dp = statistics.median(v["prayer_lng"] - v["polygonW"] for v in corr.values())
ds = statistics.median(v["sunrise_lng"] - v["polygonW"] for v in corr.values())
table = []
for c in codes:
    if c in corr:
        row = {"code": c, "prayerLng": round(corr[c]["prayer_lng"], 3), "sunriseLng": round(corr[c]["sunrise_lng"], 3), "fitted": True}
        if "lat" in corr[c]: row["lat"] = round(corr[c]["lat"], 3)
        table.append(row)
    else: table.append({"code": c, "prayerLng": round(west[idx[c]] + dp, 3), "sunriseLng": round(west[idx[c]] + ds, 3), "fitted": False})
print(json.dumps({"lat0": LAT0, "lng0": LNG0, "step": STEP, "rows": rows, "cols": cols, "file": "my-jakim-zones.bin", "zones": table}, ensure_ascii=False))
print(f"bin {len(out)} bytes, cells in zones {int((grid > 0).sum())}", file=sys.stderr)
