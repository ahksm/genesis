//! Kinship as the observer knows it: everyone who ever lived in the world,
//! their parents and children (from the world's own records) and who
//! formed a pair with whom (from the events). Rebuilt when the program
//! starts; one small record per agent that ever lived.

use crate::model::{
    FamilyOut, LineageOut, LineagesOut, PartnerRelOut, RelativeOut, TreeNodeOut, TreeOut, TreePersonOut,
};
use crate::text;
use genesis_core::{Calendar, DeathCause, LifeStages, Sex, Tick, WorldState};
use std::collections::{BTreeMap, BTreeSet};

/// Most people one `/v1/agents/{id}/tree` answer holds.
pub const TREE_MAX: usize = 200;
/// `/v1/lineages` lists everyone only in a world of at most this many people.
pub const LINEAGE_MAX: usize = 300;
/// Most partners a card lists (the latest).
const PARTNERS_SHOWN: usize = 20;

/// Two agents as a pair: matings seen and children together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pairing {
    pub first: Tick,
    pub last: Tick,
    pub times: u32,
    pub children: u32,
}

/// One agent that lived in the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub id: u64,
    pub sex: Sex,
    /// When it appeared: born, a founder (0) or added by the operator.
    pub born: Tick,
    pub age_at_spawn: u64,
    pub generation: u32,
    pub mother: Option<u64>,
    pub father: Option<u64>,
    pub died: Option<(Tick, DeathCause)>,
    /// Children, ascending (the oldest first).
    pub children: Vec<u64>,
    pub partners: BTreeMap<u64, Pairing>,
}

impl Person {
    pub fn alive(&self) -> bool {
        self.died.is_none()
    }

    /// Alive at `tick`: already there and not yet dead (a death at `tick`
    /// itself still counts as alive).
    pub fn alive_at(&self, tick: Tick) -> bool {
        self.born <= tick && self.died.is_none_or(|(d, _)| d >= tick)
    }

    /// Age at `tick`, or at death if it died earlier.
    pub fn age(&self, tick: Tick) -> u64 {
        let t = self.died.map_or(tick, |(d, _)| d.min(tick));
        self.age_at_spawn + t.saturating_sub(self.born)
    }

    /// Born in the world: it has parents and came newborn. (A founder of
    /// the band may have parents in the world too, but was born before it.)
    pub fn born_here(&self) -> bool {
        self.mother.is_some() && self.age_at_spawn == 0
    }

    /// One of the agents the world began with.
    pub fn founder(&self) -> bool {
        self.born == 0 && !self.born_here()
    }
}

/// Everyone who ever lived, by id.
#[derive(Clone, Debug, Default)]
pub struct Families {
    people: BTreeMap<u64, Person>,
    /// Entries of the world's list of the dead already applied.
    dead_seen: usize,
}

impl Families {
    pub fn get(&self, id: u64) -> Option<&Person> {
        self.people.get(&id)
    }

    pub fn sex(&self, id: u64) -> Option<Sex> {
        self.people.get(&id).map(|p| p.sex)
    }

    pub fn len(&self) -> usize {
        self.people.len()
    }

    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Person> {
        self.people.values()
    }

    /// Takes in the newly born and the newly dead of the world.
    pub fn sync(&mut self, s: &WorldState) {
        let mut new = Vec::new();
        for d in s.dead.iter().skip(self.dead_seen) {
            let died = Some((d.died, d.cause));
            match self.people.get_mut(&d.id.0) {
                Some(p) => p.died = died,
                None => new.push(Person {
                    id: d.id.0,
                    sex: d.sex,
                    born: d.born,
                    age_at_spawn: d.age.saturating_sub(d.died.saturating_sub(d.born)),
                    generation: d.generation,
                    mother: d.mother.map(|m| m.0),
                    father: d.father.map(|f| f.0),
                    died,
                    children: Vec::new(),
                    partners: BTreeMap::new(),
                }),
            }
        }
        self.dead_seen = s.dead.len();
        for (id, l) in s.life.iter() {
            if !self.people.contains_key(&id.0) {
                new.push(Person {
                    id: id.0,
                    sex: l.sex,
                    born: l.born,
                    age_at_spawn: l.age_at_spawn,
                    generation: l.generation,
                    mother: l.mother.map(|m| m.0),
                    father: l.father.map(|f| f.0),
                    died: None,
                    children: Vec::new(),
                    partners: BTreeMap::new(),
                });
            }
        }
        self.add(new);
    }

