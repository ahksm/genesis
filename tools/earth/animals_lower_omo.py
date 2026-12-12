# Makes packs/earth-lower-omo/animals.json: the animals of the lower Omo world
# (docs/design/animals-v1.md, step 1). Every terrestrial or freshwater mammal of
# 1 kg or more in fauna.json (PHYLACINE 1.2.1, CC0), plus the Nile crocodile by
# hand (PHYLACINE has only mammals). Traits that PHYLACINE does not give (feeding
# guild, need of water, habitat, activity, group size) are set by hand per
# species; the source of each is named in the species' `sources`.
#
#   python3 -I tools/earth/animals_lower_omo.py packs/earth-lower-omo/fauna.json packs/earth-lower-omo/animals.json
import json, re, sys

src, out = sys.argv[1], sys.argv[2]
fauna = json.load(open(src))

KINGDON = "Kingdon 2015, The Kingdon Field Guide to African Mammals, 2nd ed. (set by hand; to check per species)"
R3 = "docs/research/03-animals.md"

# binomial: (guild, water, habitat weights, elevation m [min, max], activity, group [typical, max], group source)
#   guild: grazer, browser, mixed, frugivore, omnivore, carnivore, insectivore
#   water: dependent (drinks daily), moderate, independent, riverine (lives by water), aquatic (in water)
#   habitat keys: grass, shrub, tree, bare, wet, rock (shares of the cell, see crates/genesis-pack/src/fauna.rs)
#   activity: day, night, dusk (crepuscular), any (cathemeral)
H = {
 "Loxodonta africana": ("mixed", "dependent", "grass .6 shrub 1 tree 1 wet .6", None, "any", [20, 50], R3 + " §1 (Omo 1965-67)"),
 "Hippopotamus amphibius": ("grazer", "aquatic", "grass 1 wet 1", None, "night", [10, 100], R3 + " §2 (PanTHERIA; groups to hundreds)"),
 "Diceros bicornis": ("browser", "dependent", "shrub 1 tree .6", None, "night", [1, 3], KINGDON),
 "Giraffa camelopardalis": ("browser", "moderate", "tree 1 shrub .8 grass .2", None, "any", [6, 11], R3 + " §1 (Omo 3-11)"),
 "Syncerus caffer": ("grazer", "dependent", "grass 1 wet .8 tree .5 shrub .4", None, "night", [20, 126], R3 + " §1 (Omo 20-126)"),
 "Tragelaphus oryx": ("mixed", "independent", "shrub 1 grass .6 tree .6", None, "day", [4, 180], R3 + " §1-2 (PanTHERIA 4; Omo herds to 180)"),
 "Equus grevyi": ("grazer", "moderate", "grass 1 shrub .7 bare .3", None, "any", [5, 20], KINGDON),
 "Hippotragus equinus": ("grazer", "dependent", "grass 1 tree .6", None, "any", [8, 15], KINGDON),
 "Tragelaphus strepsiceros": ("browser", "moderate", "tree 1 shrub 1 rock .5", None, "any", [5, 12], R3 + " §2 (PanTHERIA 12)"),
 "Kobus ellipsiprymnus": ("grazer", "riverine", "grass 1 wet 1 tree .4", None, "any", [8, 30], KINGDON),
 "Hylochoerus meinertzhageni": ("mixed", "dependent", "tree 1 wet .4", [1000, 3800], "night", [6, 20], KINGDON),
 "Equus quagga": ("grazer", "dependent", "grass 1 shrub .4", None, "any", [5, 375], R3 + " §1-2 (family ~5; Omo gatherings 200-375)"),
 "Alcelaphus buselaphus": ("grazer", "moderate", "grass 1 shrub .4", None, "day", [8, 30], KINGDON),
 "Oryx beisa": ("mixed", "independent", "grass .8 shrub .8 bare .6", None, "any", [10, 60], R3 + " §1 (to 40 PanTHERIA, 60 Omo)"),
 "Panthera leo": ("carnivore", "moderate", "grass 1 shrub 1 tree .6", None, "night", [6, 20], KINGDON),
 "Damaliscus lunatus": ("grazer", "dependent", "grass 1 wet .6", None, "day", [10, 250], R3 + " §1 (Omo herds to 250)"),
 "Potamochoerus larvatus": ("omnivore", "dependent", "tree 1 shrub .8 wet .6", None, "night", [6, 15], KINGDON),
 "Phacochoerus africanus": ("grazer", "moderate", "grass 1 shrub .5", None, "day", [4, 18], R3 + " §2 (Omo 2-18)"),
 "Tragelaphus imberbis": ("browser", "independent", "shrub 1 tree .5", None, "night", [3, 6], R3 + " §2 (PanTHERIA 3)"),
 "Kobus kob": ("grazer", "riverine", "grass 1 wet 1", None, "day", [15, 40], KINGDON),
 "Phacochoerus aethiopicus": ("grazer", "independent", "shrub 1 grass .6 bare .4", None, "day", [3, 10], KINGDON),
 "Crocuta crocuta": ("carnivore", "moderate", "grass 1 shrub 1 tree .5", None, "night", [4, 30], KINGDON),
 "Nanger granti": ("mixed", "independent", "grass 1 shrub .7 bare .5", None, "day", [10, 30], R3 + " §1 (Omo to 30)"),
 "Panthera pardus": ("carnivore", "independent", "tree 1 shrub 1 rock .8 grass .3", None, "night", [1, 1], R3 + " §2 (solitary)"),
 "Orycteropus afer": ("insectivore", "independent", "grass 1 shrub 1 tree .5", None, "night", [1, 1], KINGDON),
 "Acinonyx jubatus": ("carnivore", "independent", "grass 1 shrub .6", None, "day", [1, 4], KINGDON),
 "Redunca redunca": ("grazer", "riverine", "wet 1 grass .8", None, "dusk", [2, 6], KINGDON),
 "Tragelaphus scriptus": ("browser", "riverine", "tree 1 shrub .6 wet .6", None, "dusk", [1, 2], KINGDON),
 "Hyaena hyaena": ("carnivore", "independent", "shrub 1 grass .6 bare .6 rock .5", None, "night", [1, 3], KINGDON),
 "Litocranius walleri": ("browser", "independent", "shrub 1 bare .4", None, "day", [3, 8], KINGDON),
 "Redunca fulvorufula": ("grazer", "moderate", "rock 1 grass .6", None, "dusk", [4, 8], KINGDON),
 "Papio anubis": ("omnivore", "dependent", "tree 1 rock .8 shrub .6 grass .4", None, "day", [40, 80], R3 + " §1-2 (PanTHERIA 40-45; Omo 50)"),
 "Eudorcas albonotata": ("grazer", "moderate", "grass 1 wet .5", None, "day", [10, 50], KINGDON),
 "Lycaon pictus": ("carnivore", "independent", "grass 1 shrub 1 tree .4", None, "day", [8, 20], R3 + " §1 (Omo packs 7-9)"),
 "Sylvicapra grimmia": ("browser", "independent", "shrub 1 tree .6 grass .3", None, "dusk", [1, 1], KINGDON),
 "Aonyx capensis": ("carnivore", "aquatic", "wet 1", None, "dusk", [1, 3], KINGDON),
 "Ourebia ourebi": ("grazer", "moderate", "grass 1", None, "day", [2, 4], KINGDON),
 "Colobus guereza": ("browser", "independent", "tree 1", None, "day", [8, 15], KINGDON),
 "Hystrix cristata": ("mixed", "independent", "shrub 1 rock .8 grass .5 tree .5", None, "night", [1, 4], KINGDON),
 "Cephalophus harveyi": ("frugivore", "independent", "tree 1", [600, 3000], "day", [1, 1], KINGDON),
 "Caracal caracal": ("carnivore", "independent", "shrub 1 grass .6 rock .6 bare .4", None, "night", [1, 1], KINGDON),
 "Oreotragus oreotragus": ("browser", "independent", "rock 1", None, "day", [2, 4], KINGDON),
 "Civettictis civetta": ("omnivore", "moderate", "tree 1 shrub 1 wet .5", None, "night", [1, 1], KINGDON),
 "Leptailurus serval": ("carnivore", "riverine", "wet 1 grass .8", None, "dusk", [1, 1], KINGDON),
 "Caracal aurata": ("carnivore", "independent", "tree 1", [600, 3600], "night", [1, 1], KINGDON),
 "Canis aureus": ("carnivore", "independent", "grass 1 shrub .8 bare .5", None, "any", [2, 6], KINGDON),
 "Canis adustus": ("omnivore", "independent", "shrub 1 tree .8 wet .6", None, "night", [2, 4], KINGDON),
 "Canis simensis": ("carnivore", "moderate", "grass 1 rock .5", [3000, 4500], "day", [6, 13], KINGDON),
 "Proteles cristata": ("insectivore", "independent", "grass 1 shrub .8", None, "night", [1, 2], KINGDON),
 "Canis mesomelas": ("omnivore", "independent", "grass 1 shrub 1 bare .4", None, "any", [2, 6], R3 + " §2 (pairs)"),
 "Mellivora capensis": ("carnivore", "independent", "grass 1 shrub 1 tree 1 rock .6 bare .4", None, "any", [1, 2], KINGDON),
 "Erythrocebus patas": ("omnivore", "moderate", "grass 1 shrub .6", None, "day", [15, 40], KINGDON),
 "Madoqua guentheri": ("browser", "independent", "shrub 1 tree .3", None, "dusk", [2, 3], KINGDON),
 "Smutsia temminckii": ("insectivore", "independent", "shrub 1 grass .6 tree .6", None, "night", [1, 1], KINGDON),
 "Felis silvestris": ("carnivore", "independent", "shrub 1 grass .8", None, "night", [1, 1], KINGDON),
 "Cercopithecus neglectus": ("frugivore", "riverine", "tree 1 wet .6", None, "day", [4, 10], KINGDON),
 "Herpestes ichneumon": ("carnivore", "moderate", "wet 1 grass .6 shrub .6", None, "day", [1, 3], KINGDON),
 "Cercopithecus mitis": ("frugivore", "independent", "tree 1", [1000, 3300], "day", [10, 40], KINGDON),
 "Otocyon megalotis": ("insectivore", "independent", "grass 1 shrub .6 bare .4", None, "night", [3, 6], KINGDON),
 "Hydrictis maculicollis": ("carnivore", "aquatic", "wet 1", None, "day", [1, 5], KINGDON),
 "Chlorocebus aethiops": ("omnivore", "moderate", "tree 1 shrub .8 wet .6", None, "day", [15, 50], KINGDON),
 "Chlorocebus djamdjamensis": ("browser", "independent", "tree 1", [2400, 3500], "day", [10, 30], KINGDON),
 "Chlorocebus pygerythrus": ("omnivore", "moderate", "tree 1 wet .8 shrub .6", None, "day", [15, 40], KINGDON),
 "Ichneumia albicauda": ("insectivore", "independent", "grass 1 shrub .8", None, "night", [1, 1], KINGDON),
 "Atilax paludinosus": ("carnivore", "riverine", "wet 1", None, "dusk", [1, 1], KINGDON),
 "Lepus capensis": ("grazer", "independent", "grass 1 shrub .6 bare .6", None, "night", [1, 1], KINGDON),
 "Procavia capensis": ("mixed", "independent", "rock 1", None, "day", [10, 30], KINGDON),
 "Thryonomys gregorianus": ("grazer", "riverine", "wet 1 grass .6", None, "night", [1, 4], KINGDON),
 "Heterohyrax brucei": ("browser", "independent", "rock 1", None, "day", [10, 30], KINGDON),
 "Genetta maculata": ("carnivore", "independent", "tree 1 shrub .8", None, "night", [1, 1], KINGDON),
 "Lepus habessinicus": ("grazer", "independent", "grass 1 shrub .6", None, "night", [1, 1], KINGDON),
 "Mungos mungo": ("insectivore", "moderate", "shrub 1 grass .8 tree .6", None, "day", [10, 40], KINGDON),
 "Genetta genetta": ("carnivore", "independent", "shrub 1 tree .8 rock .5", None, "night", [1, 1], KINGDON),
 "Lepus victoriae": ("grazer", "independent", "grass 1 shrub .6", None, "night", [1, 1], KINGDON),
 "Ictonyx striatus": ("carnivore", "independent", "grass 1 shrub .8 bare .4", None, "night", [1, 1], KINGDON),
 "Cricetomys gambianus": ("omnivore", "independent", "tree 1 shrub .8", None, "night", [1, 1], KINGDON),
}

