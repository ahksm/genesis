# World starts (presets)

A new world begins with one of three starts. `genesis new` makes a band
unless `--preset` says otherwise.

| key | id | name in the program | who | agents |
|---|---|---|---|---|
| `band` | P4 | «Band» | people of all ages with kin, couples and a shared past (default) | 25 by default, `--agents` 4 to 200 |
| `group` | P3 | «Группа» | unrelated adults, as many women as men, 16–35 years | 10 by default |
| `pair` | P1 | «Пара основателей» | a woman and a man, 18–25 years, near water | always 2 |

The group and the pair are unchanged: worlds made with them before the band
existed open, run and verify as before, and the reference worlds of the
tests (the golden hash) are group worlds made by `WorldConfig::new`, which
still defaults to the group. `genesis bench` and the balance audit also
still default to the group, since the audit's targets were set with it.

```powershell
.\target\release\genesis.exe new worlds\band --seed 42                  # a band of 25
.\target\release\genesis.exe new worlds\big  --seed 42 --agents 40      # a band of 40
.\target\release\genesis.exe new worlds\old  --seed 42 --preset group   # the former default
```

## The band (P4)

Code: `crates/genesis-core/src/band.rs` (composition) and
`World::spawn_band` in `crates/genesis-core/src/world.rs` (placing it).

### How it is put together

1. **One elder lineage**, and a second one in half of the bands of 20 or
   more: a woman of 48–66 and her partner, each alive or not according to
   forager survival since she was 20 (at least one of them is alive).
2. Her **children**, generated birth by birth (see the numbers below); each
   lives to its age now with the forager survival of a child born alive.
   An adult child (16+) stays in the band with one chance in two, whatever
   its sex. A child who stayed and is 18 or older lives with a partner
   from elsewhere (no kin in the band) with a chance of 80 %, in a
   household of its own, with their own children.
3. **Unrelated families**: a couple (woman 17–42) with the children they
   have now, generated the same way, until a family no longer fits.
4. **Single unrelated adults** (16–55, either sex) fill the rest.
5. A man is 0–8 years older than his partner.
6. A mother nurses her youngest child in the band while it is younger than
   2.8 years: she starts lactating, carries it, and the child is not
   weaned. Every child below that age has its mother in the band.
7. Genes: a founder with a parent in the band inherits from that parent; a
   parent who is not in the band (dead or living elsewhere) is drawn as a
   founder genome.
8. Each household gets its own hearth, a dry patch within three patches of
   the start site; members of a household start on it.

Everything comes from two random streams keyed by the seed and the branch
salt, so the same seed gives the same band, and another seed or salt
another band. No fractional numbers are used.

### Numbers and their sources

| what | value used | source |
|---|---|---|
| Survival of a child born alive to its age now | Siler hazard h(x) = a1·e^(−b1·x) + a2 + a3·e^(b3·x) with a1 0.422, b1 1.131, a2 0.013, a3 1.47·10⁻⁴, b3 0.086, integrated to a table by whole year. Gives l(15) = 0.564, l(45) = 0.354 | Gurven & Kaplan 2007, table 2, row "average hunter-gatherer" (the paper gives l15 = 0.57, l45 = 0.36) |
| A woman's first birth | uniform 18–21 years, mean 19.5 | Robson & Wood 2008, table 2: forager mean 19.5 years (four groups, 18.8 Hadza to 20.5 Hiwi) |
| Between two births | uniform 36–53 months, mean 3.7 years | Robson & Wood 2008, table 2: forager mean 3.69 years (3.2 Ache to 4.12 !Kung). The spread around the mean is our choice |
| Weaning | 2.8 years | Robson & Wood 2008, table 2 (Ache and !Kung) |
| Last birth | before 45 | the base pack's female fertility, which is zero from 45 |
| Either sex stays with its parents or leaves; adult siblings often live together; most band members are not kin | an adult child stays with one chance in two, of either sex; one or two lineages plus unrelated families and singles | Hill et al. 2011 (32 foraging societies, 5 067 people) |
| Band size | 25 | the median residential group of foragers is 27 (mean 41.4, range 13–250, 263 groups: Marlowe 2005 as tabulated in Smith et al. 2010, table 1); a Hadza camp averages about 30 (Berbesque et al. 2016, citing Marlowe). 25 is a little under, so that a world year still runs fast |

Modelling choices without a source: the elder woman's age (48–66), the
couple woman's age (17–42), the singles' ages (16–55), the partner age gap
(0–8 years), the 80 % of adult children with a partner, the 50 % chance of
a second lineage, and the "one in two" of staying (Hill et al. say either
sex may stay or leave; they do not give this number for our use).

### What it gives

