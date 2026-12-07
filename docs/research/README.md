# "Planet" research survey (stage 0)

In short. This is the result of stage 0 of the "Planet" milestone: eight files with numbers and datasets about the real Earth. The world's rules and data packs ("Earth" at ~1 km resolution and "East Africa") will later be built from them. There is no code here.

The rule of the survey: **every number has a source (a link or DOI), every dataset has a licence.** If a source was not found or did not open, there is no number: it says "not found". The project may be sold. So a dataset is suitable only if its licence permits commercial use. It is stated separately whether the data itself may be put inside the program, or only our own pack may be derived from it.

Verification dates. Researchers opened and read the sources on 14–15.11.2026. In each file every source carries a mark: "opened and checked", "abstract only", "via a secondary source" or "could not be opened". An independent check of the licences and of 24 numbers was made on 15.11.2026: no errors were found in the numbers, and 11 licence rows were corrected or supplemented. This README was compiled on 15.11.2026 from the eight files and the verification report. The author of this README did not open sources online: behind every number below is a file of the survey, and the source is named there.

Who this knowledge is for. Only for the world's rules and data packs. Nothing from the survey is told to the agents: what is edible, what heals, where it is dangerous, where north is and what a constellation is called, they learn by themselves.

This is not legal advice. Before a sale, the licence table must be shown to a lawyer.

## What is in the survey

| File | Topic | Sources opened / listed | Rows with numbers | The main point in one line |
|---|---|---|---|---|
| [01-relief-water.md](01-relief-water.md) | Relief, sea floor, rivers, lakes | 69 / 69 | 91 | The basis of the land is Copernicus DEM (30 and 90 m); in savannas it errs by about 2 m. Rivers and lakes come from HydroSHEDS and CC BY datasets. From GEBCO we take only the sea. For Turkana and the Omo there are level, depth, water chemistry, discharge (about 20 km³ a year) and the flood season. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | Climate, land cover, soils, rocks | 60 / 58 ¹ | 82 | Climate is CHELSA 2.1 (CC0). Daily weather is made with GWGEN formulas from monthly normals. At the start there are 320–380 mm of rain a year with a huge spread between years. Temperature falls with elevation by 5.8 °C per kilometre. The composition of the stone from which the Omo-Kibish tools were made is known. |
| [03-animals.md](03-animals.md) | Animals | 51 / 51 | 121 | Mammals come from PHYLACINE (CC0): at Omo Kibish, 62 species from 1 kg today and 75 "without humans". Densities are computed from scaling laws (Damuth; Fritz and Duncan; Hatton). There are numbers of attacks by lions, crocodiles, elephants, hippopotamuses and snakes. The IUCN and BirdLife maps and the FishBase database are closed. |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | Plants, food, medicinal substances | 35 / 37 | 137 | 38 wild edible species of the lower Omo. Food composition per 100 g. Hadza foraging rates for tubers, berries, honey and game. Two arrow poisons. The strength of evidence for honey on wounds, clay, salicin and fever. USDA FoodData Central, the Dr. Duke database and World Flora Online (CC0) may be put into the program. |
| [05-health.md](05-health.md) | Health | 71 / 71 | 117 | "Cards" for about 20 diseases of the Omo valley. The threshold for crowd diseases (measles persists only in a community of 250–500 thousand people or more). Maternal antibodies. Congenital conditions, with the formula for Down syndrome by maternal age. Limits of heat and cold. Forager mortality for checking the world. |
| [06-sky.md](06-sky.md) | The sky | 47 / 48 | 105 | The sky is computed by code: Astronomy Engine (MIT, accuracy ±1′) and ERFA (BSD). For checking there is the NASA catalogue: 11,898 solar eclipses. A finding: the annular eclipse of 2 July 2038 passes over the start area. Stars are a difficulty: the BSC5 catalogue has no licence, and ESA data is non-commercial. |
| [07-hazards.md](07-hazards.md) | Natural hazards | 35 / 38 | 77 | At the start the main hazards are drought, the Omo flood, fires and weak earthquakes (28 shocks of M ≥ 4.5 in 54 years within a 300 km circle). Tsunamis and cyclones do not reach the Omo. The Smithsonian volcano database, EM-DAT and the Dartmouth flood archive are closed for sale. |
| [08-people-start.md](08-people-start.md) | People and the starting site | 43 / 49 | 84 | Omo I is no younger than 233 ± 22 thousand years. The KHS excavation lies near the Omo River, about 2.5 km from it. Forager numbers for checking the world are collected: daily path, sleep, food acquisition, births and deaths. The part 3 audit is in range, except first births: in the world they come ~4.7 years later. |
| **Total** | | **411 / 421** | **814** | 104 licence rows (datasets and code libraries). |

All eight files have the same structure: which stage it is needed for; datasets and their licences; numbers for the world; how to turn them into world rules; disputed points and questions to the owner; what was not found; sources.

"Opened" is according to the topic researcher's report. "Listed" and "rows with numbers" were recounted from the files themselves on 15.11.2026. The same article may appear in two files: duplicates are not subtracted.

¹ In topic 2 the researcher counted opened pages, and one list entry sometimes has several.

"Opened" does not always mean "read in full". Some articles were read only from the abstract: 20 of 71 in topic 5, 11 each in topics 3 and 8, fewer in the others. In the files this is marked at each such source.

## Dataset licences

The table is taken from the independent check of 15.11.2026. It has 104 rows: datasets and code libraries for the sky (code has a licence too).

How to read it.

- **Commercial**: whether the dataset may be used in a program that is sold.
- **Inside the program**: whether the data itself or a part of it may be put in the distribution.
- **Attribution**: what must be written in the program. English strings are quoted verbatim.
- **Decision**: one of four:
  - **take**: may be put in the program, with attribution where required;
  - **take only for building our own pack**: we work with the dataset on the developer's machine: we derive our own numbers from it or check a calculation against it; the dataset itself is not put in the program;
  - **do not take**: the licence does not allow it. If the dataset is simply not needed, this is said in words;
  - **clarify**: there are no terms, or they have not been read; until there is an answer it is not put in the program.
- The link in the "Licence" column leads to the terms page.
- The sign † at a name: during the check of 15.11.2026 the terms page was not reopened. The row is based on the researcher's record of 14–15.11.2026.

