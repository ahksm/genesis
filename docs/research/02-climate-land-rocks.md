# 2. Климат, растительный покров, почвы, горные породы и ископаемые

Коротко. Миру нужны: месячные нормы температуры и осадков на сетке ~1 км, правило «как из нормы сделать погоду дня», поправка температуры на высоту, тип растительности и почвы клетки, и каменная «геология под ногами» — где лежит камень, из которого можно бить орудия, где соль, охра, глина.
Нашлось: открытые наборы с лицензией, допускающей продажу программы: CHELSA 2.1 (CC0), TerraClimate (CC0), CHIRPS (общественное достояние), ERA5/ERA5-Land (CC BY с 2 июля 2025), карты Кёппена Beck 2023 (CC BY 4.0), RESOLVE Ecoregions 2017, ESA WorldCover 2021, SoilGrids 2.0 и Macrostrat (все CC BY 4.0), GLiM (CC BY 3.0), MODIS MCD12Q1 (без ограничений). WorldClim исключаем: он запрещает коммерческое использование.
По месту старта (низовья Омо, Кибиш) нашлись: годовые осадки 320–380 мм, осадки по берегам Туркана 152–324 мм, огромный разброс по годам (Лодвар: от 18,5 до 472,3 мм), два сезона дождей (пики в апреле и ноябре), состав камня орудий Омо-Кибиш (≈70 % кремнистые породы: яшма, кремень, халцедон; остальное базальт, риолит, сланец) и координаты стоянок.
Измеренный в Восточной Африке градиент температуры с высотой — 5,8 ± 0,1 °C/км, а не 6,5 °C/км из плана.
Главные пробелы: не удалось открыть первоисточники месячных норм для Лодвара, Джинки и Калокола (файлы NOAA/DWD/FAO закрыты для автоматического чтения); лицензия CHELSA-W5E5 (дневные данные) не прочитана; почвы и экорегионы именно у Омо–Туркана не сверены по первоисточнику; источники глины не найдены.

## Для какого этапа «Планеты» это нужно

| Этап | Что из этой темы |
|---|---|
| 1. Масштаб и ленивый мир | Погода дня из месячных норм (генератор погоды), поправка на высоту для клеток 75 м, правило «спящий район догоняет по сезону» по климату. |
| 2. Пакет «Восточная Африка» | Климат CHELSA (1 км), класс Кёппена, экорегион, растительный покров, почвы, горные породы (литология) для пакета «Земля». |
| 4. Животные | Экорегион и растительность задают корм и укрытия (совместно с темой о видах). |
| 5. Предметы, огонь, изобретения | Камень для орудий (кремнистые породы, обсидиан, базальт, риолит), охра, глина, соль: где лежат и какого размера куски. |
| 6. Здоровье | Жара, сухость, влажность воздуха как вход для правил здоровья (сами правила — в теме о здоровье). |
| 7. Опасности | Засуха и межгодовой разброс осадков, связь с Эль-Ниньо. |
| 8. Вся планета | Глобальные наборы: тот же климат и литология на всю сушу; рудные месторождения (MRDS, Macrostrat), уголь и нефть (USGS) — для поздних эпох. |

## Наборы данных

Все условия ниже прочитаны мной 14.11.2026, если не сказано иное. «Внутри программы» — можно ли класть сами данные (или их пересчёт) в продаваемую программу.

