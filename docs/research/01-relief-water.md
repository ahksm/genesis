# 1. Рельеф, дно морей, реки и озёра

Коротко. Миру нужны высота суши и дна моря, уклоны, реки с расходом и паводками, озёра с уровнем, глубиной и солёностью. Основа суши — Copernicus DEM (30 и 90 м): ограничения цели нет, нужна подпись. NASADEM/SRTM и ASTER GDEM — общественное достояние. Для дна моря есть GEBCO (уже выпуск 2026 г.) и ETOPO 2022, но их суша собрана в том числе из наборов с запретом коммерции, поэтому из них берём только море. HydroSHEDS (реки, бассейны) можно использовать внутри продаваемой программы, но не отдельным файлом; HydroLAKES, GLWD v2, GRWL — CC BY 4.0. FABDEM, MERIT и CGIAR SRTM для продажи не годятся. По Туркане и Омо есть уровень, глубина, химия воды, сезон паводка, сток до плотины Гибе III, дельта и сезонная река Кибиш. Пробелы: длина Омо (первоисточник не открылся), помесячные расходы по годам, родники у Омо Кибиш, карта глубин Турканы.

## Для какого этапа «Планеты» это нужно

| Этап | Что из этой темы |
|---|---|
| 1. Масштаб 75 м и ленивый мир | Как из ячейки ~1 км и зерна мира строить клетки 75 м: высота, уклон, обрыв, осыпь, вода. Нужны точность DEM и связь уклона с разрешением. |
| 2. Пакет «Восточная Африка» | Высоты Copernicus GLO-30/GLO-90, реки HydroRIVERS, бассейны HydroBASINS, озёра HydroLAKES, болота GLWD v2, ширина рек GRWL. Туркана и Омо: уровень, сезон паводка, солёность, дельта, Кибиш. |
| 6. Здоровье, второй круг | Вода Турканы: фтор и соли. Связь «вода → здоровье» (агенты этого не знают, мир лишь считает последствия). |
| 7. Опасности | Паводки Омо (июль–ноябрь; в 2006 г. погибли люди и скот), колебания уровня озера, сухие годы. |
| 8. Вся планета | Дно морей и берега (GEBCO, ETOPO 2022), объёмы данных для всей суши. |

## Наборы данных

Условия прочитаны 14.11.2026 на страницах владельцев. Это не юридическая консультация: перед продажей показать юристу.

| Набор | Что даёт | Разрешение / охват | Лицензия (дословно) | Коммерция | Внутри программы | Условия | Сверено |
|---|---|---|---|---|---|---|---|
| Copernicus DEM GLO-30 | Высота поверхности (DSM: с кронами и домами), маски воды | 1″ (~30 м), вся суша, плитки 1°×1°; съёмка 12.2010–01.2015 [4] | «reproduction; distribution; communication to the General Public; adaptation, modification and combination…»; «free of charge»; «worldwide and without limitation in time». Подпись: «produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved» | Да (слова «commercial» нет, ограничения цели тоже нет) | Да, с подписью и оговоркой «…do not incur any liability…»; не намекать на одобрение ЕС/ЕКА; тех, кому мы передаём данные, связать теми же обязанностями (ст. 6(e) лицензии: прописать в пользовательском соглашении) | [1], [2], [3] | да; пункт о ст. 6(e) добавлен: исправлено при сверке 15.11.2026 |
| Copernicus DEM GLO-90 | То же | 3″ (~90 м) | Тот же текст, «WorldDEM™-90» | Да | Да, так же | [2], [3] | да |
| NASADEM_HGT v001 | Переработанный SRTM 2000 г.; дыры закрыты ASTER, ALOS и др. [66] | 1″, 60° с. ш. – 56° ю. ш. | «openly shared, without restriction»; NASA: «licensed as Creative Commons Zero (CC0)» | Да | Да | [7], [8] | да |
| SRTM v3 (SRTMGL1/GL3) | Высота 2000 г. | 1″/3″, 60° с. ш. – 56° ю. ш. | Правило NASA (CC0) [7]; USGS: «Sources/Usage: Public Domain» [68]; data.gov: доступ «public» [69] | Да | Да | [7], [68] | да (страница LP DAAC не открылась) |
| CGIAR-CSI SRTM v4.1 | SRTM с закрытыми дырами | 3″ | «Users are prohibited from any commercial, non-free resale, or redistribution without explicit written permission from CIAT» | Нет | Нет | [64] | да |
| ASTER GDEM v3 | Высота (стереосъёмка) | 1″, 83° с. ш. – 83° ю. ш. | «it will become public domain, so anyone can freely use it»; подпись «ASTER GDEM courtesy of METI and NASA» | Да | Да | [11], [12] | да |
| MERIT DEM / MERIT Hydro | Высота без ошибок SRTM; сток, ширина рек, HAND | 3″, 90° с. ш. – 60° ю. ш. | CC BY-NC 4.0 или ODbL 1.0: «commercial use permitted, provided derived datasets are released under the same ODbL license» | Только по ODbL (пакет открыть) | Нет | [13], [14] | да |
| FABDEM V1-0 (есть V1-2) | Copernicus без леса и домов | 1″ | «CC BY-NC-SA 4.0»; «available under a commercial license or free for non-commercial use» | Нет (только платно) | Нет | [15], [16] | да |
| GEBCO Grid 2024 / 2025 / 2026 | Суша и дно одной сеткой + TID (откуда точка) | 15″, 43 200 × 86 400 | «placed in the public domain and may be used free of charge» | Да для моря. Суша — из SRTM15+ [58], а та (V2.0) — из CGIAR SRTM [62], [64] | Глубины — да; сушу брать из Copernicus | [18], [19], [58] | да |
| NOAA ETOPO 2022 | Суша + дно; «лёд» и «коренная порода» | 15″, 30″, 60″ | CC0 1.0; «freely available to use for all private, academic, or commercial purposes» | Да по словам NOAA, но суша собрана в т. ч. из FABDEM [65] | Море и сверка — да; сушу из Copernicus | [20], [21], [22], [65] | да |
| HydroSHEDS (DEM, DIR, ACC) | Сток по рельефу (SRTM) | 3″, 15″, 30″; 56° ю. ш. – 84° с. ш. | «free for non-commercial and commercial use»; «In no event shall Licensee license or distribute the Licensed Materials as a stand-alone product» | Да | Только внутри продукта, под нашим соглашением не слабее исходного; подпись «© World Wildlife Fund, Inc. (2006-2022)» | [23], [24] | да |
| HydroRIVERS v1.0 | ~8,5 млн отрезков рек: длина, порядок, расход | Водосбор ≥ 10 км² или ≥ 0,1 м³/с | «freely available for scientific, educational and commercial use»; лицензия как у ядра HydroSHEDS | Да | Как HydroSHEDS | [25], [24] | да |
| HydroBASINS | 12 уровней бассейнов | Из 15″ | Как HydroRIVERS | Да | Как HydroSHEDS | [27] | да |
| HydroLAKES v1.0 | ~1,4 млн озёр ≥ 10 га: площадь, глубина, объём | Полигоны | «Creative Commons Attribution (CC-BY) 4.0» | Да | Да, с подписью | [26] | да |
| GLWD v2 (2025) | 33 типа озёр, рек и болот | 15″ | «Creative Commons Attribution (CC-BY) 4.0» | Да | Да, с подписью | [28] | да |
| GRWL V01.01 | Ширина рек при среднем расходе | Landsat 30 м | «Creative Commons Attribution 4.0 International» | Да | Да, с подписью | [29] | да |
| OpenStreetMap (вода) | Берега, реки, родники, колодцы | Векторы | ODbL 1.0: «you may distribute the result only under the same licence» | Да | Да, но производную базу воды — всем под ODbL | [31], [32], [33] | да |
| DAHITI | Уровень Турканы с 1992 г. | Точки по датам | Лицензии на странице нет | Неясно | Неясно: только сверка | [41] | открыт, условий нет |

