# Generates packs/earth-lower-omo/{plants,habitats}.json from the species table
# below (sources: docs/research/04-plants-food-medicine.md). Kept in the repo as
# tools/earth/make_lower_omo.py. Run: python3 tools/earth/make_lower_omo.py packs/earth-lower-omo
import json, sys, datetime
out = sys.argv[1]
KCAL_PER_UNIT = 165          # one standard unit of food (docs/living-world.md)
HUNGER_PER_UNIT = 25000      # hunger removed by one standard unit
THIRST_PER_ML = 60           # thirst removed per ml of water in food (base berries: 250 ml -> 15000)

def md(m, d): return f"{m:02d}-{d:02d}"
def month_end(m): return (datetime.date(2001, m % 12 + 1, 1) - datetime.timedelta(days=1)).day if m != 12 else 31

def food(kcal100, water_pct, kcal_per_hour):
    grams = KCAL_PER_UNIT / kcal100 * 100            # grams in one unit
    water = grams * water_pct / 100
    gather = round(kcal_per_hour / KCAL_PER_UNIT / 60 * 1000)
    return {"hunger_relief": HUNGER_PER_UNIT, "thirst_relief": round(water * THIRST_PER_ML),
            "units_per_eat": 1, "gather": max(1, min(1000, gather))}

def fruiting(ripe_from, ripe_to, cap, rain_window=120, factor=(400, 1600)):
    """Ripe from the 1st of month ripe_from to the end of month ripe_to; rises
    over the month before, falls over the 3 weeks after."""
    start_m = (ripe_from - 2) % 12 + 1
    ripe = [(md(start_m, 1), 0), (md(start_m, 20), 200), (md(ripe_from, 10), 1000),
            (md(ripe_to, month_end(ripe_to) - 1), 1000), (md(ripe_to % 12 + 1, 20), 0)]
    return {"kind": "fruiting", "cap": cap, "season_start": md(start_m, 1), "ripe": ripe,
            "rain_window_days": rain_window, "year_factor": list(factor)}

def vegetative(cap, curve, growth, temp=(150, 220, 330, 420), drought=600, rain=None):
    g = {"kind": "vegetative", "cap": cap, "cap_curve": curve, "growth": growth,
         "temp": list(temp), "drought": drought}
    if rain: g["rain"] = rain
    return g

YEAR = [["01-01", 1000]]
# Leafy greens come up about two weeks after rain [2]: the stock needs the
# last 21 days of rain, all year (long rains Mar-May, short rains Oct-Nov).
AFTER_RAIN = {"days": 21, "mm": 20}

# id, name, growth, food(kcal/100 g as eaten, water %, kcal per hour of gathering),
# shade, habitat: land cover weights (WorldCover class -> weight), water distance
# range in patches, note.
S = []
def dug(f):
    """A food dug out of the ground: its rate is a digging stick's
    (docs/design/material-culture.md, section 8.5)."""
    return dict(f, dug=True)

def sp(id, name, growth, f, shade, cover, water, note):
    S.append(dict(id=id, name=name, growth=growth, food=f, shade=shade, cover=cover, water=water, note=note))

RIVERINE = {10: 1.0, 20: 0.3, 90: 0.3}
SHRUB = {20: 1.0, 10: 0.4, 30: 0.3, 60: 0.1}
GRASS = {30: 1.0, 20: 0.3, 60: 0.2}

# --- fruits -------------------------------------------------------------
sp("cordia_sinensis", "Cordia sinensis (grey-leaved saucer berry)",
   fruiting(5, 6, 140), food(92, 72, 2500), 15, SHRUB, [0, 16],
   "Fresh fruit ~92 kcal/100 g (Murray 2001 dry-matter value, moisture 71-73 %); women gather 2771 g/h (Hawkes 1995). Ripe May-June as the Konso tree fruits [2]; famine food at the Omo [1].")
sp("grewia", "Grewia (G. bicolor, G. villosa, G. kakothamnos)",
   fruiting(5, 6, 120), food(250, 25, 1500), 10, SHRUB, [0, 16],
   "Dry matter 330-337 kcal/100 g at 24-26 % moisture (Murray 2001), so ~250 as eaten. Gathering rate not measured: estimate. Season as Konso tree fruits [2].")