| Набор | Что даёт | Разрешение/охват | Лицензия (дословно ключевая фраза) | Коммерческое использование | Можно ли поставлять внутри программы | Ссылка на условия | Сверено |
|---|---|---|---|---|---|---|---|
| CHELSA V2.1, климатологии | Месячные нормы: tas, tasmax, tasmin, pr, hurs, clt (облачность), sfcWind (ветер), rsds (солнечная радиация), pet, cmi, vpd; периоды 1981–2010 и прогнозы до 2071–2100; файлы COG | «kilometer-scale» (страница набора); суша всего мира | «Creative Commons Zero - No Rights Reserved (CC0 1.0)» | да | да (CC0; ссылку на Karger et al. 2017 даём из вежливости) | chelsa-climate.org/datasets/chelsa_climatologies [1] | открыт и сверен 14.11.2026 |
| CHELSA-W5E5 v1.0 | Дневные tas, tasmax, tasmin, pr, rsds за 1979–2016 | 30″ (~1 км), также 90″, 300″, 0,5° | Условия не прочитаны: сайт ISIMIP закрыт от роботов; на странице ISIMIP только общая фраза о контенте сайта; для раундов ISIMIP3a/3b ISIMIP «рекомендует» CC0 [5][6] | неясно | неясно | data.isimip.org/10.48364/ISIMIP.836809 | не удалось открыть (условия) |
| WorldClim 2.1 | Месячные нормы 1970–2000 | ~1 км | «Redistribution or commercial use is not allowed without prior permission.» | нет | нет | worldclim.org/about.html [7] | открыт и сверен 14.11.2026 |
| ERA5-Land (и другие наборы Copernicus CDS) | Почасовые температура, осадки, ветер, влажность почвы с 1950 г. | 0,1° (родное ~9 км), почасово | Страница набора: «CC-BY licence»; с 2 июля 2025 «Creative Commons Attribution License (CC-BY)» заменила «Licence to use Copernicus Products» | да (CC BY 4.0) | да, с указанием авторства (ссылки — в разделе References каждого набора) | cds.climate.copernicus.eu/datasets/reanalysis-era5-land [8]; forum.ecmwf.int [9] | открыт и сверен 14.11.2026 (страницу ERA5 на одиночных уровнях отдельно не открывал; переход на CC BY объявлен для всех продуктов CDS) |
| TerraClimate | Месячные ряды 1958–2024: tmmx, tmmn, pr, vap, vpd, srad, ws, aet, pet, def, soil, swe, ro, pdsi | 4638 м (~1/24°), суша | «The data set is in the public domain as licensed under the Creative Commons Public Domain (CC0) license.» | да | да | каталог Google Earth Engine, IDAHO_EPSCOR_TERRACLIMATE [10] | открыт и сверен 14.11.2026 (по каталогу GEE, не по сайту авторов) |
| CHIRPS v2.0 | Дневные осадки со спутника и станций с 1981 г. | 0,05° (5566 м), 50° ю. ш. – 50° с. ш. | «This dataset is in the public domain.» «To the extent possible under law, Pete Peterson has waived all copyright and related or neighboring rights» | да | да | каталог GEE, UCSB-CHG_CHIRPS_DAILY [11] | открыт и сверен 14.11.2026 (по каталогу GEE) |
| Köppen-Geiger, Beck et al. 2023 | Класс климата Кёппена для 1901–1930, 1931–1960, 1961–1990, 1991–2020 и прогнозы 2041–2070, 2071–2099 | 0,01° (~1 км), а также 0,1°, 0,5°, 1°; архив tif 90 МБ | «Freely use, adapt, and share these maps under CC BY 4.0, with attribution to Beck et al. (2023).» | да | да, с указанием авторства | gloh2o.org/koppen [12]; статья [13] | открыт и сверен 14.11.2026 |
| Köppen-Geiger, Beck et al. 2018 | Классы для 1980–2016 и 2071–2100; точность классификации 80,0 % | 0,0083° (~1 км) | На открытой странице статьи лицензия данных не указана | неясно | неясно | nature.com/articles/sdata2018214 [14] | открыт; лицензия не найдена |
| RESOLVE Ecoregions 2017 | 846 наземных экорегионов, 14 биомов, 8 царств | полигоны, вся суша | «Terms of Use: CC-BY-4.0» | да | да, с указанием авторства | каталог GEE, RESOLVE_ECOREGIONS_2017 [15] | открыт и сверен 14.11.2026 (по каталогу GEE) |
| ESA WorldCover 2021 v200 | 11 классов покрова: деревья, кустарник, травы, пашня, застройка, голая земля, снег/лёд, вода, травяные болота, мангры, мхи/лишайники | 10 м, весь мир; 124 ГБ | «Creative Commons Attribution 4.0 International» | да | да, с указанием авторства | zenodo.org/records/7254221 [16] | открыт и сверен 14.11.2026 |
| MODIS MCD12Q1 v061 | Ежегодный покров по схемам IGBP, UMD, LAI, BGC, PFT, с 2001 г. | 500 м | «This dataset is openly shared, without restriction, in accordance with the EOSDIS Data Use and Citation Guidance.» | да | да | earthdata.nasa.gov/data/catalog/lpcloud-mcd12q1-061 [18] | открыт и сверен 14.11.2026 |
| SoilGrids 2.0 | pH, органический углерод, плотность, камни (coarse fragments), песок, пыль (silt), глина, ёмкость обмена, азот; 6 глубин | 250 м | «The SoilGrids maps are publicly available under the CC-BY 4.0 License.» | да | да, с указанием авторства | docs.isric.org/globaldata/soilgrids [19] | открыт и сверен 14.11.2026 |
| GLiM v1.0 (Global Lithological Map) | Горные породы на поверхности: 16 классов 1-го уровня, ещё 12 и 14 подклассов; 1 235 400 полигонов | глобально, полигоны | «Creative Commons Attribution 3.0 Unported» (CC-BY-3.0) | да | да, с указанием авторства; проверить, что архив самой карты (запись PANGAEA весит 37,8 кБ — вероятно, ссылка на файлы) несёт ту же лицензию | doi.pangaea.de/10.1594/PANGAEA.788537 [20] | открыт и сверен 14.11.2026 |
| USGS MRDS | Месторождения и проявления металлов и неметаллов всего мира; 304 643 записи с оценкой качества A–E | точки; «most thoroughly within the U.S.» | На странице набора фразы о лицензии нет. Общая политика USGS: данные, целиком сделанные USGS, выпускаются под CC0 | скорее да (по общей политике USGS) | скорее да; сверить метаданные набора | mrdata.usgs.gov/mrds [21]; usgs.gov/data-management/data-licensing [24] | открыт; лицензия по общей политике |
| USGS World Petroleum Assessment 2000 (DDS-60) | 159 нефтегазовых систем, 270 единиц оценки в 96 странах | полигоны/таблицы | На открытых страницах лицензии нет; общая политика USGS — CC0 | скорее да | скорее да | pubs.usgs.gov/dds/dds-060 [26] | открыт; лицензия по общей политике |
| USGS World Coal Quality Inventory | 1580 проб угля из 56 стран | точки | На странице лицензии нет | неясно (скорее да) | неясно | usgs.gov/centers/eersc/science/world-coal-quality-inventory [27] | открыт; лицензия не найдена |
| Macrostrat | Геологические карты и разрезы, сведённые из многих источников | разное | «Data are licensed CC BY 4.0: attribute Macrostrat and the original data sources.» | да | да, с указанием Macrostrat и исходных карт | macrostrat.org/about [28] | открыт и сверен 14.11.2026 |

Важно для продажи: почти всё здесь — CC BY. Значит, в программе нужен экран «Источники данных» со списком авторов и лицензий. CC0 и общественное достояние (CHELSA, TerraClimate, CHIRPS) этого не требуют.

## Числа для мира

