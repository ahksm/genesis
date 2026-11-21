# 2. Климат, растительный покров, почвы, горные породы и ископаемые

Коротко. Миру нужны: месячные нормы температуры и осадков на сетке ~1 км, правило «как из нормы сделать погоду дня», поправка температуры на высоту, растительность и почва клетки, и «камень под ногами»: где лежит камень для орудий, соль, охра, глина.
Открытые наборы, чья лицензия допускает продажу программы: CHELSA 2.1 и TerraClimate (CC0), CHIRPS (общественное достояние), ERA5/ERA5-Land (CC BY с 2 июля 2025), Кёппен Beck 2023, RESOLVE Ecoregions 2017, ESA WorldCover 2021, SoilGrids 2.0, Macrostrat (CC BY 4.0), GLiM (CC BY 3.0 — только растр 0,5°; у полной векторной карты лицензия не найдена, исправлено при сверке 15.11.2026), MODIS MCD12Q1 (без ограничений). WorldClim и HWSD 2.0 исключаем: они некоммерческие.
По месту старта нашлись: месячные нормы Лодвара и Локитаунга (FAO), осадки долины Кибиш 320–380 мм в год, огромный разброс по годам (Лодвар: 18,5–472,3 мм), два сезона дождей (пики в апреле и ноябре), экорегионы и почвы (трескающиеся глины-вертисоли в пойме Омо), состав камня орудий Омо-Кибиш (≈70 % кремнистые породы).
Измеренный в Восточной Африке градиент температуры с высотой — 5,8 ± 0,1 °C/км, а не 6,5 °C/км из плана.
Пробелы: месячные нормы Джинки и самой точки Кибиш (хранилища CHELSA, NASA POWER, TerraClimate из этой среды закрыты); лицензия дневного набора CHELSA-W5E5 (найдена при сверке 15.11.2026: CC0); формулы Geng 1986 (заменены опубликованными формулами GWGEN); ближайшие к Кибишу выходы обсидиана.

## Для какого этапа «Планеты» это нужно

| Этап | Что из этой темы |
|---|---|
| 1. Масштаб и ленивый мир | Погода дня из месячных норм, поправка на высоту для клеток 75 м, «спящий район догоняет по сезону». |
| 2. Пакет «Восточная Африка» | Климат CHELSA (1 км), класс Кёппена, экорегион, покров, почвы, литология. |
| 4. Животные | Экорегион и растительность задают корм и укрытия. |
| 5. Предметы, огонь, изобретения | Камень для орудий, охра, глина, соль: где лежат, какого размера куски. |
| 6. Здоровье | Жара, сухость, влажность воздуха как вход для правил здоровья. |
| 7. Опасности | Засухи, разброс осадков по годам, связь с Эль-Ниньо и Индийским океаном, паводки Омо. |
| 8. Вся планета | Тот же климат и литология на всю сушу; руды (MRDS, Macrostrat), уголь и нефть (USGS). |

## Наборы данных

Условия прочитаны мной 14.11.2026. В колонке «Сверено» и ниже знак ✓ значит «открыт и сверен 14.11.2026». «Внутри программы» — можно ли класть сами данные (или их пересчёт) в продаваемую программу.