ODbL для нас. «Produced Work» (картинку, карту) можно выпускать под любой лицензией. Но если публично используется производная база или сделанный из неё «Produced Work», надо предложить всем копию производной базы или файл изменений (разд. 4.6) [32]. Пакет «Земля» — это база. Если в него войдут реки или берега из OSM, эту часть придётся открыть. Совет из рассылки OSM: «в сомнительном случае считайте, что у вас производная база» [34]. Продавать игру ODbL не мешает.

## Числа для мира

Колонка «Сверено»: «да» — источник открыт и сверен 14.11.2026; «расчёт» — наш расчёт по указанным данным; «втор.» — по вторичному источнику (первоисточник не открыт).

### 1. Точность высот (DEM)

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Copernicus DEM, заявленная точность (90 % ошибок меньше) | Абсолютная по высоте < 4 м; относительная < 2 м при уклоне ≤ 20 % и < 4 м при уклоне > 20 %; в плане < 6 м | GLO-30 и GLO-90 | [3], [4] | да |
| Copernicus DEM, измеренная LE90 | 2,57 м (весь мир); 1,92 м без Гренландии и Антарктиды | Против ICESat | Handbook, табл. 12 [4] | да |
| То же, отчёт о проверке | 2,17 м; средняя ошибка −1,29 м; RMSE 1,68 м (111 млн точек ICESat); расходится с [4] | Без Гренландии и Антарктиды | [5] | да |
| То же по зонам WWF (LE90) | Тропические саванны и кустарники 1,86 м; пустыни 1,85; влажные тропические леса 2,09; хвойные леса умеренного пояса 2,80; тундра 2,83; «скалы и лёд» 14,14 м | По экорегионам | [5] | да |
| Против ICESat-2 (средняя абсолютная ошибка; RMSE) | Copernicus 6,37 м; 14,32 м. FABDEM 3,41 м; 11,13 м | 1 900 случайных плиток | Hawker et al. 2022 [17] | да |
| Лес (южнее 52° с. ш., против лидара) | Copernicus 5,15 м, RMSE 7,98; FABDEM 2,88 м, RMSE 4,96 | Copernicus в лесу видит кроны | [17] | да |
| SRTM, ошибки (90 %) | Абсолютная: Африка 5,6 м; Австралия 6,0; Евразия 6,2; Сев. Америка 9,0; Юж. Америка 6,2. Африка: в плане 11,9 м, относительная 9,8 м | GPS-профили вдоль дорог; для гор оценка оптимистична | Rodríguez et al. 2006, табл. 10 [9] | да |
| SRTM и NASADEM | Исходный SRTM: «several (5-10) meters»; полосы съёмки расходятся на ~6 м; в NASADEM расхождения в основном ≤ 1 м | Великие равнины США | Crippen et al. 2016 [67] | да |
| ASTER GDEM v3 | Стандартное отклонение ошибки 12,1 м (v2: 12,6; v1: 14,8); сетка 1″, проверенное разрешение 2,4″ (~72 м) | Япония, против DEM 10 м | [10] | да |
| Обзор литературы | Copernicus ~1–3 м; TanDEM-X ~1–5; SRTM ~2–10; ALOS ~2–10; ASTER ~6–20 м; настоящее разрешение SRTM вероятно 45–60 м при сетке 30 м | Против ICESat-2; Анды | Purinton & Bookhagen 2021 [35] | да |
| Рейтинг DEM 1″ | Copernicus ≈ FABDEM лучше всех; чуть хуже ALOS; заметно хуже NASADEM и SRTM; ещё хуже ASTER | Против лидара 1–5 м | Bielski et al. 2024 [36] | да (аннотация) |

Вывод. В саваннах и пустынях Восточной Африки Copernicus ошибается примерно на 2 м. В лесу высота завышена на высоту крон. В горах ошибка растёт.

