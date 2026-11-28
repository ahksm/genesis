//! `genesis bench --calibrate-terrain`: the numbers of the procedural
//! ground, measured on generated chunks. It prints
//!
//! - the share of water for the fixed water level and nearby levels;
//! - how often a step from land to land is a dangerous drop, for ten
//!   values of `rugged_permille` (the calibration table of the fall rule);
//! - the richness of every species against its `richness_total`, and the
//!   `richness_scale` that would reach it;
//! - where the start window lands on six seeds, and which bands of the
//!   start rule the windows around the origin miss;
//! - the time of one chunk and of one sketch.
//!
//! Nothing is changed: the numbers go into `packs/base/plants.json` and
//! `ProcParams` by hand, with the reason in the commit.

use anyhow::Result;
use genesis_core::catalog::{Catalog, RICHNESS_AREA, RICHNESS_AS_PLACED};
use genesis_core::terrain::{
    ProceduralSource, START_DEEP, START_FOOD, START_PIT, START_PITS, START_RICHNESS, START_SHORE_LAND, START_WATER,
    StartSearch, find_start, peak_units, start_windows, step_drop,
};
use genesis_core::{CHUNK, CHUNK_CELLS, ChunkPos, ChunkSource, NO_SPECIES, ProcParams};
use std::time::Instant;

/// Seeds of the ground statistics.
const SEEDS: [u64; 3] = [1, 7, 42];
/// Seeds of the start windows (the six of the long audits).
const START_SEEDS: [u64; 6] = [1, 7, 42, 2, 3, 4];
/// The ten values of the fall table, the default among them.
const RUGGED: [u16; 10] = [600, 650, 700, 750, 790, 830, 870, 910, 950, 1000];
/// Half side of the small sample, chunks: 512 × 512 patches around the origin.
const SMALL: i32 = 4;
/// Half side of the large sample, chunks: 32 × 32 chunks around the origin.
const LARGE: i32 = 16;

/// Today's bounded maps (128 × 128, main 767768b, mean of seeds 1, 7, 42, 2,
/// 3, 4): the richness sum of a species and its food units at the peak. The
/// reference the ground without an edge is fitted to.
const TODAY: [(&str, u64, u64); 9] = [
    ("berry_bush", 116_581, 24_469),
    ("fruit_tree", 9_979, 4_232),
    ("nut_tree", 104_921, 14_151),
    ("roots", 94_993, 3_454),
    ("greens", 91_941, 4_890),
    ("toxic_berries", 25_001, 5_197),
    ("mushroom", 19_987, 348),
    ("toadstool", 19_975, 351),
    ("grass", 856_680, 10_596),
];

/// `n / d` as a percentage with two decimals, the Russian way.
fn percent(n: u64, d: u64) -> String {
    let v = if d == 0 { 0 } else { (n as u128 * 10_000 / d as u128) as u64 };
    format!("{},{:02}", v / 100, v % 100)
}

/// A deviation `got / want − 1` in percent with one decimal and a sign.
fn deviation(got: u64, want: u64) -> String {
    let v = if want == 0 { 0 } else { (got as i128 - want as i128) * 1000 / want as i128 };
    format!("{}{},{}", if v < 0 { "−" } else { "+" }, v.abs() / 10, v.abs() % 10)
}

/// Heights, water and broken ground of a square of chunks around the origin.
struct Sample {
    side: usize,
    elevation: Vec<i32>,
    basin: Vec<u8>,
    rugged: Vec<u8>,
}

fn sample(source: &ProceduralSource, catalog: &Catalog, half: i32) -> Sample {
    let chunk = CHUNK as usize;
    let side = (2 * half) as usize * chunk;
    let mut s =
        Sample { side, elevation: vec![0; side * side], basin: vec![0; side * side], rugged: vec![0; side * side] };
    for cy in -half..half {
        for cx in -half..half {
            let base = source.generate(ChunkPos { cy, cx }, catalog);
            let (ox, oy) = ((cx + half) as usize * chunk, (cy + half) as usize * chunk);
            for row in 0..chunk {
                let (from, to) = (row * chunk, (oy + row) * side + ox);
                s.elevation[to..to + chunk].copy_from_slice(&base.elevation[from..from + chunk]);
                s.basin[to..to + chunk].copy_from_slice(&base.basin[from..from + chunk]);
                s.rugged[to..to + chunk].copy_from_slice(&base.rugged[from..from + chunk]);
            }
        }
    }
    s
}