| Набор | Что даёт | Разрешение/охват | Лицензия (дословно ключевая фраза) | Коммерческое использование | Можно ли поставлять внутри программы | Ссылка на условия | Сверено |
|---|---|---|---|---|---|---|---|
| CHELSA V2.1, климатологии | Месячные tas, tasmax, tasmin, pr, hurs, clt (облачность), sfcWind (ветер), rsds (радиация), pet, cmi, vpd; 1981–2010 и прогнозы до 2071–2100 | «kilometer-scale» (30″), суша | «Creative Commons Zero - No Rights Reserved (CC0 1.0)» | да | да | chelsa-climate.org [1] | ✓ |
| CHELSA-W5E5 v1.0 | Дневные tas, tasmax, tasmin, pr, rsds, 1979–2016 | 30″ … 0,5° | «Creative Commons Zero v1.0 Universal» (поле rightsList в записи DOI 10.48364/ISIMIP.836809.3 в реестре DataCite: cc0-1.0; издатель «ISIMIP Repository», версия 1.0.3). CC BY 4.0 на странице [2] — лицензия статьи | да | да (но объём огромен) | api.datacite.org/dois/10.48364/ISIMIP.836809.3; data.isimip.org/10.48364/ISIMIP.836809 | запись DataCite открыта 15.11.2026; сам сайт ISIMIP закрыт от роботов; исправлено при сверке 15.11.2026 (было «неясно») |
| WorldClim 2.1 | Месячные нормы 1970–2000 | ~1 км | «Redistribution or commercial use is not allowed without prior permission.» | нет (только с разрешения) | нет | worldclim.org/about.html [4] | ✓ |
| ERA5-Land и другие наборы Copernicus CDS | Почасовые температура, осадки, ветер, влажность почвы с 1950 г. | 0,1° | «CC-BY licence»; с 2 июля 2025 CC BY заменила «Licence to use Copernicus Products» | да | да, с указанием авторства | cds.climate.copernicus.eu [5]; forum.ecmwf.int [6] | ✓ |
| TerraClimate | Месячные ряды 1958–2024: tmmx, tmmn, pr, vap, vpd, srad, ws, aet, pet, def, soil, swe, ro, pdsi | 4638 м | «The data set is in the public domain as licensed under the Creative Commons Public Domain (CC0) license.» | да | да | каталог GEE [7] | ✓ (каталог GEE); при сверке 15.11.2026: на странице авторов climatologylab.org/terraclimate.html лицензии нет, вердикт держится на каталоге GEE — перед поставкой взять строку лицензии из метаданных файлов |
| CHIRPS v2.0 | Дневные осадки с 1981 г. | 0,05°, 50° ю. ш. – 50° с. ш. | «This dataset is in the public domain.» «…Pete Peterson has waived all copyright and related or neighboring rights» | да | да | каталог GEE [8] | ✓ (каталог GEE) |
| Köppen-Geiger, Beck et al. 2023 | Класс Кёппена 1901–1930 … 1991–2020, прогнозы до 2071–2099 | 0,01° … 1° | «Freely use, adapt, and share these maps under CC BY 4.0, with attribution to Beck et al. (2023).» | да | да, с авторством | gloh2o.org/koppen [9]; [10]; запись данных: api.figshare.com/v2/articles/21789074 | ✓; при сверке 15.11.2026: на сайте текст называет CC BY 4.0 («for both commercial and non-commercial purposes»), но ссылка под словом «license» ведёт на CC BY-NC 4.0; запись figshare (DOI 10.6084/m9.figshare.21789074.v2) — CC BY 4.0. Файлы брать с figshare |
| Köppen-Geiger, Beck et al. 2018 | Классы 1980–2016 и 2071–2100; точность 80,0 % | 0,0083° | запись данных на figshare (DOI 10.6084/m9.figshare.6396959): поле license = «CC BY 4.0»; на странице статьи лицензия данных не указана | да | да, с авторством | nature.com [11]; api.figshare.com/v2/articles/6396959 | запись figshare открыта 15.11.2026; исправлено при сверке 15.11.2026 (было «неясно») |
| RESOLVE Ecoregions 2017 | 846 экорегионов, 14 биомов, 8 царств | полигоны | «Terms of Use: CC-BY-4.0» | да | да, с авторством | каталог GEE [12] | ✓ (каталог GEE) |
| ESA WorldCover 2021 v200 | 11 классов покрова | 10 м; 124 ГБ | «Creative Commons Attribution 4.0 International» | да | да, с авторством | zenodo.org/records/7254221 [13] | ✓ |
| MODIS MCD12Q1 v061 | Ежегодный покров (IGBP и др.) с 2001 г. | 500 м | «This dataset is openly shared, without restriction, in accordance with the EOSDIS Data Use and Citation Guidance.» | да | да | earthdata.nasa.gov [15] | ✓ |
| SoilGrids 2.0 | pH, углерод, плотность, камни, песок, пыль, глина, ёмкость обмена, азот; 6 глубин | 250 м | «The SoilGrids maps are publicly available under the CC-BY 4.0 License.» | да | да, с авторством | docs.isric.org [16] | ✓ |
| HWSD v2.0 (FAO, IIASA) | Почвенные единицы, 7 слоёв | ~1 км | «Attribution-NonCommercial-ShareAlike 3.0 International (CC BY-NC-SA 3.0)» (ссылка в той же записи ведёт на 4.0) | нет | нет | data.moa.gov.et (зеркало метаданных FAO) [18] | ✓ (зеркало; сайты FAO и IIASA закрыты от роботов) |
| GLiM v1.0, растр 0,5° (запись PANGAEA) | Породы на поверхности: 16 классов, ещё 12 и 14 подклассов. Запись называется «Global Lithological Map Database v1.0 (gridded to 0.5° spatial resolution)», файл 37,8 КБ: это сетка ~55 км, а не сама карта | глобально, 0,5° | «Creative Commons Attribution 3.0 Unported (CC-BY-3.0)» | да | да, с авторством | doi.pangaea.de/10.1594/PANGAEA.788537 [17] | ✓; исправлено при сверке 15.11.2026: лицензия CC BY 3.0 относится только к растру 0,5° |
| GLiM v1.0, полная векторная карта | 1 235 400 полигонов (файл «LiMW_GIS 2015.gdb») | глобально, полигоны | на странице Университета Гамбурга лицензии нет: только ссылка на файл и на заказ карты в CCGM | неясно | неясно: до письменного ответа авторов не брать | geo.uni-hamburg.de/geologie/forschung/aquatische-geochemie/glim.html | страница открыта 15.11.2026, условий нет; строка добавлена при сверке 15.11.2026 |
| USGS MRDS | Месторождения и проявления; 304 643 записи с классом качества A–E | точки | на странице нет; политика USGS: данные, целиком сделанные USGS, — CC0 [22] | скорее да | скорее да; сверить метаданные | mrdata.usgs.gov/mrds [19] | открыт; по общей политике |
| USGS World Petroleum Assessment 2000 | 159 нефтегазовых систем, 270 единиц оценки, 96 стран | полигоны, таблицы | на страницах нет; политика USGS — CC0 | скорее да | скорее да | pubs.usgs.gov/dds/dds-060 [24] | открыт; по общей политике |
| USGS World Coal Quality Inventory | 1580 проб угля из 56 стран | точки | на странице нет | неясно (скорее да) | неясно | usgs.gov [25] | открыт; лицензии нет |
| Macrostrat | Геологические карты и разрезы из многих источников | разное | «Data are licensed CC BY 4.0: attribute Macrostrat and the original data sources.» | да | да, с авторством Macrostrat и исходных карт | macrostrat.org/about [26] | ✓ |

Для продажи: почти всё — CC BY, значит в программе нужен экран «Источники данных» с авторами и лицензиями. CC0 и общественное достояние (CHELSA, TerraClimate, CHIRPS) этого не требуют.

## Числа для мира

### А. Место старта и ближайшие станции

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Координаты стоянок | KHS: 5°24,152′ с. ш., 35°55,812′ в. д., 432 м; AHS: 5°26,037′, 35°55,171′, 412 м; BNS: 5°24,462′, 35°53,975′, 424 м | Омо-Кибиш | Shea 2008 [34] | ✓ |
| Станция Оморате | 4,803° с. ш., 36,0538° в. д.; высота «365» (по смыслу м); «Steppe - Hot arid»; с 2010 г.; норм на странице нет | Ближайшая к дельте Омо станция Эфиопии | EMI [30] | ✓ |
| Станция Лодвар | WMO 63612, 515 м; в таблице «3.07» и «35.37» — по нашему прочтению градусы и минуты (3°07′ с. ш., 35°37′ в. д.); ≈257 км от KHS (наш расчёт) | Запад Туркана | FAO [28] | ✓ |
| Станция Локитаунг | WMO 63610, 730 м | Северо-запад Туркана | FAO [28] | ✓ |