### 2. Уклон: можно ли по DEM 30/90 м узнать обрыв или осыпь в клетке 75 м

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Уклон осыпи (талуса) | ~35° (угол остаточного сдвига известняковой осыпи) | Восточные Альпы | Sanders 2012 [38] | да |
| Что считать скальной стенкой | Склон ≥ 45° | То же | [38] | да |
| Наибольший уклон при разной сетке | 5 м: 81,2°; 20 м: 64,0°; SRTM 30 м: 61,1°; ASTER 30 м: 65,5°; SRTM 90 м: 54,8° | Скопье, 400 км², высоты 232–1 378 м | Milevski & Milevska 2015, табл. 2 [37] | да |
| Средний уклон там же | 5 м: 11,0°; SRTM 30 м: 10,1°; SRTM 90 м: 8,8° | То же | [37] | да |
| Доля площади с уклоном > 30° | 5 м: 6,3 %; SRTM 30 м: 4,5 %; SRTM 90 м: 3,0 % | То же | [37] | да |
| Разница уклонов с Copernicus | До 0,3 % (TanDEM-X), 1,5 % (ALOS), 4,5 % (SRTM-NASADEM), 6,2 % (ASTER); у SRTM и ASTER уклоны занижены | Анды, сетка 30 м | [35] | да |
| Склоны у места старта | Склоны нагорий в среднем 5–10°; средние части склонов 35–45°; подгорные равнины 0,5–5°; овраги в дельтовых толщах — перепад > 40 м | Низовья Омо | Butzer 1969 [49] | да (скан) |
| Перепад в клетке 75 м при уклоне 35° | 52,5 м (75 × tg 35°) | Любая осыпь | По [38] | расчёт |
| Ошибка уклона на базе 75 м | При относительной ошибке Copernicus 4 м уклон 35° читается как 33–37° | Copernicus | По [3] | расчёт |
| Как DEM «видит» стенку высотой 20 м | Шаг 30 м — около 34°; шаг 90 м — около 12,5° | Вертикальная стенка, сглаженная сеткой | arctg 20/30, arctg 20/90 | расчёт |

Вывод. На GLO-90 обрыв в десятки метров не отличить от склона. На GLO-30 он похож на осыпь (уклон ~35–60°). Значит, обрывы и осыпи в клетке 75 м достраивать правилом: по уклону и перепаду из GLO-30, по породе (тема геологии) и зерну мира. Проверить там, где есть лидар.

### 3. Объём данных

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Число плиток 1°×1° | GLO-30: 26 450; GLO-90: 26 475 | Копия на AWS | tileList.txt [6] (скачан, посчитан) | да |
| Плитки в коробке Восточной Африки (30–45° в. д., 5° ю. ш. – 15° с. ш.) | 282 из 300 (остальное — море) | То же | [6] | да |
| Одна плитка в Восточной Африке (сжатый COG float32) | GLO-30: 31,3–42,0 МБ; GLO-90: 3,8–5,1 МБ (12 плиток, в т. ч. Омо и Туркана) | То же | Запросы HEAD к [6] | да |
| Весь набор (сжатый) | GLO-30 ~661 ГБ (598–723); GLO-90 ~82 ГБ (75–89); по 200 случайным плиткам | Мир | По [6] | расчёт |
| Несжатая высота, 2 байта на точку | GLO-30: 452 ГБ (405 ГБ без Антарктиды); GLO-90: 50 ГБ (45 ГБ) | Мир | По [4], [6] | расчёт |
| То же для коробки Восточной Африки | GLO-30: 7,3 ГБ (14,6 ГБ во float32; сжатый ≈ 10,6 ГБ); GLO-90: 0,8 ГБ (сжатый ≈ 1,3 ГБ) | 282 плитки | По [6] | расчёт |
| Площадь суши в Copernicus DEM | ~149 млн км² | GLO-30, GLO-90 | [3] | да |
| Слой 1 км | Вся суша ~149 млн ячеек → ~298 МБ на слой по 2 байта; коробка Восточной Африки ~3,68 млн км² → ~7,4 МБ | Пакет «Земля» | По [3] | расчёт |
| Клетки 75 м | Коробка Восточной Африки ~6,5×10⁸ (≈ 1,3 ГБ на слой по 2 байта); вся суша ~2,6×10¹⁰; плитка 1°×1° у экватора ~2,2×10⁶ | Поэтому клетки — по требованию | — | расчёт |
| GEBCO_2025 | 3 732 480 000 точек; один файл netCDF 7,5 ГБ; сетка TID 4 ГБ | Мир | [58] | да |
| GRWL V01.01 | 3,5 ГБ (из них векторы 3,1 ГБ) | Мир | [29] | да |
| Площадь рек и ручьёв | 773 000 ± 79 000 км² = 0,58 ± 0,06 % суши без ледников | При среднем расходе | Allen & Pavelsky 2018 [30] | да (аннотация) |
| HydroRIVERS | ~8,5 млн отрезков, средняя длина 4,2 км, всего 35,9 млн км | Мир | [25] | да |

### 4. Дно моря

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Доля дна, снятая по современным меркам (Seabed 2030) | 26,1 % (GEBCO_2024, 24.07.2024); 27,3 % (21.06.2025); 28,7 % (GEBCO_2026, 27.04.2026) | Мировой океан | [57], [61], [60] | да |
| Прирост за год | +4,34 млн км² (к 2024 г.); +4 млн км² (2025); почти 5 млн км² (2026) | То же | [57], [61], [60] | да |
| Доля дна, заданная промерами судов, в SRTM15+ V2.0 | 10,84 % ячеек 15″ (было 9,60 %) | Основа глубин GEBCO | Tozer et al. 2019 [62] | да (аннотация) |
| Ошибка глубин, выведенных по спутниковой альтиметрии | ±150 м в открытом океане; ±180 м от берега до подножия материкового склона | Где нет промеров | [62] | да (аннотация) |
| Откуда точка: сетка TID | 0 — суша; 10–17 — прямые промеры (эхолот, многолучевой эхолот, лидар…); 40–46 — интерполяция, в т. ч. по гравитации со спутника; 70–72 — неизвестно | GEBCO | [59] | да |
| Суша в GEBCO_2025 | SRTM15+ V2.7 вне полярных зон; > 60° с. ш. — в основном GMTED2010; < 60° ю. ш. — BedMachine Antarctica v2 | GEBCO | [58]; README V2.7 источник суши не называет [63] | да |
| Суша в ETOPO 2022 | Copernicus DEM 30 м, FABDEM, CUDEM (США), BedMachine; глубины крупных озёр из GEBCO; высоты от геоида EGM2008; 288 плиток 15°×15° | ETOPO | User Guide [65] | да |