# Reproduction and longevity: PanTHERIA and AnAge as tabled in research 03 §2.
REPRO = {
 "Equus quagga": (371, 1, 385, 710, 40), "Syncerus caffer": (337, 1.1, 639, 1684, 29.5),
 "Loxodonta africana": (660, 1, 1825, 4978, 80), "Giraffa camelopardalis": (455, 1, 608, 1634, 36),
 "Hippopotamus amphibius": (235, 1, 697, 2030, 54.5), "Tragelaphus oryx": (271, 1, 337, 672, 25),
 "Tragelaphus strepsiceros": (221, 1, 365, 665, 23), "Damaliscus lunatus": (238, 1, None, 665, 18),
 "Panthera leo": (109, 2.75, 730, 988, 30), "Panthera pardus": (97, 2.1, 476, 811, 23),
 "Crocuta crocuta": (112, 1.9, 441, 790, 41), "Canis mesomelas": (62.5, 3.9, 274, 241, 14),
 "Lycaon pictus": (71, 8.1, 356, 817, 11), "Papio anubis": (179, 1, 753, None, 25),
}

# Preferred prey mass, kg: the range of prey a carnivore takes more often than
# it meets them (Jacobs' index > 0). Hayward & Kerley 2005 (lion), Hayward et
# al. 2006 (leopard, J. Zool. 270; cheetah, J. Zool. 270; African wild dog, J.
# Zool. 270), Hayward 2006 (spotted hyena, J. Zool. 270). The wild dog also
# prefers 120-140 kg (kudu, wildebeest); the smaller range is kept.
PREFERS = {
 "Panthera leo": ([190, 550], "Hayward & Kerley 2005"),
 "Panthera pardus": ([10, 40], "Hayward et al. 2006 (leopard)"),
 "Acinonyx jubatus": ([23, 56], "Hayward et al. 2006 (cheetah)"),
 "Lycaon pictus": ([16, 32], "Hayward et al. 2006 (African wild dog)"),
 "Crocuta crocuta": ([56, 182], "Hayward 2006 (spotted hyena)"),
}