### Б. Климат низовьев Омо и озера Туркана

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Осадки по месяцам, Лодвар | 15, 8, 27, 56, 27, 6, 23, 10, 2, 9, 21, 16 мм (январь → декабрь); год 220 мм; период не указан | Лодвар | FAO, табл. 3.2 [28] | ✓ |
| Средний максимум, Лодвар | 35,5; 36,5; 36,0; 35,0; 34,8; 34,1; 33,0; 33,3; 34,8; 35,2; 34,6; 34,5 °C; год 34,8 | Лодвар | FAO [28] | ✓ |
| Средний минимум, Лодвар | 22,2; 23,1; 24,3; 24,3; 24,6; 24,0; 23,5; 23,5; 23,8; 24,5; 23,5; 22,6 °C; год 23,7 (средняя за год 29,2) | Лодвар | FAO [28] | ✓ |
| Испаряемость, Лодвар | 167–208 мм в месяц; год 2249 мм — примерно в 10 раз больше осадков (наш расчёт) | Лодвар | FAO [28] | ✓ |
| Осадки по месяцам, Локитаунг | 12, 17, 53, 119, 47, 22, 32, 13, 7, 13, 32, 28 мм; год 395 мм; испаряемость 2148 мм | Локитаунг | FAO [28] | ✓ |
| Годовые осадки и жара в долине Кибиш | 320–380 мм; средний максимум 40 °C | Низовья Омо | Assefa, Yirga, Reed 2008 [35] | ✓ |
| Оценка Бутцера для нижнего Омо | осадки «about 350 to 600 mm» (выведено по северу Кении); средние месячные температуры, «вероятно», 26–29 °C; суточный размах 9–15 °C | Низовья Омо | Butzer 1970 [29] | ✓ (скан с ошибками распознавания) |
| Годовые осадки на берегах Туркана | Todenyang 324, Ileret 280, Alia Bay 240, Lodwar 192, Loiyangalani 152 мм; среднее 238 | Береговые станции | Avery & Tebbs 2018 [27] | ✓ |
| Разброс годовых осадков | 18,5–472,3 мм/год | Лодвар, с 1921 г. | Avery & Tebbs 2018 [27] | ✓ |
| Отдельные годы | 1974: Longech 214,7, Kalokol 201,0, Lodwar 290,3 мм; 1973: Kalokol 129,4 мм | Запад Туркана | Avery & Tebbs 2018 [27] | ✓ |
| Ливень-исключение | ноябрь 1961: Локитаунг 302 мм при норме ноября 39 мм | Север Кении | Nicholson 2017 [32] | ✓ |
| Осадки над озером | береговые +30 % (допущение авторов); спутник: 298–811 мм/год | Озеро Туркана | Avery & Tebbs 2018 [27] | ✓ |
| Осадки в верховьях Омо | до 1900 мм/год на нагорье; 1087,5 мм/год у Kuraz (06.2012–02.2015) | Бассейн Омо | Avery & Tebbs 2018 [27] | ✓ |
| Испарение с озера | принято 3029 мм/год (8,3 мм/сут); другие оценки 2160–3200 (и завышенная 5800) | Озеро Туркана | Avery & Tebbs 2018 [27] | ✓ |
| Доля Омо в притоке озера | >80 %, в среднем 20,0 км³/год (модель, 1993–2014) [27]; «perhaps 80-90 per cent» [29] | Озеро Туркана | [27]; [29] | ✓ |
| Уровень озера | годовой ход 80–90 см, от года к году — как минимум вдвое больше; болота дельты под водой 2–5 месяцев в году | Дельта Омо | Butzer 1970 [29] | ✓ |
| Река Кибиш | паводок после весеннего равноденствия, обычно сухая; Омо — единственная постоянная река нижнего бассейна | Низовья Омо | Butzer 1970 [29] | ✓ |
| Потепление | ≈ +1 °C воздуха и воды с 1972 г. | Озеро Туркана | Avery & Tebbs 2018 [27] | ✓ |
| Климат прошлого | формация Кибиш отлагалась при условиях влажнее нынешних | Формация Кибиш | Fleagle et al. 2008 [36] | ✓ |

### В. Сезоны дождей и разброс по годам

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Пики дождей | нагорье — один пик (июль–август); низовья Омо и озеро — два: апрель и ноябрь | Бассейн Омо–Туркана | Avery & Tebbs 2018 [27] | ✓ |
| Дожди в дельте Омо | в основном грозы с конца марта до начала июня; менее надёжные — июль–август и октябрь–декабрь | Низовья Омо | Butzer 1970 [29] | ✓ |
| Сезоны юга Эфиопии | дожди Ganna (март–май) и Hagayya (сентябрь–ноябрь); сухие Bona (декабрь–февраль) и Adolessa (июнь–август); Ganna в целом суше Hagayya; годы засух: 1984, 1985, 1992, 1999, 2000, 2001, 2011 | Борана, 8 станций, 1981–2018 | Worku 2024 [33] | ✓ |
| Сроки сезонов | длинные дожди в среднем 25 марта – 21 мая; короткие 23 октября – 26 декабря | Кения, север Танзании | Nicholson 2017 со ссылками на Camberlin и др. [32] | ✓ (по обзору) |
| Сила сезонов | MAM — в среднем чуть меньше 2 мм/сут, до 4; OND — примерно вдвое слабее | Бассейн Turkwel, CHIRPS 1981–2016 | Hirpa et al. 2018 [31] | ✓ |
| Какой сезон ненадёжнее | «The long rains are more reliable»; разброс 77 % (короткие) и 38 % (длинные) — какая это мера, не сказано; средние 226 и 357 мм | Кения, север Танзании | Nicholson 2017 [32] | ✓ |
| Связь с океанами | короткие дожди: корреляция с индексом IOD 0,80, с востоком Тихого океана 0,64 (1979–2012); за 1874–2012: IOD 0,61, Niño 3.4 0,49 | Восточная Африка | Nicholson 2017 [32] | ✓ |
| Доля Эль-Ниньо | «ENSO and the wind shear together explain almost 55%» межгодовой дисперсии [32]; «до 50 %» — у [27] со ссылкой на другие работы | Восточная Африка | [32]; [27] | ✓ |
| Тренд у Туркана | спад примерно с 300 до 140 мм за 1979–2012 (регрессия; сезон в этой фразе не назван) | Бассейн Туркана | Nicholson 2017 [32] | ✓ |
| Отказы сезонов | один или оба сезона часто не приходят | Экорегион AT0711 | WWF [39] | ✓ |
| Коэффициент вариации осадков | за год 17,79–29,93 % по станциям (наибольший — Jinka, наименьший — Erbore, как в тексте); по сезонам: весна (Belg, март–май) 21,23–41,56 %, лето (Kiremt, июнь–август) 36,38–122,00 %, осень (сентябрь–ноябрь) 32,37–68,08 %; декабрь–февраль дают 11,3 % осадков | Юго-запад Эфиопии, в т. ч. Jinka и Omorate; 1983–2016, данные NMA + ENACTS | статья 2023 г. [58] | ✓ (страница аннотации и части текста) |

### Г. Высота и температура

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Современный градиент | −5,8 ± 0,1 °C/км (Рувензори −5,9; станции GSOD и реанализ NCEP −5,8) | Восточная Африка | Loomis et al. 2017 [40] | ✓ |
| Градиент в последний ледниковый максимум | −6,7 ± 0,3 °C/км | Восточная Африка | Loomis et al. 2017 [40] | ✓ |
| Градиент у вершины Килиманджаро | −0,75 °C/100 м (5603–5873 м); в дожди сильнее, утром в 2–4 раза сильнее, после 16:00 почти исчезает | Ледник Керстен | Mölg et al. 2020 [41] | ✓ |