### 5. Озеро Туркана

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Уровень | Нуль отсчёта 365,4 м (EGM2008); равновесие без забора воды 364 м (модель); самый низкий нашего времени 360,4 м | Туркана | Avery & Tebbs 2018 [39]; ILEC [40] | да |
| Уровень в прошлом веке | ~370 м в 1960-х [48], [49]; падение на 10 м за 1975–1994 [50] | То же | Butzer 1969, 1970; Carr 2017 | да |
| Уровень по спутникам, 14.10.1992 – 07.10.2026 | 360,72–370,15 м, среднее 364,37 м (1 212 замеров); система высот не указана | То же | DAHITI [41] | да |
| Колебание за год | 80–90 см (1960-е; от года к году — как минимум вдвое больше); падение до 1,3 м и подъём до 1,6 м (1993–2014); «около 1–1,5 м» | То же | [48]; [39]; [40] | да |
| Колебание за много лет | ~4 м (1993–2014); +3,5 м за Эль-Ниньо 1997/98; 9,4 м (1992–2026) | То же | [39]; [41] | да |
| Уровень ~5 500 лет назад | На 80–100 м выше нынешнего | То же | [39] | да |
| Длина | ~250 км | То же | Worku et al. 2014 [47] | да |
| Площадь | 7 392 км² при 364 м; 6 750 км² по ILEC (уровень не указан) | То же | [39]; [40] | да |
| Объём, глубина, водосбор | 203,6 км³; наибольшая глубина 109 м, средняя 30,2 м (на юге > 100 м); водосбор 130 860 км²; обмен воды 12,5 года | То же | [40]; [39]; [50]; [53] | да |
| Испарение | 2 335 мм/год (ILEC); 3 029 мм/год у Avery (8,3 мм/сут), разброс 2 160–3 488; ~22,4 км³/год | То же | [40]; [39] | да |
| Дождь | Среднее по берегу 238 мм/год (над водой Avery добавляет 30 %) | То же | [39] | да |
| Температура воды | У поверхности 27,5–31 °C; на 70 м 25,5–27,0 °C; перемешивается раз в год | 1987–1988 | [40] | да |
| Электропроводность | 2 860–3 830 мкСм/см (с 1932 г.); до 6 900 в заливе Фергюсон; вода Омо ~80 | То же | [39] | да |
| Солёность (сухой остаток) | ~2 500 мг/л [42]; ~2 330 мг/л до плотины, прогноз роста до ~2 800 [50] | То же | [42] (по Yuretich & Cerling 1983); [50] | втор. для [42]; да для [50] |
| pH | 9,3; 10,27 в заливе Фергюсон в 1985 г. (9,62–10,49) | То же | [42]; [40] | да |
| Фтор | В основной части озера обычно > 10 мг/л; меньше у дельты Омо | То же | [39] | да |
| Норма ВОЗ по фтору | 1,5 мг/л; изменения костей при 3–6 мг/л; тяжёлый флюороз скелета обычно при > 10 мг/л | Люди | [43] | да |
| Пригодна ли вода для питья | Нет: «не годится для людей и скота»; вода рек «в целом пригодна для всех нужд»; вокруг озера есть родники | Туркана | [39]; [53] | да |
| Доля Омо в притоке | > 80 % [39]; > 90 % [40]; ~90 % [53]; 80–90 % [47] | То же | [39], [40], [47], [53] | да |
| Другие притоки | Turkwel 0,426 км³/год; Kerio с соседней рекой 0,746; мелкие береговые 0,251; подземный приток, возможно, ~2,7 м³/с | То же | [39] | да |

### 6. Река Омо и плотина Гибе III

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Длина Омо (Омо-Ботего) | 760 км | Эфиопия | ЦСА Эфиопии, Statistical Abstract 2008, табл. A.1 (ссылка найдена через Википедию) | первоисточник не открылся |
| Бассейн Омо-Гибе | ~79 000 км² (в приложении [44] 74 000 км²); высоты от 365 м у устья до ~4 000 м | Эфиопия | Yazew et al. 2015 [44]; Worku et al. 2014 [47] | да |
| Водосбор у створа Гибе III | 34 150 км² (~43 % бассейна); ниже плотины 39 850 км² | То же | [44] | да |
| Средний годовой приток Омо в озеро до плотины | 20,0 км³/год ≈ 632 м³/с (модель 1993–2014); другие оценки 15,8–26,0; 16,6 км³/год ≈ 526 м³/с (генплан 1996 г.); 19 км³/год (UNEP 2004) | Устье | [39]; [44] | да |
| Чувствительность озера | Подъём озера на ~2 м ≈ рост среднего расхода на ~20 м³/с | Туркана | [47] | да |
| Средний расход у створа Гибе III | 435 м³/с = 13,5 км³/год | Середина реки | [44] со ссылкой на WWDSE & SDCSE 2013 | втор. |
| Сезонный ход | Среднемесячный расход от ~60 м³/с в марте до > 1 500 м³/с в августе; самый низкий естественный среднемесячный ~25 м³/с (март) | Вероятно, у створа Гибе III | [44] со ссылкой на WWDSE & SDCSE 2013, EEPCO 2009 | втор. |
| Сезон дождей и паводка | Дожди в основном июль–сентябрь; пик расхода август–октябрь; пик уровня озера ноябрь–январь | Бассейн | [47] | да |
| Сезон паводка в низовьях | Июль–ноябрь; рост с апреля до августа–сентября | Низовья | [39] | да |
| Самые низкие месячные расходы | 55–313 м³/с, в среднем 124 (1956–1994); 1977–1980: 20, 240, 247 и 137 м³/с | Низовья | [39] | да |
| Паводок раз в 10 лет | 4 800 м³/с (оценка) | Створ плотины | [39] | да |
| Паводок 2006 г. | Погибли более 300 человек и 2 000 голов скота | Бассейн Омо-Гибе | Yared et al. 2014 [56] | да (аннотация) |
| Затопление поймы | ~19 000 га на 2,5 м при пике 2006 г.; при регулировании ~11 000 га | Низовья | [44] со ссылкой на Endalamaw 2015 | втор. |
| Плотина Гибе III | Высота 243 м [53] или 250 м [54]; гребень 630 м; водохранилище 200 км²; объём 15 км³ [39], [53] или 14 км³ [54]; 1 870 МВт; 6 500 ГВт·ч/год | Плотина | [39], [53], [54] | да |
| Заполнение и режим после плотины | Заполнение с января 2015 г. (до трёх лет), открыта в декабре 2016 г.; озеро упало на ~2 м. Минимальный сброс 25 м³/с; искусственный паводок 1 000–1 200 м³/с на 10 дней в сентябре; размах уровня озера может сжаться до ~0,3 м | То же | [39]; [55] | да |