sp("salvadora_persica", "Salvadora persica (toothbrush tree)",
   fruiting(10, 11, 120), food(108, 75, 1383), 20, {20: 1.0, 10: 0.6, 90: 0.5, 60: 0.2}, [0, 8],
   "Fresh berries 108 kcal/100 g (Galvin); women 1281 g/h (Hawkes 1995). Moisture not in sources: estimate 75 %. Second Konso fruit season Oct-Nov [2].")
sp("balanites_rotundifolia", "Balanites rotundifolia (desert date)",
   fruiting(12, 1, 100), food(100, 60, 1000), 15, {20: 0.8, 60: 0.6, 30: 0.4}, [0, 16],
   "Balanites fruits Dec-Jan in southern Ethiopia [2]; famine food [1]. Composition and gathering rate not in sources: estimates.")
sp("tamarindus_indica", "Tamarind (Tamarindus indica)",
   fruiting(7, 12, 160, rain_window=180), food(239, 31, 1500), 40, RIVERINE, [0, 6],
   "Pulp 239 kcal/100 g, water 31 % (USDA). July-December at the Omo [1]. Gathering rate: estimate.")
sp("ficus_sycomorus", "Sycamore fig (Ficus sycomorus)",
   fruiting(2, 5, 160), food(74, 79, 1500), 50, RIVERINE, [0, 4],
   "Fresh fig 74 kcal/100 g, water 79 % (USDA, Ficus carica as substitute). Fruits several times a year; one long season here. Season and rate: estimates.")
sp("diospyros_mespiliformis", "Jackalberry (Diospyros mespiliformis)",
   fruiting(4, 6, 120), food(80, 75, 1200), 40, RIVERINE, [0, 6],
   "Eaten cooked at the Omo [1]. Composition, season and rate not in sources: estimates.")
sp("celtis", "Celtis (C. toka, C. africana)",
   fruiting(10, 12, 80), food(80, 60, 800), 35, RIVERINE, [0, 6],
   "Raw fruit [1]. Composition, season and rate: estimates.")
sp("hyphaene_doum", "Doum palm (Hyphaene)",
   fruiting(1, 4, 220, rain_window=300, factor=(600, 1400)), food(296, 11, 1000), 25, {10: 0.8, 20: 0.6, 90: 0.5, 30: 0.3}, [0, 5],
   "Along rivers of Turkana [8]; pulp flour 296 kcal/100 g, water 10.7 % [7]; ripens 8-12 months, ~50 kg a tree a year [7]; a dry-season food [8].")
sp("borassus_aethiopum", "African fan palm (Borassus aethiopum)",
   fruiting(3, 5, 120, rain_window=300), food(100, 60, 1000), 25, RIVERINE, [0, 4],
   "Outer part of the fruit eaten raw [1]. Composition, season and rate: estimates.")
sp("ximenia_americana", "Sour plum (Ximenia americana)",
   fruiting(5, 6, 60), food(100, 70, 1000), 10, SHRUB, [0, 16],
   "Fresh fruit pulp [1]. Composition and rate: estimates; Konso season [2].")
sp("dobera_glabra", "Dobera glabra",
   fruiting(3, 4, 100, factor=(950, 1050)), food(150, 40, 1000), 20, {20: 0.8, 60: 0.6, 30: 0.3}, [0, 16],
   "Famine food [1]; more fruit when rains are late [2] (the pack format cannot let a dry year give more, so the factor is nearly flat). The kernel eaten in quantity gives stomach pain unless boiled up to 24 h [2]: see diseases.json. Composition, season and rate: estimates.")
sp("uvaria_leptocladon", "Uvaria leptocladon",
   fruiting(7, 12, 60), food(100, 70, 1000), 10, SHRUB, [0, 16],
   "Raw fruit, July-December [1]. Composition and rate: estimates.")
sp("flueggea_virosa", "White berry bush (Flueggea virosa)",
   fruiting(4, 6, 80), food(90, 75, 1200), 10, {20: 0.7, 10: 0.7, 90: 0.4}, [0, 8],
   "Famine food, eaten cooked [1]. Composition, season and rate: estimates.")