    /// Adds people that are not known yet and links them to their parents.
    /// The parents of a founder who was born before the world began (the
    /// band) were a pair then: they are partners with that child, with no
    /// mating seen.
    pub fn add(&mut self, new: Vec<Person>) {
        // All first, then the links: a dead child may come before its parent.
        let links: Vec<(u64, [Option<u64>; 2])> = new.iter().map(|p| (p.id, [p.mother, p.father])).collect();
        let mut before: Vec<(u64, u64)> = Vec::new();
        for p in new {
            if let (false, false, Some(m), Some(f)) =
                (self.people.contains_key(&p.id), p.born_here(), p.mother, p.father)
            {
                before.push((m, f));
            }
            self.people.entry(p.id).or_insert(p);
        }
        for (m, f) in before {
            for (a, b) in [(m, f), (f, m)] {
                if let Some(p) = self.people.get_mut(&a) {
                    p.partners.entry(b).or_insert(Pairing { first: 0, last: 0, times: 0, children: 0 }).children += 1;
                }
            }
        }
        for (id, parents) in links {
            for parent in parents.into_iter().flatten() {
                if let Some(pp) = self.people.get_mut(&parent)
                    && let Err(i) = pp.children.binary_search(&id)
                {
                    pp.children.insert(i, id);
                }
            }
        }
    }

    /// `a` mated with `b` (its own `Mated` event); true the first time.
    pub fn mated(&mut self, a: u64, b: u64, tick: Tick) -> bool {
        let Some(p) = self.people.get_mut(&a) else { return false };
        let e = p.partners.entry(b).or_insert(Pairing { first: tick, last: tick, times: 0, children: 0 });
        e.last = tick;
        e.times += 1;
        e.times == 1
    }

    /// A child of `mother` and `father` was born.
    pub fn born(&mut self, mother: u64, father: u64, tick: Tick) {
        for (a, b) in [(mother, father), (father, mother)] {
            if let Some(p) = self.people.get_mut(&a) {
                let e = p.partners.entry(b).or_insert(Pairing { first: tick, last: tick, times: 0, children: 0 });
                e.children += 1;
            }
        }
    }

    /// Siblings of `p`: (id, kind) — `twin`, `sibling`,
    /// `half_sibling_maternal` or `half_sibling_paternal`; full ones first,
    /// each group the oldest first.
    pub(crate) fn siblings(&self, p: &Person) -> Vec<(u64, &'static str)> {
        let of = |parent: Option<u64>| -> BTreeSet<u64> {
            parent
                .and_then(|id| self.people.get(&id))
                .map(|pp| pp.children.iter().copied().collect())
                .unwrap_or_default()
        };
        let (by_mother, by_father) = (of(p.mother), of(p.father));
        let mut full = Vec::new();
        let mut half = Vec::new();
        for id in by_mother.union(&by_father).copied().filter(|id| *id != p.id) {
            let Some(s) = self.people.get(&id) else { continue };
            let both = by_mother.contains(&id) && by_father.contains(&id);
            if both {
                full.push((id, if s.born == p.born && p.born_here() { "twin" } else { "sibling" }));
            } else if by_mother.contains(&id) {
                half.push((id, "half_sibling_maternal"));
            } else {
                half.push((id, "half_sibling_paternal"));
            }
        }
        full.extend(half);
        full
    }

    /// Descendants of all generations of `id` (each once), and how many are alive.
    fn descendants(&self, id: u64) -> (Vec<u64>, u32) {
        let mut seen = BTreeSet::new();
        let mut next: Vec<u64> = self.people.get(&id).map(|p| p.children.clone()).unwrap_or_default();
        while let Some(c) = next.pop() {
            if seen.insert(c)
                && let Some(p) = self.people.get(&c)
            {
                next.extend(p.children.iter().copied());
            }
        }
        let alive = seen.iter().filter(|c| self.people.get(c).is_some_and(Person::alive)).count() as u32;
        (seen.into_iter().collect(), alive)
    }