# Daily activity from EltonTraits where research 03 §2 tables it (it overrides the hand value).
ACT_R3 = {"Equus quagga": "any", "Oryx beisa": "any", "Damaliscus lunatus": "day", "Tragelaphus strepsiceros": "any",
          "Tragelaphus imberbis": "night", "Syncerus caffer": "night", "Loxodonta africana": "any",
          "Giraffa camelopardalis": "night", "Hippopotamus amphibius": "night", "Tragelaphus oryx": "day",
          "Panthera leo": "night", "Panthera pardus": "night", "Crocuta crocuta": "night", "Canis mesomelas": "any",
          "Papio anubis": "day", "Acinonyx jubatus": "day", "Lycaon pictus": "day"}

# Survey densities to compare the model with (animals per km²), as research 03
# tables them: §2 medians over African TetraDENSITY estimates (mostly protected
# land), §1 counts in the Omo-Mago-Turkana area 1991-2002 (an already depleted
# fauna). Shown beside the model's numbers; not used to set them.
AFRICA = "research 03 §2: median of African estimates (TetraDENSITY)"
OMO = "research 03 §1: Omo-Mago-Turkana counts 1991-2002 (TetraDENSITY)"
SURVEYS = {
 "Equus quagga": [(6.3, AFRICA)], "Oryx beisa": [(0.08, AFRICA), (0.18, OMO)],
 "Damaliscus lunatus": [(0.33, AFRICA), (1.04, OMO)], "Tragelaphus strepsiceros": [(0.10, AFRICA)],
 "Tragelaphus imberbis": [(0.075, AFRICA), (0.31, OMO)], "Syncerus caffer": [(0.68, AFRICA), (0.25, OMO)],
 "Phacochoerus africanus": [(0.24, AFRICA)], "Loxodonta africana": [(0.17, AFRICA), (0.05, OMO)],
 "Giraffa camelopardalis": [(0.42, AFRICA)], "Hippopotamus amphibius": [(0.16, AFRICA)],
 "Tragelaphus oryx": [(0.13, AFRICA), (0.66, OMO)], "Panthera leo": [(0.108, AFRICA)],
 "Panthera pardus": [(0.049, AFRICA)], "Crocuta crocuta": [(0.18, AFRICA)],
 "Canis mesomelas": [(0.74, "research 03 §2: PanTHERIA")], "Papio anubis": [(1.7, AFRICA)],
 "Acinonyx jubatus": [(0.012, AFRICA)], "Lycaon pictus": [(0.016, AFRICA)],
 "Nanger granti": [(0.33, OMO)], "Litocranius walleri": [(0.17, OMO)], "Alcelaphus buselaphus": [(0.11, OMO)],
 "Madoqua guentheri": [(0.47, OMO)],
}