| File | Dataset | What for | Licence (link to terms) | Commercial | Can it be shipped inside the program | Attribution | Decision |
|---|---|---|---|---|---|---|---|
| [01](01-relief-water.md) | Copernicus DEM GLO-30 | land elevation, ~30 m resolution (basis of the "East Africa" pack) | [own EU and ESA licence: «Licence for the use of the Copernicus WorldDEM-30» (not CC)](https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf) | yes | yes | «produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved» and a liability disclaimer | **take**: the basis of the land; art. 6(e) to be written into the user agreement |
| [01](01-relief-water.md) | Copernicus DEM GLO-90 † | land elevation, ~90 m resolution ("Earth" pack) | [the same licence (WorldDEM-90)](https://dataspace.copernicus.eu/sites/default/files/media/files/2025-06/copernicus_contributing_mission_data_access_v2_cop_dem_licenses.pdf) | yes | yes | the same, with «WorldDEM-90» | **take** |
| [01](01-relief-water.md) | NASADEM_HGT v001 | land elevation in 2000 (backup dataset, cross-check) | [CC0 under the general NASA policy](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | yes | yes | not required; a citation of the dataset is requested | **take**: backup dataset and cross-check |
| [01](01-relief-water.md) | SRTM v3 (SRTMGL1/GL3) | land elevation in 2000 (cross-check) | [CC0 under NASA policy; at USGS, «Public Domain»](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | yes | yes | not required; a citation of the dataset is requested | **take**: cross-check |
| [01](01-relief-water.md) | CGIAR-CSI SRTM v4.1 | SRTM with voids filled | [own (CIAT): commercial use and redistribution only with written permission](https://srtm.csi.cgiar.org/disclaimer/) | no | no | — | **do not take** |
| [01](01-relief-water.md) | ASTER GDEM v3 | land elevation (stereo imagery) | [public domain (statement by Japan Space Systems)](https://www.jspacesystems.or.jp/ersdac/GDEM/E/3.html) | yes | yes | «ASTER GDEM courtesy of METI and NASA» is requested | **do not take**: the licence allows it, but the dataset is not needed (accuracy worse than Copernicus) |
| [01](01-relief-water.md) | MERIT DEM | elevation without SRTM errors | [choice of CC BY-NC 4.0 or ODbL 1.0](https://global-hydrodynamics.github.io/MERIT_DEM) | only under ODbL (the pack would have to be opened) | no | Yamazaki et al. 2017 | **do not take**: unsuitable for a closed pack |
| [01](01-relief-water.md) | MERIT Hydro † | flow, river width | [the same dual licence](https://global-hydrodynamics.github.io/MERIT_Hydro) | only under ODbL | no | Yamazaki et al. 2019 | **do not take**: the same |
| [01](01-relief-water.md) | FABDEM | elevation without forest and buildings | [CC BY-NC-SA 4.0 (per the researcher's record); commercial use under a paid Fathom licence](https://www.fathom.global/insight/fabdem-download/) | no | no | — | **do not take**: paid only |
| [01](01-relief-water.md) | GEBCO Grid 2024/2025/2026 | sea floor, 15″ resolution (stage 8) | [public domain](https://www.gebco.net/data-products/gridded-bathymetry/terms-of-use) | yes | yes | name the GEBCO Compilation Group, the year and DOI of the release; no suggestion of endorsement; "not for navigation" | **take**: sea depths only; do not take the land |
| [01](01-relief-water.md) | NOAA ETOPO 2022 | land and sea floor on one grid | [CC0 1.0 (license field of the data.gov record)](https://catalog.data.gov/dataset/etopo-2022-15-arc-second-global-relief-model) | yes | unclear: the land is assembled partly from FABDEM | not required; DOI 10.25921/fd45-gt74 is requested | **take only for building our own pack**: only a cross-check of depths; do not take the land |
| [01](01-relief-water.md) | HydroSHEDS core (DEM, DIR, ACC) | flow from relief | [HydroSHEDS Version 1 License Agreement (own, WWF)](https://data.hydrosheds.org/file/technical-documentation/HydroSHEDS_TechDoc_v1_4.pdf) | yes | yes, but only inside our product, not as a separate file | text from Exhibit B: «…incorporates data from the HydroSHEDS version 1 database which is © World Wildlife Fund, Inc. (2006-2022)…» | **take only for building our own pack**: only our own derived numbers go into the pack; show to a lawyer |
| [01](01-relief-water.md) | HydroRIVERS v1.0 | rivers: length, order, discharge | [the same HydroSHEDS agreement](https://www.hydrosheds.org/products/hydrorivers) | yes | yes, with the same condition | text from Exhibit B and Lehner & Grill 2013 | **take only for building our own pack**: the same |
| [01](01-relief-water.md) | HydroBASINS † | river basins | [the same HydroSHEDS agreement](https://www.hydrosheds.org/products/hydrobasins) | yes | yes, with the same condition | text from Exhibit B | **take only for building our own pack**: the same |
| [01](01-relief-water.md) | HydroLAKES v1.0 | lakes: area, depth, volume | [CC BY 4.0](https://www.hydrosheds.org/products/hydrolakes) | yes | yes | Messager et al. 2016 and CC BY 4.0 | **take** |
| [01](01-relief-water.md) | GLWD v2 | lakes, rivers and wetlands (33 types) | [CC BY 4.0](https://www.hydrosheds.org/products/glwd) | yes | yes | Lehner et al. 2025 and CC BY 4.0 | **take** |
| [01](01-relief-water.md) | GRWL V01.01 | river width | [CC BY 4.0 (DataCite record)](https://api.datacite.org/dois/10.5281/zenodo.1297434) | yes | yes | Allen & Pavelsky 2018 and CC BY 4.0 | **take** |
| [01](01-relief-water.md) | OpenStreetMap (water) † | shores, rivers, springs, wells | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | yes | unclear: a derived database would have to be opened | «© OpenStreetMap contributors» | **do not take**: the water pack would have to be opened; see question 1 |
| [01](01-relief-water.md) | DAHITI (lake levels) | Turkana level since 1992 | [not stated](https://dahiti.dgfi.tum.de/en/29) | unclear | unclear | — | **clarify**: no terms; for now manual cross-check only |
| [02](02-climate-land-rocks.md) | CHELSA V2.1 climatologies | monthly climate normals, ~1 km | [CC0 1.0](https://www.chelsa-climate.org/datasets/chelsa_climatologies) | yes | yes | not required; Karger et al. 2021, doi:10.16904/envidat.228 is requested | **take** |
| [02](02-climate-land-rocks.md) | CHELSA-W5E5 v1.0 | daily weather series 1979–2016 | [CC0 1.0 (DataCite record)](https://api.datacite.org/dois/10.48364/ISIMIP.836809.3) | yes | yes | not required; doi:10.48364/ISIMIP.836809.3 is requested | **do not take**: the licence allows it, but the dataset is not needed (huge volume; daily weather is made by the generator) |
| [02](02-climate-land-rocks.md) | WorldClim 2.1 | monthly climate normals | [own: «Redistribution or commercial use is not allowed without prior permission»](https://worldclim.org/about.html) | no | no | — | **do not take**: CHELSA instead |
| [02](02-climate-land-rocks.md) | ERA5 / ERA5-Land (Copernicus CDS) | hourly weather since 1950 | [CC BY 4.0 (since 02.07.2025)](https://forum.ecmwf.int/t/cc-by-licence-to-replace-licence-to-use-copernicus-products-on-02-july-2025/13464) | yes | yes | per the dataset's References section; the string «Contains modified Copernicus Climate Change Service information [year]» was written from memory, not checked | **take**: backup source; not yet used in the rules |
| [02](02-climate-land-rocks.md) | TerraClimate | monthly series 1958–2024 (spread between years) | [CC0 per the Google Earth Engine catalogue; no licence on the authors' page](https://developers.google.com/earth-engine/datasets/catalog/IDAHO_EPSCOR_TERRACLIMATE) | yes | yes | not required; Abatzoglou et al. 2018 is requested | **take**: before shipping, take the licence string from the file metadata |
| [02](02-climate-land-rocks.md) | CHIRPS v2.0 | daily precipitation since 1981 (share of rainy days) | [public domain (waiver of rights)](https://www.chc.ucsb.edu/data/chirps) | yes | yes | not required; Funk et al. 2015 is requested | **take** |
| [02](02-climate-land-rocks.md) | Köppen-Geiger, Beck et al. 2023 | Köppen climate class | [CC BY 4.0 (figshare record)](https://www.gloh2o.org/koppen/) | yes | yes | Beck et al. 2023 and CC BY 4.0 | **take**: take the files from figshare (on the website the "license" link leads to CC BY-NC) |
| [02](02-climate-land-rocks.md) | Köppen-Geiger, Beck et al. 2018 | climate class (previous version) | [CC BY 4.0 (figshare record)](https://api.figshare.com/v2/articles/6396959) | yes | yes | Beck et al. 2018 and CC BY 4.0 | **do not take**: the licence allows it, but the dataset is not needed (we take the 2023 version) |
| [02](02-climate-land-rocks.md) | RESOLVE Ecoregions 2017 | ecoregions and biomes | [CC BY 4.0](https://ecoregions.appspot.com/) | yes | yes | Dinerstein et al. 2017; «Ecoregions 2017 © Resolve» | **take** |
| [02](02-climate-land-rocks.md) | ESA WorldCover 2021 v200 | land cover, 10 m | [CC BY 4.0 (DataCite record)](https://api.datacite.org/dois/10.5281/zenodo.7254221) | yes | yes | «© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium», written from memory, not checked | **take** |
| [02](02-climate-land-rocks.md) | MODIS MCD12Q1 v061 | land cover by year, 500 m | [CC0 under NASA policy](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | yes | yes | not required; a citation of the dataset is requested | **take** |
| [02](02-climate-land-rocks.md) | SoilGrids 2.0 | soils, 250 m | [CC BY 4.0](https://docs.isric.org/globaldata/soilgrids/) | yes | yes | Poggio et al. 2021; ISRIC and CC BY 4.0 | **take** |
| [02](02-climate-land-rocks.md) | HWSD v2.0 (FAO, IIASA) † | soils, ~1 km | [CC BY-NC-SA 3.0 (per a mirror of the FAO metadata)](https://data.moa.gov.et/dataset/harmonized-world-soil-database-hwsd-version-2-0) | no | no | — | **do not take**: SoilGrids instead |
| [02](02-climate-land-rocks.md) | GLiM v1.0, 0.5° raster (PANGAEA 788537) | surface rocks, coarse 0.5° grid | [CC BY 3.0](https://doi.pangaea.de/10.1594/PANGAEA.788537) | yes | yes | Hartmann & Moosdorf 2012, doi:10.1594/PANGAEA.788537 | **take**: only this coarse grid |
| [02](02-climate-land-rocks.md) | GLiM v1.0, full vector map (1,235,400 polygons) | surface rocks, detailed map | [not stated](https://www.geo.uni-hamburg.de/geologie/forschung/aquatische-geochemie/glim.html) | unclear | unclear | — | **clarify**: a letter to the authors; do not take until they answer (see question 5) |
| [02](02-climate-land-rocks.md) | USGS MRDS † | mineral deposits (stage 8) | [not on the page; general USGS policy is US public domain](https://mrdata.usgs.gov/mrds/) | unclear (probably yes) | unclear | «Credit: U.S. Geological Survey» | **clarify**: at stage 8, read the dataset metadata |
| [02](02-climate-land-rocks.md) | USGS World Petroleum Assessment 2000 † | oil and gas (stage 8) | [not on the page; general USGS policy](https://pubs.usgs.gov/dds/dds-060/ESpt2.html) | unclear (probably yes) | unclear | «Credit: U.S. Geological Survey» | **clarify**: the same |
| [02](02-climate-land-rocks.md) | USGS World Coal Quality Inventory † | coal (stage 8) | [not on the page](https://www.usgs.gov/centers/eersc/science/world-coal-quality-inventory) | unclear | unclear | «Credit: U.S. Geological Survey» | **clarify**: the same |
| [02](02-climate-land-rocks.md) | Macrostrat | geological maps and sections | [CC BY 4.0](https://web.production.svc.macrostrat.org/about) | yes | yes | name Macrostrat and the primary maps | **take** |
| [03](03-animals.md) | PHYLACINE 1.2.1 | mammal ranges "today" and "without humans", body mass, diet | [CC0 1.0](https://github.com/MegaPast2Future/PHYLACINE_1.2) | yes | yes | not required; Faurby et al. 2018 is requested | **take** |
| [03](03-animals.md) | IUCN Red List, range maps † | ranges of all assessed species | [non-commercial only; commercial use via the paid IBAT](https://nc.iucnredlist.org/redlist/content/attachment_files/Guidelines_for_Appropriate_Uses_of_IUCN_Red_List_Data_ver_4.pdf) | no | no | — | **do not take**: see question 4 |
| [03](03-animals.md) | BirdLife, bird range maps † | bird ranges | [own: commercial use and transfer prohibited](https://datazone.birdlife.org/info/dataterms) | no | no | — | **do not take**: see question 4 |
| [03](03-animals.md) | GARD 1.1 (reptile ranges) | reptile ranges | [CC0 1.0 (Dryad record)](https://api.datacite.org/dois/10.5061/dryad.83s7k) | yes | yes | not required; Roll et al. 2017 is requested | **take** |
| [03](03-animals.md) | AmphiBIO v1 | amphibian traits | [CC BY 4.0 (figshare record)](https://api.figshare.com/v2/articles/4644424) | yes | yes | Oliveira et al. 2017 and CC BY 4.0 | **take** |
| [03](03-animals.md) | PanTHERIA 1.0 | mammal traits: group, home range, reproduction | [no formal licence: «Copyright restrictions: None», but «free for scientific use»](https://esapubs.org/Archive/ecol/E090/184/metadata.htm) | yes | unclear | Jones et al. 2009 | **take only for building our own pack**: do not ship the file itself; the same traits are in COMBINE |
| [03](03-animals.md) | EltonTraits 1.0 | diet and activity of birds and mammals | [no formal licence: «Copyright restrictions: None. Proprietary restrictions: None.»](https://esapubs.org/archive/ecol/E095/178/metadata.php) | yes | yes | Wilman et al. 2014 | **take**: no formal licence; show to a lawyer |
| [03](03-animals.md) | COMBINE | compilation of mammal traits | [CC BY 4.0 (figshare record)](https://api.figshare.com/v2/articles/13028255) | yes | yes | Soria et al. 2021 and CC BY 4.0 | **take** |
| [03](03-animals.md) | AnAge (HAGR) | lifespan, maturity, mass | [CC BY 3.0](https://genomics.senescence.info/legal.html) | yes | yes | mention HAGR/AnAge | **take** |
| [03](03-animals.md) | Amniote Life-History Database | mass, clutch, lifespan of birds, mammals, reptiles | [no formal licence: «Copyright restrictions: None.»](https://esapubs.org/archive/ecol/E096/269/metadata.php) | yes | yes | Myhrvold et al. 2015 | **take**: no formal licence; show to a lawyer |
| [03](03-animals.md) | TetraDENSITY (v1 2018; v2.0 2024) | animal densities from surveys | [version 1: CC BY 4.0 (figshare record); version 2.0: not found](https://api.figshare.com/v2/articles/5371633) | yes for version 1 | yes for version 1 | Santini, Isaac, Ficetola 2018 and CC BY 4.0 | **take**: version 1 only; clarify version 2.0 |
| [03](03-animals.md) | FishBase † | fish: size, growth, diet | [CC BY-NC 4.0](https://fishbase.de/summary/citation.php) | no | no | — | **do not take**: fish are modelled as groups from articles; see question 4 |
| [03](03-animals.md) | GBIF, occurrence points (animals) | animal occurrence points | [each dataset has its own: CC0, CC BY or CC BY-NC](https://www.gbif.org/terms) | yes for CC0 and CC BY records | yes for CC0 and CC BY records | DOI of the GBIF download and the list of CC BY datasets | **take only for building our own pack**: only CC0 and CC BY records; we compute our own ranges |
| [03](03-animals.md) | Malaria Atlas Project, maps | maps of malaria and Anopheles mosquitoes | [CC BY 3.0 (maps)](https://malariaatlas.org/open-access-policy/) | yes | yes | a proper citation of the map and of the Malaria Atlas Project | **take**: maps only; there are no terms for the mosquito occurrence points |
| [03](03-animals.md) | FAO/PAAT, tsetse atlas (2024) | tsetse fly maps | [none on the atlas pages; under FAO rules, publications of 06.2018–12.2024 remain under the earlier «CC IGO 3.0» licence](https://openknowledge.fao.org/bitstreams/6e7af061-3928-4c55-99c5-6b5e4cb8e3f0/download) | unclear (probably no) | unclear | Cecchi et al. 2024, doi:10.4060/cd2022en | **clarify**: do not ship until the atlas PDF is checked |
| [04](04-plants-food-medicine.md) | USDA FoodData Central | food composition per 100 g | [CC0 1.0](https://fdc.nal.usda.gov/api-guide.html) | yes | yes | not required; «U.S. Department of Agriculture, Agricultural Research Service. FoodData Central, 2019. fdc.nal.usda.gov.» is requested | **take**: take the numbers from the USDA website when building |
| [04](04-plants-food-medicine.md) | Dr. Duke's Phytochemical and Ethnobotanical Databases | plant substances and their effects | [CC0 1.0 (license field of the data.gov record)](https://catalog.data.gov/dataset/dr-dukes-phytochemical-and-ethnobotanical-databases) | yes | yes | not required; doi:10.15482/USDA.ADC/1239279 | **take** |
| [04](04-plants-food-medicine.md) | World Flora Online Plant List (12.2024) † | scientific plant names | [CC0 1.0 (per the researcher's record)](https://zenodo.org/records/14538251) | yes | yes | doi:10.5281/zenodo.14538251 | **take** |
| [04](04-plants-food-medicine.md) | GBIF, occurrence points (plants) | plant occurrence points | [each dataset has its own: CC0, CC BY or CC BY-NC](https://www.gbif.org/terms) | yes for CC0 and CC BY records | yes for CC0 and CC BY records | DOI of the GBIF download and the list of CC BY datasets | **take only for building our own pack**: only CC0 and CC BY records |
| [04](04-plants-food-medicine.md) | TRY Plant Trait Database | plant traits | [open part: CC BY (version not named)](https://www.try-db.org/TryWeb/Data.php) | yes for the open part | yes for the open part | Kattge et al. 2020 and the primary datasets | **clarify**: read the terms of the specific release; not yet used in the rules |
| [04](04-plants-food-medicine.md) | FAO/INFOODS WAFCT 2019 | composition of African foods | [FAO terms: non-commercial only](https://fao.org/contact-us/terms/en/) | no | no | — | **do not take**: numbers are taken from USDA and articles; see question 4 |
| [04](04-plants-food-medicine.md) | Kenya Food Composition Tables 2018 † | composition of Kenyan foods | [the same FAO terms](https://fao.org/contact-us/terms/en/) | no | no | — | **do not take**: the same |
| [04](04-plants-food-medicine.md) | PROTA (PROTA4U, Pl@ntUse) † | descriptions of useful African plants | [CC BY-NC-SA 3.0 Netherlands (texts)](https://prota.prota4u.org/disclaimer.asp) | no | no | — | **do not take**: read only to find the primary article |
| [04](04-plants-food-medicine.md) | Useful Tropical Plants Database † | descriptions of tropical plants | [CC BY-NC-SA 3.0](https://tropical.theferns.info/) | no | no | — | **do not take**: the same |
| [05](05-health.md) | Malaria Atlas Project, rasters (malaria, HbS, G6PD) | maps of malaria, the HbS gene, G6PD deficiency | [CC BY 3.0](https://malariaatlas.org/open-access-policy/) | yes | yes | the source article of the map and the Malaria Atlas Project | **take**: clarify that the HbS and G6PD maps are under the same licence |
| [05](05-health.md) | Malaria Atlas Project, survey points | raw survey data | [not named: «There are no restrictions to access or use of the data»](https://malariaatlas.org/open-access-policy/) | unclear | unclear | the primary sources from the download | **do not take**: the data does not belong to MAP |
| [05](05-health.md) | GBD (IHME) † | mortality and diseases by country | [IHME Free-of-Charge Non-Commercial User Agreement](https://www.healthdata.org/node/822) | no | no | — | **do not take**: manual cross-check only |
| [05](05-health.md) | WHO GHO † | health indicators by country | [WHO terms: no commercial use and no transfer](https://www.who.int/about/policies/publishing/data-policy/terms-and-conditions) | no | no | — | **do not take**: manual cross-check only |
| [06](06-sky.md) | JPL DE440 / DE440s / DE441 | precise positions of the Sun, Moon, planets | [no licence; NAIF rules: «No fees or licensing are required»](https://naif.jpl.nasa.gov/naif/rules.html) | yes | yes, the file unchanged | not required; «Acknowledgement of the use of NASA's SPICE system is encouraged» | **take only for building our own pack**: checking calculations on the developer's machine; not put in the program |
| [06](06-sky.md) | VSOP87 | series for the planets | [no terms](https://raw.githubusercontent.com/ctdk/vsop87/master/vsop87.txt) | unclear | unclear | Bretagnon & Francou 1988 | **do not take**: no terms from the authors. Truncated series come with the Astronomy Engine code (MIT); show to a lawyer |
| [06](06-sky.md) | ELP-2000/82, ELP/MPP02 | series for the Moon | [authors' terms not found; the ready implementation ElpMpp02 is GPL-3.0](https://github.com/ytliu0/ElpMpp02) | unclear | unclear | — | **do not take**: GPL code must not go into a closed program; the Moon is computed by Astronomy Engine |
| [06](06-sky.md) | IERS finals2000A.all | Earth rotation (ΔT) | [IERS terms not found; a copy is in the astropy-iers-data package (BSD-3)](https://github.com/astropy/astropy-iers-data) | unclear | unclear | — | **take only for building our own pack**: our own small ΔT table |
| [06](06-sky.md) | Yale Bright Star Catalogue BSC5 | naked-eye stars | [neither a licence nor a copyright notice](https://www.physics.sfasu.edu/astroweb/courses/ast305/homework/ZZ-SFAStarChartExtras/BrightStarCatalog/ReadMe.txt) | unclear | unclear | Hoffleit & Warren 1991 | **clarify**: a letter to CDS; until an answer, do not include the star pack in a sold product (see question 5) |
| [06](06-sky.md) | HYG v4.4 | compiled star catalogue | [CC BY-SA 4.0](https://codeberg.org/astronexus/hyg) | unclear: contains Hipparcos data (non-commercial) | no | — | **do not take**: the share-alike condition and Hipparcos data inside |
| [06](06-sky.md) | Hipparcos, Tycho, Gaia DR3 (ESA) | precise star catalogues | [CC BY-NC 3.0 IGO](https://cosmos.esa.int/web/esdc/terms-and-conditions) | no | no | «Credit: ESA»; «Credit: ESA, Gaia DPAC» | **do not take**: only with written permission from ESA |
| [06](06-sky.md) | NASA Five Millennium Canon | eclipse catalogue (checking calculations) | [permission with attribution](https://eclipse.gsfc.nasa.gov/SEcat5/SEcatalog.html) | yes | yes | «Eclipse Predictions by Fred Espenak (NASA's GSFC)» | **take**: needed only for tests |
| [06](06-sky.md) | EclipseWise, path tables | eclipse paths by minute (checking) | [permission with attribution and a link](https://www.eclipsewise.com/solar/SEpath/2001-2100/SE2038Jul02Apath.html) | yes | yes | «Eclipse Predictions by Fred Espenak, EclipseWise.com» and a link to the page | **take**: only for tests |
| [06](06-sky.md) | IMO Working List (2027 calendar) | meteor showers | [no licence: «© International Meteor Organization, 2026»](https://imo.net/files/meteor-shower/cal2027.pdf) | unclear | unclear | IMO Meteor Shower Calendar 2027 | **take only for building our own pack**: our own table of numbers with a reference to IMO |
| [06](06-sky.md) | EOT20 (tides) | ocean tides (stage 8) | [CC BY 4.0 (DataCite record)](https://api.datacite.org/dois/10.17882/79489) | yes | yes | Hart-Davis et al. 2021, doi:10.17882/79489 and CC BY 4.0 | **take**: for stage 8 |
| [06](06-sky.md) | FES2014 / FES2022 (tides) † | ocean tides | [under the AVISO agreement (text not read)](https://www.aviso.altimetry.fr/en/data/products/auxiliary-products/global-tide-fes.html) | yes (according to the page) | unclear | — | **do not take**: the agreement was not read; we take EOT20 |
| [06](06-sky.md) | TPXO10 (tides) † | ocean tides | [© State of Oregon; under agreement](https://ftp.tugraz.at/pub/ITSG/oceanAndAtmosphericTides/models/TPXO10_OCN/00README.txt) | unclear | no | — | **do not take**: only under a contract with the university; we take EOT20 |
| [06](06-sky.md) | Astronomy Engine (code) | code: Sun, Moon, planets, eclipses (±1′) | [MIT](https://raw.githubusercontent.com/cosinekitty/astronomy/master/LICENSE) | yes | yes | MIT text, © 2019–2025 Don Cross | **take**: we port it to Rust ourselves |
| [06](06-sky.md) | IAU SOFA (code) | code: time scales, precession | [SOFA Software License](https://iausofa.org/terms-and-conditions) | yes | yes | rewritten code: without the «iau» and «sofa» prefixes, with a note that it is not from SOFA | **take**: if needed; ERFA is simpler |
| [06](06-sky.md) | ERFA (code) | code: the same as SOFA | [BSD-3-Clause](https://raw.githubusercontent.com/liberfa/erfa/master/LICENSE) | yes | yes | the licence text, © NumFOCUS | **take** |
| [06](06-sky.md) | Skyfield, jplephem (code) | code: precise calculation from JPL files | [MIT](https://raw.githubusercontent.com/skyfielders/python-skyfield/master/LICENSE) | yes | yes | MIT text, © Brandon Rhodes | **take only for building our own pack**: cross-check on the developer's machine |
| [06](06-sky.md) | astro (saurvs/astro-rust) | Rust code: Meeus formulas | [MIT](https://raw.githubusercontent.com/saurvs/astro-rust/master/LICENSE.md) | yes | yes | MIT text | **do not take**: the licence allows it, but the code is not needed (the project has been abandoned since 2019) |
| [06](06-sky.md) | vsop87 (Razican/vsop87-rs) | Rust code: VSOP87 series | [MIT or Apache-2.0](https://raw.githubusercontent.com/Razican/vsop87-rs/master/LICENSE-MIT) | yes | yes | the licence text | **take**: if needed |
| [06](06-sky.md) | anise, hifitime (nyx-space) | Rust code: reading JPL files, time scales | [MPL-2.0](https://raw.githubusercontent.com/nyx-space/anise/master/LICENSE) | yes | yes | MPL-2.0 text; changes to MPL files must be published | **take only for building our own pack**: reading JPL files during cross-checks |
| [06](06-sky.md) | sofars, erfars, rust-erfa | Rust code: SOFA and ERFA | [sofars: MIT and the SOFA terms; erfars (Apache-2.0) and rust-erfa (MPL-2.0): per the crate page, file not read](https://raw.githubusercontent.com/astro-xao/sofars/main/LICENSE) | yes | yes | the licence text | **clarify**: only sofars was checked |
| [06](06-sky.md) | Third-party Rust ports of Astronomy Engine | Rust code: other people's ports | [MIT](https://raw.githubusercontent.com/maxb2/astronomy-engine-bindings/main/LICENSE) | yes | unclear: the code was not read | MIT text | **do not take**: do not rely on them; we port it ourselves |
| [06](06-sky.md) | Meeus, «Astronomical Algorithms» † | formulas | [a copyrighted book](https://github.com/saurvs/astro-rust) | unclear | unclear | — | **take only for building our own pack**: our own code from the formulas; do not copy the text or listings |
| [07](07-hazards.md) | USGS ComCat | earthquake catalogue | [US public domain](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) | yes | yes | «Credit: U.S. Geological Survey» | **take** |
| [07](07-hazards.md) | ISC-GEM Catalogue v13.0 | reviewed catalogue of strong earthquakes | [CC BY-SA 3.0](https://isc.ac.uk/iscgem/download.php) | yes | yes, but a derived dataset stays under CC BY-SA | ISC-GEM, doi:10.31905/D808B825 and CC BY-SA 3.0 | **take only for building our own pack**: only fitting numbers; show to a lawyer |
| [07](07-hazards.md) | GEM Global Active Faults (GAF-DB) | lines of active faults | [CC BY-SA 4.0](https://github.com/GEMScienceTools/gem-global-active-faults) | yes | yes, but a derived dataset stays under CC BY-SA | Styron & Pagani 2020 and CC BY-SA 4.0 | **clarify**: proposed to ship as a separate open file with attribution; see question 1 |
| [07](07-hazards.md) | GEM SSA hazard model v2018.1.0 | seismic hazard model of Africa | [CC BY-NC-SA 4.0](https://globalquakemodel.org/product/sub-saharan-africa-hazard) | no | no | — | **do not take**: commercial use only under a separate contract |
| [07](07-hazards.md) | Smithsonian GVP, Volcanoes of the World | volcanoes and eruptions | [Smithsonian terms: «You may not use the Content for commercial purposes.»](https://volcano.si.edu/gvp_termsofuse.cfm) | no | no | — | **do not take**: volcanoes near the start are described from articles; see question 4 |
| [07](07-hazards.md) | NOAA NCEI/WDS Global Historical Tsunami Database | tsunamis (stage 8) | [not stated; data.gov: «No license information was provided»](https://catalog.data.gov/dataset/ncei-wds-global-historical-tsunami-database-2100-bc-to-present1) | unclear (probably yes) | unclear | doi:10.7289/V5PN93H7 | **clarify**: at stage 8, find the dataset's terms |
| [07](07-hazards.md) | IBTrACS v04r01 | cyclone tracks (stage 8) | [no formal licence: «full and open access»; on commercial use, WMO Resolution 40 (not read)](https://www.ncei.noaa.gov/products/international-best-track-archive) | unclear | unclear | Knapp et al. 2010; Gahtan et al. 2024, doi:10.25921/82ty-9e16 | **clarify**: at stage 8, read WMO Resolution 40 |
| [07](07-hazards.md) | EM-DAT | list of disasters by country | [own: commercial use only under a paid contract; derived databases prohibited](https://doc.emdat.be/docs/legal/terms-of-use/) | no | no | — | **do not take**: casualty numbers are taken from articles and reports |
| [07](07-hazards.md) | Dartmouth Flood Observatory, flood archive † | archive of large floods | [only «scholarly research and education»](https://floodobservatory.colorado.edu/Archives/index.html) | no | no | — | **do not take**: only research and education are allowed |
| [07](07-hazards.md) | MCD64A1 v061 (burned area) | burned area, 500 m | [CC0 under NASA policy](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | yes | yes | not required; a citation of the dataset is requested | **take** |
| [07](07-hazards.md) | GFED | burned area and emissions, 0.25° | [not named: «freely available and proper citation is sufficient»](https://globalfiredata.org/faq.html) | unclear | unclear | Chen et al. 2023 | **do not take**: the licence is not named, and the dataset is not needed (MCD64A1 is available) |
| [07](07-hazards.md) | LIS/OTD Lightning Climatology | lightning density | [CC0 under NASA policy](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | yes | yes | not required; a citation of the dataset is requested | **take** |
| [07](07-hazards.md) | SPEIbase | drought index | [ODbL 1.0](https://spei.csic.es/database.html) | yes | yes, but a modified database stays under ODbL | Vicente-Serrano et al. 2010 or Beguería et al. 2010, 2014 and ODbL | **take only for building our own pack**: only fitting numbers; show to a lawyer |
| [08](08-people-start.md) | Howell, Bushman Demography (DataFirst) † | !Kung demography: births, marriages, height, weight | [not named: «Public use files, available to all»](https://www.datafirst.uct.ac.za/dataportal/index.php/catalog/448) | unclear | unclear | — | **clarify**: for now only our own numbers from articles |
| [08](08-people-start.md) | D-PLACE: Binford 2001 | 339 forager groups: area, density, moves | [CC BY-NC 4.0](https://raw.githubusercontent.com/D-PLACE/dplace-dataset-binford/main/LICENSE) | no | no | — | **do not take**: read for reference only |

Totals over 104 rows: "take" 42, "take only for building our own pack" 15, "do not take" 34, "clarify" 13.

The conclusion in one line. For land, water, climate, soils, mammals, reptiles, food composition, malaria maps, earthquakes, burned area, lightning and sky computation there is data and code with the right to sell. Closed: volcanoes, birds, fish, African food tables and health compilations. Unresolved: stars, the full rock map and the tsetse fly map.

What follows from this.

- **Closed by licence.** CGIAR-CSI SRTM, FABDEM, WorldClim, HWSD, the IUCN and BirdLife maps, FishBase, the FAO tables (West Africa, Kenya), PROTA, Useful Tropical Plants, GBD, WHO GHO, the ESA catalogues (Hipparcos, Tycho, Gaia) and the HYG catalogue built on Hipparcos, the TPXO tide model (only under contract), the GEM hazard model for Africa, the Smithsonian volcano database, EM-DAT, the Dartmouth flood archive, the Binford dataset in D-PLACE.
- **Allowed, but "share alike".** ISC-GEM, GEM fault lines, SPEIbase, OpenStreetMap, MERIT. Selling is possible, but a derived dataset must stay open under the same licence. Question 1 is about this.
- **Allowed, but not needed.** ASTER GDEM, CHELSA-W5E5, the 2018 Köppen map, the `astro` crate.
- **A "Data sources" screen.** Almost all "take" datasets are CC BY or have their own licence with mandatory attribution. A program that is sold needs a screen with the authors and licences. It is proposed for stage 2 ([02](02-climate-land-rocks.md), question 7).
- **Two attributions were written from memory** and not checked: ERA5 and ESA WorldCover. Before shipping, take the exact text from the dataset pages.
- **22 rows were not reopened during the check** (sign †): Copernicus DEM GLO-90; MERIT Hydro; HydroBASINS; OpenStreetMap (water); HWSD v2.0 (FAO, IIASA); USGS MRDS; USGS World Petroleum Assessment 2000; USGS World Coal Quality Inventory; IUCN Red List, range maps; BirdLife, bird range maps; FishBase; World Flora Online Plant List (12.2024); Kenya Food Composition Tables 2018; PROTA (PROTA4U, Pl@ntUse); Useful Tropical Plants Database; GBD (IHME); WHO GHO; FES2014 / FES2022 (tides); TPXO10 (tides); Meeus, «Astronomical Algorithms»; Dartmouth Flood Observatory, flood archive; Howell, Bushman Demography (DataFirst). Four of them go into use: Copernicus GLO-90 (the licence text is the same as for the checked GLO-30), HydroBASINS (the HydroSHEDS agreement itself was checked), World Flora Online (Zenodo is closed to robots) and the formulas from Meeus's book. The remaining 18 we do not take or have postponed.

What to show a lawyer before a sale.

1. Copernicus DEM, article 6(e): those to whom we pass the data must be bound by the same obligations. This is a line in the user agreement ([01](01-relief-water.md)).
2. HydroSHEDS: the data may be kept only inside our product, and our agreement with the user must protect it no less than the original ([01](01-relief-water.md)).
3. GEBCO and ETOPO: the terms are free, but their land is assembled partly from datasets that prohibit commercial use. It is proposed to take only sea cells ([01](01-relief-water.md)).
4. "Share-alike" datasets: whether numbers can be derived from them without opening our own pack; whether the fault lines can be shipped as a separate open file next to the closed program ([07](07-hazards.md)).
5. Tables without a formal licence, where the authors wrote only "Copyright restrictions: None": PanTHERIA, EltonTraits, Amniote ([03](03-animals.md)).
6. The sky: VSOP87 series without the authors' terms inside the MIT-licensed Astronomy Engine code; our own table derived from JPL files; our own code from the formulas in Meeus's book ([06](06-sky.md)).

## What turned out to be inaccurate in the plan

The "Planet" plan itself is not in this branch. Its claims are taken from the stage 0 assignment and checked against the sources.

Confirmed without corrections: HydroLAKES is CC BY 4.0 ([01](01-relief-water.md)); RESOLVE Ecoregions 2017 and SoilGrids 2.0 are CC BY 4.0 ([02](02-climate-land-rocks.md)); the NASA catalogue has 11,898 solar eclipses for −1999…+3000; the ΔT error at −1000 is 636 s, which is 2.65° of longitude ([06](06-sky.md)).

### Licences

1. **Copernicus DEM.** The plan said: "free with attribution, the clause on commercial use still to be read". It has been read. The word "commercial" is not in the licence, but neither is a restriction of purpose: copying, distribution and modification are allowed free of charge and without time limit. Attribution and a liability disclaimer are mandatory. Endorsement by the EU and ESA must not be implied. Those to whom we pass the data must be bound by the same obligations. — [01](01-relief-water.md)
2. **SRTM.** "Public domain" is correct for the NASA and USGS versions. But the commonly used void-filled version, CGIAR-CSI SRTM v4.1, prohibits commercial use without written permission. — [01](01-relief-water.md)
3. **GEBCO and ETOPO 2022.** The terms are indeed free. But GEBCO's land is taken from SRTM15+, and its version 2.0 is built on CGIAR SRTM. ETOPO's land is assembled partly from FABDEM (CC BY-NC-SA). From both we take only the sea. GEBCO 2024 is no longer the latest: the 2025 and 2026 releases are out. — [01](01-relief-water.md)
4. **HydroRIVERS.** Confirmed, with a refinement: the files may be passed on only as part of our product, under an agreement no weaker than the original, with the WWF attribution. — [01](01-relief-water.md)
5. **CHELSA.** CC0 is confirmed for the 2.1 climatologies. The daily dataset CHELSA-W5E5 is also under CC0: this was found during the check, in the DataCite record. — [02](02-climate-land-rocks.md)
6. **WorldClim.** The prohibition is not total: "…not allowed without prior permission". Avoiding it is still right. — [02](02-climate-land-rocks.md)
7. **GLiM.** The plan said: "licence unknown". In fact only the coarse 0.5° grid on PANGAEA has CC BY 3.0. No licence was found for the full map (1,235,400 polygons). — [02](02-climate-land-rocks.md)
8. **Soils.** Besides SoilGrids there is a second well-known database, HWSD 2.0. It is under CC BY-NC-SA: do not take. — [02](02-climate-land-rocks.md)
9. **PHYLACINE.** CC0 is confirmed, the current version is 1.2.1. The grid is coarse, 96.5 km. It is a "species possible" mask, not a map. The "without humans" layer also includes long-extinct mammals: they must be filtered out. — [03](03-animals.md)
10. **IUCN.** "Probably prohibits commercial use" is confirmed: non-commercial only, commercial use via the paid IBAT. The same for BirdLife bird maps. Not in the plan: FishBase is CC BY-NC. — [03](03-animals.md)
11. **Stars.** HYG is under CC BY-SA 4.0, as in the plan. But the main obstacle is different: HYG is built on Hipparcos, and ESA distributes its archives under CC BY-NC 3.0 IGO. "Prefer BSC5" does not solve the matter: BSC5 has no licence at all. It has 9,110 records, of which 9,096 are stars. — [06](06-sky.md)
12. **Hazards.** Found during the check. The Smithsonian volcano database explicitly prohibits commercial use. So do EM-DAT and the Dartmouth flood archive. The GEM seismic hazard model for Africa is CC BY-NC-SA. ISC-GEM, GEM fault lines and SPEI are "share alike". — [07](07-hazards.md)

### Numbers and facts

13. **Temperature and elevation.** The plan had 6.5 °C per kilometre. In East Africa 5.8 ± 0.1 °C per kilometre has been measured. — [02](02-climate-land-rocks.md)
14. **Meteors.** Quadrantids 80 and Geminids 150 are confirmed. For the Perseids the IMO 2027 calendar gives 110, not ~100. The table was read from the PDF by a program: check it by eye before entering it into the pack. — [06](06-sky.md)
15. **Jebel Irhoud.** The date of ~300 thousand years is taken not from Hublin et al. 2017 (which describes the bones) but from Richter et al. 2017: 315 ± 34 thousand years. Both articles were read from the abstracts. — [08](08-people-start.md)
16. **Omo Kibish.** 233 ± 22 thousand years is confirmed. But this is only a lower bound on the age; there is no reliable upper bound. — [08](08-people-start.md), [01](01-relief-water.md)
17. **"Start at Lake Turkana".** The KHS excavation lies by the Omo River. When the layers with the find were accumulating, the delta and the northern end of the lake lay about 100 km further north than today. Today the excavation stands by the river, not by the lake: the start must be tied to the bank of the Omo. — [08](08-people-start.md)
18. **Crowd diseases (Wolfe, Dunavan, Diamond 2007).** Confirmed. The article names measles, rubella and whooping cough. Smallpox is not named in that sentence, and no threshold was found for it. — [05](05-health.md)
19. **WHO on congenital disorders.** Confirmed; WHO's exact words are "the most common severe". — [05](05-health.md)
20. **"CDC: natural immunity".** Not checked against the CDC. The reference is better replaced with the ones found: after tetanus there is no protection (WHO); with malaria it is incomplete and short-lived; maternal antibodies against measles last 3.78 months (the median in children of mothers who had the disease). — [05](05-health.md)
21. **A total eclipse at one point.** "Once in ~375 years" is confirmed as the average over the Earth (373 ± 7). At the latitude of the start it is rarer: once in ~430 years. — [06](06-sky.md)
22. **ΔT today.** The Espenak–Meeus formula used in Astronomy Engine already overestimates ΔT by 6.4 s. This is about 3 km in the position of an eclipse path. — [06](06-sky.md)
23. **Fires.** Almost all fires in Ethiopia are started by people. The rule "dry grass + lightning" will give far less burned area in a world where agents have no fire than today. — [07](07-hazards.md)
24. **Cyclones.** The band closed to hurricanes is about 500 km from the equator. Omo Kibish lies at ~600 km, at its very edge. There are no cyclones there above all because the ocean is about 1,000 km away. — [07](07-hazards.md)
25. **Ungulates and soils.** The common "on rich soils biomass is 20 times greater" (Fritz & Duncan 1994) is the ratio of the intercepts of the equations. At the actual rainfall of 300–800 mm, the difference by the same equations is 2.7–1.9 times. — [03](03-animals.md)
26. **Food at the Omo.** The inventory of wild edible plants of the lower Omo does not include the doum palm, ziziphus, baobab or cereal grains. Doum is confirmed for Turkana, baobab only for the Hadza. — [04](04-plants-food-medicine.md)
27. **Tubers.** The foraging rate of 1000–3500 kcal per hour rests on older estimates of nutritional value. New measurements are 2–2.5 times lower: 33 kcal per 100 g of raw tuber versus 85. — [04](04-plants-food-medicine.md)

### The current world and the part 3 audit

28. **Day length.** In the current world the day table is taken for 42° N: from 9 h 20 min to 15 h ([living-world.md](../living-world.md)). At the Omo the day is from 11 h 49 min to 12 h 26 min, civil twilight 21–23 minutes. — [06](06-sky.md)
29. **The part 3 audit.** In range: death before age one 24.4 % and before 15 years 41.3 %; the interval between births 2.8 years (2.8 for the Hadza too); maternal death 1.3 % of births; twins 1.3 %. One thing differs: first births in the world come at 24.4 years, among foragers at 19.7. — [08](08-people-start.md)

### Assumptions of the assignment that were not confirmed

All are from the health topic, [05](05-health.md).

- Scurvy comes not after "weeks" without vitamin C but after 2–3 months.
- The heat limit of 35 °C wet-bulb is a theoretical ceiling. In humans about 30.6 °C has been measured.
- The sickle-cell gene (HbS) is almost absent in the Horn of Africa; more than 9 % occurs at Lake Victoria. At the Omo the frequency is probably low; the number itself must be read from the map.
- Schistosomiasis: on the western shore of Turkana there is almost no transmission; there is no data for the Omo delta.
- "Albinism is common in East Africa" is not checked: there are only numbers for Africa as a whole.
- Consanguineous marriages: a mortality number exists only for children of first cousins; there are no numbers for closer unions.
- The Down syndrome curve is the work of Morris, Mutton, Alberman from 2002, not 2003.

### Discrepancies between files of the survey

The topic files were written separately. Here is where they say different things. They were not corrected in this run; this has to be decided when building the pack.

- **The Omo I point.** In [01](01-relief-water.md) (section 8) the IUGS point is named as the site of Omo I. According to [08](08-people-start.md), that point is given for the Kibish Formation as a whole, and the KHS excavation lies about 10 km further north. [08](08-people-start.md) is right.
- **The Omo flood calendar.** "July–November" in [01](01-relief-water.md), "July–October" and "July–November" in [07](07-hazards.md), "from March to September" in [08](08-people-start.md). The sources differ. It is proposed to take the discharge series from [01](01-relief-water.md).
- **Rainfall at Kibish.** 320–380 mm a year in [02](02-climate-land-rocks.md) and [08](08-people-start.md); 400–600 mm in [01](01-relief-water.md) and [04](04-plants-food-medicine.md). The sources differ; there are no measurements of our own at the point (see "Gaps").
- **Rainfall at Lodwar.** 220 mm a year according to FAO and 192 mm according to Avery & Tebbs 2018: different periods, both numbers in [02](02-climate-land-rocks.md).
- **The Omo's share of the inflow to Turkana.** "More than 80 %" and "90 %": [01](01-relief-water.md), [07](07-hazards.md).
- **Lightning deaths in Malawi.** 84 per million inhabitants per year in [05](05-health.md) and 5.5 in [07](07-hazards.md). The sources differ (two reports by the same author). Check before entering into the rules.
- **Daily energy expenditure of Hadza women.** 1939 ± 384 kcal in [04](04-plants-food-medicine.md) and 1877 ± 364 kcal in [08](08-people-start.md): a 2018 review and a 2012 article.
- **Verification date.** Files 01, 02, 04, 05, 08 say 14.11.2026; 06 and 07 say 15.11.2026; 03 has both days. These are the actual working days of the researchers. Corrections from the independent check are marked 15.11.2026.

## Questions to the owner

Twelve questions, the most important first. The topic files have more questions (7–8 each): here they are merged. For each there is the researchers' proposal and the reason.

### 1. Should we take data "with conditions"?

Some good datasets allow sale, but with a condition. The ISC-GEM earthquake catalogue, the GEM fault lines, the SPEI drought index, OpenStreetMap and MERIT require that everything made from them stays open under the same licence. The HydroSHEDS rivers may be kept only inside our product, not as a separate file. Three animal trait tables have no formal licence, only the authors' words "no restrictions".

- (a) Take only datasets without conditions: CC0, CC BY, public domain.
- (b) Take datasets with conditions only to derive our own numbers. Do not put them in the program. The exception is the fault lines: ship them as a separate open file with attribution.
- (c) Open part of our own pack under the same licences.

**Proposed: (b)**, and show the licence table to a lawyer once before a sale. Why: the clean datasets are enough for rivers, lakes and climate. There is no other world map of faults, and an open file with the lines reveals nothing of ours. — [01](01-relief-water.md), [03](03-animals.md), [07](07-hazards.md)

### 2. The Earth "as today", or the Earth without human traces?

The milestone was approved as the present-day Earth. But the world holds one small group, while today's data carries the traces of billions of people. The Gibe III dam stopped the Omo flood in 2015. Land cover maps show fields and towns. The fauna is depleted: at Omo Kibish there are 62 mammal species from 1 kg today; without humans there would be 75. Almost all fires in Ethiopia are started by people. Up to 99 % of human rabies cases come from dogs.

- (a) A wild Earth: relief, climate and calendar as today, but human traces removed. The Omo flood is natural. Natural cover instead of fields. Animals "without humans", but only species alive today. Fires only from lightning and lava, until the agents master fire themselves.
- (b) The Earth exactly as today: with the dam, fields and depleted fauna.
- (c) As (a), but also bring back long-extinct animals (the giant buffalo and others).

**Proposed: (a).** Why: without the flood there is nothing to live on by the river; the people who wiped out the rhinoceros and Grévy's zebra do not exist in this world; and long-extinct animals no longer belong to the present-day Earth. The cost: the savanna will be denser and bushier than in satellite images. — [01](01-relief-water.md), [02](02-climate-land-rocks.md), [03](03-animals.md), [05](05-health.md), [07](07-hazards.md)

### 3. How harsh should the world be?

Among real foragers about 43 % of children do not live to 15. A small group can be killed by a single flood or a single drought. The crocodile, the lion and snakes are genuinely dangerous.

- (a) As in life, without concessions.
- (b) Soften diseases and mortality 2–3 times.
- (c) As in life, but soften natural hazards in the first years.

**Proposed: (a).** Why: you asked for a literal model, and without real mortality neither fertility nor immunity will add up. Before launch, run several world seeds and look at how often the group perishes. Show it soberly in the interface. Set the danger of animals as the outcome of a single encounter (a crocodile at the water, a lion at night), not as "deaths per year". — [03](03-animals.md), [05](05-health.md), [07](07-hazards.md)

### 4. What to do with closed datasets?

Closed for sale: the Smithsonian volcano database, bird range maps (BirdLife, IUCN), fish (FishBase), the FAO African food composition tables, the GBD and WHO health compilations.

- (a) Do without: build our own tables from articles and open data.
- (b) Ask the owners for written permission (Smithsonian Institution, FAO).
- (c) Buy licences (IBAT for bird maps, a separate contract with IHME for health compilations).

**Proposed: (a) now, (b) for volcanoes before stage 8, (c) do not buy.** How exactly: describe the volcanoes around the start from articles (there are 30 of them in the rectangle 33–40° E, 0–9° N). At stages 2–4 keep only significant birds, by hand; by stage 8 build ranges from GBIF occurrence points (only CC0 and CC BY records). Model fish as groups from articles. Take food composition from USDA (CC0) and articles. For health, build our own tables from articles, and open GBD and WHO only for manual cross-checks. — [03](03-animals.md), [04](04-plants-food-medicine.md), [05](05-health.md), [07](07-hazards.md)

### 5. Where to get the stars?

You asked for the real starry sky. The BSC5 catalogue is exactly what the eye sees (9,096 stars), but it has no licence at all. HYG is built on Hipparcos data and requires everything made from it to be opened. ESA data (Hipparcos, Tycho, Gaia) is now "non-commercial".

- (a) BSC5 and a letter to CDS (Strasbourg) asking about the terms.
- (b) A letter to ESA for permission to use Hipparcos.
- (c) Check the NASA SKY2000 catalogue: its terms have not been looked at yet.

**Proposed: (a); (b) and (c) are fallbacks.** Until there is an answer, do not include the star pack in a sold product. The Sun, Moon, planets and eclipses do not depend on this: they are computed by MIT-licensed code. A similar letter is needed to the authors of the GLiM rock map ([02](02-climate-land-rocks.md)). — [06](06-sky.md)

### 6. Where and when does the first group start?

Place. The KHS excavation, where Omo I was found, lies by the Omo River, not by the lake.

- (a) The bank of the Omo nearest to the KHS excavation.
- (b) The excavation itself: about 2.5 km from the river.
- (c) The IUGS point: it is ~10 km further south and is given for the whole formation, not for the excavation.

Time. The environment is present-day, while the people are "as 233 thousand years ago"; it was wetter here then. Real eclipses can be tied to the place only within 2–3 thousand years of our days.

- (a) A present-day date and present-day climate; the preset description says plainly that the environment is present-day.
- (b) Later, make a separate "ancient" preset: with a wetter climate and an approximate sky, without real eclipses.

**Proposed: place (a), time (a).** Do not fit the start date to the annular eclipse of 2 July 2038: it will come by itself in the world's 11th–12th year and will serve as a check of the calculation. Take the rainfall norm from the last 20–30 years. Take the Turkana level as 364 m and the Omo discharge as 20 km³ a year. — [08](08-people-start.md), [06](06-sky.md), [02](02-climate-land-rocks.md), [07](07-hazards.md), [01](01-relief-water.md)

### 7. Where can "the greatest detail" be simplified?

You asked for a world in the greatest detail. In four places neither the machine nor the data can support it.

- Animals. Each animal individually across the whole map, or a number per ~1 km cell, with individual animals and herds only near people.
- Fish. All 47 species of Turkana, or groups: large predator, tilapias, catfish, small schooling fish.
- Birds. All species, or at stages 2–4 only significant ones: ostrich, guineafowl, bustards, waterbirds, scavengers.
- Food composition. 9 quantities (energy, water, protein, fat, carbohydrates, fibre, vitamin C, iron, calcium), or 30 or more.

**Proposed: simplify in all four:** a number per cell, fish groups, significant birds, 9 quantities (vitamin A later). Why: otherwise the world will not support even East Africa; there are no free maps of birds and fish; for the other substances there are no measurements for wild plants. — [03](03-animals.md), [04](04-plants-food-medicine.md)

### 8. Should the light scale change?

Now a night with a full Moon is 200 of 1000. In nature the Moon is about 500,000 times weaker than the Sun, and a quarter Moon gives about 9 % of the light of a full one.

- (a) Keep the current scale.
- (b) Move to lux and a logarithm; tie sight range to thresholds.

**Proposed: (b).** Why: otherwise twilight, a quarter Moon and a starlit night cannot be told apart. This will change the balance of night life, so your decision is needed. — [06](06-sky.md)

### 9. Which diseases to include, and when?

- Crowd diseases (measles, rubella, whooping cough). Do not include before stage 8; include "out of nowhere"; or include when the world's connected population exceeds a threshold of hundreds of thousands of people. **Proposed: the third:** this is scientifically honest, and the disease will appear by itself when the world becomes dense.
- Cholera. Include at once or postpone. **Proposed: postpone to stage 7–8;** at the start, giardiasis and amoebic dysentery.
- Schistosomiasis. Wherever there is water, or only in fresh standing water and slow rivers. **Proposed: the second;** treat alkaline Turkana as safe until there is new data.
- Rabies. There are no domestic dogs in the world. **Proposed: a risk much lower than today's,** marked "estimate": no numbers for wild carnivores were found.
- The sickle-cell gene in the first group. The East African average, or the value from the map at the starting point. **Proposed: the value from the map.**
- Congenital conditions (Down syndrome, albinism and others). **Proposed: show them neutrally,** as medical facts, with the scientific name.

— [05](05-health.md)

### 10. Generate events by rules, or replay real ones?

- Daily weather. A generator from monthly normals plus the real spread between years, or the real daily series of 1979–2016.
- Earthquakes, eruptions, floods. Rules only; rules, with catalogues for checking; or real events up to today, then rules.
- Global catastrophes. Everything at the real frequency; up to Tambora-scale eruptions (1–2 times per 1,000 years), with super-eruptions behind a switch; or switched off.
- Meteorites. Compute damage, or only light and sound.

**Proposed: a weather generator; rules, with catalogues for checking; super-eruptions behind a switch; from meteorites only light and sound.** Why: the world runs from the start date into a future nobody knows, and the agents' actions take it away from real history. The generator takes little space, and its licences are clean. Science estimates the consequences of a super-eruption from "almost nothing" to −19 degrees. — [02](02-climate-land-rocks.md), [06](06-sky.md), [07](07-hazards.md)

### 11. Should arrow poison and medicinal substances with weak evidence be introduced?

- Arrow poison (Adenium, Acokanthera). It exists in the region's nature and sharply changes hunting and hostility. **Proposed: introduce at stage 5.** Whether the agents discover it is up to them.
- Medicinal actions. Honey on wounds and fever are well proven; salicin and clay moderately; bitter plants and swallowing leaves are single observations; tannins are untested. **Proposed:** introduce honey, fever, clay and salicin; give leaves and bitter plants a small effect at stage 6; do not introduce tannins.
- Tubers. 33 or 85 kcal per 100 g. **Proposed:** composition by the new measurements, and the labour tuned so that an adult acquires about 1,000 kcal per hour; check in the world whether the group survives.
- Substitutes. For some fruits there are measurements only for related species. **Proposed: take them marked "substitute".**

— [04](04-plants-food-medicine.md)

### 12. What to do about late first births in the current world?

According to the part 3 audit, first births in the world come at 24.4 years. Among foragers, at 19.7.

- (a) First recompute the audit only over women born in the world: the mean may include founders, who are 16–35 at the start.
- (b) Lower the age at which conception begins straight away.

**Proposed: (a), then (b) if the difference remains.** At the same time add the age at last birth and the number of children per woman (6.1 among the Hadza) to the audit. Nothing else is proposed to change: the interval between births, maternal death and twins are in range. Do not set violence as a cause of death: it should arise from the agents' behaviour. — [08](08-people-start.md)

## Gaps

What is not in open data and how it will be closed. The method in the right column is taken from the topic file. Where the file does not name a method, there is a proposal of this survey: such places are marked with an asterisk *.

Three marks that will remain in the packs:

- **"reconstructed"**: this is not in the data; the world builds it by a rule from what exists and from the world seed. It is stored with a flag and a confidence level. It is not passed off as the real place.
- **"estimate"**: a number for which no source was found. It carries a separate flag.
- **"substitute"**: the measurement was made on a related species.

| What is missing | File | How we will close it |
|---|---|---|
| Cliffs and screes inside a 75 m cell: from elevations at 30 m resolution a cliff cannot be told from a steep slope | [01](01-relief-water.md) | A rule from slope, drop, rock and the world seed: **reconstructed** |
| Springs at Omo Kibish; the Kibish River in numbers | [01](01-relief-water.md), [08](08-people-start.md) | A seasonal river from the description; water under the dry bed at depth (pits up to 7–8 m): **reconstructed** |
| A depth map of Turkana | [01](01-relief-water.md) | Only the maximum and mean depth are known. Build the shape of the bottom by a rule: **reconstructed** * |
| Omo discharge by month and year; the length of the Omo from a primary source | [01](01-relief-water.md) | 12 monthly shares of the mean and a random spread between years: **reconstructed**. Compute the length ourselves from HydroRIVERS at stage 2 |
| Monthly climate normals at the Kibish point itself; the number of rainy days by month | [02](02-climate-land-rocks.md) | Not a data gap: the CHELSA storage did not open from the working environment. Read from CHELSA and CHIRPS at stage 2 |
| The nearest obsidian outcrops to Kibish; ochre | [02](02-climate-land-rocks.md) | For now the start has only the real pebbles of the gravels. Outcrops by rock type: **reconstructed**, after a separate search |
| Salt crusts, salt licks, clay by cell | [02](02-climate-land-rocks.md) | Known places plus a rule at drying water bodies and watering places: **reconstructed** |
| The full GLiM rock map (no licence found) | [02](02-climate-land-rocks.md) | A letter to the authors. Until the answer, only the coarse 0.5° grid. A possible substitute is the Macrostrat geological maps (CC BY 4.0) * |
| Free bird range maps; fish by species | [03](03-animals.md) | Birds: by hand for significant species; by stage 8, ranges from GBIF points and climate, **reconstructed**. Fish: in groups, from articles |
| Animal density in every cell | [03](03-animals.md) | Density laws (mass, rainfall, soil), fitted to TetraDENSITY version 1 surveys: **reconstructed** |
| Daily travel distance of animals in kilometres; flight distance (only for impala) | [03](03-animals.md) | Travel to be tuned during calibration. Flight: a reference of 55–70 m for a medium-sized antelope, for others **estimate** * |
| Tsetse fly and mosquito maps for the lower Omo | [03](03-animals.md), [05](05-health.md) | Risk maps from climate and water: **reconstructed**; check malaria against the Malaria Atlas Project maps |
| Composition of some wild fruits and tubers | [04](04-plants-food-medicine.md) | For Ziziphus, Ficus sycomorus, Moringa stenopetala, related species from USDA: **substitute**. For Balanites, Dobera, Nymphaea and wild cereal grains no measurements were found: keep looking, and until then also **substitute** * |
| Plant density per hectare and yield per tree | [04](04-plants-food-medicine.md) | A rule by terrain type: **reconstructed**; checked against Hadza foraging rates |
| Lethal doses of poisons; tannins against worms | [04](04-plants-food-medicine.md) | There is only the time to death from a poisoned arrow wound (30 minutes to 2 hours). Doses: **estimate** *. Do not introduce tannins until checked |
| Schistosomiasis in the Omo delta; mortality from untreated wound infection; rabies from wild carnivores | [05](05-health.md) | A rule by water type: **reconstructed**; numbers **estimate** |
| Gene frequencies (HbS, G6PD) at the Omo specifically | [05](05-health.md) | Read from the Malaria Atlas Project maps at stage 2 |
| Heat limits for children and the elderly; frostbite thresholds; a map of iodine deficiency | [05](05-health.md) | Heat for children and the elderly: **estimate**. Frostbite: **estimate** *. There is no data yet for an iodine map |
| A licence for the star catalogue | [06](06-sky.md) | A letter to CDS (question 5) |
| A list of eclipses at the Omo for 2026–2040 | [06](06-sky.md) | Compute with our own code and check against the NASA catalogue |
| Tides and seiches of Turkana; background meteors by month | [06](06-sky.md) | Do not model lake tides. Background meteors: **estimate** * |
| Lightning density at Turkana | [07](07-hazards.md) | Not a data gap: read from the LIS/OTD dataset at stage 2 |
| Parameters of the rift's seismic zones (the article is paid); attenuation of shaking with distance | [07](07-hazards.md) | The frequency of shocks is our own rough estimate from the USGS catalogue. Attenuation: **estimate** * |
| Frequency of eruptions of the middle magnitudes; a list of volcanoes of the whole planet | [07](07-hazards.md) | The frequency is our own estimate by the rule "each step is 6–7 times rarer". The list from articles or with permission (question 4) |
| Dust storms: frequency and wind threshold | [07](07-hazards.md) | Nothing to take it from yet: **estimate** |
| The home range of one group in km²; maternal death among foragers | [08](08-people-start.md) | Computed from Hadza density (100–125 km² per camp); the authors' estimate, not a measurement |
| Distance from the excavation to the Omo bank on the map | [08](08-people-start.md) | Measure when building the pack |

The full lists of "what was not found" are at the end of each file. Many sources did not open from the working environment (PubMed Central, Zenodo, FAO websites): this is also marked in the files.

## What comes next

Tasks not related to code: before stage 2, answer questions 1–7; send letters to CDS (stars) and to the GLiM authors (rock map); before a sale, show the licence table to a lawyer.

### Stage 1. Scale and a world that opens up

A 75 m cell, a one-minute tick, cells built on demand, distant areas "asleep".

| File | What is needed from it |
|---|---|
| [01-relief-water.md](01-relief-water.md) | How to build 75 m cells from a ~1 km cell and the world seed: elevation, slope, cliff, scree, water (sections 1–3 and the rules). Data volumes: why cells are built on demand. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | Daily weather from monthly normals (section E). Correction of temperature for elevation inside a 1 km cell (section D). How an "asleep" area catches up with the season. |
| [03-animals.md](03-animals.md) | Animals as a number per ~1 km cell; a herd "unfolds" when people approach (rules 6 and 7). |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | Time for foraging: a tuber is dug for hours, a berry patch is 4–6 km from camp, a load is 4–6 kg (section 4.4). |
| [05-health.md](05-health.md) | Where infection happens: standing water, the river bank, carrion, termite mounds. Durations of diseases in days with a one-minute tick. |
| [06-sky.md](06-sky.md) | Length of day and twilight at the latitude of the start (section 2). The world currently has a table for 42° N. |
| [07-hazards.md](07-hazards.md) | Flood, drought and fire must also be computable in a large step, for "asleep" areas. |
| [08-people-start.md](08-people-start.md) | A check of scale: a pace of 1.25 m/s is one cell per minute; daily path, time for food, rest and sleep (sections D and E). |

### Stage 2. The "East Africa" pack

| File | What is needed from it |
|---|---|
| [01-relief-water.md](01-relief-water.md) | Copernicus elevations (282 tiles, about 10.6 GB of raw data), rivers, basins, lakes, wetlands, river width. Turkana and the Omo: level, flood, salinity, delta, Kibish. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | CHELSA climate, Köppen class, ecoregion, land cover, soils, rocks. Checking the pack against the Lodwar table. The "Data sources" screen. |
| [03-animals.md](03-animals.md) | A list of species by ~1 km cell: the PHYLACINE mask and habitat suitability. Densities for the start area. |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | A table of species: edible part, season, composition per 100 g, processing, poison. Linking species to terrain type. |
| [05-health.md](05-health.md) | Risk maps on a ~1 km grid: malaria, tsetse fly, sandflies, snails. Gene frequencies for the starting point. |
| [07-hazards.md](07-hazards.md) | Fault lines and volcanoes near the start, the flood and fire season, the lightning map, the spread of rainfall between years. |
| [08-people-start.md](08-people-start.md) | The starting point on the Omo bank, permanent water, water under the dry bed of the Kibish. |

The ground pack format (tiles of 64 × 64 cell squares, named versioned layers, the pack hash in the world manifest) and the path of its data into the core are described in [`../pack-format.md`](../pack-format.md) (task #31): tasks #29, #30 and #32 add layers to it.

The pack must be built on a machine with open access to the data storage: some of it did not open from the researchers' working environment ([02](02-climate-land-rocks.md)). The file [06-sky.md](06-sky.md) will be needed in full at stage 3.