### Д. Как делать погоду дня из месячных норм

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| WGEN | цепь Маркова «сухо/мокро» + количество дождя; Tmax, Tmin, радиация — со средними и разбросом, разными для сухих и мокрых дней; помесячно p01, p11, гамма (2 параметра), косинусные кривые температуры; оценка — по дневным рядам | Общая модель | Richardson 1981 [42]; Semenov et al. 1998 [43] | ✓ ([42] — аннотация) |
| Связь вероятностей | доля мокрых дней π = p01 / (1 + p01 − p11); r1 = p11 − p01; гамма: µ = αβ, σ² = αβ² | Цепь 1-го порядка | Wilks & Wilby 1999 [44] | ✓ |
| Слабые места | межгодовой разброс меньше реального; мало длинных засух | Генераторы типа WGEN | Wilks & Wilby 1999 [44] | ✓ |
| GWGEN: вероятности из доли мокрых дней f | p11 = 0,2549 + 0,7451·f; p101 = 0,8463·f; p001 = 0,7240·f (p11 — «a wet day being followed by a wet day»; p101 — мокрый, сухой, мокрый; p001 — «two dry days being followed by a wet day») | 9508 станций GHCN-Daily | Sommer & Kaplan 2017, ур. 1–3 [47] | ✓ |
| GWGEN: количество дождя | масштаб гамма θ = 1,262 × средний дождь мокрого дня (R² = 0,936); форма α = 1/1,262 ≈ 0,79 (постоянная) | то же | [47], ур. 7–8 | ✓ |
| GWGEN: вход и выход | вход — небольшой набор месячных средних; выход — дневные Tmin, Tmax, осадки, облачность, ветер; облачность и ветер — по 6978 станциям EECRA; проверка на 921 отложенной станции | весь мир | [47] | ✓ |
| Метод Geng et al. 1986 | обе вероятности переходов — из среднего числа дождливых дней месяца; вход: 12 сумм + 12 чисел дождливых дней; формулы не прочитаны | любые станции | по вторичным: [46] | частично |
| MarkSim | цепь 3-го порядка; >9200 станций в 664 кластерах; параметры из месячных осадков, температуры, амплитуды, высоты, широты; сетка 10′ | Африка, Латинская Америка | Jones & Thornton 1999, 2000 [45] | ✓ (аннотации) |

### Е. Экорегионы, растительность и почвы у Омо–Туркана

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Экорегион дельты и озера | AT1313 Masai xeric grasslands and shrublands: «encompasses most of Lake Turkana and the Omo River Delta»; 39 000 кв. миль (≈101 000 км², наш пересчёт) | Туркана, дельта Омо | WWF [37] | ✓ |
| Климат AT1313 | осадки 200–400 мм/год; короткий сезон дождей март–июнь; средний максимум ~30 °C, минимум 18–21 °C; высоты в основном 200–700 м | AT1313 | WWF [37] | ✓ |
| Растения AT1313 | травы *Aristida adscensionis*, *A. mutabilis*; кустарнички *Duosperma eremophilum*, *Indigofera spinosa* (на дюнах); у берега — злаки и пальма дум *Hyphaene thebaica* | AT1313 | WWF [37] | ✓ |
| Соседний экорегион к востоку | AT0715 Somali Acacia-Commiphora bushlands and thickets, «bound on the west by the Omo River»: *Acacia*, *Commiphora*, *Euphorbia*, *Aloe*, *Boscia*, *Dobera*, *Salvadora*, *Grewia*; максимум ~30 °C, минимум 15–18 °C | Восточнее Омо | WWF [38] | ✓ |
| Соседний экорегион к югу и западу | AT0711 Northern Acacia-Commiphora bushlands and thickets: ~200 мм у Туркана, до ~600 мм; *Acacia*, *Commiphora*, *Boswellia*; травы *Aristida*, *Stipa*, *Chloris* | Север Кении и соседи | WWF [39] | ✓ |
| Растительность долины Кибиш | в излучинах — леса от сомкнутых до разреженных; дальше — кустарник, травы, заросли | Низовья Омо | Assefa et al. 2008 [35] | ✓ |
| Растительность дельты | галерейные леса на прирусловых валах; осока, рогоз, тростник на заливаемых равнинах | Дельта Омо | Butzer 1970 [29] | ✓ |
| Склон у AHS; леса как убежище | «a steep, thorn-covered slope»; приречные леса могли быть убежищем в засухи | Омо-Кибиш | Shea 2008 [34] | ✓ |
| Почвы поймы | тёмные трескающиеся глины (вертисоли) в пойме Омо, низовьях Кибиша, на равнинах Alabilab и Lotigipi; трещины в сухой сезон на 50–120 см | Низовья Омо | Butzer 1970 [29] | ✓ |
| Свойства почв дельты | органики «seldom exceeds 3-5 per cent»; pH болотных глин ~6,0, других речных наносов 6,5–7,2; в погребённой почве глины 45,5 % против 40,5 % в исходной породе | Дельта Омо | Butzer 1970 [29] | ✓ |
| Почвы вокруг озера | AT1313: голая скала, литосоли, солончаки, йермосоли, регосоли; AT0711: энтисоли в бассейне Туркана, вертисоли по западным окраинам; AT0715: ксеросоли, йермосоли | Бассейн Туркана | WWF [37][38][39] | ✓ |
| Точность WorldCover | 76,7 % (карта 2021 v200) | весь мир | [14] | ✓ |