### А. Место старта и ближайшие станции

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Координаты стоянки KHS (Kamoya's Hominid Site) | 5°24,152′ с. ш., 35°55,812′ в. д.; 432 м над морем | Омо-Кибиш, стоянка с орудиями среднего каменного века | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Координаты стоянки AHS (Awoke's Hominid Site) | 5°26,037′ с. ш., 35°55,171′ в. д.; 412 м | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Координаты стоянки BNS | 5°24,462′ с. ш., 35°53,975′ в. д.; 424 м | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Метеостанция Омораte (Omorate) | 4,803° с. ш., 36,0538° в. д.; высота «365» (единица не указана, по смыслу м); тип климата «Steppe - Hot arid»; работает с 2010 г. | Ближайшая к дельте Омо станция Эфиопского метеоинститута | ethiomet.gov.et/stations/44 [31] | открыт и сверен 14.11.2026; климатических норм на странице нет |

### Б. Климат низовьев Омо и озера Туркана

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Годовые осадки сегодня | 320–380 мм | Долина Кибиш (низовья Омо) | Assefa, Yirga, Reed 2008 [34] | открыт и сверен 14.11.2026 |
| Средняя максимальная температура | 40 °C | Долина Кибиш | Assefa et al. 2008 [34] | открыт и сверен 14.11.2026 |
| Годовые осадки на берегах Туркана | Todenyang 324, Ileret 280, Alia Bay 240, Lodwar 192, Loiyangalani 152 мм; среднее 238 мм | Береговые станции | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Разброс годовых осадков по годам | 18,5–472,3 мм/год | Лодвар, с 1921 г. | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Осадки отдельных лет | 1974: Longech 214,7, Kalokol 201,0, Lodwar 290,3 мм; 1973: Kalokol 129,4 мм | Западный берег Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Осадки над самим озером | береговые +30 % (принятое авторами допущение); спутниковые оценки расходятся (298–811 мм/год) | Озеро Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Осадки в верховьях Омо | в среднем до 1900 мм/год на нагорье; 1087,5 мм/год на участке Kuraz (06.2012–02.2015) | Эфиопское нагорье и среднее течение | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Испарение с озера | принято 3029 мм/год (8,3 мм/сут); другие оценки 2160–2640 (спутник), 2335 (по спаду уровня), 3200 (эвапориметр), 5800 (испаритель, завышено) | Озеро Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Сезонность дождей | на нагорье — один пик (июль–август); в низовьях Омо и у озера — два пика: апрель и ноябрь | Бассейн Омо–Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| «Длинные» и «короткие» дожди | март–май (MAM) — самые сильные, в среднем чуть меньше 2 мм/сут, до 4 мм/сут; октябрь–декабрь (OND) — примерно вдвое слабее; вне MAM обычны ~1 мм/сут | Бассейн реки Turkwel (запад Туркана), CHIRPS 1981–2016 | Hirpa et al. 2018 [32] | открыт и сверен 14.11.2026 |
| Доля Эль-Ниньо в разбросе осадков | до 50 % межгодовой дисперсии | Восточная и южная Африка | по вторичному источнику: Avery & Tebbs 2018 [29] со ссылкой на другие работы | открыт; первоисточник не открыт |
| Потепление у озера | +~1 °C средней температуры воздуха и воды с начала записей (1972) | Озеро Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Доля Омо в притоке озера | более 80 %; в среднем 20,0 км³/год (модель, 1993–2014) | Озеро Туркана | Avery & Tebbs 2018 [29] | открыт и сверен 14.11.2026 |
| Климат прошлого у Кибиша | Часть видов фауны формации Кибиш сейчас живёт только в других частях Африки: формация отлагалась при условиях влажнее нынешних | Формация Кибиш | Fleagle et al. 2008 [35] | открыт и сверен 14.11.2026 |

Месячные нормы (по месяцам) для Лодвара, Калокола и Джинки первоисточником подтвердить не удалось — см. «Чего не нашлось».

### В. Высота и температура

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Современный градиент температуры с высотой | −5,8 ± 0,1 °C/км | Восточная Африка: датчики на горах Рувензори (−5,9), станции GSOD и реанализ NCEP (−5,8) | Loomis et al. 2017 [37] | открыт и сверен 14.11.2026 |
| Градиент в последний ледниковый максимум | −6,7 ± 0,3 °C/км | Восточная Африка | Loomis et al. 2017 [37] | открыт и сверен 14.11.2026 |
| Градиент над ледником у вершины Килиманджаро | −0,75 °C на 100 м (5603–5873 м), сильнее «стандартных» 0,65; в сезоны дождей сильнее, утром в 2–4 раза сильнее, после 16:00 почти исчезает | Ледник Керстен | Mölg et al. 2020 [38] | открыт и сверен 14.11.2026 |