    fn relative(
        &self,
        p: &Person,
        kind: &'static str,
        relation: String,
        now: Tick,
        stages: &LifeStages,
    ) -> RelativeOut {
        let life_text = text::person(p.sex, p.age(now), stages);
        let death_text = p.died.map(|(_, cause)| {
            format!(
                "{} {} в возрасте {}",
                text::by_sex(Some(p.sex), "умер", "умерла"),
                text::died_of(cause),
                text::age_of(p.age(now))
            )
        });
        let status = death_text.clone().unwrap_or_else(|| life_text.clone());
        RelativeOut {
            agent: p.id,
            sex: text::sex_id(p.sex),
            alive: p.alive(),
            kind,
            text: format!("{relation} — A{}, {status}", p.id),
            relation,
            life_text,
            died_tick: p.died.map(|d| d.0),
            death_cause: p.died.map(|d| text::death_cause(d.1).0),
            death_text,
            other_parent: None,
        }
    }

    /// «Семья» of `id` at `now`.
    pub fn family(&self, id: u64, now: Tick, stages: &LifeStages) -> Option<FamilyOut> {
        let p = self.people.get(&id)?;
        let rel = |other: Option<u64>, kind: &'static str, word: fn(Sex) -> &'static str| {
            let o = self.people.get(&other?)?;
            Some(self.relative(o, kind, word(o.sex).to_string(), now, stages))
        };
        let mother = rel(p.mother, "mother", |_| "мать");
        let father = rel(p.father, "father", |_| "отец");
        let mut pairs: Vec<(&u64, &Pairing)> = p.partners.iter().collect();
        pairs.sort_by_key(|(_, pr)| std::cmp::Reverse(pr.last));
        pairs.truncate(PARTNERS_SHOWN);
        pairs.sort_by_key(|(id, pr)| (pr.first, **id));
        let partners = pairs
            .into_iter()
            .filter_map(|(other, pr)| {
                let o = self.people.get(other)?;
                let word = text::by_sex(Some(o.sex), "партнёр", "партнёрша").to_string();
                let mut relative = self.relative(o, "partner", word, now, stages);
                let mut more = Vec::new();
                if pr.times > 0 {
                    let n = u64::from(pr.times);
                    more.push(format!("образовывали пару {} {}", text::int(n), text::plural(n, "раз", "раза", "раз")));
                }
                if pr.children > 0 {
                    more.push(format!("общих детей: {}", pr.children));
                }
                if !more.is_empty() {
                    relative.text = format!("{}; {}", relative.text, more.join(", "));
                }
                Some(PartnerRelOut {
                    relative,
                    mated: pr.times,
                    first_tick: pr.first,
                    last_tick: pr.last,
                    children: pr.children,
                })
            })
            .collect();
        let children = p
            .children
            .iter()
            .filter_map(|c| {
                let o = self.people.get(c)?;
                let word = text::by_sex(Some(o.sex), "сын", "дочь").to_string();
                let mut r = self.relative(o, "child", word, now, stages);
                // Whose child it is besides this agent: «…; мать — A15».
                let (other, role) = if o.mother == Some(id) { (o.father, "отец") } else { (o.mother, "мать") };
                if let Some(other) = other {
                    r.text = format!("{}; {role} — A{other}", r.text);
                    r.other_parent = Some(other);
                }
                Some(r)
            })
            .collect();
        let siblings = self
            .siblings(p)
            .into_iter()
            .filter_map(|(sid, kind)| {
                let o = self.people.get(&sid)?;
                let f = o.sex == Sex::Female;
                let word = match (kind, f) {
                    ("twin", true) => "сестра-близнец",
                    ("twin", false) => "брат-близнец",
                    ("half_sibling_maternal", true) => "единоутробная сестра",
                    ("half_sibling_maternal", false) => "единоутробный брат",
                    ("half_sibling_paternal", true) => "единокровная сестра",
                    ("half_sibling_paternal", false) => "единокровный брат",
                    (_, true) => "сестра",
                    (_, false) => "брат",
                };
                Some(self.relative(o, kind, word.to_string(), now, stages))
            })
            .collect();
        let (desc, living) = self.descendants(id);
        let generation_text = match (p.generation, p.founder(), p.born_here()) {
            (0, true, _) => "поколение 0, из первых агентов мира".to_string(),
            (0, false, false) => {
                format!("поколение 0, {} оператором", text::by_sex(Some(p.sex), "добавлен", "добавлена"))
            }
            (g, ..) => format!("поколение {g}"),
        };
        Some(FamilyOut {
            generation: p.generation,
            founder: p.founder(),
            born_here: p.born_here(),
            generation_text,
            mother,
            father,
            partners,
            children,
            siblings,
            descendants: desc.len() as u32,
            living_descendants: living,
        })
    }