### Ж. Камень для орудий у Омо-Кибиш

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Откуда сырьё | «relatively high-quality raw materials procured as pebbles from local gravels» — галька из гравиев члена I формации Кибиш | Все три стоянки | Shea 2008 [34] | ✓ |
| Состав гравиев | большинство галек — базальт и риолит с плохим раковистым изломом; мелкозернистые базальт и риолит найти нетрудно; кремнистые породы есть везде, но мелкими кусками | Формация Кибиш | Shea 2008 [34] | ✓ |
| Орудия KHS (n = 150) | яшма 27 %, кремень (chert) 26 %, халцедон 16 %, прочие скрытокристаллические 3 %; базальт 10 %, сланец 8 %, риолит 5 %, неопр. вулканические 6 % | KHS | Shea 2008, табл. 11 [34] | ✓ |
| Орудия AHS (n = 909) | кремень ~44 % (в тексте 43 %); затем риолит и розовый сланец; ~70 % «качественных» пород | AHS | Shea 2008 [34] | ✓ |
| Орудия BNS (n = 720) | кремень 39 %, халцедон 14 %, яшма 13 %, прочие скрытокристаллические 4 %; риолит 18 %, базальт 7 %, неопр. вулканические 4 %, сланец 1 % | BNS | Shea 2008 [34] | ✓ |
| Доля качественного камня | 60–95 % изделий на памятник | Омо-Кибиш | Shea 2008 [34] | ✓ |
| Размер кусков | >85 % нуклеусов меньше 50 см³; средний 25 см³ (мелкая галька) | Омо-Кибиш | Shea 2008 [34] | ✓ |
| Опал | 26 обломков; ближайший источник — отложения горячих источников в 20 км к северу; в гравиях члена I нет | KHS, AHS | Shea 2008 [34] | ✓ |
| Обсидиан у Кибиша | крупные куски в формации Кибиш редки | Омо-Кибиш | Shea 2008 [34] | ✓ |

### З. Обсидиан, охра, соль, глина в Восточной Африке

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Обсидиан Эфиопии | в основном Афар и Главный Эфиопский рифт; используется с раннего каменного века, обычен в среднем; скребки делали до недавнего времени | Эфиопия | Negash 2022 [48] | ✓ (аннотация) |
| Пригодные источники центра рифта | Worja, Alutu, Bericcia — «артефактного» качества; Butajira — порфировый, непригоден | Район озера Зивай | Negash et al. 2010 [49] | ✓ |
| Расстояние до источника | Alutu ~30 км к юго-востоку от стоянок; у Aduma ближайший обсидиан ~30 км | Эфиопский рифт | [49]; Yellen et al. 2005 [50] | ✓ |
| Обсидиан у Туркана (голоцен) | Dongodien: 85 % из 294 изделий — обсидиан; Jarigole (245 изделий): предпочтение обсидиану и больше базальтовой гальки | Восточный берег Туркана, ранние скотоводы | Goldstein [57] | ✓ |
| Дальний перенос камня | ≥25–50 км; 295–320 тыс. лет назад; там же красная краска из железистых пород | Олоргесайли, Кения | Brooks et al. 2018 [51] | ✓ (аннотация) |
| Охра Порк-Эпик | 4213 кусков, 39,97 кг; гематит, гётит, кварц; с ≥45 тыс. лет назад, пик ~40 тыс.; лучшая охра в основном не совпадает с местными пробами | Дыре-Дауа, Эфиопия | Rosso et al. 2023 [52] | ✓ |
| Соль Данакиля | толща эвапоритов ~400 м; вершина Даллол на 80–90 м ниже уровня моря | Афар | Mège et al. 2023 [53] | ✓ |
| Солевой кратер Boke | кратер с озером, 4,080° с. ш., 37,420° в. д.; *Suaeda monoica* используют при добыче соли | Борана | Dime et al. 2012 [54] | ✓ |
| Соль в дельте Омо | натриевые соли с небольшой примесью гипса выпадают в высыхающих прудах, особенно при спаде озера | Дельта Омо | Butzer 1970 [29] | ✓ |
| Солонцы и солёные растения | солонцы вдоль водопоев; солёные растения, солёную воду и солонцы используют 96 %, 92 % и 90 % опрошенных; натрий: *Salsola dendroides* 54, *Dactyloctenium* spp. 28, *Lycium europaeum* 24, *Salvadora persica* 15, *Indigofera hochstetteri* 1 г/кг сухого вещества | Марсабит, север Кении | Lengarite et al. 2012 [55] | ✓ |
| Глина у Омо | тонкослоистая бурая глина между протоками дельты; массивные известковые трескающиеся глины в заливе Сандерсона; монтмориллонитовые глины в дельте и заливе; бурая пылеватая глина в старицах | Дельта Омо | Butzer 1970 [29] | ✓ |
| Расстояния от KHS | до кратера Boke ≈ 220 км; до Даллола ≈ 1100 км; до Лодвара ≈ 257 км | — | наш расчёт по [28], [34], [53], [54] | расчёт |

### И. Глобальные данные о недрах

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Записей в MRDS | 304 643, у каждой класс качества A–E | весь мир | USGS [21] | ✓ |
| Состояние MRDS | обновления прекращены в 2011 г.; «large, complex, and somewhat problematic»; «most thoroughly within the U.S.» | весь мир | [19]; [20] | ✓ |
| Нефть и газ | 159 систем, 270 единиц оценки, 96 стран + 2 совместные зоны | весь мир | USGS DDS-60 [24] | ✓ |
| Уголь | 1580 проб из 56 стран | весь мир | USGS WoCQI [25] | ✓ |

## Как это перевести в правила мира

- **Пакет «Земля», 1 км (заранее).** На клетку: 12 месячных tas, tasmax, tasmin, pr, а также hurs, clt, sfcWind, rsds (CHELSA); класс Кёппена (Beck 2023); экорегион (RESOLVE); доли покрова (WorldCover, свёрнутый с 10 м); верхний слой почвы (песок, глина, камни, pH, углерод — SoilGrids); класс пород (GLiM). Высота — из темы о рельефе.
- **Проверка пакета.** Значения CHELSA в клетке Лодвара сравнить с таблицей FAO (раздел Б). Расхождение больше ~1 °C или ~30 % осадков — повод искать ошибку.
- **Параметры погоды (заранее, на клетку 1 км или зону).** Доля мокрых дней f по месяцам — из CHIRPS за 1981–2010 (в CHELSA её нет). Из f — p11, p101, p001 и гамма по GWGEN (раздел Д). Средние и разброс Tmax/Tmin — отдельно для сухих и мокрых дней.
- **Погода дня (на лету).** Чистая функция (зерно мира, зона, дата). Ничего не хранить.
- **Разброс по годам (заранее, малый файл).** Генераторы его занижают [44], а у Туркана он огромен. Предлагаю таблицу годовых и месячных отклонений из TerraClimate (CC0, 1958–2024) по крупным районам; зерно мира выбирает «какой реальный год» идёт. Засухи придут с реальной частотой и сразу на весь район.
- **Клетка 75 м (на лету).** Температура = значение клетки 1 км + 5,8 °C/км × (высота клетки 1 км − высота клетки 75 м). Осадки — как у клетки 1 км.
- **Озеро и паводки.** Годовой ход уровня Туркана ~80–90 см, паводок Кибиша после равноденствия [29] — вход для темы о воде.
- **Камень (на лету из литологии и гравиев).** Клетка 75 м получает «что лежит на земле» по классу GLiM и близости реки (исправлено при сверке 15.11.2026: под открытой лицензией есть только растр GLiM 0,5°; у полной векторной карты лицензия не найдена — см. таблицу наборов); для гравиев Кибиша есть реальный состав (раздел Ж). Каждому камню — физические свойства (излом, размер куска), а не ярлык «годен для орудий»: агенты сами узнают, что бьётся лучше.
- **Пометка «достроено».** Всё, что не взято прямо из данных (например, «в известняках бывают кремнёвые желваки», «в кислых вулканитах бывает обсидиан»), хранится с флагом `достроено` и уровнем уверенности; такие места не выдаются за реальные.
- **Соль, охра, глина.** Соль — известные места (Данакиль, кратер Boke) + корки у высыхающих водоёмов и солонцы у водопоев (правило, «достроено»). Глина — вертисоли поймы и глины дельты (SoilGrids + литология). Охра — по железистым породам («достроено»).
- **Пашня и города.** WorldCover и MODIS показывают сегодняшние поля и застройку: в пакете заменять их естественным покровом экорегиона.
- **Руды (этап 8).** MRDS как точки; вне США дополнять по литологии с пометкой «достроено».