### Г. Как делать погоду дня из месячных норм

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Модель WGEN (Richardson 1981) | Осадки отдельно: цепь Маркова (сухой/мокрый день) + экспоненциальное распределение количества; Tmax, Tmin и радиация — со средними и разбросом, разными для сухих и мокрых дней | Общая модель | Richardson 1981 [39] | открыт (аннотация) и сверен 14.11.2026 |
| Что нужно WGEN на вход | Помесячно: вероятности переходов «сухо→мокро», «мокро→мокро»; гамма-распределение количества дождя (2 параметра); для температуры — косинусные кривые среднего и разброса; параметры оцениваются по наблюдённым дневным рядам | WGEN и LARS-WG | Semenov et al. 1998 [40] | открыт и сверен 14.11.2026 |
| Связь вероятностей | доля мокрых дней π = p01 / (1 + p01 − p11); автокорреляция r1 = p11 − p01; для гамма: среднее µ = αβ, дисперсия σ² = αβ² | Цепь Маркова 1-го порядка | Wilks & Wilby 1999 [41] | открыт и сверен 14.11.2026 |
| Слабые места таких генераторов | Межгодовой разброс меньше реального; слишком мало длинных засух; совпадение месячных средних — не проверка | Все генераторы типа WGEN | Wilks & Wilby 1999 [41] | открыт и сверен 14.11.2026 |
| Генератор по одним нормам (Geng et al. 1986) | На вход 12 месячных сумм осадков + 12 месячных чисел дождливых дней | Метод Geng, Penning de Vries, Supit 1986 | по вторичному источнику: описание функции genRain [43]; сама статья и её формулы не открыты | частично |
| MarkSim (Африка, Латинская Америка) | Цепь Маркова 3-го порядка; подогнана по >9200 станциям, сгруппированным в 664 кластера; параметры дождя вычисляются из месячных осадков, температуры, суточной амплитуды, высоты и широты; поверхности 10′ | Африка | Jones 2000 [42]; Jones 1999 [42a] | открыт (аннотации) и сверен 14.11.2026 |

### Д. Растительность и почвы у Омо

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Растительность долины Кибиш | В излучинах реки — от сомкнутых до разреженных лесов; дальше от реки — кустарник, травы, заросли буша | Низовья Омо | Assefa et al. 2008 [34] | открыт и сверен 14.11.2026 |
| Склон у AHS | «a steep, thorn-covered slope» — крутой склон, заросший колючкой | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Лес вдоль Омо как убежище | Автор допускает, что приречные леса были убежищем в засушливые периоды | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Покров по WorldCover | общая точность карты 2021 v200 — 76,7 % | весь мир | worldcover2021.esa.int [17] | открыт и сверен 14.11.2026 |

### Е. Камень для орудий: что было под рукой у людей Омо-Кибиш

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Откуда сырьё | галька из местных гравиев (члена I формации Кибиш); «relatively high-quality raw materials procured as pebbles from local gravels» | Омо-Кибиш, все три стоянки | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Состав гравиев | подавляющее большинство галек — базальт и риолит, у большинства плохой раковистый излом (крупные кристаллы); мелкозернистые базальт и риолит найти нетрудно; кремнистые породы есть везде, но мелкими кусками | Гравии формации Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Состав орудий KHS (n = 150) | яшма 27 %, кремень (chert) 26 %, халцедон 16 %, прочие скрытокристаллические 3 %; базальт 10 %, сланец 8 %, риолит 5 %, неопр. вулканические 6 % | Стоянка KHS | Shea 2008, табл. 11 [33] | открыт и сверен 14.11.2026 |
| Состав орудий AHS (n = 909) | кремень ~44 % (в тексте 43 %); за ним риолит и розовый сланец; ~70 % «качественных» пород | Стоянка AHS | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Состав орудий BNS (n = 720) | кремень 39 %, халцедон 14 %, яшма 13 %, прочие скрытокристаллические 4 %; риолит 18 %, базальт 7 %, неопр. вулканические 4 %, сланец 1 % | Стоянка BNS | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Доля качественного камня | 60–95 % изделий на памятник | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Размер кусков | >85 % нуклеусов меньше 50 см³; средний объём нуклеуса 25 см³ — из-за мелкой гальки | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Опал | 26 обломков бело-зелёного кремнистого камня; ближайший источник — отложения горячих источников в 20 км к северу; в гравиях члена I не встречен | KHS, AHS | Shea 2008 [33] | открыт и сверен 14.11.2026 |
| Обсидиан у Кибиша | крупные куски обсидиана в формации Кибиш редки | Омо-Кибиш | Shea 2008 [33] | открыт и сверен 14.11.2026 |

### Ж. Обсидиан, охра, соль в Восточной Африке

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Где в Эфиопии обсидиан | в основном в Афарской впадине и Главном Эфиопском рифте; используется с раннего каменного века, обычен в среднем; скребки из обсидиана делали до недавнего времени | Эфиопия | Negash 2022 [44] | открыт (аннотация) и сверен 14.11.2026 |
| Пригодные источники центра рифта | три вулканических района с обсидианом «артефактного» качества: Worja, Alutu, Bericcia; Butajira — порфировый, для орудий непригоден | Район озера Зивай | Negash et al. 2010 [45] | открыт и сверен 14.11.2026 |
| Расстояние до источника | Alutu — около 30 км к юго-востоку от стоянок; у стоянок Aduma (Афар) ближайший известный обсидиан — около 30 км | Эфиопский рифт, Аваш | Negash et al. 2010 [45]; Yellen et al. 2005 [46] | открыт и сверен 14.11.2026 |
| Дальний перенос камня | ≥25–50 км; 295–320 тыс. лет назад; там же — красная краска из железистых пород | Олоргесайли, Кения | Brooks et al. 2018 [47] | открыт (аннотация) и сверен 14.11.2026 |
| Охра в пещере Порк-Эпик | 4213 кусков, 39,97 кг; гематит, гётит и кварц почти во всех; использование с ≥45 тыс. лет назад, пик ~40 тыс.; качественная железистая охра в основном не совпадает с местными пробами (принесена издалека или обменяна) | Дыре-Дауа, Эфиопия | Rosso, Regert, d'Errico 2023 [48] | открыт и сверен 14.11.2026 |
| Соль Данакиля | толща эвапоритов (солей) ~400 м; вершина Даллол на 80–90 м ниже уровня моря | Афар, Эфиопия | Mège et al. 2023 [49] | открыт и сверен 14.11.2026 |
| Солевой кратер на юге Эфиопии | «Boke salt valley», вулканический кратер с озером на дне; 4,080° с. ш., 37,420° в. д.; растение *Suaeda monoica* используют для добычи поваренной соли из кратерного озера | Борана, Эфиопия | Dime et al. 2012 [50] | открыт и сверен 14.11.2026 |
| Природные солонцы и солёные растения | солонцы вдоль водопоев; солёные растения и солёную воду используют 96 % и 92 % опрошенных скотоводов, солонцы — 90 %; натрий в растениях: *Lycium europaeum* 24, *Salsola dendroides* 54, *Salvadora persica* 15, *Indigofera hochstetteri* 1, *Dactyloctenium* spp. 28 г/кг сухого вещества | Марсабит, север Кении | Lengarite et al. 2012 [51] | открыт и сверен 14.11.2026 |
| Расстояния от Кибиша (наш расчёт по координатам выше) | до солевого кратера Boke ≈ 220 км; до Даллола ≈ 1100 км | — | наш расчёт по [33], [49], [50] | расчёт |