### 7. Низовья Омо: русло, пойма, дельта, река Кибиш

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Русло и пойма | Русло в межень 120–150 м [49]; пойма 4–5 км [49], выше дельты 2–4 км [48]; активная зона русла в дельте редко шире 500 м [48] | Нижний Омо | Butzer 1969, 1970 | да (скан) |
| Береговые валы (прирусловые) | На 1–2 м выше пойменных низин [49]; в дельте гребни на 3–5 м выше отмелей у вершины дельты и на 6–9 м выше по течению; рукава врезаны на 2–5 м [48] | То же | [48], [49] | да (скан) |
| Паводки 1967 и 1968 гг. | Гребень паводка на несколько метров ниже береговых валов: старая пойма почти не заливается | То же | [49] | да (скан) |
| Площадь современной дельты | ~500 км² | Дельта Омо | Carr 2017 [50] | да |
| Рост дельты | Внешняя кромка намыта примерно в 1920–1960 гг.; с 1962 г. под водой, кроме валов главных рукавов. «Птичья лапа» поддельты Эрдете выдавалась в озеро до 14 км | Дельта, 1960-е | Butzer 1970 [48] | да (скан) |
| Сдвиг дельты 1973–2006 | Южный край ушёл к югу примерно на 12 км; в 1973 г. дельта была целиком в Эфиопии. Причины — низкий уровень озера и больше наносов | Дельта | UNEP 2009 [51] | да |
| Дельта после плотин | Голых наносов меньше, растительность гуще, форма проще и спокойнее | Дельта | Zen et al. 2023 [52] | да (аннотация) |
| Болото дельты | Залито 2–5 месяцев в году; осоки, рогоз, тростник; на валах галерейный лес | Дельта | [48] | да (скан) |
| Река Кибиш | Сезонная; питается с нагорья Маджи; несёт паводок после весеннего равноденствия, большую часть года сухая; до залива Сандерсон и озера доходит редко; в межень в русле крупный песок, поймы почти нет | Рядом с местом старта | [48], [49] | да (скан) |
| Подземная вода | Болота нижней дельты «частично питаются просачиванием» | Дельта | [49] | да (скан) |
| Высоты вокруг | Озеро ~370 м (1960-е); равнины 400–500 м; верх озёрно-дельтовых толщ 450–455 м; нагорья 1 000–2 000 м | Нижний Омо | [48], [49] | да (скан) |
| Дождь | Около 400–600 мм/год (оценка по соседним станциям); ливни в апреле–мае, севернее 5–6° с. ш. — в июле–августе | Нижний Омо | [49] | да (скан) |

### 8. Место старта: Омо Кибиш

| Величина | Значение | Где и для кого | Источник | Сверено |
|---|---|---|---|---|
| Координаты местонахождения Омо I | 05°18′46″ с. ш., 035°56′22″ в. д. (берега Омо, низовья долины) | Точка старта | IUGS Geoheritage [45] | да |
| Что под ногами | Свита Кибиш: озёрные и дельтовые отложения общей толщиной ~105 м; 4 пачки (~20, ~32, ~30, ~28 м); верхняя пачка IV образует равнину Кибиш | Грунт у места старта | [45] со ссылкой на Brown & Fuller 2008 | да (Brown & Fuller не открыт) |
| Возраст Омо I | Не моложе 233 ± 22 тыс. лет (2σ). Туф KHS над слоем с Омо I совпадает с игнимбритом Qi2 вулкана Шала (~350 км к северо-востоку). Надёжного верхнего предела возраста нет | Пресет мира | Vidal et al. 2022 [46] | да |

Под местом старта — отложения древнего озера и дельты; сейчас там равнина у реки. Высоту места взять из Copernicus при сборке пакета: в источниках её нет.

Для мира: моделируем естественный сток (до 2015 г.): паводок июль–ноябрь с пиком в августе–октябре, низкая вода в феврале–марте, ~16–20 км³ в год. Гибе III и орошение Kuraz в «дикий» мир не входят.

## Как это перевести в правила мира

- Пакет «Земля» (~1 км, весь мир, считать заранее): высота (2 байта), доля и тип воды (море, озеро, река), порядок реки и средний расход (HydroRIVERS), номер бассейна (HydroBASINS), для озёр глубина и объём (HydroLAKES), разброс высот и наибольший уклон внутри ячейки (по GLO-30).
- Пакет «Восточная Африка» (этап 2, заранее): тот же набор, высота из GLO-30, сведённая к шагу ~75 м (~10,6 ГБ сырья; ~1,3 ГБ на слой высоты без сжатия).
- Клетки 75 м — на лету из пакета и зерна мира: высота = сведённый GLO-30 + малый шум. Уклон между соседями ≥ 45° — «скала»; 30–40° под скалой — «осыпь» (пороги из [38], проверить).
- Вода в клетке 75 м: реки шире ~30 м — по GRWL или маске воды Copernicus; ручьи — по своей сети стока по GLO-30 (D8), без чужих лицензий.
- Сезон реки: 12 чисел на реку (доля от среднего по месяцам). Омо: максимум август–сентябрь (до октября), минимум март. Пойма заливается по высоте над руслом (HAND считать самим, не из MERIT); береговые валы на 1–2 м выше поймы.
- Сезонная река (как Кибиш): вода с конца марта на несколько недель, остальное время сухое песчаное русло; до устья доходит редко [48], [49].
- Болото дельты: залито 2–5 месяцев в году по ходу уровня озера [48].
- Уровень озера: базовый + сезон (±0,4–0,8 м) + медленный многолетний ход. В DEM гладь Турканы — снимок уровня времени съёмки (12.2010–01.2015) [4]; дна DEM не видит. Площадь при другом уровне считать по дну, а открытой карты глубин нет — пробел.
- Химия воды как свойство водоёма: солёность, pH, фтор. Мир считает последствия (жажда не утоляется, флюороз при долгом питье); агентам это не сообщается.
- Дно морей (этап 8): глубины GEBCO 15″ только в ячейках моря (TID ≠ 0); суша — только Copernicus; берег — по маске воды Copernicus.
- Подписи в программе: Copernicus, HydroSHEDS (WWF), CC BY (HydroLAKES, GLWD, GRWL), GEBCO.

## Спорное и вопросы к владельцу

