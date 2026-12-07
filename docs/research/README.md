# Свод исследований «Планеты» (этап 0)

Коротко. Это итог этапа 0 вехи «Планета»: восемь файлов с числами и наборами данных о настоящей Земле. Из них потом собираются правила мира и пакеты данных («Земля» с шагом ~1 км и «Восточная Африка»). Кода здесь нет.

Правило свода: **у каждого числа есть источник (ссылка или DOI), у каждого набора данных есть лицензия.** Если источник не нашёлся или не открылся, числа нет: стоит «не найдено». Проект может продаваться. Поэтому набор годится, только если лицензия разрешает коммерческое использование. Отдельно сказано, можно ли класть сами данные внутрь программы или можно только вывести из них свой пакет.

Даты сверки. Источники открывали и читали исследователи 14–15.11.2026. В каждом файле у каждого источника стоит пометка: «открыт и сверен», «только аннотация», «по вторичному источнику» или «не удалось открыть». Независимая сверка лицензий и 24 чисел сделана 15.11.2026: ошибок в числах не нашлось, в 11 строк лицензий внесены поправки или дополнения. Этот README собран 15.11.2026 из восьми файлов и отчёта сверки. Автор README источники в сети сам не открывал: за каждым числом ниже стоит файл свода, а источник назван в нём.

Для кого эти знания. Только для правил мира и пакетов данных. Агентам из свода ничего не сообщается: что съедобно, что лечит, где опасно, где север и как зовут созвездие, они узнают сами.

Это не юридическая консультация. Перед продажей таблицу лицензий нужно показать юристу.

## Что в своде

| Файл | Тема | Источников открыто / в списке | Строк с числами | Главное в одной строке |
|---|---|---|---|---|
| [01-relief-water.md](01-relief-water.md) | Рельеф, дно морей, реки, озёра | 69 / 69 | 91 | Основа суши — Copernicus DEM (30 и 90 м), в саваннах он ошибается примерно на 2 м. Реки и озёра — HydroSHEDS и наборы CC BY. Из GEBCO берём только море. По Туркане и Омо есть уровень, глубина, химия воды, сток (около 20 км³ в год) и сезон паводка. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | Климат, покров, почвы, породы | 60 / 58 ¹ | 82 | Климат — CHELSA 2.1 (CC0). Погода дня делается формулами GWGEN из месячных норм. У старта 320–380 мм дождя в год и огромный разброс по годам. Температура падает с высотой на 5,8 °C за километр. Известен состав камня, из которого сделаны орудия Омо-Кибиш. |
| [03-animals.md](03-animals.md) | Животные | 51 / 51 | 121 | Млекопитающие — PHYLACINE (CC0): у Омо Кибиш 62 вида от 1 кг сегодня и 75 «без человека». Плотности считаются по законам (Damuth; Fritz и Duncan; Hatton). Есть числа нападений львов, крокодилов, слонов, бегемотов и змей. Карты IUCN и BirdLife и база FishBase закрыты. |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | Растения, пища, лечебные вещества | 35 / 37 | 137 | 38 диких съедобных видов низовий Омо. Состав пищи на 100 г. Скорость добычи клубней, ягод, мёда и дичи у хадза. Два яда для стрел. Сила доказательств для мёда на ранах, глины, салицина и жара. В программу можно класть USDA FoodData Central, базу Dr. Duke и World Flora Online (CC0). |
| [05-health.md](05-health.md) | Здоровье | 71 / 71 | 117 | «Карточки» примерно 20 болезней долины Омо. Порог массовых болезней (корь держится только в общине от 250–500 тыс. человек). Антитела матери. Врождённые состояния, с формулой синдрома Дауна по возрасту матери. Пределы жары и холода. Смертность собирателей для проверки мира. |
| [06-sky.md](06-sky.md) | Небо | 47 / 48 | 105 | Небо считается кодом: Astronomy Engine (MIT, точность ±1′) и ERFA (BSD). Для проверки есть каталог NASA: 11 898 солнечных затмений. Находка: кольцеобразное затмение 2 июля 2038 г. проходит через район старта. Со звёздами трудность: у каталога BSC5 лицензии нет, данные ESA — без коммерции. |
| [07-hazards.md](07-hazards.md) | Стихии | 35 / 38 | 77 | У старта главные опасности — засуха, паводок Омо, пожары и слабые землетрясения (28 толчков M ≥ 4,5 за 54 года в круге 300 км). Цунами и циклоны до Омо не доходят. База вулканов Смитсоновского института, EM-DAT и архив паводков Дартмута для продажи закрыты. |
| [08-people-start.md](08-people-start.md) | Люди и место старта | 43 / 49 | 84 | Омо I не моложе 233 ± 22 тыс. лет. Раскоп KHS стоит у реки Омо, до неё около 2,5 км. Собраны числа собирателей для проверки мира: путь за день, сон, добыча еды, рождения и смерти. Аудит части 3 в норме, кроме первых родов: в мире они позже на ~4,7 года. |
| **Всего** | | **411 / 421** | **814** | 104 строки лицензий (наборы данных и библиотеки кода). |

Все восемь файлов устроены одинаково: для какого этапа это нужно; наборы данных и их лицензии; числа для мира; как перевести их в правила мира; спорное и вопросы к владельцу; чего не нашлось; источники.

«Открыто» — по отчёту исследователя темы. «В списке» и «строк с числами» пересчитаны по самим файлам 15.11.2026. Одна и та же статья может стоять в двух файлах: повторы не вычтены.

¹ В теме 2 исследователь считал открытые страницы, а в одной записи списка их бывает несколько.

«Открыт» не всегда значит «прочитан целиком». Часть статей прочитана только по аннотации: 20 из 71 в теме 5, по 11 в темах 3 и 8, меньше в остальных. В файлах это помечено у каждого такого источника.

## Лицензии наборов данных

Таблица взята из независимой сверки 15.11.2026. В ней 104 строки: наборы данных и библиотеки кода для неба (у кода тоже есть лицензия).

Как читать.

- **Коммерция** — можно ли пользоваться набором в продаваемой программе.
- **Внутри программы** — можно ли положить сами данные или их кусок в поставку.
- **Подпись** — что обязательно написать в программе. Английские строки приведены дословно.
- **Вывод** — одно из четырёх:
  - **берём** — можно класть в программу, с подписью, где она нужна;
  - **берём только для сборки своего пакета** — работаем с набором на машине разработчика: выводим из него свои числа или проверяем по нему расчёт; сам набор в программу не кладём;
  - **не берём** — лицензия не позволяет. Если набор просто не нужен, это сказано словами;
  - **уточнить** — условий нет или они не прочитаны; до ответа в программу не кладём.
- Ссылка в колонке «Лицензия» ведёт на страницу условий.
- Знак † у названия: при сверке 15.11.2026 страница условий не переоткрывалась. Строка стоит по записи исследователя от 14–15.11.2026.