def ident(binomial):
    return re.sub(r"[^a-z]+", "_", binomial.lower()).strip("_")


def habitat(text):
    parts = text.split()
    return {parts[i]: float(parts[i + 1]) for i in range(0, len(parts), 2)}


species = []
for s in fauna["species"]:
    if not s["mass_g"] or s["mass_g"] < 1000 or s.get("aerial"):
        continue
    b = s["binomial"]
    if b not in H:
        sys.exit(f"no hand traits for {b}")
    guild, water, hab, elev, act, group, gsrc = H[b]
    srcs = {
        "mass, diet, range": "PHYLACINE 1.2.1 (Faurby et al. 2018; CC0)",
        "guild, water, habitat, elevation": KINGDON,
        "group": gsrc,
        "activity": (R3 + " §2 (EltonTraits)") if b in ACT_R3 else KINGDON,
    }
    a = {
        "id": ident(b), "name": s["name"], "binomial": b, "order": s["order"], "family": s["family"],
        "mass_kg": round(s["mass_g"] / 1000, 2),
        "diet": {"plant": s["diet_plant"], "vertebrate": s["diet_vertebrate"], "invertebrate": s["diet_invertebrate"]},
        "guild": guild, "water": water, "habitat": habitat(hab),
        "elevation_m": elev, "activity": ACT_R3.get(b, act), "group": group,
        "ranges": s["cells_present_natural"], "today": s["cells_current"],
    }
    if b in SURVEYS:
        a["surveys"] = [{"km2": v, "source": w} for v, w in SURVEYS[b]]
    if b in REPRO:
        g, n, ib, mat, life = REPRO[b]
        a["repro"] = {"gestation_d": g, "young": n, "interbirth_d": ib, "maturity_d": mat, "longevity_y": life}
        srcs["repro"] = R3 + " §2 (PanTHERIA; longevity AnAge)"
    if b in PREFERS:
        a["prefers_kg"], srcs["prefers_kg"] = PREFERS[b]
    a["sources"] = srcs
    species.append(a)