/// Directed steps from a land patch to a neighbouring land patch inside
/// the sample: (those with a drop of at least `fall_drop`, all).
fn dangerous_steps(s: &Sample, fall_drop: u16) -> (u64, u64) {
    let side = s.side as i32;
    let (mut dangerous, mut steps) = (0u64, 0u64);
    for y in 0..side {
        for x in 0..side {
            let from = (y * side + x) as usize;
            if s.basin[from] > 0 {
                continue;
            }
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= side || ny >= side {
                    continue;
                }
                let to = (ny * side + nx) as usize;
                if s.basin[to] > 0 {
                    continue;
                }
                steps += 1;
                dangerous += u64::from(step_drop(s.elevation[from], s.elevation[to], s.rugged[to]) >= fall_drop);
            }
        }
    }
    (dangerous, steps)
}

/// How many patches of each species have each richness, as placed.
type Richness = Vec<[u64; 256]>;

/// The richness sum of a species once its patches are scaled by `scale` ‰.
fn scaled_sum(counts: &[u64; 256], scale: u64) -> u64 {
    (1..256u64).map(|raw| counts[raw as usize] * (raw * scale / 1000).clamp(1, 255)).sum()
}

/// The scale whose sum per `RICHNESS_AREA` patches is nearest to `total`.
fn fitted_scale(counts: &[u64; 256], cells: u64, total: u64) -> Option<u64> {
    if counts.iter().sum::<u64>() == 0 || cells == 0 {
        return None;
    }
    let per_area = |scale: u64| scaled_sum(counts, scale) * RICHNESS_AREA / cells;
    let mut best = 1;
    for scale in 1..=u64::from(u16::MAX) {
        if per_area(scale).abs_diff(total) < per_area(best).abs_diff(total) {
            best = scale;
        }
        if per_area(scale) > total {
            break;
        }
    }
    Some(best)
}

