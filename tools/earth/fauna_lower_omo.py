# Turns the PHYLACINE extract into packs/earth-lower-omo/fauna.json: living
# species (present-natural ranges, prehistoric extinctions and Homo sapiens left
# out), common names for those of 1 kg and more, and an expected density per km²
# from the density laws of docs/research/03-animals.md section 4.
import json, math, sys
from names import NAMES
src, out = sys.argv[1], sys.argv[2]
d = json.load(open(src))
RAIN_MM = 350          # Kibish valley, 320-380 mm (research/02)
# Fritz & Duncan 1994, medium soils (rift-valley sediments): large ungulate biomass, kg/km².
BT = 10 ** (1.78 * math.log10(RAIN_MM) - 1.32)
UNGULATES = {"Cetartiodactyla", "Perissodactyla", "Proboscidea"}
def damuth(g): return 10 ** (-0.75 * math.log10(g) + 4.23)   # individuals/km², Damuth 1981
sp = [s for s in d["species"] if s["iucn"] not in ("EP", "EX", "EW") and s["binomial"] != "Homo sapiens" and s["cells_present_natural"]]
for s in sp:
    s["name"] = NAMES.get(s["binomial"])
    s["diet"] = "carnivore" if (s["diet_vertebrate"] or 0) >= 50 else "herbivore" if (s["diet_plant"] or 0) >= 70 else "insectivore" if (s["diet_invertebrate"] or 0) >= 50 else "omnivore"
# Large ungulates: Damuth densities scaled together to the Fritz & Duncan biomass.
big = [s for s in sp if s["order"] in UNGULATES and s["mass_g"] and s["mass_g"] >= 5000 and s["diet"] == "herbivore"]
raw = sum(damuth(s["mass_g"]) * s["mass_g"] / 1000 for s in big)
k = BT / raw
for s in sp:
    m = s["mass_g"]
    if not m: s["density_km2"] = None; s["density_rule"] = "no mass"; continue
    if s in big:
        s["density_km2"] = damuth(m) * k
        s["density_rule"] = f"Damuth 1981 x {k:.3f}: large ungulates together {BT:.0f} kg/km² (Fritz & Duncan 1994, medium soils, {RAIN_MM} mm)"
    elif s["diet"] == "carnivore" and m >= 1000:
        prey = BT  # kg/km² of large prey
        s["density_km2"] = 0.009 * prey / (m / 1000)
        s["density_rule"] = "Carbone & Gittleman 2002: 90 kg of a carnivore per 10 000 kg of prey"
    else:
        s["density_km2"] = damuth(m)
        s["density_rule"] = "Damuth 1981, world average for the body mass (not checked locally)"
    if s["aerial"]: s["density_rule"] += "; bat: roosts and flies, density least certain"
for s in sp:
    if s["density_km2"] is not None: s["density_km2"] = float(f"{s['density_km2']:.3g}")
    for key in ("diet_plant", "diet_vertebrate", "diet_invertebrate", "mass_g"):
        if s[key] is not None: s[key] = float(f"{s[key]:.4g}")
sp.sort(key=lambda s: -(s["mass_g"] or 0))
d["species"] = sp
d["density_note"] = (f"Expected individuals per km² where the species' range covers the place, before seasons and habitat: "
                     f"large ungulates share {BT:.0f} kg/km² (Fritz & Duncan 1994 at {RAIN_MM} mm, medium soils); "
                     "carnivores of 1 kg and more by Carbone & Gittleman 2002; others by Damuth 1981. Counts at the Omo in 1995-97 were several times lower: the fauna was already depleted (research/03).")
# Cell bounds in degrees: Behrmann cells are lon x lat rectangles.
from pyproj import Transformer
inv = Transformer.from_crs("+proj=cea +lat_ts=30 +lon_0=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m", "EPSG:4326", always_xy=True)
for c in d["cells"]:
    x0, y0 = -17367529.0 + c["col"] * 96486.27, 7348382.0 - c["row"] * 96514.96
    w, n = inv.transform(x0, y0)
    e, s_ = inv.transform(x0 + 96486.27, y0 - 96514.96)
    c.update({"west": round(w, 5), "east": round(e, 5), "south": round(s_, 5), "north": round(n, 5)})
json.dump(d, open(out, "w"), indent=1, ensure_ascii=False)
print(len(sp), "species;", sum(1 for s in sp if s["name"]), "named; ungulate scale", round(k, 3), "Bt", round(BT))
print([(s["name"], s["density_km2"]) for s in sp[:12]])