## Спорное и вопросы к владельцу

1. **Климат какой эпохи?** Данные — современные (1981–2010), а формация Кибиш отлагалась при условиях влажнее нынешних [36]. Варианты: (а) современный климат; (б) современный + ползунок «влажнее/суше». Предлагаю (а): «Планета» утверждена как современная Земля; ползунок — позже.
2. **Градиент с высотой.** В плане 6,5 °C/км; измерено 5,8 ± 0,1 [40]. Предлагаю 5,8 для тропиков; высота уже учтена в CHELSA, градиент нужен только внутри клетки 1 км.
3. **Погода: генератор или реальные годы?** (а) GWGEN из месячных норм + реальные годовые отклонения TerraClimate; (б) дневные ряды CHELSA-W5E5 (1979–2016). Предлагаю (а): мало места, формулы опубликованы, лицензии чистые; у (б) огромный объём (лицензия — CC0 по записи DataCite; исправлено при сверке 15.11.2026).
4. **Кёппен: 2023 или 2018?** Предлагаю Beck 2023: CC BY 4.0 сказано прямо, есть 1991–2020.
5. **Почвы: SoilGrids или HWSD?** HWSD 2.0 — некоммерческая. Предлагаю только SoilGrids 2.0.
6. **Обсидиан у старта.** Ближайшие к Кибишу выходы не найдены; в гравиях Кибиша крупный обсидиан редок [34], а у восточного берега Туркана в голоцене он основной камень [57]. Варианты: (а) в долине Омо только реальная галька гравиев; (б) «достроенный» выход у ближайших вулканов. Предлагаю (а) сейчас (честнее к данным), (б) — после отдельного поиска.
7. **Экран авторов данных.** Почти все наборы — CC BY. Предлагаю сделать экран на этапе 2.
8. **MRDS и уголь USGS без лицензии на странице.** Политика USGS — CC0. Предлагаю брать только для этапа 8, прочитав метаданные набора.

## Чего не нашлось или не удалось открыть