### З. Глобальные данные о недрах

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Записей в MRDS | 304 643, каждой присвоен класс качества A–E | весь мир | USGS, Record quality tables for MRDS [23] | открыт и сверен 14.11.2026 |
| Обновление MRDS | систематические обновления прекращены в 2011 г.; база «large, complex, and somewhat problematic» | весь мир | mrdata.usgs.gov/mrds [21] | открыт и сверен 14.11.2026 |
| Перекос MRDS | «covering the world, most thoroughly within the U.S.» | весь мир | ScienceBase [22] | открыт и сверен 14.11.2026 |
| Нефть и газ | 159 систем, 270 единиц оценки, 96 стран + 2 совместные зоны | весь мир | USGS DDS-60 [26] | открыт и сверен 14.11.2026 |
| Уголь | 1580 проб из 56 стран (не все месторождения) | весь мир | USGS WoCQI [27] | открыт и сверен 14.11.2026 |

## Как это перевести в правила мира

- **Пакет «Земля», 1 км (готовим заранее).** На каждую клетку: 12 месячных значений tas, tasmax, tasmin, pr (CHELSA, CC0), а также hurs, clt, sfcWind, rsds; класс Кёппена (Beck 2023); номер экорегиона (RESOLVE); доли покрова (WorldCover, свёрнутые с 10 м до 1 км); верхний слой почвы (песок, глина, камни, pH, органический углерод — SoilGrids); класс горных пород (GLiM). Высота — из темы о рельефе.
- **Параметры погоды (заранее, на клетку 1 км или на «климатическую зону»).** Из месячных норм: доля дождливых дней, p01 и p11, параметры гамма-распределения дождя, средние и разброс Tmax/Tmin отдельно для сухих и мокрых дней. Числа дождливых дней в CHELSA нет — их надо получить из CHIRPS (дневной, общественное достояние) или ERA5-Land, усреднив за 1981–2010.
- **Погода дня (на лету).** Чистая функция (зерно мира, зона, дата) — как сейчас в ядре. Цепь Маркова «сухо/мокро» + количество дождя + температура. Ничего не хранить.
- **Межгодовой разброс (заранее, малый файл).** Генераторы занижают разброс между годами [41], а у Туркана он огромен (18,5–472,3 мм). Предлагаю: таблица годовых и месячных отклонений из TerraClimate (CC0, 1958–2024) по крупным районам; зерно мира выбирает «какой реальный год» сейчас идёт. Так появятся засухи и влажные годы с реальной частотой.
- **Клетка 75 м (на лету).** Температура = значение клетки 1 км + 5,8 °C/км × (высота клетки 1 км − высота клетки 75 м). Осадки — как у клетки 1 км. Утром градиент сильнее [38] — можно не учитывать на первом шаге.
- **Камень (на лету из литологии + речных гравиев).** Клетка 75 м получает «что лежит на земле» по классу GLiM и близости реки. Для гравиев Омо-Кибиш есть готовый состав (раздел Е). Каждому камню — физические свойства (излом, размер куска), а не ярлык «хороший для орудий»: агенты сами узнают, что бьётся лучше.
- **Пометка «достроено».** Всё, что не взято прямо из данных (например, «в карбонатных породах встречаются кремнёвые желваки», «в кислых вулканитах может быть обсидиан»), хранится с флагом `достроено` и уровнем уверенности; такие места не выдаются за реальные месторождения.
- **Соль, охра, глина.** Соль — точечные объекты: известные места (Данакиль, кратер Boke) + солонцы у водопоев (правило по засушливости и почве). Охра — по железистым породам (правило, «достроено»). Глина — из доли глины SoilGrids у рек и озёр (правило, «достроено»).
- **Рудные месторождения (этап 8).** MRDS как точки; вне США дополнять по литологии с пометкой «достроено», потому что в MRDS сильный перекос к США.

## Спорное и вопросы к владельцу