1. **Основа высоты суши.** Варианты: Copernicus; FABDEM (лучше в лесу, но некоммерческий); MERIT (ODbL). Предлагаю Copernicus: лучший по точности [36], раздача и изменения разрешены с подписью [1].
2. **Кроны вместо земли.** В лесу Copernicus завышает высоту на 5–8 м [17]. Варианты: принять; вычитать высоту крон по открытому набору о лесе; купить FABDEM. Предлагаю принять для Восточной Африки (саванна, ошибка ~1,9 м [5]) и вернуться к вопросу на этапе 8.
3. **Данные под ODbL (OSM, MERIT).** С ними пакет придётся открыть. Предлагаю пока не брать: реки и озёра закрываются CC BY и HydroSHEDS.
4. **HydroRIVERS / HydroBASINS.** Коммерция можно, но только внутри продукта [24]. Варианты: класть файлы в пакет; класть только производные числа (порядок, расход по ячейкам). Предлагаю второе и показать юристу.
5. **«Нынешний» уровень Турканы.** В 2020-х до ~370 м [41]; в 1993–2014 гг. колебался в пределах ~4 м, равновесие без плотин ~364 м [39]. Предлагаю 364 м плюс сезон и многолетние колебания.
6. **Годовой сток Омо.** Оценки 15,8–26 км³/год [39], [44]. Предлагаю 20 км³/год (632 м³/с) [39] и случайный разброс между годами.
7. **Дно моря: GEBCO или ETOPO 2022.** Оба объявлены свободными, но их суша частично из наборов с запретом коммерции (CGIAR SRTM под SRTM15+ [62], [64]; FABDEM в ETOPO [65]). Предлагаю: глубины из GEBCO (только море, по TID), сушу только из Copernicus, ETOPO для сверки; показать юристу.
8. **Какую дельту Омо рисовать.** Дельта движется с уровнем озера: с 1973 по 2006 г. край ушёл на ~12 км к югу [51]. Варианты: как в DEM (2011–2015); подгонять под уровень 364 м. Предлагаю как в DEM («современная география»), разливы давать правилом.

## Чего не нашлось или не удалось открыть

- Длина Омо: первоисточник (Statistical Abstract ЦСА Эфиопии 2008, табл. A.1) не открылся, web.archive.org закрыт. 760 км — по вторичному источнику; 1 104 км в карточке Википедии без источника. Можно посчитать самим по HydroRIVERS.
- Помесячные расходы Омо у Омо-Рате по годам и рекордный суточный пик: есть на графиках Avery 2012 (рис. 47–48), но эти главы не открылись.
- Река Кибиш в числах (длина, водосбор, расход): не найдено; числа Википедии без источника не берём.
- Родники у Омо Кибиш: не найдено; есть лишь «родники вокруг озера» [53] и просачивание в болота дельты [49].
- Ряд площади дельты по годам: только ~500 км² [50] и сдвиг на 12 км [51]; Zen et al. 2023 — только аннотация.
- Ширина Турканы и открытая карта глубин: не найдено.
- Yuretich & Cerling 1983 (сухой остаток, pH): не открыт.
- Точность NASADEM против ICESat в числах: в [66], [67] нет.
- Источник суши в SRTM15+ V2.7 (основа суши GEBCO_2025): README [63] не называет; известен только для V2.0 [62].
- Точность ETOPO 2022 против ICESat-2: «still being compiled» [65].
- Страница LP DAAC SRTMGL1 v003 не открылась; условия DAHITI не указаны; издание статьи Butzer 1969 на скане не видно.

## Источники