| Файл | Набор | Для чего | Лицензия (ссылка на условия) | Коммерция | Можно ли поставлять внутри программы | Подпись | Вывод |
|---|---|---|---|---|---|---|---|
| [01](01-relief-water.md) | Copernicus DEM GLO-30 | высота суши, шаг ~30 м (основа пакета «Восточная Африка») | [своя лицензия ЕС и ЕКА: «Licence for the use of the Copernicus WorldDEM-30» (не CC)](https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf) | да | да | «produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved» и оговорка об ответственности | **берём**: основа суши; ст. 6(e) прописать в пользовательском соглашении |
| [01](01-relief-water.md) | Copernicus DEM GLO-90 † | высота суши, шаг ~90 м (пакет «Земля») | [та же лицензия (WorldDEM-90)](https://dataspace.copernicus.eu/sites/default/files/media/files/2025-06/copernicus_contributing_mission_data_access_v2_cop_dem_licenses.pdf) | да | да | то же, с «WorldDEM-90» | **берём** |
| [01](01-relief-water.md) | NASADEM_HGT v001 | высота суши 2000 г. (запасной набор, сверка) | [CC0 по общему правилу NASA](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | да | да | не обязательна; просят ссылку на набор | **берём**: запасной набор и сверка |
| [01](01-relief-water.md) | SRTM v3 (SRTMGL1/GL3) | высота суши 2000 г. (сверка) | [CC0 по правилу NASA; у USGS — «Public Domain»](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | да | да | не обязательна; просят ссылку на набор | **берём**: сверка |
| [01](01-relief-water.md) | CGIAR-CSI SRTM v4.1 | SRTM с закрытыми дырами | [своя (CIAT): коммерция и раздача только с письменного разрешения](https://srtm.csi.cgiar.org/disclaimer/) | нет | нет | — | **не берём** |
| [01](01-relief-water.md) | ASTER GDEM v3 | высота суши (стереосъёмка) | [общественное достояние (заявление Japan Space Systems)](https://www.jspacesystems.or.jp/ersdac/GDEM/E/3.html) | да | да | просят «ASTER GDEM courtesy of METI and NASA» | **не берём**: лицензия позволяет, но набор не нужен (точность хуже, чем у Copernicus) |
| [01](01-relief-water.md) | MERIT DEM | высота без ошибок SRTM | [на выбор: CC BY-NC 4.0 или ODbL 1.0](https://global-hydrodynamics.github.io/MERIT_DEM) | только по ODbL (пакет пришлось бы открыть) | нет | Yamazaki et al. 2017 | **не берём**: для закрытого пакета не годится |
| [01](01-relief-water.md) | MERIT Hydro † | сток, ширина рек | [та же двойная лицензия](https://global-hydrodynamics.github.io/MERIT_Hydro) | только по ODbL | нет | Yamazaki et al. 2019 | **не берём**: то же |
| [01](01-relief-water.md) | FABDEM | высота без леса и домов | [CC BY-NC-SA 4.0 (по записи исследователя); коммерция — платная лицензия Fathom](https://www.fathom.global/insight/fabdem-download/) | нет | нет | — | **не берём**: только платно |
| [01](01-relief-water.md) | GEBCO Grid 2024/2025/2026 | дно моря, шаг 15″ (этап 8) | [общественное достояние](https://www.gebco.net/data-products/gridded-bathymetry/terms-of-use) | да | да | назвать GEBCO Compilation Group, год и DOI выпуска; без намёка на одобрение; «не для навигации» | **берём**: только глубины моря; сушу не брать |
| [01](01-relief-water.md) | NOAA ETOPO 2022 | суша и дно одной сеткой | [CC0 1.0 (поле license записи data.gov)](https://catalog.data.gov/dataset/etopo-2022-15-arc-second-global-relief-model) | да | неясно: суша собрана в том числе из FABDEM | не обязательна; просят DOI 10.25921/fd45-gt74 | **берём только для сборки своего пакета**: только сверка глубин; сушу не брать |
| [01](01-relief-water.md) | HydroSHEDS core (DEM, DIR, ACC) | сток по рельефу | [HydroSHEDS Version 1 License Agreement (своя, WWF)](https://data.hydrosheds.org/file/technical-documentation/HydroSHEDS_TechDoc_v1_4.pdf) | да | да, но только внутри нашего продукта, не отдельным файлом | текст из Exhibit B: «…incorporates data from the HydroSHEDS version 1 database which is © World Wildlife Fund, Inc. (2006-2022)…» | **берём только для сборки своего пакета**: в пакет — только свои производные числа; показать юристу |
| [01](01-relief-water.md) | HydroRIVERS v1.0 | реки: длина, порядок, расход | [то же соглашение HydroSHEDS](https://www.hydrosheds.org/products/hydrorivers) | да | да, с тем же условием | текст из Exhibit B и Lehner & Grill 2013 | **берём только для сборки своего пакета**: то же |
| [01](01-relief-water.md) | HydroBASINS † | бассейны рек | [то же соглашение HydroSHEDS](https://www.hydrosheds.org/products/hydrobasins) | да | да, с тем же условием | текст из Exhibit B | **берём только для сборки своего пакета**: то же |
| [01](01-relief-water.md) | HydroLAKES v1.0 | озёра: площадь, глубина, объём | [CC BY 4.0](https://www.hydrosheds.org/products/hydrolakes) | да | да | Messager et al. 2016 и CC BY 4.0 | **берём** |
| [01](01-relief-water.md) | GLWD v2 | озёра, реки и болота (33 типа) | [CC BY 4.0](https://www.hydrosheds.org/products/glwd) | да | да | Lehner et al. 2025 и CC BY 4.0 | **берём** |
| [01](01-relief-water.md) | GRWL V01.01 | ширина рек | [CC BY 4.0 (запись DataCite)](https://api.datacite.org/dois/10.5281/zenodo.1297434) | да | да | Allen & Pavelsky 2018 и CC BY 4.0 | **берём** |
| [01](01-relief-water.md) | OpenStreetMap (вода) † | берега, реки, родники, колодцы | [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | да | неясно: производную базу пришлось бы открыть | «© OpenStreetMap contributors» | **не берём**: пакет воды пришлось бы открыть; см. вопрос 1 |
| [01](01-relief-water.md) | DAHITI (уровни озёр) | уровень Турканы с 1992 г. | [не указана](https://dahiti.dgfi.tum.de/en/29) | неясно | неясно | — | **уточнить**: условий нет; пока только ручная сверка |
| [02](02-climate-land-rocks.md) | CHELSA V2.1 climatologies | месячные нормы климата, ~1 км | [CC0 1.0](https://www.chelsa-climate.org/datasets/chelsa_climatologies) | да | да | не обязательна; просят Karger et al. 2021, doi:10.16904/envidat.228 | **берём** |
| [02](02-climate-land-rocks.md) | CHELSA-W5E5 v1.0 | дневные ряды погоды 1979–2016 | [CC0 1.0 (запись DataCite)](https://api.datacite.org/dois/10.48364/ISIMIP.836809.3) | да | да | не обязательна; просят doi:10.48364/ISIMIP.836809.3 | **не берём**: лицензия позволяет, но набор не нужен (объём огромен, погоду дня делает генератор) |
| [02](02-climate-land-rocks.md) | WorldClim 2.1 | месячные нормы климата | [своя: «Redistribution or commercial use is not allowed without prior permission»](https://worldclim.org/about.html) | нет | нет | — | **не берём**: вместо него CHELSA |
| [02](02-climate-land-rocks.md) | ERA5 / ERA5-Land (Copernicus CDS) | почасовая погода с 1950 г. | [CC BY 4.0 (с 02.07.2025)](https://forum.ecmwf.int/t/cc-by-licence-to-replace-licence-to-use-copernicus-products-on-02-july-2025/13464) | да | да | по разделу References набора; строка «Contains modified Copernicus Climate Change Service information [год]» записана по памяти, не сверена | **берём**: запасной источник; в правилах пока не используется |
| [02](02-climate-land-rocks.md) | TerraClimate | месячные ряды 1958–2024 (разброс по годам) | [CC0 по каталогу Google Earth Engine; на странице авторов лицензии нет](https://developers.google.com/earth-engine/datasets/catalog/IDAHO_EPSCOR_TERRACLIMATE) | да | да | не обязательна; просят Abatzoglou et al. 2018 | **берём**: перед поставкой взять строку лицензии из метаданных файлов |
| [02](02-climate-land-rocks.md) | CHIRPS v2.0 | дневные осадки с 1981 г. (доля дождливых дней) | [общественное достояние (отказ от прав)](https://www.chc.ucsb.edu/data/chirps) | да | да | не обязательна; просят Funk et al. 2015 | **берём** |
| [02](02-climate-land-rocks.md) | Köppen-Geiger, Beck et al. 2023 | класс климата по Кёппену | [CC BY 4.0 (запись figshare)](https://www.gloh2o.org/koppen/) | да | да | Beck et al. 2023 и CC BY 4.0 | **берём**: файлы брать с figshare (на сайте ссылка «license» ведёт на CC BY-NC) |
| [02](02-climate-land-rocks.md) | Köppen-Geiger, Beck et al. 2018 | класс климата (прежняя версия) | [CC BY 4.0 (запись figshare)](https://api.figshare.com/v2/articles/6396959) | да | да | Beck et al. 2018 и CC BY 4.0 | **не берём**: лицензия позволяет, но набор не нужен (берём версию 2023) |
| [02](02-climate-land-rocks.md) | RESOLVE Ecoregions 2017 | экорегионы и биомы | [CC BY 4.0](https://ecoregions.appspot.com/) | да | да | Dinerstein et al. 2017; «Ecoregions 2017 © Resolve» | **берём** |
| [02](02-climate-land-rocks.md) | ESA WorldCover 2021 v200 | покров земли, 10 м | [CC BY 4.0 (запись DataCite)](https://api.datacite.org/dois/10.5281/zenodo.7254221) | да | да | «© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium» — записана по памяти, не сверена | **берём** |
| [02](02-climate-land-rocks.md) | MODIS MCD12Q1 v061 | покров по годам, 500 м | [CC0 по правилу NASA](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | да | да | не обязательна; просят ссылку на набор | **берём** |
| [02](02-climate-land-rocks.md) | SoilGrids 2.0 | почвы, 250 м | [CC BY 4.0](https://docs.isric.org/globaldata/soilgrids/) | да | да | Poggio et al. 2021; ISRIC и CC BY 4.0 | **берём** |
| [02](02-climate-land-rocks.md) | HWSD v2.0 (FAO, IIASA) † | почвы, ~1 км | [CC BY-NC-SA 3.0 (по зеркалу метаданных FAO)](https://data.moa.gov.et/dataset/harmonized-world-soil-database-hwsd-version-2-0) | нет | нет | — | **не берём**: вместо него SoilGrids |
| [02](02-climate-land-rocks.md) | GLiM v1.0, растр 0,5° (PANGAEA 788537) | породы на поверхности, грубая сетка 0,5° | [CC BY 3.0](https://doi.pangaea.de/10.1594/PANGAEA.788537) | да | да | Hartmann & Moosdorf 2012, doi:10.1594/PANGAEA.788537 | **берём**: только эта грубая сетка |
| [02](02-climate-land-rocks.md) | GLiM v1.0, полная векторная карта (1 235 400 полигонов) | породы на поверхности, подробная карта | [не указана](https://www.geo.uni-hamburg.de/geologie/forschung/aquatische-geochemie/glim.html) | неясно | неясно | — | **уточнить**: письмо авторам; до ответа не брать (см. вопрос 5) |
| [02](02-climate-land-rocks.md) | USGS MRDS † | месторождения (этап 8) | [на странице нет; общая политика USGS — общественное достояние США](https://mrdata.usgs.gov/mrds/) | неясно (скорее да) | неясно | «Credit: U.S. Geological Survey» | **уточнить**: на этапе 8 прочитать метаданные набора |
| [02](02-climate-land-rocks.md) | USGS World Petroleum Assessment 2000 † | нефть и газ (этап 8) | [на странице нет; общая политика USGS](https://pubs.usgs.gov/dds/dds-060/ESpt2.html) | неясно (скорее да) | неясно | «Credit: U.S. Geological Survey» | **уточнить**: то же |
| [02](02-climate-land-rocks.md) | USGS World Coal Quality Inventory † | уголь (этап 8) | [на странице нет](https://www.usgs.gov/centers/eersc/science/world-coal-quality-inventory) | неясно | неясно | «Credit: U.S. Geological Survey» | **уточнить**: то же |
| [02](02-climate-land-rocks.md) | Macrostrat | геологические карты и разрезы | [CC BY 4.0](https://web.production.svc.macrostrat.org/about) | да | да | назвать Macrostrat и первичные карты | **берём** |
| [03](03-animals.md) | PHYLACINE 1.2.1 | ареалы млекопитающих «сегодня» и «без человека», масса, питание | [CC0 1.0](https://github.com/MegaPast2Future/PHYLACINE_1.2) | да | да | не обязательна; просят Faurby et al. 2018 | **берём** |
| [03](03-animals.md) | IUCN Red List, карты ареалов † | ареалы всех оценённых видов | [только некоммерческое; коммерция — через платный IBAT](https://nc.iucnredlist.org/redlist/content/attachment_files/Guidelines_for_Appropriate_Uses_of_IUCN_Red_List_Data_ver_4.pdf) | нет | нет | — | **не берём**: см. вопрос 4 |
| [03](03-animals.md) | BirdLife, карты ареалов птиц † | ареалы птиц | [своя: коммерция и передача запрещены](https://datazone.birdlife.org/info/dataterms) | нет | нет | — | **не берём**: см. вопрос 4 |
| [03](03-animals.md) | GARD 1.1 (ареалы рептилий) | ареалы рептилий | [CC0 1.0 (запись Dryad)](https://api.datacite.org/dois/10.5061/dryad.83s7k) | да | да | не обязательна; просят Roll et al. 2017 | **берём** |
| [03](03-animals.md) | AmphiBIO v1 | признаки амфибий | [CC BY 4.0 (запись figshare)](https://api.figshare.com/v2/articles/4644424) | да | да | Oliveira et al. 2017 и CC BY 4.0 | **берём** |
| [03](03-animals.md) | PanTHERIA 1.0 | признаки млекопитающих: группа, участок, размножение | [формальной нет: «Copyright restrictions: None», но «free for scientific use»](https://esapubs.org/Archive/ecol/E090/184/metadata.htm) | да | неясно | Jones et al. 2009 | **берём только для сборки своего пакета**: сам файл не класть; те же признаки есть в COMBINE |
| [03](03-animals.md) | EltonTraits 1.0 | питание и активность птиц и зверей | [формальной нет: «Copyright restrictions: None. Proprietary restrictions: None.»](https://esapubs.org/archive/ecol/E095/178/metadata.php) | да | да | Wilman et al. 2014 | **берём**: формальной лицензии нет; показать юристу |
| [03](03-animals.md) | COMBINE | сводка признаков млекопитающих | [CC BY 4.0 (запись figshare)](https://api.figshare.com/v2/articles/13028255) | да | да | Soria et al. 2021 и CC BY 4.0 | **берём** |
| [03](03-animals.md) | AnAge (HAGR) | срок жизни, зрелость, масса | [CC BY 3.0](https://genomics.senescence.info/legal.html) | да | да | упомянуть HAGR/AnAge | **берём** |
| [03](03-animals.md) | Amniote Life-History Database | масса, кладка, срок жизни птиц, зверей, рептилий | [формальной нет: «Copyright restrictions: None.»](https://esapubs.org/archive/ecol/E096/269/metadata.php) | да | да | Myhrvold et al. 2015 | **берём**: формальной лицензии нет; показать юристу |
| [03](03-animals.md) | TetraDENSITY (v1 2018; v2.0 2024) | плотности зверей по учётам | [версия 1 — CC BY 4.0 (запись figshare); версия 2.0 — не найдена](https://api.figshare.com/v2/articles/5371633) | да для версии 1 | да для версии 1 | Santini, Isaac, Ficetola 2018 и CC BY 4.0 | **берём**: только версию 1; версию 2.0 — уточнить |
| [03](03-animals.md) | FishBase † | рыбы: размер, рост, питание | [CC BY-NC 4.0](https://fishbase.de/summary/citation.php) | нет | нет | — | **не берём**: рыб ведём группами по статьям; см. вопрос 4 |
| [03](03-animals.md) | GBIF, точки находок (животные) | точки находок животных | [у каждого набора своя: CC0, CC BY или CC BY-NC](https://www.gbif.org/terms) | да для записей CC0 и CC BY | да для записей CC0 и CC BY | DOI выгрузки GBIF и список наборов CC BY | **берём только для сборки своего пакета**: только записи CC0 и CC BY; считаем свои ареалы |
| [03](03-animals.md) | Malaria Atlas Project, карты | карты малярии и комаров Anopheles | [CC BY 3.0 (карты)](https://malariaatlas.org/open-access-policy/) | да | да | правильная ссылка на карту и Malaria Atlas Project | **берём**: только карты; про точки находок комаров условий нет |
| [03](03-animals.md) | FAO/PAAT, атлас цеце (2024) | карты мухи цеце | [на страницах атласа нет; по правилам FAO издания 06.2018–12.2024 остаются под прежней лицензией «CC IGO 3.0»](https://openknowledge.fao.org/bitstreams/6e7af061-3928-4c55-99c5-6b5e4cb8e3f0/download) | неясно (скорее нет) | неясно | Cecchi et al. 2024, doi:10.4060/cd2022en | **уточнить**: до проверки PDF атласа не класть |
| [04](04-plants-food-medicine.md) | USDA FoodData Central | состав пищи на 100 г | [CC0 1.0](https://fdc.nal.usda.gov/api-guide.html) | да | да | не обязательна; просят «U.S. Department of Agriculture, Agricultural Research Service. FoodData Central, 2019. fdc.nal.usda.gov.» | **берём**: числа при сборке брать с сайта USDA |
| [04](04-plants-food-medicine.md) | Dr. Duke's Phytochemical and Ethnobotanical Databases | вещества растений и их действие | [CC0 1.0 (поле license записи data.gov)](https://catalog.data.gov/dataset/dr-dukes-phytochemical-and-ethnobotanical-databases) | да | да | не обязательна; doi:10.15482/USDA.ADC/1239279 | **берём** |
| [04](04-plants-food-medicine.md) | World Flora Online Plant List (12.2024) † | научные названия растений | [CC0 1.0 (по записи исследователя)](https://zenodo.org/records/14538251) | да | да | doi:10.5281/zenodo.14538251 | **берём** |
| [04](04-plants-food-medicine.md) | GBIF, точки находок (растения) | точки находок растений | [у каждого набора своя: CC0, CC BY или CC BY-NC](https://www.gbif.org/terms) | да для записей CC0 и CC BY | да для записей CC0 и CC BY | DOI выгрузки GBIF и список наборов CC BY | **берём только для сборки своего пакета**: только записи CC0 и CC BY |
| [04](04-plants-food-medicine.md) | TRY Plant Trait Database | признаки растений | [открытая часть — CC BY (версия не названа)](https://www.try-db.org/TryWeb/Data.php) | да для открытой части | да для открытой части | Kattge et al. 2020 и первичные наборы | **уточнить**: прочитать условия конкретной выдачи; в правилах пока не используется |
| [04](04-plants-food-medicine.md) | FAO/INFOODS WAFCT 2019 | состав африканских продуктов | [условия FAO: только некоммерческое](https://fao.org/contact-us/terms/en/) | нет | нет | — | **не берём**: числа берём из USDA и статей; см. вопрос 4 |
| [04](04-plants-food-medicine.md) | Kenya Food Composition Tables 2018 † | состав кенийских продуктов | [те же условия FAO](https://fao.org/contact-us/terms/en/) | нет | нет | — | **не берём**: то же |
| [04](04-plants-food-medicine.md) | PROTA (PROTA4U, Pl@ntUse) † | описания полезных растений Африки | [CC BY-NC-SA 3.0 Netherlands (тексты)](https://prota.prota4u.org/disclaimer.asp) | нет | нет | — | **не берём**: читаем, только чтобы найти первичную статью |
| [04](04-plants-food-medicine.md) | Useful Tropical Plants Database † | описания тропических растений | [CC BY-NC-SA 3.0](https://tropical.theferns.info/) | нет | нет | — | **не берём**: то же |
| [05](05-health.md) | Malaria Atlas Project, растры (малярия, HbS, G6PD) | карты малярии, гена HbS, нехватки G6PD | [CC BY 3.0](https://malariaatlas.org/open-access-policy/) | да | да | статья-источник карты и Malaria Atlas Project | **берём**: что карты HbS и G6PD под той же лицензией — уточнить |
| [05](05-health.md) | Malaria Atlas Project, точки обследований | сырые данные обследований | [не названа: «There are no restrictions to access or use of the data»](https://malariaatlas.org/open-access-policy/) | неясно | неясно | первичные источники из выгрузки | **не берём**: данные принадлежат не MAP |
| [05](05-health.md) | GBD (IHME) † | смертность и болезни по странам | [IHME Free-of-Charge Non-Commercial User Agreement](https://www.healthdata.org/node/822) | нет | нет | — | **не берём**: только ручная сверка |
| [05](05-health.md) | WHO GHO † | показатели здоровья по странам | [условия ВОЗ: без коммерции и без передачи](https://www.who.int/about/policies/publishing/data-policy/terms-and-conditions) | нет | нет | — | **не берём**: только ручная сверка |
| [06](06-sky.md) | JPL DE440 / DE440s / DE441 | точные положения Солнца, Луны, планет | [лицензии нет; правила NAIF: «No fees or licensing are required»](https://naif.jpl.nasa.gov/naif/rules.html) | да | да, файл без изменений | не обязательна; «Acknowledgement of the use of NASA's SPICE system is encouraged» | **берём только для сборки своего пакета**: проверка расчёта на машине разработчика; в программу не кладём |
| [06](06-sky.md) | VSOP87 | ряды для планет | [условий нет](https://raw.githubusercontent.com/ctdk/vsop87/master/vsop87.txt) | неясно | неясно | Bretagnon & Francou 1988 | **не берём**: условий авторов нет. Урезанные ряды приходят с кодом Astronomy Engine (MIT); показать юристу |
| [06](06-sky.md) | ELP-2000/82, ELP/MPP02 | ряды для Луны | [условия авторов не найдены; готовая реализация ElpMpp02 — GPL-3.0](https://github.com/ytliu0/ElpMpp02) | неясно | неясно | — | **не берём**: код GPL в закрытую программу не брать; Луну считает Astronomy Engine |
| [06](06-sky.md) | IERS finals2000A.all | вращение Земли (ΔT) | [условия IERS не найдены; копия лежит в пакете astropy-iers-data (BSD-3)](https://github.com/astropy/astropy-iers-data) | неясно | неясно | — | **берём только для сборки своего пакета**: своя малая таблица ΔT |
| [06](06-sky.md) | Yale Bright Star Catalogue BSC5 | звёзды, видимые глазом | [нет ни лицензии, ни знака авторского права](https://www.physics.sfasu.edu/astroweb/courses/ast305/homework/ZZ-SFAStarChartExtras/BrightStarCatalog/ReadMe.txt) | неясно | неясно | Hoffleit & Warren 1991 | **уточнить**: письмо в CDS; до ответа пакет звёзд в продажу не включать (см. вопрос 5) |
| [06](06-sky.md) | HYG v4.4 | сводный каталог звёзд | [CC BY-SA 4.0](https://codeberg.org/astronexus/hyg) | неясно: внутри данные Hipparcos (без коммерции) | нет | — | **не берём**: условие «на тех же условиях» и данные Hipparcos внутри |
| [06](06-sky.md) | Hipparcos, Tycho, Gaia DR3 (ESA) | точные каталоги звёзд | [CC BY-NC 3.0 IGO](https://cosmos.esa.int/web/esdc/terms-and-conditions) | нет | нет | «Credit: ESA»; «Credit: ESA, Gaia DPAC» | **не берём**: только с письменного разрешения ESA |
| [06](06-sky.md) | NASA Five Millennium Canon | каталог затмений (проверка расчёта) | [разрешение с подписью](https://eclipse.gsfc.nasa.gov/SEcat5/SEcatalog.html) | да | да | «Eclipse Predictions by Fred Espenak (NASA's GSFC)» | **берём**: нужен только для тестов |
| [06](06-sky.md) | EclipseWise, таблицы путей | пути затмений по минутам (проверка) | [разрешение с подписью и ссылкой](https://www.eclipsewise.com/solar/SEpath/2001-2100/SE2038Jul02Apath.html) | да | да | «Eclipse Predictions by Fred Espenak, EclipseWise.com» и ссылка на страницу | **берём**: только для тестов |
| [06](06-sky.md) | IMO Working List (календарь 2027) | метеорные потоки | [лицензии нет: «© International Meteor Organization, 2026»](https://imo.net/files/meteor-shower/cal2027.pdf) | неясно | неясно | IMO Meteor Shower Calendar 2027 | **берём только для сборки своего пакета**: своя таблица чисел со ссылкой на IMO |
| [06](06-sky.md) | EOT20 (приливы) | приливы океана (этап 8) | [CC BY 4.0 (запись DataCite)](https://api.datacite.org/dois/10.17882/79489) | да | да | Hart-Davis et al. 2021, doi:10.17882/79489 и CC BY 4.0 | **берём**: для этапа 8 |
| [06](06-sky.md) | FES2014 / FES2022 (приливы) † | приливы океана | [по соглашению AVISO (текст не прочитан)](https://www.aviso.altimetry.fr/en/data/products/auxiliary-products/global-tide-fes.html) | да (по словам страницы) | неясно | — | **не берём**: соглашение не прочитано; берём EOT20 |
| [06](06-sky.md) | TPXO10 (приливы) † | приливы океана | [© State of Oregon; по соглашению](https://ftp.tugraz.at/pub/ITSG/oceanAndAtmosphericTides/models/TPXO10_OCN/00README.txt) | неясно | нет | — | **не берём**: только по договору с университетом; берём EOT20 |
| [06](06-sky.md) | Astronomy Engine (код) | код: Солнце, Луна, планеты, затмения (±1′) | [MIT](https://raw.githubusercontent.com/cosinekitty/astronomy/master/LICENSE) | да | да | текст MIT, © 2019–2025 Don Cross | **берём**: переносим на Rust сами |
| [06](06-sky.md) | IAU SOFA (код) | код: шкалы времени, прецессия | [SOFA Software License](https://iausofa.org/terms-and-conditions) | да | да | переписанный код: без префиксов «iau» и «sofa», с пометкой, что он не от SOFA | **берём**: при надобности; проще ERFA |
| [06](06-sky.md) | ERFA (код) | код: то же, что SOFA | [BSD-3-Clause](https://raw.githubusercontent.com/liberfa/erfa/master/LICENSE) | да | да | текст лицензии, © NumFOCUS | **берём** |
| [06](06-sky.md) | Skyfield, jplephem (код) | код: точный расчёт по файлам JPL | [MIT](https://raw.githubusercontent.com/skyfielders/python-skyfield/master/LICENSE) | да | да | текст MIT, © Brandon Rhodes | **берём только для сборки своего пакета**: сверка на машине разработчика |
| [06](06-sky.md) | astro (saurvs/astro-rust) | код Rust: формулы Meeus | [MIT](https://raw.githubusercontent.com/saurvs/astro-rust/master/LICENSE.md) | да | да | текст MIT | **не берём**: лицензия позволяет, но код не нужен (проект заброшен с 2019 г.) |
| [06](06-sky.md) | vsop87 (Razican/vsop87-rs) | код Rust: ряды VSOP87 | [MIT или Apache-2.0](https://raw.githubusercontent.com/Razican/vsop87-rs/master/LICENSE-MIT) | да | да | текст лицензии | **берём**: при надобности |
| [06](06-sky.md) | anise, hifitime (nyx-space) | код Rust: чтение файлов JPL, шкалы времени | [MPL-2.0](https://raw.githubusercontent.com/nyx-space/anise/master/LICENSE) | да | да | текст MPL-2.0; правки в файлах MPL открывать | **берём только для сборки своего пакета**: чтение файлов JPL при сверке |
| [06](06-sky.md) | sofars, erfars, rust-erfa | код Rust: SOFA и ERFA | [sofars — MIT и условия SOFA; erfars (Apache-2.0) и rust-erfa (MPL-2.0) — по карточке, файл не читан](https://raw.githubusercontent.com/astro-xao/sofars/main/LICENSE) | да | да | текст лицензии | **уточнить**: сверен только sofars |
| [06](06-sky.md) | Сторонние Rust-переносы Astronomy Engine | код Rust: чужие переносы | [MIT](https://raw.githubusercontent.com/maxb2/astronomy-engine-bindings/main/LICENSE) | да | неясно: код не читан | текст MIT | **не берём**: не опираться; переносим сами |
| [06](06-sky.md) | Meeus, «Astronomical Algorithms» † | формулы | [книга под авторским правом](https://github.com/saurvs/astro-rust) | неясно | неясно | — | **берём только для сборки своего пакета**: свой код по формулам; текст и листинги не копировать |
| [07](07-hazards.md) | USGS ComCat | каталог землетрясений | [общественное достояние США](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) | да | да | «Credit: U.S. Geological Survey» | **берём** |
| [07](07-hazards.md) | ISC-GEM Catalogue v13.0 | выверенный каталог сильных землетрясений | [CC BY-SA 3.0](https://isc.ac.uk/iscgem/download.php) | да | да, но производный набор остаётся под CC BY-SA | ISC-GEM, doi:10.31905/D808B825 и CC BY-SA 3.0 | **берём только для сборки своего пакета**: только подгонка чисел; показать юристу |
| [07](07-hazards.md) | GEM Global Active Faults (GAF-DB) | линии активных разломов | [CC BY-SA 4.0](https://github.com/GEMScienceTools/gem-global-active-faults) | да | да, но производный набор остаётся под CC BY-SA | Styron & Pagani 2020 и CC BY-SA 4.0 | **уточнить**: предлагается положить отдельным открытым файлом с подписью; см. вопрос 1 |
| [07](07-hazards.md) | GEM SSA hazard model v2018.1.0 | модель сейсмической опасности Африки | [CC BY-NC-SA 4.0](https://globalquakemodel.org/product/sub-saharan-africa-hazard) | нет | нет | — | **не берём**: коммерция только по отдельному договору |
| [07](07-hazards.md) | Smithsonian GVP, Volcanoes of the World | вулканы и извержения | [условия Смитсоновского института: «You may not use the Content for commercial purposes.»](https://volcano.si.edu/gvp_termsofuse.cfm) | нет | нет | — | **не берём**: вулканы у старта описываем по статьям; см. вопрос 4 |
| [07](07-hazards.md) | NOAA NCEI/WDS Global Historical Tsunami Database | цунами (этап 8) | [не указана; data.gov: «No license information was provided»](https://catalog.data.gov/dataset/ncei-wds-global-historical-tsunami-database-2100-bc-to-present1) | неясно (скорее да) | неясно | doi:10.7289/V5PN93H7 | **уточнить**: на этапе 8 найти условия набора |
| [07](07-hazards.md) | IBTrACS v04r01 | пути циклонов (этап 8) | [формальной нет: «full and open access»; о коммерции — резолюция 40 ВМО (не прочитана)](https://www.ncei.noaa.gov/products/international-best-track-archive) | неясно | неясно | Knapp et al. 2010; Gahtan et al. 2024, doi:10.25921/82ty-9e16 | **уточнить**: на этапе 8 прочитать резолюцию 40 ВМО |
| [07](07-hazards.md) | EM-DAT | список бедствий по странам | [своя: коммерция только по платному договору; производные базы запрещены](https://doc.emdat.be/docs/legal/terms-of-use/) | нет | нет | — | **не берём**: числа жертв берём из статей и отчётов |
| [07](07-hazards.md) | Dartmouth Flood Observatory, архив паводков † | архив больших паводков | [только «scholarly research and education»](https://floodobservatory.colorado.edu/Archives/index.html) | нет | нет | — | **не берём**: разрешены только наука и обучение |
| [07](07-hazards.md) | MCD64A1 v061 (гари) | гари, 500 м | [CC0 по правилу NASA](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | да | да | не обязательна; просят ссылку на набор | **берём** |
| [07](07-hazards.md) | GFED | гари и выбросы, 0,25° | [не названа: «freely available and proper citation is sufficient»](https://globalfiredata.org/faq.html) | неясно | неясно | Chen et al. 2023 | **не берём**: лицензия не названа, и набор не нужен (есть MCD64A1) |
| [07](07-hazards.md) | LIS/OTD Lightning Climatology | плотность молний | [CC0 по правилу NASA](https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance) | да | да | не обязательна; просят ссылку на набор | **берём** |
| [07](07-hazards.md) | SPEIbase | индекс засухи | [ODbL 1.0](https://spei.csic.es/database.html) | да | да, но изменённая база остаётся под ODbL | Vicente-Serrano et al. 2010 или Beguería et al. 2010, 2014 и ODbL | **берём только для сборки своего пакета**: только подгонка чисел; показать юристу |
| [08](08-people-start.md) | Howell, Bushman Demography (DataFirst) † | демография !кунг: рождения, браки, рост, вес | [не названа: «Public use files, available to all»](https://www.datafirst.uct.ac.za/dataportal/index.php/catalog/448) | неясно | неясно | — | **уточнить**: пока только свои числа из статей |
| [08](08-people-start.md) | D-PLACE: Binford 2001 | 339 групп собирателей: площадь, плотность, переезды | [CC BY-NC 4.0](https://raw.githubusercontent.com/D-PLACE/dplace-dataset-binford/main/LICENSE) | нет | нет | — | **не берём**: только читать для справки |

Итог по 104 строкам: «берём» — 42, «берём только для сборки своего пакета» — 15, «не берём» — 34, «уточнить» — 13.

Вывод одной строкой. Для суши, воды, климата, почв, млекопитающих, рептилий, состава пищи, карт малярии, землетрясений, гарей, молний и расчёта неба есть данные и код с правом продажи. Закрыты вулканы, птицы, рыбы, африканские таблицы пищи и сводки здоровья. Не решены звёзды, полная карта пород и карта мухи цеце.

Что из этого следует.

- **Закрыто лицензией.** CGIAR-CSI SRTM, FABDEM, WorldClim, HWSD, карты IUCN и BirdLife, FishBase, таблицы FAO (Западная Африка, Кения), PROTA, Useful Tropical Plants, GBD, WHO GHO, каталоги ESA (Hipparcos, Tycho, Gaia) и построенный на Hipparcos каталог HYG, модель приливов TPXO (только по договору), модель опасности GEM для Африки, база вулканов Смитсоновского института, EM-DAT, архив паводков Дартмута, набор Binford в D-PLACE.
- **Разрешено, но «на тех же условиях».** ISC-GEM, линии разломов GEM, SPEIbase, OpenStreetMap, MERIT. Продавать можно, но производный набор обязан остаться открытым под той же лицензией. Об этом вопрос 1.
- **Разрешено, но не нужно.** ASTER GDEM, CHELSA-W5E5, карта Кёппена 2018 г., крейт `astro`.
- **Экран «Источники данных».** Почти все наборы «берём» — это CC BY или своя лицензия с обязательной подписью. В продаваемой программе нужен экран с авторами и лицензиями. Его предлагается сделать на этапе 2 ([02](02-climate-land-rocks.md), вопрос 7).
- **Две подписи записаны по памяти** и не сверены: ERA5 и ESA WorldCover. Перед поставкой взять точный текст со страниц наборов.
- **Не переоткрыты при сверке 22 строки** (знак †): Copernicus DEM GLO-90; MERIT Hydro; HydroBASINS; OpenStreetMap (вода); HWSD v2.0 (FAO, IIASA); USGS MRDS; USGS World Petroleum Assessment 2000; USGS World Coal Quality Inventory; IUCN Red List, карты ареалов; BirdLife, карты ареалов птиц; FishBase; World Flora Online Plant List (12.2024); Kenya Food Composition Tables 2018; PROTA (PROTA4U, Pl@ntUse); Useful Tropical Plants Database; GBD (IHME); WHO GHO; FES2014 / FES2022 (приливы); TPXO10 (приливы); Meeus, «Astronomical Algorithms»; Dartmouth Flood Observatory, архив паводков; Howell, Bushman Demography (DataFirst). В работу из них идут четыре: Copernicus GLO-90 (текст лицензии тот же, что у сверенного GLO-30), HydroBASINS (само соглашение HydroSHEDS сверено), World Flora Online (Zenodo закрыт от роботов) и формулы из книги Meeus. Остальные 18 мы не берём или отложили.

Что показать юристу до продажи.

1. Copernicus DEM, статья 6(e): тех, кому мы передаём данные, надо связать теми же обязанностями. Это строка в пользовательском соглашении ([01](01-relief-water.md)).
2. HydroSHEDS: данные можно держать только внутри нашего продукта, а наше соглашение с пользователем должно защищать их не слабее исходного ([01](01-relief-water.md)).
3. GEBCO и ETOPO: условия свободные, но их суша собрана в том числе из наборов с запретом коммерции. Предлагается брать только ячейки моря ([01](01-relief-water.md)).
4. Наборы «на тех же условиях»: можно ли вывести из них числа и не открывать свой пакет; можно ли положить линии разломов отдельным открытым файлом рядом с закрытой программой ([07](07-hazards.md)).
5. Таблицы без формальной лицензии, где авторы написали только «Copyright restrictions: None»: PanTHERIA, EltonTraits, Amniote ([03](03-animals.md)).
6. Небо: ряды VSOP87 без условий авторов внутри кода Astronomy Engine под MIT; своя таблица, выведенная из файлов JPL; свой код по формулам из книги Meeus ([06](06-sky.md)).

## Что в плане оказалось неточным

Самого плана «Планеты» в этой ветке нет. Его утверждения взяты из задания этапа 0 и проверены по источникам.

Подтвердилось без поправок: HydroLAKES — CC BY 4.0 ([01](01-relief-water.md)); RESOLVE Ecoregions 2017 и SoilGrids 2.0 — CC BY 4.0 ([02](02-climate-land-rocks.md)); каталог NASA — 11 898 солнечных затмений за −1999…+3000 гг.; ошибка ΔT на −1000 г. — 636 с, это 2,65° долготы ([06](06-sky.md)).

### Лицензии

1. **Copernicus DEM.** В плане: «бесплатно с подписью, пункт о коммерции ещё прочитать». Прочитано. Слова «commercial» в лицензии нет, но и ограничения цели нет: копировать, раздавать и изменять можно бесплатно и без срока. Обязательны подпись и оговорка об ответственности. Нельзя намекать на одобрение ЕС и ЕКА. Тех, кому мы передаём данные, надо связать теми же обязанностями. — [01](01-relief-water.md)
2. **SRTM.** «Общественное достояние» верно для версий NASA и USGS. Но ходовая версия с закрытыми дырами, CGIAR-CSI SRTM v4.1, запрещает коммерцию без письменного разрешения. — [01](01-relief-water.md)
3. **GEBCO и ETOPO 2022.** Условия и правда свободные. Но суша GEBCO взята из SRTM15+, а та в версии 2.0 построена на CGIAR SRTM. Суша ETOPO собрана в том числе из FABDEM (CC BY-NC-SA). Из обоих берём только море. GEBCO 2024 уже не последний: вышли выпуски 2025 и 2026 гг. — [01](01-relief-water.md)
4. **HydroRIVERS.** Подтверждено, с уточнением: файлы можно передавать только как часть нашего продукта, под соглашением не слабее исходного, с подписью WWF. — [01](01-relief-water.md)
5. **CHELSA.** CC0 подтверждён для климатологий 2.1. Дневной набор CHELSA-W5E5 тоже под CC0: это нашлось при сверке, в записи DataCite. — [02](02-climate-land-rocks.md)
6. **WorldClim.** Запрет не полный: «…not allowed without prior permission». Обходить его по-прежнему правильно. — [02](02-climate-land-rocks.md)
7. **GLiM.** В плане: «лицензия неизвестна». На деле CC BY 3.0 есть только у грубой сетки 0,5° на PANGAEA. У полной карты (1 235 400 полигонов) лицензия не найдена. — [02](02-climate-land-rocks.md)
8. **Почвы.** Кроме SoilGrids есть вторая известная база, HWSD 2.0. Она под CC BY-NC-SA: не брать. — [02](02-climate-land-rocks.md)
9. **PHYLACINE.** CC0 подтверждён, нынешняя версия 1.2.1. Сетка грубая, 96,5 км. Это маска «вид возможен», а не карта. Слой «без человека» включает и давно вымерших зверей: их надо отсеивать. — [03](03-animals.md)
10. **IUCN.** «Вероятно, запрещает коммерцию» — подтверждено: только некоммерческое, коммерция через платный IBAT. У карт птиц BirdLife так же. В плане не было: FishBase — CC BY-NC. — [03](03-animals.md)
11. **Звёзды.** HYG под CC BY-SA 4.0, как в плане. Но главное препятствие другое: HYG построен на Hipparcos, а ESA раздаёт свои архивы под CC BY-NC 3.0 IGO. «Предпочесть BSC5» дела не решает: у BSC5 нет никакой лицензии. В нём 9 110 записей, из них звёзд 9 096. — [06](06-sky.md)
12. **Стихии.** Найдено при проверке. База вулканов Смитсоновского института прямо запрещает коммерцию. EM-DAT и архив паводков Дартмута — тоже. Модель сейсмической опасности GEM для Африки — CC BY-NC-SA. ISC-GEM, линии разломов GEM и SPEI — «на тех же условиях». — [07](07-hazards.md)

### Числа и факты

13. **Температура и высота.** В плане 6,5 °C на километр. В Восточной Африке измерено 5,8 ± 0,1 °C на километр. — [02](02-climate-land-rocks.md)
14. **Метеоры.** Quadrantids 80 и Geminids 150 подтверждены. У Perseids в календаре IMO на 2027 г. стоит 110, а не ~100. Таблицу читала программа из PDF: перед вводом в пакет сверить глазами. — [06](06-sky.md)
15. **Джебель-Ирхуд.** Дата ~300 тыс. лет взята не из Hublin et al. 2017 (там описаны кости), а из Richter et al. 2017: 315 ± 34 тыс. лет. Обе статьи прочитаны по аннотациям. — [08](08-people-start.md)
16. **Омо Кибиш.** 233 ± 22 тыс. лет подтверждено. Но это только нижний предел возраста; надёжного верхнего предела нет. — [08](08-people-start.md), [01](01-relief-water.md)
17. **«Старт у озера Туркана».** Раскоп KHS стоит у реки Омо. Когда копились слои с находкой, дельта и северный край озера лежали примерно на 100 км севернее нынешних. Сегодня раскоп стоит у реки, а не у озера: старт надо привязывать к берегу Омо. — [08](08-people-start.md)
18. **Массовые болезни (Wolfe, Dunavan, Diamond 2007).** Подтверждено. Статья называет корь, краснуху и коклюш. Оспа в этой фразе не названа, порог для неё не найден. — [05](05-health.md)
19. **ВОЗ о врождённых нарушениях.** Подтверждено; точные слова ВОЗ — «самые частые тяжёлые». — [05](05-health.md)
20. **«CDC: естественный иммунитет».** По CDC не сверено. Ссылку лучше заменить на найденные: после столбняка защиты нет (ВОЗ); при малярии она неполная и нестойкая; антитела матери против кори держатся 3,78 месяца (медиана у детей переболевших матерей). — [05](05-health.md)
21. **Полное затмение в одной точке.** «Раз в ~375 лет» подтверждено как среднее по Земле (373 ± 7). На широте старта реже: раз в ~430 лет. — [06](06-sky.md)
22. **ΔT сегодня.** Формула Espenak–Meeus, которая стоит в Astronomy Engine, уже сейчас завышает ΔT на 6,4 с. Это около 3 км в положении полосы затмения. — [06](06-sky.md)
23. **Пожары.** Почти все пожары в Эфиопии зажигают люди. Правило «сухая трава + молния» даст в мире без огня у агентов гораздо меньше гарей, чем сегодня. — [07](07-hazards.md)
24. **Циклоны.** Запретная для ураганов полоса — около 500 км от экватора. Омо-Кибиш лежит в ~600 км, у самого её края. Циклонов там нет прежде всего потому, что до океана около 1 000 км. — [07](07-hazards.md)
25. **Копытные и почвы.** Расхожее «на богатых почвах биомасса в 20 раз больше» (Fritz & Duncan 1994) — это отношение свободных членов уравнений. При настоящих осадках 300–800 мм разница по тем же уравнениям в 2,7–1,9 раза. — [03](03-animals.md)
26. **Пища у Омо.** В описи диких съедобных растений низовий Омо нет пальмы дум, зизифуса, баобаба и зёрен злаков. Дум подтверждён для Турканы, баобаб — только для хадза. — [04](04-plants-food-medicine.md)
27. **Клубни.** Скорость добычи 1000–3500 ккал в час стоит на прежних оценках питательности. Новые замеры ниже в 2–2,5 раза: 33 ккал на 100 г сырого клубня против 85. — [04](04-plants-food-medicine.md)

### Нынешний мир и аудит части 3

28. **Длина дня.** В действующем мире таблица дня взята для 42° с. ш.: от 9 ч 20 мин до 15 ч ([living-world.md](../living-world.md)). У Омо день от 11 ч 49 мин до 12 ч 26 мин, гражданские сумерки 21–23 минуты. — [06](06-sky.md)
29. **Аудит части 3.** В норме: смерть до года 24,4 % и до 15 лет 41,3 %; интервал между родами 2,8 года (у хадза тоже 2,8); смерть матерей 1,3 % родов; близнецы 1,3 %. Расходится одно: первые роды в мире в 24,4 года, у собирателей в 19,7. — [08](08-people-start.md)

### Допущения задания, которые не подтвердились

Все — из темы здоровья, [05](05-health.md).

- Цинга приходит не через «недели» без витамина C, а через 2–3 месяца.
- Предел жары 35 °C по влажному термометру — теоретический потолок. На людях измерено около 30,6 °C.
- Серповидного гена (HbS) на Африканском Роге почти нет; больше 9 % — у озера Виктория. У Омо частота, вероятно, низкая; само число надо прочитать из карты.
- Шистосомоз: на западном берегу Турканы передачи почти нет; по дельте Омо данных нет.
- «Альбинизм част в Восточной Африке» — не сверено: есть только числа по Африке в целом.
- Браки родни: число смертности есть только для детей двоюродных; для более близких союзов чисел нет.
- Кривая синдрома Дауна — работа Morris, Mutton, Alberman 2002 года, а не 2003.

### Расхождения между файлами свода

Тематические файлы писались отдельно. Вот где они говорят разное. Править их в этом прогоне не стали; решать надо при сборке пакета.

- **Точка Омо I.** В [01](01-relief-water.md) (раздел 8) местом Омо I названа точка IUGS. По [08](08-people-start.md) эта точка дана для свиты Кибиш в целом, а раскоп KHS лежит примерно на 10 км севернее. Верно [08](08-people-start.md).
- **Календарь паводка Омо.** «Июль–ноябрь» в [01](01-relief-water.md), «июль–октябрь» и «июль–ноябрь» в [07](07-hazards.md), «с марта по сентябрь» в [08](08-people-start.md). Источники разные. Предлагается брать ряд расходов воды из [01](01-relief-water.md).
- **Дожди у Кибиша.** 320–380 мм в год в [02](02-climate-land-rocks.md) и [08](08-people-start.md); 400–600 мм в [01](01-relief-water.md) и [04](04-plants-food-medicine.md). Источники разные; своих замеров в точке нет (см. «Пробелы»).
- **Дожди в Лодваре.** 220 мм в год по FAO и 192 мм по Avery & Tebbs 2018: разные периоды, оба числа в [02](02-climate-land-rocks.md).
- **Доля Омо в притоке Турканы.** «Больше 80 %» и «90 %» — [01](01-relief-water.md), [07](07-hazards.md).
- **Гибель от молнии в Малави.** 84 на миллион жителей в год в [05](05-health.md) и 5,5 в [07](07-hazards.md). Источники разные (два доклада одного автора). Перед вводом в правила сверить.
- **Суточный расход энергии женщин хадза.** 1939 ± 384 ккал в [04](04-plants-food-medicine.md) и 1877 ± 364 ккал в [08](08-people-start.md): обзор 2018 г. и статья 2012 г.
- **Дата сверки.** В файлах 01, 02, 04, 05, 08 стоит 14.11.2026; в 06 и 07 — 15.11.2026; в 03 — оба дня. Это настоящие дни работы исследователей. Поправки независимой сверки помечены 15.11.2026.

## Вопросы к владельцу

Двенадцать вопросов, самые важные первыми. В тематических файлах вопросов больше (по 7–8 в каждом): здесь они слиты. На каждый есть предложение исследователей и причина.

### 1. Брать ли данные «с условиями»?

Часть хороших наборов разрешает продажу, но с условием. Каталог землетрясений ISC-GEM, линии разломов GEM, индекс засухи SPEI, OpenStreetMap и MERIT требуют: всё, что из них сделано, остаётся открытым под той же лицензией. Реки HydroSHEDS можно держать только внутри нашего продукта, не отдельным файлом. У трёх таблиц признаков животных формальной лицензии нет, есть только слова авторов «ограничений нет».

- (а) Брать только наборы без условий: CC0, CC BY, общественное достояние.
- (б) Наборы с условиями брать только для того, чтобы вывести свои числа. В программу их не класть. Исключение — линии разломов: положить отдельным открытым файлом с подписью.
- (в) Открыть часть своего пакета под теми же лицензиями.

**Предлагается (б)** и один раз показать таблицу лицензий юристу до продажи. Почему: рек, озёр и климата хватает из чистых наборов. Другой мировой карты разломов нет, а открытый файл с линиями ничего нашего не раскрывает. — [01](01-relief-water.md), [03](03-animals.md), [07](07-hazards.md)

### 2. Земля «как сегодня» или Земля без следов людей?

Веха утверждена как современная Земля. Но в мире живёт одна малая группа, а сегодняшние данные несут следы миллиардов людей. Плотина Гибе III остановила паводок Омо в 2015 г. На картах покрова стоят поля и города. Фауна обеднена: у Омо Кибиш сегодня 62 вида млекопитающих от 1 кг, без человека было бы 75. Почти все пожары в Эфиопии зажигают люди. До 99 % случаев бешенства у людей — от собак.

- (а) Дикая Земля: рельеф, климат и календарь нынешние, а следы людей убраны. Паводок Омо естественный. Вместо полей — природный покров. Звери — «без человека», но только ныне живущие виды. Пожары — только от молнии и лавы, пока агенты сами не освоят огонь.
- (б) Земля ровно как сегодня: с плотиной, полями и обеднённой фауной.
- (в) Как (а), но вернуть и давно вымерших зверей (гигантского буйвола и других).

**Предлагается (а).** Почему: без паводка у реки нечем жить; людей, которые выбили носорога и зебру Греви, в этом мире нет; а давно вымершие звери к современной Земле уже не относятся. Цена: саванна будет гуще и кустистее, чем на снимках. — [01](01-relief-water.md), [02](02-climate-land-rocks.md), [03](03-animals.md), [05](05-health.md), [07](07-hazards.md)

### 3. Насколько суровым делать мир?

У настоящих собирателей до 15 лет не доживает около 43 % детей. Малую группу может убить один паводок или одна засуха. Крокодил, лев и змеи опасны по-настоящему.

- (а) Как в жизни, без поблажек.
- (б) Смягчить болезни и смертность в 2–3 раза.
- (в) Как в жизни, но смягчить стихии на первые годы.

**Предлагается (а).** Почему: вы просили буквальную модель, и без настоящей смертности не сойдутся ни рождаемость, ни иммунитет. Перед запуском прогонять несколько зёрен мира и смотреть, как часто группа гибнет. В интерфейсе показывать сдержанно. Опасность зверей задавать как исход одной встречи (крокодил у воды, лев ночью), а не как «смертей в год». — [03](03-animals.md), [05](05-health.md), [07](07-hazards.md)

### 4. Что делать с закрытыми наборами?

Для продажи закрыты: база вулканов Смитсоновского института, карты ареалов птиц (BirdLife, IUCN), рыбы (FishBase), африканские таблицы состава пищи FAO, сводки здоровья GBD и ВОЗ.

- (а) Обойтись: собрать свои таблицы по статьям и открытым данным.
- (б) Просить письменное разрешение у владельцев (Смитсоновский институт, FAO).
- (в) Покупать лицензии (IBAT для карт птиц, отдельный договор с IHME для сводок здоровья).

**Предлагается (а) сейчас, (б) для вулканов до этапа 8, (в) не покупать.** Как именно: вулканы вокруг старта описать по статьям (в прямоугольнике 33–40° в. д., 0–9° с. ш. их 30). Птиц на этапах 2–4 вести только значимых и вручную, к этапу 8 строить ареалы по точкам находок GBIF (только записи CC0 и CC BY). Рыб вести группами по статьям. Состав пищи брать из USDA (CC0) и статей. Для здоровья собирать свои таблицы из статей, а GBD и ВОЗ открывать только для ручной сверки. — [03](03-animals.md), [04](04-plants-food-medicine.md), [05](05-health.md), [07](07-hazards.md)

### 5. Откуда взять звёзды?

Вы просили настоящее звёздное небо. Каталог BSC5 — ровно то, что видит глаз (9 096 звёзд), но у него нет никакой лицензии. HYG построен на данных Hipparcos и требует открывать всё, что из него сделано. Данные ESA (Hipparcos, Tycho, Gaia) теперь «без коммерции».

- (а) BSC5 и письмо в CDS (Страсбург) с вопросом об условиях.
- (б) Письмо в ESA за разрешением на Hipparcos.
- (в) Проверить каталог NASA SKY2000: его условия ещё не смотрели.

**Предлагается (а); (б) и (в) — запасные ходы.** До ответа пакет звёзд в продажу не включать. Солнце, Луна, планеты и затмения от этого не зависят: они считаются кодом с лицензией MIT. Похожее письмо нужно авторам карты пород GLiM ([02](02-climate-land-rocks.md)). — [06](06-sky.md)

### 6. Где и когда стартует первая группа?

Место. Раскоп KHS, где найден Омо I, стоит у реки Омо, а не у озера.

- (а) Берег Омо, ближайший к раскопу KHS.
- (б) Сам раскоп: до реки около 2,5 км.
- (в) Точка IUGS: она на ~10 км южнее и дана для всей свиты, не для раскопа.

Время. Среда нынешняя, а люди «как 233 тыс. лет назад»; тогда здесь было влажнее. Настоящие затмения можно привязать к месту только на 2–3 тысячи лет от наших дней.

- (а) Современная дата и современный климат; в описании пресета прямо сказать, что среда нынешняя.
- (б) Позже сделать отдельную «древнюю» заготовку: с более влажным климатом и приближённым небом, без настоящих затмений.

**Предлагается: место (а), время (а).** Дату старта под кольцеобразное затмение 2 июля 2038 г. не подгонять: оно придёт само на 11–12-м году мира и послужит проверкой расчёта. Норму дождей брать по последним 20–30 годам. Уровень Турканы считать 364 м, сток Омо — 20 км³ в год. — [08](08-people-start.md), [06](06-sky.md), [02](02-climate-land-rocks.md), [07](07-hazards.md), [01](01-relief-water.md)

### 7. Где можно упростить «наибольшую подробность»?

Вы просили мир в наибольшей подробности. В четырёх местах её не потянут ни машина, ни данные.

- Звери. Каждый зверь отдельно по всей карте, или число на клетку ~1 км, а отдельные звери и стада — только рядом с людьми.
- Рыбы. Все 47 видов Турканы, или группы: крупный хищник, тиляпии, сомы, стайная мелочь.
- Птицы. Все виды, или на этапах 2–4 только значимые: страус, цесарки, дрофы, водные, падальщики.
- Состав пищи. 9 величин (энергия, вода, белок, жир, углеводы, клетчатка, витамин C, железо, кальций), или 30 и больше.

**Предлагается упростить во всех четырёх:** число на клетку, группы рыб, значимые птицы, 9 величин (витамин A — позже). Почему: иначе мир не потянет даже Восточную Африку; свободных карт птиц и рыб нет; по остальным веществам нет замеров для диких растений. — [03](03-animals.md), [04](04-plants-food-medicine.md)

### 8. Менять ли шкалу света?

Сейчас ночь с полной Луной — это 200 из 1000. В природе Луна слабее Солнца примерно в 500 000 раз, а Луна в четверти даёт около 9 % света полной.

- (а) Оставить нынешнюю шкалу.
- (б) Перейти на люксы и логарифм; дальность зрения привязать к порогам.

**Предлагается (б).** Почему: иначе сумерки, Луна в четверти и звёздная ночь неразличимы. Это изменит баланс ночной жизни, поэтому нужно ваше решение. — [06](06-sky.md)

### 9. Какие болезни включать и когда?

- Массовые болезни (корь, краснуха, коклюш). Не включать до этапа 8; включать «из ниоткуда»; или включать, когда связанное население мира превысит порог в сотни тысяч человек. **Предлагается третье:** так честно по науке, болезнь появится сама, когда мир станет плотным.
- Холера. Включить сразу или отложить. **Предлагается отложить до этапа 7–8;** на старте — лямблии и амёбная дизентерия.
- Шистосомоз. Везде, где есть вода, или только в пресных стоячих водах и тихих реках. **Предлагается второе;** щелочную Туркану считать безопасной до новых данных.
- Бешенство. Домашних собак в мире нет. **Предлагается риск намного ниже сегодняшнего,** с пометкой «оценка»: числа для диких хищников не нашлось.
- Серповидный ген у первой группы. Среднее по Восточной Африке или значение с карты для точки старта. **Предлагается значение с карты.**
- Врождённые состояния (синдром Дауна, альбинизм и другие). **Предлагается показывать нейтрально,** как медицинские факты, с научным названием.

— [05](05-health.md)

### 10. Порождать события по правилам или проигрывать настоящие?

- Погода дня. Генератор из месячных норм плюс настоящий разброс по годам, или настоящие дневные ряды 1979–2016 гг.
- Землетрясения, извержения, паводки. Только правила; правила, а каталоги для проверки; или до сегодняшнего дня настоящие события, дальше правила.
- Мировые катастрофы. Всё по настоящей частоте; до извержений уровня Тамборы (1–2 раза за 1 000 лет), а сверхизвержения — выключателем; или выключить.
- Метеориты. Считать вред или только свет и звук.

**Предлагается: генератор погоды; правила, а каталоги для проверки; сверхизвержения — выключателем; от метеоритов только свет и звук.** Почему: мир идёт от даты старта в будущее, которого никто не знает, а поступки агентов уводят его от настоящей истории. Генератор занимает мало места, и лицензии у него чистые. Последствия сверхизвержения наука оценивает от «почти ничего» до −19 градусов. — [02](02-climate-land-rocks.md), [06](06-sky.md), [07](07-hazards.md)

### 11. Вводить ли яд для стрел и лечебные вещества со слабыми доказательствами?

- Яд для стрел (Adenium, Acokanthera). Он есть в природе региона и резко меняет охоту и вражду. **Предлагается ввести на этапе 5.** Откроют ли его агенты — их дело.
- Лечебные действия. Мёд на ранах и жар доказаны хорошо; салицин и глина — средне; горькие растения и глотание листьев — единичные наблюдения; танины не проверены. **Предлагается:** мёд, жар, глину и салицин ввести; листьям и горьким растениям дать малое действие на этапе 6; танины не вводить.
- Клубни. 33 или 85 ккал на 100 г. **Предлагается** состав по новым замерам, а труд подобрать так, чтобы взрослый добывал около 1 000 ккал в час, и проверить в мире, выживает ли группа.
- Замены. Для части плодов есть замеры только у родственных видов. **Предлагается брать их с пометкой «замена».**

— [04](04-plants-food-medicine.md)

### 12. Что делать с поздними первыми родами в нынешнем мире?

По аудиту части 3 первые роды в мире приходятся на 24,4 года. У собирателей — на 19,7.

- (а) Сначала пересчитать аудит только по женщинам, рождённым в мире: в среднее могли попасть основательницы, которым при старте 16–35 лет.
- (б) Сразу снизить возраст начала зачатий.

**Предлагается (а), потом (б), если разница останется.** Заодно вывести в аудит возраст последних родов и число детей на женщину (у хадза 6,1). Остальное менять не предлагается: интервал между родами, смерть матерей и близнецы в норме. Насилие как причину смерти не задавать: оно должно возникать из поведения агентов. — [08](08-people-start.md)

## Пробелы

Чего нет в открытых данных и как это будет закрыто. Способ в правой колонке взят из тематического файла. Где файл способа не называет, стоит предложение этого свода: такие места помечены звёздочкой *.

Три пометки, которые останутся в пакетах:

- **«достроено»** — этого нет в данных, мир строит это правилом из того, что есть, и из зерна мира. Хранится с флагом и уровнем уверенности. За настоящее место не выдаётся.
- **«оценка»** — число, для которого источника не нашлось. Стоит отдельным флагом.
- **«замена»** — замер сделан на родственном виде.

| Чего нет | Файл | Как закроем |
|---|---|---|
| Обрывы и осыпи внутри клетки 75 м: по высотам с шагом 30 м обрыв не отличить от крутого склона | [01](01-relief-water.md) | Правило по уклону, перепаду, породе и зерну мира: **достроено** |
| Родники у Омо Кибиш; река Кибиш в числах | [01](01-relief-water.md), [08](08-people-start.md) | Сезонная река по описанию; вода под сухим руслом на глубине (ямы до 7–8 м): **достроено** |
| Карта глубин Турканы | [01](01-relief-water.md) | Известны только наибольшая и средняя глубина. Форму дна строить правилом: **достроено** * |
| Расходы Омо по месяцам и годам; длина Омо по первоисточнику | [01](01-relief-water.md) | 12 месячных долей от среднего и случайный разброс между годами: **достроено**. Длину посчитать самим по HydroRIVERS на этапе 2 |
| Месячные нормы климата в самой точке Кибиш; число дождливых дней по месяцам | [02](02-climate-land-rocks.md) | Не пробел данных: хранилище CHELSA из рабочей среды не открылось. Прочитать из CHELSA и CHIRPS на этапе 2 |
| Ближайшие к Кибишу выходы обсидиана; охра | [02](02-climate-land-rocks.md) | Сейчас у старта только настоящая галька гравиев. Выходы по породам — **достроено**, после отдельного поиска |
| Соляные корки, солонцы, глина по клеткам | [02](02-climate-land-rocks.md) | Известные места плюс правило у высыхающих водоёмов и водопоев: **достроено** |
| Полная карта пород GLiM (лицензия не найдена) | [02](02-climate-land-rocks.md) | Письмо авторам. До ответа — только грубая сетка 0,5°. Возможная замена — геологические карты Macrostrat (CC BY 4.0) * |
| Свободные карты ареалов птиц; рыбы по видам | [03](03-animals.md) | Птицы: вручную для значимых видов, к этапу 8 ареалы по точкам GBIF и климату — **достроено**. Рыбы: группами по статьям |
| Плотность зверей в каждой клетке | [03](03-animals.md) | Законы плотности (масса, осадки, почва), подогнанные по учётам TetraDENSITY версии 1: **достроено** |
| Суточный переход зверей в километрах; дистанция бегства (есть только для импалы) | [03](03-animals.md) | Переход подбирать при настройке. Бегство: опорные 55–70 м для антилопы среднего размера, для остальных — **оценка** * |
| Карты мухи цеце и комаров для нижнего Омо | [03](03-animals.md), [05](05-health.md) | Карты риска из климата и воды: **достроено**; малярию сверять с картами Malaria Atlas Project |
| Состав части диких плодов и клубней | [04](04-plants-food-medicine.md) | Для Ziziphus, Ficus sycomorus, Moringa stenopetala — родственные виды из USDA: **замена**. Для Balanites, Dobera, Nymphaea и зёрен диких злаков замеров не нашлось: искать дальше, до тех пор тоже **замена** * |
| Плотность растений на гектар и урожай с дерева | [04](04-plants-food-medicine.md) | Правило по типу местности: **достроено**; проверка — скорость добычи у хадза |
| Смертельные дозы ядов; танины против глистов | [04](04-plants-food-medicine.md) | Есть только срок гибели от раны отравленной стрелой (30 минут – 2 часа). Дозы: **оценка** *. Танины не вводить до проверки |
| Шистосомоз в дельте Омо; смертность от заражения ран без лечения; бешенство от диких хищников | [05](05-health.md) | Правило по типу воды: **достроено**; числа — **оценка** |
| Частоты генов (HbS, G6PD) именно у Омо | [05](05-health.md) | Прочитать из карт Malaria Atlas Project на этапе 2 |
| Пределы жары для детей и стариков; пороги обморожения; карта нехватки йода | [05](05-health.md) | Жара для детей и стариков: **оценка**. Обморожение: **оценка** *. Для карты йода данных пока нет |
| Лицензия на каталог звёзд | [06](06-sky.md) | Письмо в CDS (вопрос 5) |
| Список затмений у Омо на 2026–2040 гг. | [06](06-sky.md) | Посчитать своим кодом и сверить с каталогом NASA |
| Приливы и сейши Турканы; фоновые метеоры по месяцам | [06](06-sky.md) | Приливы озера не моделировать. Фоновые метеоры: **оценка** * |
| Плотность молний у Турканы | [07](07-hazards.md) | Не пробел данных: прочитать из набора LIS/OTD на этапе 2 |
| Параметры сейсмических зон рифта (статья платная); затухание толчков с расстоянием | [07](07-hazards.md) | Частота толчков — своя грубая оценка по каталогу USGS. Затухание: **оценка** * |
| Частота извержений средних ступеней; список вулканов всей планеты | [07](07-hazards.md) | Частота — своя оценка по правилу «каждая ступень в 6–7 раз реже». Список — по статьям или с разрешения (вопрос 4) |
| Пыльные бури: частота и порог ветра | [07](07-hazards.md) | Взять пока неоткуда: **оценка** |
| Участок одной группы в км²; смерть матерей у собирателей | [08](08-people-start.md) | Расчёт из плотности хадза (100–125 км² на стоянку); оценка авторов статьи, не замер |
| Расстояние от раскопа до берега Омо по карте | [08](08-people-start.md) | Измерить при сборке пакета |

Полные списки «чего не нашлось» стоят в конце каждого файла. Многие источники из рабочей среды не открылись (PubMed Central, Zenodo, сайты FAO): это тоже помечено в файлах.

## Что дальше

Дела, не связанные с кодом: до этапа 2 ответить на вопросы 1–7; отправить письма в CDS (звёзды) и авторам GLiM (карта пород); до продажи показать таблицу лицензий юристу.

### Этап 1. Масштаб и открываемый мир

Клетка 75 м, такт в одну минуту, клетки строятся по требованию, дальние области «спят».

| Файл | Что из него нужно |
|---|---|
| [01-relief-water.md](01-relief-water.md) | Как из ячейки ~1 км и зерна мира строить клетки 75 м: высота, уклон, обрыв, осыпь, вода (разделы 1–3 и правила). Объёмы данных: почему клетки строятся по требованию. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | Погода дня из месячных норм (раздел Д). Поправка температуры на высоту внутри ячейки 1 км (раздел Г). Как «спящий» район догоняет по сезону. |
| [03-animals.md](03-animals.md) | Звери числом на клетку ~1 км; стадо «разворачивается» при подходе людей (правила 6 и 7). |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | Время на добычу: клубень копают часами, ягодник в 4–6 км от стоянки, груз 4–6 кг (раздел 4.4). |
| [05-health.md](05-health.md) | Где заражаются: стоячая вода, берег реки, падаль, термитники. Сроки болезней в днях при такте в минуту. |
| [06-sky.md](06-sky.md) | Длина дня и сумерек на широте старта (раздел 2). Сейчас в мире стоит таблица для 42° с. ш. |
| [07-hazards.md](07-hazards.md) | Паводок, засуха и пожар должны считаться и крупным шагом — для «спящих» областей. |
| [08-people-start.md](08-people-start.md) | Проверка масштаба: шаг 1,25 м/с — это одна клетка в минуту; путь за день, время на еду, отдых и сон (разделы Г и Д). |

### Этап 2. Пакет «Восточная Африка»

| Файл | Что из него нужно |
|---|---|
| [01-relief-water.md](01-relief-water.md) | Высоты Copernicus (282 плитки, около 10,6 ГБ сырья), реки, бассейны, озёра, болота, ширина рек. Туркана и Омо: уровень, паводок, солёность, дельта, Кибиш. |
| [02-climate-land-rocks.md](02-climate-land-rocks.md) | Климат CHELSA, класс Кёппена, экорегион, покров, почвы, породы. Проверка пакета по таблице Лодвара. Экран «Источники данных». |
| [03-animals.md](03-animals.md) | Список видов по клеткам ~1 км: маска PHYLACINE и пригодность места. Плотности для района старта. |
| [04-plants-food-medicine.md](04-plants-food-medicine.md) | Таблица видов: съедобная часть, сезон, состав на 100 г, обработка, яд. Привязка видов к типу местности. |
| [05-health.md](05-health.md) | Карты риска на сетке ~1 км: малярия, муха цеце, москиты, улитки. Частоты генов для точки старта. |
| [07-hazards.md](07-hazards.md) | Линии разломов и вулканы у старта, сезон паводка и пожаров, карта молний, разброс дождей по годам. |
| [08-people-start.md](08-people-start.md) | Точка старта на берегу Омо, постоянная вода, вода под сухим руслом Кибиша. |

Формат пакета местности (плитки по квадрату 64 × 64 участка, именованные слои с версиями, хеш пакета в паспорте мира) и путь его данных в ядро описаны в [`../pack-format.md`](../pack-format.md) (задача #31): задачи #29, #30 и #32 добавляют туда слои.

Пакет надо собирать на машине с открытым доступом к хранилищам данных: из рабочей среды исследователей часть из них не открывалась ([02](02-climate-land-rocks.md)). Файл [06-sky.md](06-sky.md) целиком понадобится на этапе 3.