# Nile crocodile: not in PHYLACINE. About 14 000 in Lake Turkana in 1968 over
# 6 750 km² of lake (research 03 §1 and §3; secondary source), i.e. 2.07 per km²
# of water; the same density is used on the rivers (an estimate).
species.append({
    "id": "crocodylus_niloticus", "name": "Nile crocodile", "binomial": "Crocodylus niloticus",
    "order": "Crocodylia", "family": "Crocodylidae", "mass_kg": 94.0,
    "diet": {"plant": 0, "vertebrate": 100, "invertebrate": 0},
    "guild": "carnivore", "water": "aquatic", "habitat": {"wet": 1.0},
    "elevation_m": [0, 1400], "activity": "any", "group": [1, 20],
    "ranges": list(range(len(fauna["cells"]))), "today": list(range(len(fauna["cells"]))),
    "density_water_km2": 2.07,
    "repro": {"gestation_d": None, "young": 46.8, "interbirth_d": 365, "maturity_d": None, "longevity_y": 60},
    "sources": {
        "mass, clutch, longevity": R3 + " §3 (female 94 kg; 46.8 eggs; 56-64 years)",
        "density": R3 + " §1 (about 14 000 in Lake Turkana, 1968, over 6 750 km²; secondary); rivers: same density, estimate",
        "group, habitat": KINGDON.replace("Mammals", "Mammals; crocodile by hand"),
        "range": "whole region (by hand: the Omo and Lake Turkana)",
    },
})

doc = {
    "format": "genesis.earth-animals.v1",
    "about": "Animals of the lower Omo world (docs/design/animals-v1.md). Made by tools/earth/animals_lower_omo.py from fauna.json.",
    "capacity": {
        "rain_mm": 349,
        "rain_source": "climate lower_omo (packs/earth-lower-omo/climates.json: Lodwar and Lokitaung tables)",
        "soil": "medium",
        "law": "log10 Bt = 1.78 log10 P - 1.32 (kg/km² of large herbivores; Fritz & Duncan 1994, medium soils)",
        "a": 1.78, "b": 1.32,
        "soil_note": "One class for the whole region until a rock map is read (research 03 question 7).",
    },
    "cells": fauna["cells"],
    "species": species,
}
json.dump(doc, open(out, "w"), ensure_ascii=False, indent=1)
open(out, "a").write("\n")
print(f"{len(species)} species -> {out}")