Over 200 seeds at the default size (5 000 founders): 39.9 % are under 15,
11.6 % under 3, 7.6 % are 50 or older; 50.7 % are women; the median age is
21; 88 % have a parent or a child in the band; a band has 7.6 households
and 2.7 nursing mothers on average. These are outputs of the rules above,
not targets checked against a population.

### What is generated, and what is not

Generated:

- ages, sexes and genomes;
- mothers and fathers in the band (both directions of the kin graph:
  children are listed with their parents, as for children born in the
  world), siblings and grandchildren through them;
- couples through shared children and a shared hearth; the dossier shows
  such a couple as partners with 0 matings recorded in this world;
- each woman's count of past deliveries (including children who died or
  live elsewhere), and her last birth set to tick 0 for mothers;
- nursing: lactation, the child carried and not weaned.

Not generated:

- **No memories.** Brain v0 starts every founder with an empty memory: it
  does not know its kin, its partner or any place. Brain v0 learns kin
  from nursing, carrying and growing up together, so a founder treats its
  adult kin as strangers (see the first days below).
- **No pair bond in the core.** The core has no "partner" state; a couple
  is only a shared hearth and shared children.
- No pregnancies at the start, no illnesses, no wounds, no hunger
  differences beyond the usual small random spread.
- No dead kin as records: a parent who is not in the band leaves only a
  missing link (`untracked` in the dossier).
- No adoption, step-parents, polygyny or divorce.
- No differences in skill, status or knowledge of the land.

## First days of a band under brain v0

Observed, not tuned: seed 1, 25 founders, 3 days, causes from the decision
log (`genesis_runtime::read_decisions`).

- Adults spend the days idling near others, eating and drinking near the
  start, huddling against the April cold (+7 to +10 °C) and sleeping about
  11 hours a night. Children under three stay in their mothers' arms.
- **Mating starts on the first day.** The first `Mate` choice is at 14:46
  on day 1, by a single man of 50 courting a 24-year-old woman whose
  household partner is someone else; they mate at 14:55 and she conceives.
  By the end of day 3, 7 pairs have mated (16 matings); 2 of them are
  couples of the composition (the elder couple and one young couple), the
  others are not.
- Because founders do not know their kin, kin court each other: a full
  brother and sister mated on days 2 and 3, and a man of 33 courted his
  own mother (she did not mate with him). A 58-year-old woman, past
  fertility, mated with an unrelated man of 21.
- In the group preset with the same seed, the first mating is on the
  morning of day 2.
- Children's health at the start is lower than adults' (27–76 % for those
  under 12): that is the size-limited maximum health of a child, not a
  decline; it is the same at tick 0.

## Sources

- Gurven M., Kaplan H. 2007. Longevity among hunter-gatherers: a
  cross-cultural examination. *Population and Development Review*
  33(2):321–365. Table 2 checked on 7.12.2026:
  https://gurven.anth.ucsb.edu/sites/secure.lsit.ucsb.edu.anth.d7_gurven/files/sitefiles/papers/GurvenKaplan2007pdr.pdf
- Robson S. L., Wood B. 2008. Hominin life history: reconstruction and
  evolution. *Journal of Anatomy* 212(4):394–425.
  doi:10.1111/j.1469-7580.2008.00867.x. Table 2 and its notes checked on
  7.12.2026: https://pmc.ncbi.nlm.nih.gov/articles/PMC2409099
- Hill K. R., Walker R. S., Božičević M., Eder J., Headland T., Hewlett B.,
  Hurtado A. M., Marlowe F., Wiessner P., Wood B. 2011. Co-residence
  patterns in hunter-gatherer societies show unique human social
  structure. *Science* 331(6022):1286–1289. doi:10.1126/science.1199071.
  Abstract checked on 7.12.2026 (full text not read):
  https://carta.anthropogeny.org/node/311043
- Smith E. A., Hill K., Marlowe F., et al. 2010. Wealth transmission and
  inequality among hunter-gatherers. *Current Anthropology* 51(1):19–34.
  Table 1 (data from Marlowe 2005) checked on 7.12.2026:
  https://pmc.ncbi.nlm.nih.gov/articles/PMC2999363/
- Berbesque J. C., Wood B. M., Crittenden A. N., Mabulla A., Marlowe F. W.
  2016. Eat first, share later. *Evolution and Human Behavior*
  37:281–286. Checked for the project's survey, reference [43] of
  `docs/research/08-people-start.md`.

Not used, though asked about: Marlowe 2010 (*The Hadza*) and Howell 1979
(*Demography of the Dobe !Kung*) were not opened; their numbers enter only
through the summaries above (Robson & Wood's !Kung birth interval,
Berbesque et al.'s Hadza camp size).