# --- leaves -------------------------------------------------------------
sp("moringa_stenopetala", "Moringa stenopetala (leaves)",
   vegetative(20, YEAR, 400, drought=400), food(64, 79, 700), 25, {10: 0.6, 20: 0.6, 30: 0.2}, [0, 16],
   "Leaves boiled several times [1]; Moringa oleifera leaves 64 kcal/100 g, water 79 % (USDA, substitute). Rate: estimate.")
sp("leptadenia_ipomoea", "Leptadenia hastata, Ipomoea plebeia (leaves, shoots)",
   vegetative(12, YEAR, 300, drought=500), food(40, 88, 600), 0, {20: 0.5, 30: 0.5, 60: 0.2}, [0, 16],
   "Boiled, all year [1]. Amaranth/Corchorus leaves 23-34 kcal/100 g (USDA) as substitute. Rate: estimate.")
sp("rain_greens", "Cleome, Corchorus, Solanum nigrum, Amaranthus (leaves)",
   vegetative(15, YEAR, 1500, drought=900, rain=AFTER_RAIN), food(34, 88, 600), 0, {30: 1.0, 20: 0.4, 90: 0.6, 40: 0.3}, [0, 16],
   "Leafy greens up ~2 weeks after rain [2]; Corchorus leaves 34 kcal/100 g, water 87.7 % (USDA). Rate: estimate.")
# --- roots --------------------------------------------------------------
sp("nymphaea", "Water lily rhizome (Nymphaea lotus, N. nouchali)",
   vegetative(15, YEAR, 60, drought=200), food(60, 75, 800), 0, {90: 1.0, 80: 0.5, 10: 0.2}, [0, 1],
   "Rhizome peeled and boiled, famine food [1]; grows in water: here on the shore patch. Composition from Hadza tubers (33-85 kcal/100 g raw, [4]); rate between tubers' 1000 kcal/h [10] and less.")
sp("cyphostemma_adenocaule", "Cyphostemma adenocaule (root)",
   vegetative(11, YEAR, 74, drought=300), dug(food(40, 80, 1000)), 0, SHRUB, [0, 16],
   "Root peeled and boiled, famine food [1]. Tuber values of the Hadza (~33-42 kcal/100 g raw, [4]); digging ~1000 kcal/h [10], with a pointed stick.")
# --- grass and bush without food ----------------------------------------
sp("grass_seeds", "Wild grasses (Aristida, Chloris, Sorghum): seeds",
   vegetative(4, [["03-01", 0], ["05-01", 1000], ["07-15", 1000], ["09-01", 200], ["11-01", 1000], ["12-31", 1000]], 40, drought=700), food(340, 10, 200), 0, GRASS, [0, 16],
   "Grass seeds are eaten only in famine [1]. Grain ~340 kcal/100 g (substitute); stripping wild grass seed by hand is slow: estimate 200 kcal/h.")
sp("acacia_commiphora", "Acacia-Commiphora bush (no food)",
   {"kind": "none"}, None, 30, {20: 1.0, 10: 0.8, 60: 0.2}, [0, 16],
   "The bushland of ecoregions AT1313/AT0711: Acacia, Commiphora, Boswellia (WWF). Shade, no food.")

plants = []
habitats = []
for s in S:
    p = {"id": s["id"], "name": s["name"], "growth": s["growth"],
         "placement": {"patch_spacing": 8, "patch_threshold": 1000, "density": 0}}
    if s["food"]: p["food"] = s["food"]
    if s["shade"]: p["shade"] = s["shade"]
    plants.append(p)
    habitats.append({"id": s["id"], "cover": {str(k): v for k, v in s["cover"].items()},
                     "water_dist": s["water"], "note": s["note"]})
json.dump({"plants": plants}, open(f"{out}/plants.json", "w"), ensure_ascii=False, indent=2)
json.dump({"format": "genesis.earth-habitats.v1", "species": habitats}, open(f"{out}/habitats.json", "w"), ensure_ascii=False, indent=2)
print(len(plants), "species")