- **Месячные нормы Джинки, Оморате, Калокола и точки Кибиш.** Хранилище CHELSA, NASA POWER и сайт TerraClimate закрыты из этой среды (прокси 403); FAO CLIMWAT — только через программу FAO; у станции Оморате норм на сайте нет [30]. Нужно извлечь 12 значений tasmin, tasmax, pr из CHELSA для точки KHS на машине владельца или в следующем запуске.
- **Период таблицы FAO для Лодвара** не указан [28]; 220 мм (FAO) и 192 мм (Avery & Tebbs) — разные периоды.
- **Число дождливых дней по месяцам** у Лодвара и Кибиша — не найдено (брать из CHIRPS).
- **Коэффициент вариации годовых осадков** по отдельным станциям (Лодвар, Jinka, Omorate) — не найден; есть диапазон по юго-западу Эфиопии [58], размах у Лодвара [27] и разброс сезонов для Кении [32]. Авторы статьи [58] на открытой странице не названы.
- **Формулы Geng et al. 1986** — статья закрыта; заменены формулами GWGEN [47].
- **Лицензия HWSD 2.0 у первоисточника** — сайты FAO, IIASA закрыты от роботов. Лицензия CHELSA-W5E5 найдена в реестре DataCite: CC0 1.0 (исправлено при сверке 15.11.2026); сам сайт ISIMIP закрыт от роботов.
- **Ближайшие к Кибишу выходы обсидиана**, ранняя охра у Омо — не найдены (у Ndiema et al. 2010 [56] открыта только аннотация).
- **Список 16 классов GLiM**, **точность WorldCover по Африке** — не сверены.
- **Wikipedia** (Lodwar, Jinka) открыта только для поиска первоисточников; числа оттуда не взяты. Рисунок IRI по Эфиопскому нагорью (18 станций, 1981–2010, https://cipha.iri.columbia.edu/) открыт, но наклона на нём нет.

## Источники

Знак ✓ = «открыт и сверен 14.11.2026» (я открыл источник и сам прочитал число или условия). Иное сказано словами.

1. Karger D. N. et al. CHELSA climatologies V2.1, страница набора. https://www.chelsa-climate.org/datasets/chelsa_climatologies ; статья Karger et al. 2017, Scientific Data 4:170122, https://doi.org/10.1038/sdata.2017.122 ; данные https://doi.org/10.16904/envidat.228 — страница ✓; статья 2017 не открыта.
2. Karger D. N., Lange S., Hari C., Reyer C. P. O., Conrad O., Zimmermann N. E., Frieler K. 2023. CHELSA-W5E5: daily 1 km meteorological forcing data for climate impact studies. Earth System Science Data 15:2445–2464. https://essd.copernicus.org/articles/15/2445/2023/ ; данные https://doi.org/10.48364/ISIMIP.836809.3 — ✓.
3. ISIMIP: описание CHELSA-W5E5 https://isimip.pik-potsdam.de/gettingstarted/input-data-bias-adjustment/details/107 ; Licenses for publicly available ISIMIP data https://www.isimip.org/gettingstarted/terms-of-use/licenses-publicly-available-isimip-data — ✓; data.isimip.org — не удалось открыть.
4. WorldClim, About. https://worldclim.org/about.html — ✓.
5. Copernicus CDS, ERA5-Land hourly data from 1950 to present. https://cds.climate.copernicus.eu/datasets/reanalysis-era5-land — ✓.
6. ECMWF Forum, CC-BY licence to replace Licence to use Copernicus Products on 02 July 2025. https://forum.ecmwf.int/t/cc-by-licence-to-replace-licence-to-use-copernicus-products-on-02-july-2025/13464 — ✓.
7. Abatzoglou J. T. et al. TerraClimate, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/IDAHO_EPSCOR_TERRACLIMATE — ✓.
8. Funk C. et al. CHIRPS Daily v2.0, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/UCSB-CHG_CHIRPS_DAILY — ✓.
9. GloH2O, Köppen-Geiger maps. https://www.gloh2o.org/koppen/ — ✓.
10. Beck H. E. et al. 2023. High-resolution (1 km) Köppen-Geiger maps for 1901–2099 based on constrained CMIP6 projections. Scientific Data 10:724. https://doi.org/10.1038/s41597-023-02549-6 — ✓.
11. Beck H. E. et al. 2018. Present and future Köppen-Geiger climate classification maps at 1-km resolution. Scientific Data 5:180214. https://doi.org/10.1038/sdata.2018.214 — ✓.
12. Dinerstein E. et al. RESOLVE Ecoregions 2017, каталог Google Earth Engine. https://developers.google.com/earth-engine/datasets/catalog/RESOLVE_ECOREGIONS_2017 — ✓.
13. Zanaga D. et al. 2022. ESA WorldCover 10 m 2021 v200. Zenodo. https://zenodo.org/records/7254221 — ✓.
14. ESA WorldCover 2021, сайт проекта. https://worldcover2021.esa.int — ✓; руководство пользователя (pure.iiasa.ac.at) — не удалось открыть.
15. NASA Earthdata, MCD12Q1 v061. https://earthdata.nasa.gov/data/catalog/lpcloud-mcd12q1-061 — ✓.
16. ISRIC, SoilGrids — global gridded soil information. https://docs.isric.org/globaldata/soilgrids/ — ✓.
17. Hartmann J., Moosdorf N. 2012. Global Lithological Map Database v1.0. PANGAEA. https://doi.org/10.1594/PANGAEA.788537 — ✓.
18. FAO & IIASA 2023. Harmonized World Soil Database version 2.0. https://doi.org/10.4060/cc3823en ; метаданные https://data.moa.gov.et/dataset/harmonized-world-soil-database-hwsd-version-2-0 — ✓; то же в https://gee-community-catalog.org/projects/hwsd/ — открыт 14.11.2026; https://pure.iiasa.ac.at/18595 — не удалось открыть.
19. USGS, Mineral Resources Data System (MRDS). https://mrdata.usgs.gov/mrds/ — ✓.
20. USGS ScienceBase, MRDS. https://www.sciencebase.gov/catalog/item/4f4e4882e4b07f02db516e09 — ✓.
21. USGS, Record quality tables for the Mineral Resources Data System. https://catalog.data.gov/dataset/record-quality-tables-for-the-mineral-resources-data-system — ✓.
22. USGS, Data Licensing. https://www.usgs.gov/data-management/data-licensing — ✓.
23. data.gov, World Petroleum Assessment 2000 Tabular Datasets. https://catalog.data.gov/dataset/world-petroleum-assessment-2000-tabular-datasets — открыт 14.11.2026 (лицензии нет).
24. USGS World Energy Assessment Team 2000. World Petroleum Assessment 2000, DDS-60, Executive Summary. https://pubs.usgs.gov/dds/dds-060/ESpt2.html — ✓.
25. USGS, World Coal Quality Inventory. https://www.usgs.gov/centers/eersc/science/world-coal-quality-inventory — ✓.
26. Macrostrat, About. https://web.production.svc.macrostrat.org/about — ✓.
27. Avery S. T., Tebbs E. J. 2018. Lake Turkana, major Omo River developments, associated hydrological cycle change and consequent lake physical and ecological change. Journal of Great Lakes Research 44:1164–1182. https://doi.org/10.1016/j.jglr.2018.08.014 (открыт PDF на turkanabasin.org) — ✓.
28. FAO. Agro-ecological land resources assessment for agricultural development planning: a case study of Kenya. Technical Annex 1 (World Soil Resources Reports 71/1), табл. 3.2. https://www.fao.org/4/t0732e/T0732E04.htm — ✓ (год на открытой странице не указан).
29. Butzer K. W. 1970. Contemporary depositional environments of the Omo Delta. Nature 226:425–430. https://sites.utexas.edu/butzer/wp-content/uploads/sites/6106/2017/07/Butzer-1970-ContemporaryOmoDelta.pdf — ✓ (скан; числа, искажённые распознаванием, не взяты).
30. Ethiopian Meteorological Institute, Station Detail: Omorate. https://www.ethiomet.gov.et/stations/44 — ✓.
31. Hirpa F. A., Dyer E. et al. 2018. Hydro-climatic risks to water security in the Turkwel river basin (REACH working paper). https://reachwater.org.uk/wp-content/uploads/2018/03/Hirpa_Dyer_and-others-_Hydroclimate_15Feb2018.pdf — ✓.
32. Nicholson S. E. 2017. Climate and climatic variability of rainfall over eastern Africa. Reviews of Geophysics 55:590–635. https://doi.org/10.1002/2016RG000544 (открыт PDF на courses.seas.harvard.edu) — ✓ (последние ~6 % текста не прочитаны).
33. Worku M. A. 2024. Spatiotemporal analysis of drought severity using SPI and SPEI: case study of semi-arid Borana area, southern Ethiopia. Frontiers in Environmental Science 12:1337190. https://doi.org/10.3389/fenvs.2024.1337190 — ✓.
34. Shea J. J. 2008. The Middle Stone Age archaeology of the Lower Omo Valley Kibish Formation: excavations, lithic assemblages, and inferred patterns of early Homo sapiens behavior. Journal of Human Evolution 55:448–485. https://doi.org/10.1016/j.jhevol.2008.05.014 (открыт PDF на in-africa.org) — ✓.
35. Assefa Z., Yirga S., Reed K. E. 2008. The large-mammal fauna from the Kibish Formation. Journal of Human Evolution 55:501–512. https://doi.org/10.1016/j.jhevol.2008.05.015 — ✓.
36. Fleagle J. G., Assefa Z., Brown F. H., Shea J. J. 2008. Paleoanthropology of the Kibish Formation, southern Ethiopia: Introduction. Journal of Human Evolution 55:360–365. https://doi.org/10.1016/j.jhevol.2008.05.007 — ✓.
37. WWF, Masai xeric grasslands and shrublands (AT1313). https://ecoregions.worldwildlife.org/ecoregions/at1313 — ✓.
38. WWF, Somali Acacia-Commiphora bushlands and thickets (AT0715). https://ecoregions.worldwildlife.org/ecoregions/at0715 — ✓ (страница архивная, не обновляется).
39. WWF, Northern Acacia-Commiphora bushlands and thickets (AT0711). https://ecoregions.worldwildlife.org/ecoregions/at0711 — ✓.
40. Loomis S. E. et al. 2017. The tropical lapse rate steepened during the Last Glacial Maximum. Science Advances 3:e1600815. https://doi.org/10.1126/sciadv.1600815 (и дополнение https://repository.library.noaa.gov/view/noaa/15741/noaa_15741_DS1.pdf) — ✓.
41. Mölg T. et al. 2020. Mesoscale atmospheric circulation controls of local meteorological elevation gradients on Kersten Glacier near Kilimanjaro summit. Earth System Dynamics 11:653–672. https://doi.org/10.5194/esd-11-653-2020 — ✓.
42. Richardson C. W. 1981. Stochastic simulation of daily precipitation, temperature, and solar radiation. Water Resources Research 17:182–190. https://doi.org/10.1029/WR017i001p00182 — открыта аннотация, сверено 14.11.2026.
43. Semenov M. A., Brooks R. J., Barrow E. M., Richardson C. W. 1998. Comparison of the WGEN and LARS-WG stochastic weather generators for diverse climates. Climate Research 10:95–107. https://int-res.com/articles/cr1998/10/c010p095.pdf — ✓.
44. Wilks D. S., Wilby R. L. 1999. The weather generation game: a review of stochastic weather models. Progress in Physical Geography 23:329–357. https://perso.univ-rennes1.fr/valerie.monbet/doc/Wilks&Wilby.pdf — ✓.
45. Jones P. G., Thornton P. K. 2000. MarkSim: software to generate daily weather data for Latin America and Africa. Agronomy Journal 92:445–453; и 1999. Fitting a third-order Markov rainfall model to interpolated climatic surfaces. Agricultural and Forest Meteorology 97:213–231. https://www.ilri.org/knowledge/publications/marksim-software-generate-daily-weather-data-latin-america-and-africa — открыты аннотации, сверено 14.11.2026.
46. Geng S., Penning de Vries F. W. T., Supit I. 1986. A simple method for generating daily rainfall data. Agricultural and Forest Meteorology 36:363–376. https://doi.org/10.1016/0168-1923(86)90014-6 — не удалось открыть; по вторичным источникам: https://rdrr.io/rforge/weather/man/genRain.html и Moon K. H. et al. 2017, Korean Journal of Agricultural and Forest Meteorology 19(1):27–35, https://koreascience.kr/article/JAKO201714563377056.pdf (открыты 14.11.2026; формулы при извлечении текста потеряны).
47. Sommer P. S., Kaplan J. O. 2017. A globally calibrated scheme for generating daily meteorology from monthly statistics: Global-WGEN (GWGEN) v1.0. Geoscientific Model Development 10:3771–3791. https://doi.org/10.5194/gmd-10-3771-2017 (PDF: https://gmd.copernicus.org/articles/10/3771/2017/gmd-10-3771-2017.pdf) — ✓; лицензия кода в тексте не названа (сказано «open-source»).
48. Negash A. 2022. Obsidian in Ethiopia: a geoarchaeological perspective. SINET 45(3). https://ejol.aau.edu.et/index.php/SINET/article/view/6968 — открыта аннотация, сверено 14.11.2026.
49. Negash A., Brown F. H., Alene M., Nash B. 2010. Provenance of Middle Stone Age obsidian artefacts from the central sector of the Main Ethiopian Rift Valley. SINET 33(1):21–30. https://core.ac.uk/download/478340992.pdf — ✓.
50. Yellen J. et al. 2005. The archaeology of Aduma Middle Stone Age sites in the Awash Valley, Ethiopia. PaleoAnthropology 2005. https://www.paleoanthropology.org/ojs/index.php/paleo/article/download/499/460 — ✓.
51. Brooks A. S. et al. 2018. Long-distance stone transport and pigment use in the earliest Middle Stone Age. Science 360:90–94. https://doi.org/10.1126/science.aao2646 — открыта аннотация, сверено 14.11.2026.
52. Rosso D. E., Regert M., d'Errico F. 2023. First identification of an evolving Middle Stone Age ochre culture at Porc-Epic Cave, Ethiopia. Scientific Reports 13:13261. https://doi.org/10.1038/s41598-023-39957-y — ✓.
53. Mège D. et al. 2023. Tectonic and hydrothermal activity at the Yellow Lake fissure in response to the 2004 Dallol dyke intrusion event in Afar. Frontiers in Earth Science 11:1250702. https://doi.org/10.3389/feart.2023.1250702 — ✓.
54. Dime T. T., Angassa A., Nemomissa S., Woldemariam T. 2012. Savanna land use and its effect on woody plant species diversity in Borana, southern Ethiopia. STAR Journal 1(2):43–52. https://core.ac.uk/download/478451713.pdf — ✓.
55. Lengarite M. I., Mbugua P. N., Gachuiri C. K., Kabuage L. W. 2012. Herders' knowledge on mineral nutrition and implication on sheep and goat productivity in Marsabit South District, Kenya. Livestock Research for Rural Development 24(4). https://lrrd.org/lrrd24/4/leng24057.htm — ✓.
56. Ndiema E., Dillian C. D., Braun D. R. 2010. Interaction and exchange across the transition to pastoralism, Lake Turkana, Kenya. In: Trade and Exchange (Springer), 95–110. https://doi.org/10.1007/978-1-4419-1072-1_6 — открыта аннотация; источники обсидиана не названы.
57. Goldstein S. T. Lithic technological strategies of the earliest herders at Lake Turkana, northern Kenya. Antiquity, дополнительные материалы. https://static.cambridge.org/content/id/urn:cambridge.org:id:article:S0003598X19001789/resource/name/S0003598X19001789sup001.pdf — ✓ (год и выходные данные статьи на странице не указаны).
58. Rainfall variability and its seasonal events with associated risks for rainfed crop production in Southwest Ethiopia. 2023 (онлайн 9 июля 2023), статья 2231693, журнал на открытой странице не назван (префикс DOI 10.1080 — издательство Taylor & Francis). https://doi.org/10.1080/23311932.2023.2231693 ; открыта страница https://informahealthcare.com/doi/abs/10.1080/23311932.2023.2231693 — ✓ (авторы и том на странице не указаны).