1. Copernicus. Licence for the use of the Copernicus WorldDEM-30. https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf — открыт и сверен 14.11.2026.
2. ESA 2025. CCM data access v2: COP-DEM licences. https://dataspace.copernicus.eu/sites/default/files/media/files/2025-06/copernicus_contributing_mission_data_access_v2_cop_dem_licenses.pdf — открыт и сверен 14.11.2026.
3. Copernicus Data Space Ecosystem. Copernicus DEM. DOI 10.5270/ESA-c5d3d65. https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM — открыт и сверен 14.11.2026.
4. AIRBUS/ESA. Copernicus DEM Product Handbook i5.0. https://dataspace.copernicus.eu/sites/default/files/media/files/2024-06/geo1988-copernicusdem-spe-002_producthandbook_i5.0.pdf — открыт и сверен 14.11.2026.
5. Copernicus DEM Validation Report I3.0, 2024. https://s3.waw3-1.cloudferro.com/swift/v1/portal_uploads_prod/GEO1988-CopernicusDEM-RP-001_ValidationReport_I3.0_08.2024.pdf — открыт и сверен 14.11.2026.
6. Registry of Open Data on AWS: Copernicus DEM (readme, tileList.txt, размеры файлов). https://registry.opendata.aws/copernicus-dem/ — открыт и сверен 14.11.2026.
7. NASA Earthdata. Data Use Guidance. https://www.earthdata.nasa.gov/engage/open-data-services-software-policies/data-use-guidance — открыт и сверен 14.11.2026.
8. NASA Earthdata. NASADEM_HGT v001. https://www.earthdata.nasa.gov/fr/data/catalog/lpcloud-nasadem-hgt-001 — открыт и сверен 14.11.2026.
9. Rodríguez E., Morris C. S., Belz J. E. 2006. A Global Assessment of the SRTM Performance. PE&RS 72(3): 249–260. https://data-ww3.ifremer.fr/BIB/Rodriguez_etal_PERS2006.pdf — открыт и сверен 14.11.2026.
10. NASA/METI. ASTGTM v3 User Guide. https://www.earthdata.nasa.gov/s3fs-public/2025-04/ASTGTM_User_Guide_V3.pdf — открыт и сверен 14.11.2026.
11. NASA Earthdata 2019. NASA, METI release ASTER Global DEM Version 3. https://www.earthdata.nasa.gov/news/nasa-meti-release-aster-global-dem-version-3 — открыт и сверен 14.11.2026.
12. Japan Space Systems. ASTER GDEM terms. https://www.jspacesystems.or.jp/ersdac/GDEM/E/3.html — открыт и сверен 14.11.2026.
13. Yamazaki D. et al. MERIT DEM (страница, лицензия); GRL 44: 5844–5853 (2017), DOI 10.1002/2017GL072874. https://global-hydrodynamics.github.io/MERIT_DEM — страница открыта и сверена 14.11.2026; статья не открыта.
14. Yamazaki D. et al. MERIT Hydro (страница, лицензия); WRR 55: 5053–5073 (2019), DOI 10.1029/2019WR024873. https://global-hydrodynamics.github.io/MERIT_Hydro — страница открыта и сверена 14.11.2026; статья не открыта.
15. Fathom. FABDEM licence. https://www.fathom.global/insight/fabdem-download/ — открыт и сверен 14.11.2026.
16. University of Bristol. FABDEM V1-0. https://data.bris.ac.uk/data/dataset/25wfy0f9ukoge2gs7a5mqpq2j7 — открыт и сверен 14.11.2026.
17. Hawker L. et al. 2022. A 30 m global map of elevation with forests and buildings removed. ERL 17: 024016. DOI 10.1088/1748-9326/ac4d4f. https://core.ac.uk/download/492594832.pdf — открыт и сверен 14.11.2026.
18. GEBCO. Terms of use for the GEBCO Grid. https://www.gebco.net/data-products/gridded-bathymetry/terms-of-use — открыт и сверен 14.11.2026.
19. GEBCO Compilation Group 2024. GEBCO 2024 Grid. DOI 10.5285/1c44ce99-0a0d-5f4f-e063-7086abc0ea0f. https://gebco.net/data_and_products/gridded_bathymetry_data/gebco_2024 — открыт и сверен 14.11.2026.
20. NOAA NCEI. ETOPO Global Relief Model. https://www.ncei.noaa.gov/products/etopo-global-relief-model — открыт и сверен 14.11.2026.
21. Data.gov. ETOPO 2022 15 Arc-Second. https://catalog.data.gov/dataset/etopo-2022-15-arc-second-global-relief-model — открыт и сверен 14.11.2026.
22. NOAA NCEI 2022. ETOPO 2022, ISO metadata. DOI 10.25921/fd45-gt74. https://data.noaa.gov/metaview/page?header=none&view=getDataView&xml=NOAA%2FNESDIS%2FNGDC%2FMGG%2FDEM%2F%2Fiso%2Fxml%2Fetopo_2022.xml — открыт и сверен 14.11.2026.
23. HydroSHEDS. Terms of Use. https://hydrosheds.org/terms-of-use — открыт и сверен 14.11.2026.
24. Lehner B. et al. HydroSHEDS Technical Documentation v1.4 (лицензия, Exhibit B). https://data.hydrosheds.org/file/technical-documentation/HydroSHEDS_TechDoc_v1_4.pdf — открыт и сверен 14.11.2026.
25. HydroSHEDS. HydroRIVERS (Lehner & Grill 2013, DOI 10.1002/hyp.9740). https://www.hydrosheds.org/products/hydrorivers — открыт и сверен 14.11.2026.
26. HydroSHEDS. HydroLAKES (Messager et al. 2016, DOI 10.1038/ncomms13603). https://www.hydrosheds.org/products/hydrolakes — открыт и сверен 14.11.2026.
27. HydroSHEDS. HydroBASINS. https://www.hydrosheds.org/products/hydrobasins — открыт и сверен 14.11.2026.
28. HydroSHEDS. GLWD v2 (Lehner et al. 2025, DOI 10.5194/essd-17-2277-2025). https://www.hydrosheds.org/products/glwd — открыт и сверен 14.11.2026.
29. Allen G. H., Pavelsky T. M. GRWL Database V01.01. Zenodo. https://zenodo.org/records/1297434 — открыт и сверен 14.11.2026.
30. Allen G. H., Pavelsky T. M. 2018. Global extent of rivers and streams. Science 361: 585–588. DOI 10.1126/science.aat0636. https://marineinfo.org/id/publication/300545 — аннотация открыта и сверена 14.11.2026.
31. OpenStreetMap. Copyright and License. https://www.openstreetmap.org/copyright — открыт и сверен 14.11.2026.
32. Open Data Commons. ODbL v1.0. https://opendatacommons.org/licenses/odbl/1-0/ — открыт и сверен 14.11.2026.
33. OSMF. Produced Work – Guideline. https://osmfoundation.org/wiki/Community_Guidelines/Produced_Work_-_Guideline — открыт и сверен 14.11.2026.
34. OSM legal-talk 2021. Using OSM data, to generate game worlds. https://lists.openstreetmap.org/pipermail/legal-talk/2021-February/009059.html — открыт 14.11.2026 (мнение участника, не норма).
35. Purinton B., Bookhagen B. 2021. Beyond Vertical Point Accuracy… Front. Earth Sci. 9: 758606. DOI 10.3389/feart.2021.758606. https://publishup.uni-potsdam.de/files/54980/pmnr1242.pdf — открыт и сверен 14.11.2026.
36. Bielski C. et al. 2024. Novel approach for ranking DEMs… IEEE TGRS. DOI 10.1109/TGRS.2024.3368015. https://arxiv.org/abs/2302.08425v3 — аннотация открыта и сверена 14.11.2026.
37. Milevski I., Milevska A. 2015. Improvement of Slope Angle Models… Geomorphometry 2015: 91–94. https://www.geomorphometry.org/uploads/pdf/pdf2015/MilevskiMilevska2015geomorphometry.pdf — открыт и сверен 14.11.2026.
38. Sanders D. 2012. Talus accumulation in detachment scars of late Holocene rock avalanches, Eastern Alps. Geo.Alp 9: 82–99. https://opac.geologie.ac.at/ais312/dokumente/07sanders.pdf — открыт и сверен 14.11.2026.
39. Avery S. T., Tebbs E. J. 2018. Lake Turkana, major Omo River developments… J. Great Lakes Res. 44: 1164–1182. DOI 10.1016/j.jglr.2018.08.014. https://www.turkanabasin.org/wp-content/uploads/2018/12/Journal-of-Great-Lakes-Research-Lake-Turkana.pdf — открыт и сверен 14.11.2026.
40. ILEC World Lake Database. Lake Turkana. https://wldb.ilec.or.jp/Display/html/3601 — открыт и сверен 14.11.2026.
41. DGFI-TUM. DAHITI: Turkana, Lake (ID 29). https://dahiti.dgfi.tum.de/en/29 — открыт и сверен 14.11.2026.
42. Saslaw M. et al. 2024. An isotope mass balance analysis of evaporative loss from Lake Turkana. WRR 60: e2023WR036076. DOI 10.1029/2023WR036076. https://par.nsf.gov/servlets/purl/10557167 — открыт и сверен 14.11.2026.
43. WHO. Chemical fact sheet: Fluoride. https://www.who.int/docs/default-source/wash-documents/wash-chemicals/fluoride-chemical-fact-sheet.pdf — открыт и сверен 14.11.2026.
44. Yazew E. et al. 2015. Multi Reservoir Operation and Challenges of the Omo River Basin, Part II. Spate Irrigation Network / Mekelle Univ. https://floodbased.org/wp-content/uploads/2021/02/2.-Omo_FBF_Final-Report.pdf — открыт и сверен 14.11.2026.
45. IUGS Geoheritage. The modern human fossils of the Kibish Formation (ссылается на Brown & Fuller 2008, DOI 10.1016/j.jhevol.2008.05.009). https://iugs-geoheritage.org/?p=10716 — открыт и сверен 14.11.2026.
46. Vidal C. M. et al. 2022. Age of the oldest known Homo sapiens from eastern Africa. Nature 601: 579–583. DOI 10.1038/s41586-021-04275-8. https://pmc.ncbi.nlm.nih.gov/articles/PMC8791829 — открыт и сверен 14.11.2026.
47. Worku F. F., Werner M., Wright N., van der Zaag P., Demissie S. 2014. Flow regime change in an endorheic basin in southern Ethiopia. HESS Discussions 11: 1301– (hess-2013-619). https://hess.copernicus.org/preprints/11/1301/2014/hess-2013-619-manuscript-version2.pdf — открыт и сверен 14.11.2026.
48. Butzer K. W. 1970. Contemporary depositional environments of the Omo delta. Nature 226: 425–430. https://sites.utexas.edu/butzer/wp-content/uploads/sites/6106/2017/07/Butzer-1970-ContemporaryOmoDelta.pdf — открыт и сверен 14.11.2026 (скан).
49. Butzer K. W. 1969. Geomorphological observations in the Lower Omo Basin, southwestern Ethiopia. С. 177–191 (издание на скане не указано). https://sites.utexas.edu/butzer/wp-content/uploads/sites/6106/2017/07/Butzer-1969-GeomorphologicalLowerOmo_Kibish.pdf — открыт и сверен 14.11.2026 (скан).
50. Carr C. J. 2017. Components of Catastrophe… In: River Basin Development and Human Rights in Eastern Africa. Springer: 75–84. DOI 10.1007/978-3-319-50469-8_5. https://link.springer.com/chapter/10.1007/978-3-319-50469-8_5/fulltext.html — открыт и сверен 14.11.2026.
51. UNEP 2009. Kenya: Atlas of Our Changing Environment — Omo Delta growth (1973, 2006). https://www.icpac.net/images-change/omo-delta-growth-kenya/ — открыт и сверен 14.11.2026.
52. Zen S., Perona P., Medina-Lopez E. 2023. River delta eco-morphodynamics under changing scenarios: Lake Turkana. Geomorphology 428: 108640. DOI 10.1016/j.geomorph.2023.108640. https://infoscience.epfl.ch/record/302016 — аннотация открыта и сверена 14.11.2026.
53. Avery S. 2012. Lake Turkana & the Lower Omo: Hydrological impacts of major dam & irrigation developments. Vol. I. African Studies Centre, Oxford. https://www.mursi.org/pdf/avery-report-vol-i — открыт и сверен 14.11.2026 (резюме и начало; главы с расходами не открылись).
54. Webuild. Gibe III Hydroelectric Project. https://webuildgroup.com/en/projects/dams-hydroelectric-plants/gibe-iii-hydroelectric-project — открыт и сверен 14.11.2026.
55. River Resource Hub. Hydrological Timeline of the Gibe III Dam Filling (автор и дата не указаны). https://www.riverresourcehub.org/wp-content/uploads/files/attached-files/hydrological_timeline.pdf — открыт и сверен 14.11.2026.
56. Yared A. et al. 2014. Characterization of the regional variability of flood regimes within the Omo-Gibe River Basin. EGU2014-12459-1. https://meetingorganizer.copernicus.org/EGU2014/EGU2014-12459-1.pdf — аннотация открыта и сверена 14.11.2026.
57. GEBCO. Release of the GEBCO_2024 Grid. https://www.gebco.net/news/release-gebco2024-grid — открыт и сверен 14.11.2026.
58. GEBCO. The GEBCO_2025 Grid. DOI 10.5285/37c52e96-24ea-67ce-e063-7086abc05f29. https://www.gebco.net/gebco2025-grid — открыт и сверен 14.11.2026.
59. GEBCO. GEBCO TID Grid. https://www.gebco.net/gebco-tid-grid — открыт и сверен 14.11.2026.
60. GEBCO. Release of the GEBCO_2026 Grid. https://www.gebco.net/news/release-gebco2026-grid — открыт и сверен 14.11.2026.
61. The Nippon Foundation 2025. 27.3% of World's Ocean Floor Now Mapped. https://tnfsa.nippon-foundation.or.jp/news/2756701 — открыт и сверен 14.11.2026.
62. Tozer B. et al. 2019. Global Bathymetry and Topography at 15 Arc Sec: SRTM15+. Earth Space Sci. 6: 1847–1864. DOI 10.1029/2019EA000658. https://repository.library.noaa.gov/view/noaa/45203 — аннотация открыта и сверена 14.11.2026.
63. Sandwell D. et al. SRTM15+ README V2.7. https://topex.ucsd.edu/pub/srtm15_plus/README_V2.7.txt — открыт и сверен 14.11.2026.
64. CIAT / CGIAR-CSI. SRTM Disclaimer (условия SRTM v4.1). https://srtm.csi.cgiar.org/disclaimer/ — открыт и сверен 14.11.2026.
65. NOAA NCEI 2022. ETOPO 2022 User Guide. https://www.ngdc.noaa.gov/mgg/global/relief/ETOPO2022/docs/1.2%20ETOPO%202022%20User%20Guide.pdf — открыт и сверен 14.11.2026.
66. NASA LP DAAC. DEM Comparison Guide. https://lpdaac.usgs.gov/documents/642/DEM_Comparison_Guide.pdf — открыт и сверен 14.11.2026.
67. Crippen R. et al. 2016. NASADEM global elevation model: methods and progress. ISPRS Archives XLI-B4: 125–128. DOI 10.5194/isprs-archives-XLI-B4-125-2016 — открыт и сверен 14.11.2026.
68. USGS EROS. SRTM (DOI набора 1″: 10.5066/F7PR7TFT). https://www.usgs.gov/centers/eros/science/usgs-eros-archive-digital-elevation-shuttle-radar-topography-mission-srtm — открыт и сверен 14.11.2026.
69. Data.gov. Shuttle Radar Topography Mission 1-arc second Global. https://catalog.data.gov/dataset/shuttle-radar-topography-mission-1-arc-second-global — открыт и сверен 14.11.2026.