1. **Климат какой эпохи?** Данные — это современный климат (1981–2010). Формация Кибиш отлагалась при условиях влажнее нынешних [35]. Варианты: (а) современный климат; (б) современный + ползунок «влажнее/суше». Предлагаю (а) сейчас: «Планета» утверждена как современная Земля; ползунок — позже, если захотите.
2. **Градиент температуры с высотой.** В плане 6,5 °C/км; измеренный в Восточной Африке — 5,8 ± 0,1 [37]. Предлагаю 5,8 для тропиков; а на крупном масштабе высота уже учтена внутри CHELSA, так что градиент нужен только для разницы высот внутри клетки 1 км.
3. **Погода: генератор или реальные годы?** Варианты: (а) генератор из месячных норм + реальные годовые отклонения TerraClimate; (б) проигрывать реальные дневные ряды CHELSA-W5E5 (1979–2016). Предлагаю (а): мало места, нет вопроса с лицензией; (б) — огромный объём и лицензия не прочитана.
4. **Кёппен: 2023 или 2018?** Предлагаю Beck 2023 (CC BY 4.0 сказано прямо, есть 1991–2020); у 2018 лицензию на странице не нашёл.
5. **Покров земли показывает поля и города.** WorldCover и MODIS отражают сегодняшнюю пашню и застройку. Варианты: (а) заменять «пашню» и «застройку» естественным покровом по экорегиону; (б) оставить как есть. Предлагаю (а) — в мире нет людей с полями.
6. **Экран авторов данных.** Почти все наборы — CC BY: в программе обязателен список авторов и лицензий. Предлагаю сделать его сразу на этапе 2.
7. **CHELSA-W5E5 и ISIMIP.** Лицензию не удалось прочитать. Предлагаю не использовать, пока владелец (или следующий исследователь) не прочтёт условия вручную в браузере.
8. **MRDS и уголь USGS без явной лицензии на странице набора.** Общая политика USGS — CC0. Предлагаю использовать только для этапа 8 и перед этим прочитать метаданные набора.

## Чего не нашлось или не удалось открыть

- **Месячные нормы по станциям.** Лодвар (WMO 63612, нормы NOAA 1961–1990): файл в веб-архиве закрыт для автоматического чтения; таблица DWD запрещена robots.txt. Джинка (FAO CLIMWAT 1971–2000): база доступна только через программу FAO, не открыта. Калокол: найдены только годовые суммы 1973–1974 [29]. NASA POWER тоже закрыт robots.txt. Хранилище CHELSA (os.unil.cloud.switch.ch) недоступно из этой среды, поэтому значения CHELSA для Кибиша не извлечены. Нужно: извлечь 12 значений tasmin, tasmax, pr из CHELSA для точки KHS вручную или на машине владельца.
- **Коэффициент вариации годовых осадков** для Лодвара/Кибиша в процентах — не найден; есть только размах 18,5–472,3 мм [29].
- **Сроки сезонов по Эфиопии** (местные названия сезонов юга страны) и обзор Nicholson 2017 (Reviews of Geophysics) — не открыты: кончился лимит загрузок.
- **Формулы Geng et al. 1986** (связь p01, p11 и гамма-параметров с долей дождливых дней) — статья не открыта.
- **Экорегионы RESOLVE вокруг Омо–Туркана по названию** и их описания WWF — не сверены (лимит загрузок).
- **Почвы низовий Омо и берегов Туркана** — первоисточник не открыт. HWSD v2.0 (FAO) и Soil Atlas of Africa — лицензии не прочитаны.
- **Глина** — источники глины у Омо не найдены.
- **Обсидиан у Туркана и юга Эфиопии**: ближайшие к Кибишу источники обсидиана не найдены (глава Ndiema et al. 2010 [52] — только аннотация, источники не названы).
- **Список 16 классов GLiM** — не сверен (на странице PANGAEA только число классов).
- **Точность WorldCover по Африке** — руководство пользователя закрыто защитой от роботов.
- **Лицензия CHELSA-W5E5** — сайт ISIMIP закрыт защитой от роботов.

## Источники

