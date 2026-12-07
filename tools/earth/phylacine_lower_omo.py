# Lists the mammals whose PHYLACINE 1.2.1 range covers the lower Omo box, with
# their traits, and which 96.5 km range cells of the box each one holds.
# Run: python3 tools/earth/phylacine_lower_omo.py <PHYLACINE Data folder> <out fauna.json>
import csv, json, sys, os
import rasterio
from pyproj import Transformer
data, out = sys.argv[1], sys.argv[2]
LAT0, LON0, HALF_KM = 5.4025333, 35.9302, 153.6
tr = Transformer.from_crs("EPSG:4326", "+proj=cea +lat_ts=30 +lon_0=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m", always_xy=True)
# Sample the box on a 10 km grid to find the PHYLACINE cells it touches.
import math
pts = []
for i in range(-16, 17):
    for j in range(-16, 17):
        dy, dx = i * HALF_KM / 16, j * HALF_KM / 16   # km south, km east (flat approx. for cell lookup)
        lat = LAT0 - dy / 111.2
        lon = LON0 + dx / (111.32 * math.cos(math.radians(LAT0)))
        pts.append((lat, lon))
ref = rasterio.open(os.path.join(data, "Ranges/Present_natural/Equus_quagga.tif"))
cells = {}
for lat, lon in pts:
    x, y = tr.transform(lon, lat)
    r, c = ref.index(x, y)
    cells.setdefault((r, c), 0); cells[(r, c)] += 1
cells = sorted(cells)
def centre(rc):
    x, y = ref.xy(*rc)
    lon, lat = Transformer.from_crs(tr.target_crs, "EPSG:4326", always_xy=True).transform(x, y)
    return round(lat, 4), round(lon, 4)
traits = {r["Binomial.1.2"]: r for r in csv.DictReader(open(os.path.join(data, "Traits/Trait_data.csv")))}
species = []
for name, t in sorted(traits.items()):
    pres = []
    for layer in ("Present_natural", "Current"):
        with rasterio.open(os.path.join(data, f"Ranges/{layer}/{name}.tif")) as d:
            a = d.read(1)
            pres.append([i for i, rc in enumerate(cells) if a[rc] > 0])
    if not pres[0] and not pres[1]:
        continue
    num = lambda k: None if t[k] in ("NA", "") else float(t[k])
    species.append({
        "binomial": name.replace("_", " "), "order": t["Order.1.2"], "family": t["Family.1.2"],
        "mass_g": num("Mass.g"), "diet_plant": num("Diet.Plant"), "diet_vertebrate": num("Diet.Vertebrate"),
        "diet_invertebrate": num("Diet.Invertebrate"),
        "terrestrial": t["Terrestrial"] == "1", "freshwater": t["Freshwater"] == "1", "aerial": t["Aerial"] == "1",
        "iucn": t["IUCN.Status.1.2"], "cells_present_natural": pres[0], "cells_current": pres[1]})
json.dump({"format": "genesis.earth-fauna.v1",
           "source": "PHYLACINE 1.2.1 (Faurby et al. 2018, 2020; CC0 1.0), ranges 'Present_natural' and 'Current', 96.5 km Behrmann cells",
           "cells": [{"row": r, "col": c, "lat": centre((r, c))[0], "lon": centre((r, c))[1]} for r, c in cells],
           "species": species}, open(out, "w"), indent=1)
print(len(cells), "cells;", len(species), "species;",
      sum(1 for s in species if s["iucn"] in ("EP", "EX", "EW")), "extinct")