    fn person_out(&self, p: &Person, now: Tick, cal: &Calendar, stages: &LifeStages) -> TreePersonOut {
        let from_year = cal.time(p.born).year;
        let to_year = p.died.map(|(d, _)| cal.time(d).year);
        let years_text = match to_year {
            // «со второго», «со сто первого», but «с третьего».
            None if from_year == 2 || (101..=199).contains(&from_year) => format!("со {from_year}-го года"),
            None => format!("с {from_year}-го года"),
            Some(y) if y == from_year => format!("{y}-й год"),
            Some(y) => format!("годы {from_year}–{y}"),
        };
        TreePersonOut {
            id: p.id,
            sex: text::sex_id(p.sex),
            alive: p.alive(),
            generation: p.generation,
            mother: p.mother,
            father: p.father,
            founder: p.founder(),
            born_here: p.born_here(),
            born_tick: p.born,
            died_tick: p.died.map(|d| d.0),
            death_cause: p.died.map(|d| text::death_cause(d.1).0),
            from_year,
            to_year,
            years_text,
            life_text: text::person(p.sex, p.age(now), stages),
            children: p.children.len() as u32,
        }
    }

    /// The family tree of `id`: grandparents and parents, partners with
    /// whom it had children, and descendants down to great-grandchildren,
    /// at most [`TREE_MAX`] people.
    pub fn tree(&self, id: u64, now: Tick, cal: &Calendar, stages: &LifeStages) -> Option<TreeOut> {
        let p = self.people.get(&id)?;
        let mut seen = BTreeSet::from([id]);
        let mut people = vec![TreeNodeOut { person: self.person_out(p, now, cal, stages), depth: 0, relation: None }];
        let mut truncated = false;
        let mut add = |out: &mut Vec<TreeNodeOut>, other: u64, depth: i32, relation: &dyn Fn(Sex) -> &'static str| {
            let Some(o) = self.people.get(&other) else { return false };
            if !seen.insert(other) {
                return false;
            }
            if out.len() >= TREE_MAX {
                truncated = true;
                return false;
            }
            let relation = Some(relation(o.sex).to_string());
            out.push(TreeNodeOut { person: self.person_out(o, now, cal, stages), depth, relation });
            true
        };
        let f = |s: Sex, male: &'static str, female: &'static str| if s == Sex::Female { female } else { male };
        // Up: parents, then their parents.
        for parent in [p.mother, p.father].into_iter().flatten() {
            if add(&mut people, parent, -1, &|s| f(s, "отец", "мать"))
                && let Some(pp) = self.people.get(&parent)
            {
                for gp in [pp.mother, pp.father].into_iter().flatten() {
                    add(&mut people, gp, -2, &|s| f(s, "дедушка", "бабушка"));
                }
            }
        }
        // The other parents of its children.
        for c in &p.children {
            if let Some(cp) = self.people.get(c) {
                for other in [cp.mother, cp.father].into_iter().flatten().filter(|o| *o != id) {
                    add(&mut people, other, 0, &|s| f(s, "партнёр", "партнёрша"));
                }
            }
        }
        // Down, a generation at a time.
        let words: [(&'static str, &'static str); 3] = [("сын", "дочь"), ("внук", "внучка"), ("правнук", "правнучка")];
        let mut level = vec![id];
        for (depth, (male, female)) in (1..=3).zip(words) {
            let mut next = Vec::new();
            for parent in &level {
                let Some(pp) = self.people.get(parent) else { continue };
                for c in &pp.children {
                    if add(&mut people, *c, depth, &|s| f(s, male, female)) {
                        next.push(*c);
                    }
                }
            }
            level = next;
        }
        Some(TreeOut { agent: id, people, truncated, max_people: TREE_MAX })
    }

    /// Founders (agents without parents) and their descendants; everyone
    /// in a world of at most [`LINEAGE_MAX`] people.
    pub fn lineages(&self, now: Tick, cal: &Calendar, stages: &LifeStages) -> LineagesOut {
        let founders = self
            .people
            .values()
            .filter(|p| !p.born_here())
            .map(|p| {
                let (desc, living) = self.descendants(p.id);
                let generations =
                    desc.iter().filter_map(|d| self.people.get(d)).map(|d| d.generation).max().unwrap_or(0);
                let n = desc.len() as u64;
                let text = if n == 0 {
                    format!("A{}: потомков нет", p.id)
                } else {
                    let word = text::plural(n, "потомок", "потомка", "потомков");
                    let alive = text::plural(u64::from(living), "жив", "живы", "живы");
                    format!("A{}: {n} {word}, из них {alive} {living}, до {generations}-го поколения", p.id)
                };
                LineageOut {
                    agent: p.id,
                    sex: text::sex_id(p.sex),
                    alive: p.alive(),
                    founder: p.founder(),
                    descendants: n as u32,
                    living_descendants: living,
                    generations,
                    text,
                }
            })
            .collect();
        let complete = self.people.len() <= LINEAGE_MAX;
        let people = if complete {
            self.people.values().map(|p| self.person_out(p, now, cal, stages)).collect()
        } else {
            Vec::new()
        };
        LineagesOut { founders, people, complete, total: self.people.len(), max_people: LINEAGE_MAX }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use genesis_core::{CalendarStart, TICKS_PER_YEAR};

    pub(crate) const Y: Tick = TICKS_PER_YEAR;

    pub(crate) fn person(id: u64, sex: Sex, born: Tick, parents: Option<(u64, u64)>, generation: u32) -> Person {
        Person {
            id,
            sex,
            born,
            age_at_spawn: if parents.is_some() { 0 } else { 20 * Y },
            generation,
            mother: parents.map(|p| p.0),
            father: parents.map(|p| p.1),
            died: None,
            children: Vec::new(),
            partners: BTreeMap::new(),
        }
    }

    /// Four founders; 5 and 6 of 1 and 2; twins 7 and 8 of 3 and 4 (3
    /// died giving birth to them); 9 of 1 and 4; 10 of 5 and 7; 11 of 10
    /// and 9; 12 of 11 and 8.
    pub(crate) fn world() -> Families {
        use Sex::{Female as F, Male as M};
        let mut f = Families::default();
        let mut people = vec![
            person(1, F, 0, None, 0),
            person(2, M, 0, None, 0),
            person(3, F, 0, None, 0),
            person(4, M, 0, None, 0),
            person(5, F, Y, Some((1, 2)), 1),
            person(6, M, 3 * Y, Some((1, 2)), 1),
            person(7, M, 2 * Y, Some((3, 4)), 1),
            person(8, F, 2 * Y, Some((3, 4)), 1),
            person(9, M, 6 * Y, Some((1, 4)), 1),
            person(10, F, 20 * Y, Some((5, 7)), 2),
            person(11, M, 40 * Y, Some((10, 9)), 3),
            person(12, F, 60 * Y, Some((8, 11)), 4),
        ];
        people[2].died = Some((2 * Y, DeathCause::Childbirth));
        // Children may come before their parents.
        people.reverse();
        f.add(people);
        f.mated(5, 7, 19 * Y);
        f.mated(5, 7, 19 * Y + 100);
        f.born(5, 7, 20 * Y);
        f
    }

    #[test]
    fn a_family_names_parents_partners_children_and_siblings() {
        let f = world();
        let st = LifeStages::default();
        let five = f.family(5, 30 * Y, &st).unwrap();
        assert_eq!(five.mother.as_ref().unwrap().text, "мать — A1, пожилая женщина, 50 лет");
        assert_eq!(five.father.as_ref().unwrap().relation, "отец");
        let sib: Vec<(u64, &str)> = five.siblings.iter().map(|s| (s.agent, s.relation.as_str())).collect();
        assert_eq!(sib, [(6, "брат"), (9, "единоутробный брат")]);
        assert_eq!(five.children.len(), 1);
        assert_eq!(five.children[0].text, "дочь — A10, девочка, 10 лет; отец — A7");
        assert_eq!(five.children[0].other_parent, Some(7));
        assert_eq!(five.mother.as_ref().unwrap().other_parent, None);
        let p = &five.partners[0];
        assert_eq!((p.relative.agent, p.mated, p.children), (7, 2, 1));
        assert_eq!(p.relative.text, "партнёр — A7, мужчина, 28 лет; образовывали пару 2 раза, общих детей: 1");
        assert_eq!((five.descendants, five.living_descendants), (3, 3));
        assert_eq!(five.generation_text, "поколение 1");

        let seven = f.family(7, 30 * Y, &st).unwrap();
        let mother = seven.mother.unwrap();
        assert!(!mother.alive);
        assert_eq!(mother.death_cause, Some("childbirth"));
        assert_eq!(mother.text, "мать — A3, умерла при родах в возрасте 22 лет");
        let sib: Vec<(&str, &str)> = seven.siblings.iter().map(|s| (s.kind, s.relation.as_str())).collect();
        assert_eq!(sib, [("twin", "сестра-близнец"), ("half_sibling_paternal", "единокровный брат")]);
        let one = f.family(1, 30 * Y, &st).unwrap();
        assert_eq!(one.generation_text, "поколение 0, из первых агентов мира");
        assert!(one.founder && !one.born_here && one.mother.is_none());
        assert_eq!(one.descendants, 6);
        assert!(f.family(99, 0, &st).is_none());
    }

    #[test]
    fn a_tree_goes_two_up_and_three_down() {
        let f = world();
        let st = LifeStages::default();
        let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
        let t = f.tree(5, 70 * Y, &cal, &st).unwrap();
        let rows: Vec<(u64, i32, Option<&str>)> =
            t.people.iter().map(|n| (n.person.id, n.depth, n.relation.as_deref())).collect();
        assert_eq!(
            rows,
            [
                (5, 0, None),
                (1, -1, Some("мать")),
                (2, -1, Some("отец")),
                (7, 0, Some("партнёр")),
                (10, 1, Some("дочь")),
                (11, 2, Some("внук")),
                (12, 3, Some("правнучка")),
            ]
        );
        assert!(!t.truncated);
        let ten = f.tree(10, 70 * Y, &cal, &st).unwrap();
        let up: Vec<(u64, i32, Option<&str>)> =
            ten.people.iter().filter(|n| n.depth < 0).map(|n| (n.person.id, n.depth, n.relation.as_deref())).collect();
        assert_eq!(
            up,
            [
                (5, -1, Some("мать")),
                (1, -2, Some("бабушка")),
                (2, -2, Some("дедушка")),
                (7, -1, Some("отец")),
                (3, -2, Some("бабушка")),
                (4, -2, Some("дедушка")),
            ]
        );
        let three = &ten.people.iter().find(|n| n.person.id == 3).unwrap().person;
        assert_eq!((three.years_text.as_str(), three.alive, three.founder), ("годы 1–3", false, true));
        let me = &ten.people[0].person;
        assert_eq!((me.years_text.as_str(), me.mother, me.father, me.children), ("с 21-го года", Some(5), Some(7), 1));

        // A big family is cut, the nearest first.
        let mut big = world();
        let kids: Vec<Person> = (100..400).map(|id| person(id, Sex::Male, 50 * Y, Some((10, 9)), 3)).collect();
        big.add(kids);
        let t = big.tree(10, 70 * Y, &cal, &st).unwrap();
        assert_eq!(t.people.len(), TREE_MAX);
        assert!(t.truncated);
        assert!(t.people.iter().any(|n| n.depth == -2), "ancestors come first");
    }

    #[test]
    fn lineages_count_descendants_of_each_founder() {
        let f = world();
        let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
        let l = f.lineages(70 * Y, &cal, &LifeStages::default());
        let rows: Vec<(u64, u32, u32)> = l.founders.iter().map(|x| (x.agent, x.descendants, x.generations)).collect();
        assert_eq!(rows, [(1, 6, 4), (2, 5, 4), (3, 5, 4), (4, 6, 4)]);
        assert_eq!(l.founders[0].text, "A1: 6 потомков, из них живы 6, до 4-го поколения");
        assert!(l.complete);
        assert_eq!((l.people.len(), l.total), (12, 12));
    }
}