pub fn calibrate_terrain() -> Result<()> {
    let catalog = genesis_pack::base();
    let params = ProcParams::default();
    let fall_drop = genesis_pack::mvp(1).physiology.fall_drop;
    // The ground as placed: richness before the scale of the pack.
    let mut as_placed = catalog.clone();
    for p in &mut as_placed.plants {
        p.placement.richness_scale = RICHNESS_AS_PLACED;
    }
    // The relief alone: the fall table needs no plants.
    let mut bare = catalog.clone();
    bare.plants.clear();
    let species = catalog.plants.len();
    let seeds = SEEDS.map(|s| s.to_string()).join(", ");

    println!("Подбор чисел местности (ничего не меняется, числа только печатаются)");
    println!("Малая выборка: 512 × 512 клеток вокруг начала координат; большая: 32 × 32 чанка (2048 × 2048 клеток).");
    println!("Зёрна: {seeds}.");

    // One pass over the large sample of every seed.
    let chunk_cells = CHUNK_CELLS as u64;
    let small_cells = (2 * SMALL as u64).pow(2) * chunk_cells;
    let large_cells = (2 * LARGE as u64).pow(2) * chunk_cells;
    let mut heights = vec![[0u64; 1001]; SEEDS.len()];
    let mut small_water = vec![0u64; SEEDS.len()];
    let mut large: Vec<Richness> = vec![vec![[0u64; 256]; species]; SEEDS.len()];
    let mut small: Vec<Richness> = vec![vec![[0u64; 256]; species]; SEEDS.len()];
    for (k, seed) in SEEDS.iter().enumerate() {
        let source = ProceduralSource::new(*seed, params);
        for cy in -LARGE..LARGE {
            for cx in -LARGE..LARGE {
                let base = source.generate(ChunkPos { cy, cx }, &as_placed);
                let inner = (-SMALL..SMALL).contains(&cx) && (-SMALL..SMALL).contains(&cy);
                for li in 0..CHUNK_CELLS {
                    heights[k][base.elevation[li].clamp(0, 1000) as usize] += 1;
                    if inner && base.basin[li] > 0 {
                        small_water[k] += 1;
                    }
                    if base.species[li] != NO_SPECIES {
                        let (s, r) = (usize::from(base.species[li]), usize::from(base.richness[li]));
                        large[k][s][r] += 1;
                        if inner {
                            small[k][s][r] += 1;
                        }
                    }
                }
            }
        }
    }

    // Water.
    let level = params.water_level_dm;
    let below = |k: usize, level: i32| heights[k][..=level.clamp(0, 1000) as usize].iter().sum::<u64>();
    println!();
    println!("ВОДА. Уровень воды {level} дм; цель — 8 % клеток под водой в самое влажное время (допуск ± 0,5).");
    println!("{:>24} {:>9} {:>9} {:>9} {:>9}", "", "зерно 1", "зерно 7", "зерно 42", "среднее");
    let line = |name: &str, values: Vec<String>| {
        println!("{name:>24} {}", values.iter().map(|v| format!("{v:>9}")).collect::<Vec<_>>().join(" "));
    };
    let mut row: Vec<String> = (0..SEEDS.len()).map(|k| percent(small_water[k], small_cells)).collect();
    row.push(percent(small_water.iter().sum(), small_cells * SEEDS.len() as u64));
    line("малая выборка, %", row);
    for other in [level - 10, level - 5, level, level + 5, level + 10] {
        let mut row: Vec<String> = (0..SEEDS.len()).map(|k| percent(below(k, other), large_cells)).collect();
        row.push(percent((0..SEEDS.len()).map(|k| below(k, other)).sum(), large_cells * SEEDS.len() as u64));
        line(&format!("большая, уровень {other}, %"), row);
    }
    let all = large_cells * SEEDS.len() as u64;
    let eighth = (0..=1000).find(|l| (0..SEEDS.len()).map(|k| below(k, *l)).sum::<u64>() * 100 >= all * 8).unwrap_or(0);
    println!("Ровно 8 % на большой выборке даёт уровень {eighth} дм.");

    // The fall table.
    println!();
    println!(
        "ОПАСНЫЕ ШАГИ. Доля шагов с суши на сушу (8 направлений, малая выборка), на которых перепад не меньше \
         {fall_drop} дм, %."
    );
    println!("Сегодня на карте 128 × 128 таких шагов 2,4–2,5 %. Число по умолчанию отмечено стрелкой.");
    println!("{:>18} {:>9} {:>9} {:>9} {:>9}", "rugged_permille", "зерно 1", "зерно 7", "зерно 42", "среднее");
    for permille in RUGGED {
        let mut cells = Vec::new();
        let (mut dangerous, mut steps) = (0u64, 0u64);
        for seed in SEEDS {
            let source = ProceduralSource::new(seed, ProcParams { rugged_permille: permille, ..params });
            let (d, n) = dangerous_steps(&sample(&source, &bare, SMALL), fall_drop);
            cells.push(percent(d, n));
            dangerous += d;
            steps += n;
        }
        cells.push(percent(dangerous, steps));
        let mark = if permille == params.rugged_permille { "→" } else { " " };
        println!("{mark}{permille:>17} {}", cells.iter().map(|v| format!("{v:>9}")).collect::<Vec<_>>().join(" "));
    }

    // Richness.
    println!();
    println!("БОГАТСТВО РАСТЕНИЙ. Сумма богатства вида на 16 384 клетки (площадь прежней карты), большая выборка,");
    println!("среднее по зёрнам. Цель — richness_total из набора, допуск ± 2 %; «сегодня» — прежние карты 128 × 128.");
    println!(
        "{:<14} {:>7} {:>8} {:>11} {:>8} {:>8} {:>8} {:>10} {:>12}   малая выборка по зёрнам, % от цели",
        "вид", "цель", "сегодня", "как посеяно", "в наборе", "с ним", "от цели", "от сегодня", "предлагается"
    );
    let edible: Vec<bool> = (0..species)
        .map(|s| !catalog.diseases.iter().any(|d| d.food.iter().any(|f| usize::from(f.species) == s)))
        .collect();
    let cells = large_cells * SEEDS.len() as u64;
    let mut worst = 0u64;
    let mut food_rows = Vec::new();
    let (mut food_now, mut food_today) = (0u64, 0u64);
    for (s, p) in catalog.plants.iter().enumerate() {
        let Some(total) = p.placement.richness_total.map(u64::from) else { continue };
        let scale = u64::from(p.placement.richness_scale);
        let mut pooled = [0u64; 256];
        for seed in &large {
            for (sum, n) in pooled.iter_mut().zip(seed[s]) {
                *sum += n;
            }
        }
        let today = TODAY.iter().find(|t| t.0 == p.id);
        let placed = scaled_sum(&pooled, 1000) * RICHNESS_AREA / cells;
        let got = scaled_sum(&pooled, scale) * RICHNESS_AREA / cells;
        let fitted = fitted_scale(&pooled, cells, total).map_or("—".to_string(), |f| f.to_string());
        let by_seed: Vec<String> = small
            .iter()
            .map(|seed| deviation(scaled_sum(&seed[s], scale) * RICHNESS_AREA / small_cells, total))
            .collect();
        worst = worst.max(got.abs_diff(total) * 1000 / total);
        println!(
            "{:<14} {:>7} {:>8} {:>11} {:>8} {:>8} {:>8} {:>10} {:>12}   {}",
            p.id,
            total,
            today.map_or("—".to_string(), |t| t.1.to_string()),
            placed,
            scale,
            got,
            deviation(got, total),
            today.map_or("—".to_string(), |t| deviation(got, t.1)),
            fitted,
            by_seed.join(" / ")
        );
        // Food units at the peak with the scale of the pack.
        let food: u64 = (1..256u64)
            .map(|raw| pooled[raw as usize] * u64::from(peak_units(p, (raw * scale / 1000).clamp(1, 255) as u8)))
            .sum::<u64>()
            * RICHNESS_AREA
            / cells;
        if edible[s] {
            food_now += food;
            food_today += today.map_or(0, |t| t.2);
        }
        food_rows.push((p.id.clone(), today.map(|t| t.2), food, edible[s]));
    }
    println!(
        "Наибольшее отклонение от цели на большой выборке: {},{} % ({}).",
        worst / 10,
        worst % 10,
        if worst <= 20 {
            "в допуске"
        } else {
            "вне допуска: внесите предлагаемые числа в richness_scale"
        }
    );
    println!();
    println!("ЕДА НА ПИКЕ. Единиц еды на 16 384 клетки в лучшую пору обычного года, большая выборка.");
    println!("{:<22} {:>8} {:>8} {:>8}", "вид", "сегодня", "теперь", "откл.%");
    for (id, today, food, edible) in &food_rows {
        println!(
            "{:<22} {:>8} {:>8} {:>8}{}",
            id,
            today.map_or("—".to_string(), |t| t.to_string()),
            food,
            today.map_or("—".to_string(), |t| deviation(*food, t)),
            if *edible { "" } else { "   (ядовит, в сумму не входит)" }
        );
    }
    println!("{:<22} {:>8} {:>8} {:>8}", "всего съедобного", food_today, food_now, deviation(food_now, food_today));

    // Start windows.
    println!();
    println!("СТАРТОВОЕ ОКНО (2 × 2 чанка). Окна перебираются кольцами вокруг начала координат; годится первое, где");
    println!(
        "воды {}–{} %, у воды не меньше {START_SHORE_LAND} клеток суши, еды на пике {}–{}, каждого вида {}–{} % цели",
        START_WATER.0, START_WATER.1, START_FOOD.0, START_FOOD.1, START_RICHNESS.0, START_RICHNESS.1
    );
    println!(
        "и не меньше {START_DEEP} % воды не пересыхает в первый год. Сегодня на карте 128 × 128: воды 8 %, еды 61 628–62 891."
    );
    let mut outside = vec![0usize; species];
    let mut windows = 0;
    let mut within = 0;
    for seed in START_SEEDS {
        let config = genesis_pack::mvp(seed);
        let source = ProceduralSource::new(seed, params);
        let start = find_start(&source, &config);
        let m = &start.measures;
        let area = RICHNESS_AREA;
        let ratios: Vec<u64> = catalog
            .plants
            .iter()
            .zip(&m.richness)
            .filter_map(|(p, sum)| p.placement.richness_total.map(|t| sum * 100 / u64::from(t)))
            .collect();
        let found = if start.verdict.accepted() {
            within += usize::from(start.ring <= 3);
            format!("найдено в кольце {}", start.ring)
        } else {
            format!("НЕ НАЙДЕНО, взято ближайшее (кольцо {}, промах {} ‰)", start.ring, start.verdict.miss)
        };
        println!(
            "зерно {seed:>2}: {found}, чанки ({}, {})…({}, {}); вода {} %, суши у воды {}, еды {}, виды {}–{} % цели, \
             не пересыхает {} % воды",
            start.chunk.cx,
            start.chunk.cy,
            start.chunk.cx + 1,
            start.chunk.cy + 1,
            percent(u64::from(m.basin), area),
            m.shore_land,
            m.peak_food,
            ratios.iter().min().copied().unwrap_or(0),
            ratios.iter().max().copied().unwrap_or(0),
            percent(u64::from(m.deep), u64::from(m.basin)),
        );
        // Which bands the 49 windows of rings 0–3 miss.
        let mut search = StartSearch::new(&source, &config);
        let (mut ok, mut water, mut shore, mut food, mut richness, mut deep) = (0, 0, 0, 0, 0, 0);
        for (ring, chunk) in start_windows() {
            if ring > 3 {
                break;
            }
            let measures = search.measure(chunk);
            let v = search.judge(&measures);
            windows += 1;
            for (s, p) in catalog.plants.iter().enumerate() {
                if let Some(total) = p.placement.richness_total.map(u64::from) {
                    let sum = measures.richness[s] * 100;
                    outside[s] += usize::from(sum < START_RICHNESS.0 * total || sum > START_RICHNESS.1 * total);
                }
            }
            ok += usize::from(v.accepted());
            water += usize::from(!v.water);
            shore += usize::from(!v.shore);
            food += usize::from(!v.food);
            richness += usize::from(!v.richness);
            deep += usize::from(!v.deep);
        }
        println!(
            "          из 49 окон колец 0–3 годятся {ok}; не проходят: по воде {water}, по берегу {shore}, по еде \
             {food}, по видам {richness}, по глубине {deep}"
        );
    }
    println!("В пределах кольца 3 окно найдено на {within} зёрнах из {} (нужно не меньше 5).", START_SEEDS.len());
    let by_species: Vec<String> = catalog
        .plants
        .iter()
        .zip(&outside)
        .filter(|(p, _)| p.placement.richness_total.is_some())
        .map(|(p, n)| format!("{} {n}", p.id))
        .collect();
    println!(
        "Сколько из {windows} окон колец 0–3 выходят за {}–{} % цели по виду: {}.",
        START_RICHNESS.0,
        START_RICHNESS.1,
        by_species.join(", ")
    );

    // Band (f): deep hollows of the start window.
    println!();
    println!(
        "ИЗРЫТАЯ ЗЕМЛЯ СТАРТОВОГО ОКНА. Котловин (клеток воды) глубже {START_PIT} дм в окне — не больше {START_PITS}: окно с"
    );
    println!(
        "крутыми берегами пропускается, поиск идёт дальше по тем же кольцам. «Опасные шаги» — доля шагов с суши на"
    );
    println!(
        "сушу внутри окна с перепадом не меньше {fall_drop} дм (для сравнения: по ней окна шести зёрен не различаются)."
    );
    // The first window that keeps the other bands, and the first that
    // keeps this one too: (ring, chunk, deep hollows).
    let pick = |seed: u64| {
        let config = genesis_pack::mvp(seed);
        let source = ProceduralSource::new(seed, params);
        let mut search = StartSearch::new(&source, &config);
        let (mut before, mut after) = (None, None);
        for (ring, chunk) in start_windows() {
            let m = search.measure(chunk);
            let v = search.judge(&m);
            if v.before_pits() && before.is_none() {
                before = Some((ring, chunk, m.pits));
            }
            if v.accepted() {
                after = Some((ring, chunk, m.pits));
                break;
            }
        }
        (before, after)
    };
    let danger = |seed: u64, window: ChunkPos| {
        let source = ProceduralSource::new(seed, params);
        let chunk = CHUNK as usize;
        let side = 2 * chunk;
        let mut s =
            Sample { side, elevation: vec![0; side * side], basin: vec![0; side * side], rugged: vec![0; side * side] };
        for wy in 0..2usize {
            for wx in 0..2usize {
                let base = source.generate(ChunkPos { cy: window.cy + wy as i32, cx: window.cx + wx as i32 }, &bare);
                for row in 0..chunk {
                    let (from, to) = (row * chunk, (wy * chunk + row) * side + wx * chunk);
                    s.elevation[to..to + chunk].copy_from_slice(&base.elevation[from..from + chunk]);
                    s.basin[to..to + chunk].copy_from_slice(&base.basin[from..from + chunk]);
                    s.rugged[to..to + chunk].copy_from_slice(&base.rugged[from..from + chunk]);
                }
            }
        }
        let (d, n) = dangerous_steps(&s, fall_drop);
        percent(d, n)
    };
    let place = |w: Option<(i32, ChunkPos, u32)>, seed: u64| match w {
        Some((ring, c, pits)) => format!(
            "кольцо {ring}, чанки ({}, {})…({}, {}), котловин глубже {START_PIT} дм {pits}, опасных шагов {} %",
            c.cx,
            c.cy,
            c.cx + 1,
            c.cy + 1,
            danger(seed, c)
        ),
        None => "окна нет".to_string(),
    };
    for seed in START_SEEDS {
        let (before, after) = pick(seed);
        if before == after {
            println!("зерно {seed:>2}: окно прежнее — {}", place(after, seed));
        } else {
            println!("зерно {seed:>2}: было — {}", place(before, seed));
            println!("          стало — {}", place(after, seed));
        }
    }
    const MANY: u64 = 200;
    let (mut moved, mut lost, mut none) = (0, 0, 0);
    let mut further = [0usize; 7];
    let mut rings = [0usize; 8];
    for seed in 1..=MANY {
        let (before, after) = pick(seed);
        match (before, after) {
            (Some(b), Some(a)) => {
                rings[a.0 as usize] += 1;
                if a != b {
                    moved += 1;
                    further[(a.0 - b.0) as usize] += 1;
                }
            }
            (Some(_), None) => lost += 1,
            _ => none += 1,
        }
    }
    let list = |v: &[usize]| v.iter().enumerate().map(|(i, n)| format!("{i} — {n}")).collect::<Vec<_>>().join(", ");
    println!(
        "Зёрна 1–{MANY}: полоса отклоняет первое годное окно на {} зёрнах; на {moved} из них найдено другое (на сколько \
         колец дальше: {}), на {lost} годного окна в кольцах 0–6 не осталось (берётся ближайшее по промаху); \
         без этой полосы окна нет на {none}.",
        moved + lost,
        list(&further)
    );
    println!("Кольцо найденного окна, зёрна 1–{MANY}: {}.", list(&rings[..7]));

    // Speed.
    println!();
    let source = ProceduralSource::new(1, params);
    let positions: Vec<ChunkPos> = (-8..8).flat_map(|cy| (-8..8).map(move |cx| ChunkPos { cy, cx })).collect();
    let mut best = u128::MAX;
    let mut kept = 0u64;
    for _ in 0..5 {
        let started = Instant::now();
        for pos in &positions {
            kept += u64::from(source.generate(*pos, &catalog).richness[0]);
        }
        best = best.min(started.elapsed().as_nanos() / positions.len() as u128);
    }
    let mut sketch = u128::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        for _ in 0..16 {
            for pos in &positions {
                kept += u64::from(source.sketch(*pos, &catalog).0[0].water);
            }
        }
        sketch = sketch.min(started.elapsed().as_nanos() / (16 * positions.len() as u128));
    }
    std::hint::black_box(kept);
    println!("СКОРОСТЬ (лучший из пяти проходов по 256 чанкам, эта сборка):");
    println!("  один чанк: {} мкс (цель не больше 600, предел 1200)", best / 1000);
    println!("  набросок чанка для дальнего вида: {},{} мкс (цель не больше 20)", sketch / 1000, sketch % 1000 / 100);
    Ok(())
}