1. Karger D. N. et al. CHELSA climatologies (V2.1), страница набора. https://www.chelsa-climate.org/datasets/chelsa_climatologies ; статья: Karger et al. 2017, Climatologies at high resolution for the earth's land surface areas, Scientific Data 4:170122, https://doi.org/10.1038/sdata.2017.122 ; данные: https://doi.org/10.16904/envidat.228 — страница открыта и сверена 14.11.2026; статья 2017 не открыта.
2. EnviDat, Climatologies at high resolution for the earth's land surface areas. https://www.envidat.ch/metadata/chelsa-climatologies — открыт 14.11.2026 (лицензии на странице не видно).
3. Karger D. N., Lange S., Hari C., Reyer C. P. O., Conrad O., Zimmermann N. E., Frieler K. 2023. CHELSA-W5E5: daily 1 km meteorological forcing data for climate impact studies. Earth System Science Data 15:2445–2464. https://essd.copernicus.org/articles/15/2445/2023/ — открыт и сверен 14.11.2026.
4. ISIMIP, CHELSA-W5E5 v1.0 (описание). https://isimip.pik-potsdam.de/gettingstarted/input-data-bias-adjustment/details/107 — открыт и сверен 14.11.2026.
5. ISIMIP, та же страница на isimip.org (общая фраза о лицензии сайта). https://www.isimip.org/gettingstarted/input-data-bias-adjustment/details/107 — открыт и сверен 14.11.2026.
6. ISIMIP, Licenses for publicly available ISIMIP data. https://www.isimip.org/gettingstarted/terms-of-use/licenses-publicly-available-isimip-data — открыт и сверен 14.11.2026. Страница данных https://data.isimip.org/10.48364/ISIMIP.836809 — не удалось открыть (защита от роботов).
7. WorldClim, About. https://worldclim.org/about.html — открыт и сверен 14.11.2026.
8. Copernicus CDS, ERA5-Land hourly data from 1950 to present. https://cds.climate.copernicus.eu/datasets/reanalysis-era5-land — открыт и сверен 14.11.2026.
9. ECMWF Forum, CC-BY licence to replace Licence to use Copernicus Products on 02 July 2025. https://forum.ecmwf.int/t/cc-by-licence-to-replace-licence-to-use-copernicus-products-on-02-july-2025/13464 — открыт и сверен 14.11.2026.
10. Abatzoglou J. T. et al. TerraClimate, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/IDAHO_EPSCOR_TERRACLIMATE — открыт и сверен 14.11.2026.
11. Funk C. et al. CHIRPS Daily v2.0, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/UCSB-CHG_CHIRPS_DAILY — открыт и сверен 14.11.2026.
12. GloH2O, Köppen-Geiger maps. https://www.gloh2o.org/koppen/ — открыт и сверен 14.11.2026.
13. Beck H. E. et al. 2023. High-resolution (1 km) Köppen-Geiger maps for 1901–2099 based on constrained CMIP6 projections. Scientific Data 10:724. https://doi.org/10.1038/s41597-023-02549-6 (PDF https://www.nature.com/articles/s41597-023-02549-6.pdf) — открыт и сверен 14.11.2026; страница figshare https://figshare.com/articles/dataset/21789074 — открыта.
14. Beck H. E. et al. 2018. Present and future Köppen-Geiger climate classification maps at 1-km resolution. Scientific Data 5:180214. https://doi.org/10.1038/sdata.2018.214 — открыт и сверен 14.11.2026.
15. Dinerstein E. et al. RESOLVE Ecoregions 2017, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/RESOLVE_ECOREGIONS_2017 — открыт и сверен 14.11.2026.
16. Zanaga D. et al. 2022. ESA WorldCover 10 m 2021 v200. Zenodo. https://zenodo.org/records/7254221 — открыт и сверен 14.11.2026.
17. ESA WorldCover 2021, сайт проекта. https://worldcover2021.esa.int — открыт и сверен 14.11.2026. Руководство пользователя https://pure.iiasa.ac.at/18983/1/WorldCover_PUM_V2.0.pdf — не удалось открыть.
18. NASA Earthdata, MCD12Q1 v061. https://earthdata.nasa.gov/data/catalog/lpcloud-mcd12q1-061 — открыт и сверен 14.11.2026.
19. ISRIC, SoilGrids — global gridded soil information. https://docs.isric.org/globaldata/soilgrids/ — открыт и сверен 14.11.2026.
20. Hartmann J., Moosdorf N. 2012. Global Lithological Map Database v1.0. PANGAEA. https://doi.org/10.1594/PANGAEA.788537 — открыт и сверен 14.11.2026.
21. USGS, Mineral Resources Data System (MRDS). https://mrdata.usgs.gov/mrds/ — открыт и сверен 14.11.2026.
22. USGS ScienceBase, MRDS. https://www.sciencebase.gov/catalog/item/4f4e4882e4b07f02db516e09 — открыт и сверен 14.11.2026.
23. USGS, Record quality tables for the Mineral Resources Data System. https://catalog.data.gov/dataset/record-quality-tables-for-the-mineral-resources-data-system — открыт и сверен 14.11.2026.
24. USGS, Data Licensing. https://www.usgs.gov/data-management/data-licensing — открыт и сверен 14.11.2026.
25. data.gov, World Petroleum Assessment 2000 Tabular Datasets. https://catalog.data.gov/dataset/world-petroleum-assessment-2000-tabular-datasets — открыт 14.11.2026 (лицензии нет).
26. USGS World Energy Assessment Team 2000. U.S. Geological Survey World Petroleum Assessment 2000, DDS-60, Executive Summary. https://pubs.usgs.gov/dds/dds-060/ESpt2.html — открыт и сверен 14.11.2026.
27. USGS, World Coal Quality Inventory. https://www.usgs.gov/centers/eersc/science/world-coal-quality-inventory — открыт и сверен 14.11.2026.
28. Macrostrat, About. https://web.production.svc.macrostrat.org/about — открыт и сверен 14.11.2026.
29. Avery S. T., Tebbs E. J. 2018. Lake Turkana, major Omo River developments, associated hydrological cycle change and consequent lake physical and ecological change. Journal of Great Lakes Research 44:1164–1182. https://doi.org/10.1016/j.jglr.2018.08.014 (PDF: https://www.turkanabasin.org/wp-content/uploads/2018/12/Journal-of-Great-Lakes-Research-Lake-Turkana.pdf) — открыт и сверен 14.11.2026.
30. (резерв)
31. Ethiopian Meteorological Institute, Station Detail: Omorate. https://www.ethiomet.gov.et/stations/44 — открыт и сверен 14.11.2026.
32. Hirpa F. A., Dyer E. et al. 2018. Hydro-climatic risks to water security in the Turkwel river basin (REACH working paper). https://reachwater.org.uk/wp-content/uploads/2018/03/Hirpa_Dyer_and-others-_Hydroclimate_15Feb2018.pdf — открыт и сверен 14.11.2026.
33. Shea J. J. 2008. The Middle Stone Age archaeology of the Lower Omo Valley Kibish Formation: excavations, lithic assemblages, and inferred patterns of early Homo sapiens behavior. Journal of Human Evolution 55:448–485. https://doi.org/10.1016/j.jhevol.2008.05.014 (PDF: https://in-africa.org/wp-content/uploads/2012/12/Shea-2008-JHE-MSA-Kibish.pdf) — открыт и сверен 14.11.2026.
34. Assefa Z., Yirga S., Reed K. E. 2008. The large-mammal fauna from the Kibish Formation, Ethiopia. Journal of Human Evolution 55:501–512. https://doi.org/10.1016/j.jhevol.2008.05.015 — открыт и сверен 14.11.2026.
35. Fleagle J. G., Assefa Z., Brown F. H., Shea J. J. 2008. Paleoanthropology of the Kibish Formation, southern Ethiopia: Introduction. Journal of Human Evolution 55:360–365. https://doi.org/10.1016/j.jhevol.2008.05.007 — открыт и сверен 14.11.2026.
36. (резерв)
37. Loomis S. E. et al. 2017. The tropical lapse rate steepened during the Last Glacial Maximum. Science Advances 3:e1600815. https://doi.org/10.1126/sciadv.1600815 (дополнение: https://repository.library.noaa.gov/view/noaa/15741/noaa_15741_DS1.pdf) — открыт и сверен 14.11.2026.
38. Mölg T. et al. 2020. Mesoscale atmospheric circulation controls of local meteorological elevation gradients on Kersten Glacier near Kilimanjaro summit. Earth System Dynamics 11:653–672. https://doi.org/10.5194/esd-11-653-2020 — открыт и сверен 14.11.2026.
39. Richardson C. W. 1981. Stochastic simulation of daily precipitation, temperature, and solar radiation. Water Resources Research 17:182–190. https://doi.org/10.1029/WR017i001p00182 — открыта аннотация (scilit.com), сверено 14.11.2026.
40. Semenov M. A., Brooks R. J., Barrow E. M., Richardson C. W. 1998. Comparison of the WGEN and LARS-WG stochastic weather generators for diverse climates. Climate Research 10:95–107. https://int-res.com/articles/cr1998/10/c010p095.pdf — открыт и сверен 14.11.2026.
41. Wilks D. S., Wilby R. L. 1999. The weather generation game: a review of stochastic weather models. Progress in Physical Geography 23:329–357. https://perso.univ-rennes1.fr/valerie.monbet/doc/Wilks&Wilby.pdf — открыт и сверен 14.11.2026.
42. Jones P. G., Thornton P. K. 2000. MarkSim: software to generate daily weather data for Latin America and Africa. Agronomy Journal 92:445–453. https://www.ilri.org/knowledge/publications/marksim-software-generate-daily-weather-data-latin-america-and-africa — открыта аннотация, сверено 14.11.2026.
42a. Jones P. G., Thornton P. K. 1999. Fitting a third-order Markov rainfall model to interpolated climatic surfaces. Agricultural and Forest Meteorology 97:213–231. https://www.ilri.org/knowledge/publications/fitting-third-order-markov-rainfall-model-interpolated-climatic-surfaces — открыта аннотация, сверено 14.11.2026.
43. Geng S., Penning de Vries F. W. T., Supit I. 1986. A simple method for generating daily rainfall data. Agricultural and Forest Meteorology 36:363–376 — не удалось открыть; по вторичному источнику: описание функции genRain, https://rdrr.io/rforge/weather/man/genRain.html (открыт 14.11.2026).
44. Negash A. 2022. Obsidian in Ethiopia: a geoarchaeological perspective. SINET: Ethiopian Journal of Science 45(3). https://ejol.aau.edu.et/index.php/SINET/article/view/6968 — открыта аннотация, сверено 14.11.2026.
45. Negash A., Brown F. H., Alene M., Nash B. 2010. Provenance of Middle Stone Age obsidian artefacts from the central sector of the Main Ethiopian Rift Valley. SINET 33(1):21–30. https://core.ac.uk/download/478340992.pdf — открыт и сверен 14.11.2026.
46. Yellen J. et al. 2005. The archaeology of Aduma Middle Stone Age sites in the Awash Valley, Ethiopia. PaleoAnthropology 2005. https://www.paleoanthropology.org/ojs/index.php/paleo/article/download/499/460 — открыт и сверен 14.11.2026.
47. Brooks A. S. et al. 2018. Long-distance stone transport and pigment use in the earliest Middle Stone Age. Science 360:90–94. https://doi.org/10.1126/science.aao2646 — открыта аннотация (experts.illinois.edu), сверено 14.11.2026.
48. Rosso D. E., Regert M., d'Errico F. 2023. First identification of an evolving Middle Stone Age ochre culture at Porc-Epic Cave, Ethiopia. Scientific Reports 13:13261. https://doi.org/10.1038/s41598-023-39957-y — открыт и сверен 14.11.2026.
49. Mège D. et al. 2023. Tectonic and hydrothermal activity at the Yellow Lake fissure in response to the 2004 Dallol dyke intrusion event in Afar. Frontiers in Earth Science 11:1250702. https://doi.org/10.3389/feart.2023.1250702 — открыт и сверен 14.11.2026.
50. Dime T. T., Angassa A., Nemomissa S., Woldemariam T. 2012. Savanna land use and its effect on woody plant species diversity in Borana, southern Ethiopia. Science, Technology and Arts Research Journal 1(2):43–52. https://core.ac.uk/download/478451713.pdf — открыт и сверен 14.11.2026.
51. Lengarite M. I., Mbugua P. N., Gachuiri C. K., Kabuage L. W. 2012. Herders' knowledge on mineral nutrition and implication on sheep and goat productivity in Marsabit South District, Kenya. Livestock Research for Rural Development 24(4). https://lrrd.org/lrrd24/4/leng24057.htm — открыт и сверен 14.11.2026.
52. Ndiema E., Dillian C. D., Braun D. R. 2010. Interaction and exchange across the transition to pastoralism, Lake Turkana, Kenya. В кн.: Trade and Exchange (Springer), 95–110. https://doi.org/10.1007/978-1-4419-1072-1_6 — открыта аннотация, источники обсидиана не названы.
53. IRI / Mason S. et al. 2019. Рис. 5.4 «Climatological monthly min temp as function of elevation», Ethiopian Highlands, 18 станций, 1981–2010. https://cipha.iri.columbia.edu/ — открыт 14.11.2026; наклона на рисунке нет, число не взято.
54. Wikipedia: статьи Lodwar и Jinka — открыты только чтобы найти первоисточники (NOAA WMO normals 1961–1990, DWD; FAO CLIMWAT 1971–2000); чисел из них не беру.
