# Body hormones, puberty and the reproductive cycle

Issue #66, rules v9 (after matter, #36, took v8). The rule system `genesis.endocrine`
(`crates/genesis-core/src/endocrine.rs`) keeps an integer hormonal state
in every body and updates it once a day per agent. Sexual maturity,
fertility and sexual interest follow from that state instead of from age
tables:

- a body can mate only after menarche (a woman) or spermarche (a man);
- a woman conceives only on one of the six fertile days of an ovulatory
  cycle, with the chance of the day;
- nursing and a lean body hold the cycle back; the cycle stops for good
  at menopause;
- the brain gets the levels as interoceptive signals in the observation
  and decides what to do with them.

The age tables of the pack (`female_fertility`, `male_fertility`,
`conception`, `conception_hunger`, `conception_hungry_factor`,
`conception_health`, `conception_weak_factor`,
`lactation_infertile_days`) no longer decide conception. They stay in the
pack format so that old packs still load. Only `conception_sick_factor`
is still read, as the factor by which an illness slows puberty and lowers
the chance that a cycle is ovulatory. The fertility gene still scales the
chance of conception.

All levels are integers in ‰ of the level a healthy adult reaches (a
cycle's estradiol peak, the luteal progesterone peak, a young man's
testosterone). Every number below is in the registry of numbers
(`body.*`, `genesis info` lists them; the lab can vary them).

## Energy balance

`balance` (‰) is how fed the body has been over the last weeks:
1000 − hunger ‰, smoothed with a time constant of `body.balance_days`
(60 days). It stands in for the energy available to reproduction and for
body fat. The energy factor is 0 at or below `body.balance_lean` (450),
1000 at or above `body.balance_full` (800) and linear between.

Why: ovarian function in women follows energy availability as a
continuum, not a switch: estradiol and progesterone fall and cycles
become anovulatory with negative energy balance or heavy work, and the
effect reverses when energy returns (Ellison 2001; Ellison 2008).
Short swings in energy change male testosterone little, long ones more
(Ellison 2008), hence the long smoothing.

## Puberty

Puberty progresses from `body.puberty_start_female` (9 years) or
`body.puberty_start_male` (10 years). In a fed and healthy body it takes
`body.puberty_days` (1300 days); a fully lean body goes at
`body.puberty_min_rate` (300 ‰) of that speed, an ill one at
`conception_sick_factor` of it. Menarche is the end of puberty; a boy
makes sperm from `body.spermarche` (700 ‰) of his puberty.

What comes out (tests in `crates/genesis-core/tests/endocrine.rs`):

| Body | Menarche | Sources |
|---|---|---|
| well fed (hunger 10 %) | about 12.6 years | well-fed populations, 12–13 years |
| lean (hunger 45 %) | 15–17.5 years | Hadza 16.0, Ju/'hoansi (!Kung) 16.6 (Walker et al. 2006, table 2) |
| starving | later still | |

A well-fed boy reaches spermarche at 12–13.6 years (median 13.4 years in
Nielsen et al. 1986, at an early stage of puberty, before the growth
spurt).

Founders and agents the operator adds arrive with the hormones of their
age: past `body.founder_menarche` (16 years, the forager value) puberty
is over, and a grown woman is on a random day of a cycle; a younger
one is part of the way through puberty. A newborn starts with no
puberty.

## The cycle

A cycle has a follicular phase of `body.follicular_days` ±
`body.follicular_spread` (17 ± 3) days and a luteal phase of
`body.luteal_days` (12) days, 29 days on average (Bull et al. 2019: mean
29.3 days over 600 000 cycles, follicular 16.9, luteal 12.4). Day 0 is
the first day of menses; ovulation is the last day of the follicular
phase. Each cycle draws its length and whether it is ovulatory from its
own random stream (`Subsystem::Endocrine`, keyed by agent and tick).

Levels: estradiol climbs to its peak the day before ovulation;
progesterone stays low until ovulation and peaks in the middle of the
luteal phase, at the cycle's luteal quality. An anovulatory cycle has no
surge and no corpus luteum.

**Fertile window.** Conception is possible only on the six days ending
with the day of ovulation, with chances 0.10, 0.16, 0.14, 0.27, 0.31 and
0.33 per mating (Wilcox, Weinberg & Baird 1995, table 1; no pregnancy
was attributed to intercourse after the day of ovulation). The chance is
multiplied by the luteal quality (lower in a lean body:
`body.lean_floor` 500 ‰ at no energy), by the woman's age factor, by
`body.conception_scale` (1000 ‰; the tests set it high to force a
conception) and by the fertility gene. The man must be past spermarche.

**Adolescent subfertility.** Just after menarche only
`body.ovulatory_at_menarche` (200 ‰) of cycles are ovulatory; the share
rises linearly to all cycles over `body.ovulatory_ramp_days` (1825 days,
5 years); about half are ovulatory two years after menarche. It is
further multiplied by the energy factor and, when ill, by
`conception_sick_factor`. Apter & Vihko (1983) found that half of the
cycles were ovulatory one year after an early menarche (before 12) and
only 4.5 years after a late one (13 or later); with menarche at 16 this
model is on the fast side (see «Not done»).

**Age.** The age factor is 1000 ‰ to 30 years, 800 at 35, 400 at 40, 200
at 43, 50 at 45 and 0 from 47, linear between: in natural-fertility
populations fertility starts to fall at about 30, is below a third of
its peak in the early forties and approaches zero at 45 (Hawkes & Smith
2010).

**Menopause.** Cycles stop at `body.menopause_years` (50): half of the
women of natural-fertility populations have their last birth at about
40 and reach menopause about ten years later (Hawkes & Smith 2010).

## Pregnancy, birth and lactational amenorrhoea

A pregnancy stops the cycle; estradiol and progesterone are high. After
a birth there is no cycle for at least `body.postpartum_days` (45):
women who do not breastfeed first ovulate on average between day 45 and
day 94 (Jackson & Glasier 2011).

Every tick a mother nurses, the food the child takes from her milk is
counted as ‰ of the food it needs in a whole day (`suckling_today`; each
child counts on its own). Once a day it is smoothed over
`body.suckling_days` (7) into `suckling`, which is her prolactin. A new
cycle starts only when prolactin is below a threshold that depends on
her energy: `body.resume_lean` (450 ‰) for a lean mother, up to
`body.resume_fed` (800 ‰) for a well-fed one.

Why both: Konner & Worthman (1980) found that !Kung mothers nursed about
four times an hour, day and night, with long amenorrhoea and a mean
birth spacing of 44 months; ovarian steroids were low in nursing women
and correlated with the interval between bouts, not with the total time
nursing. Valeggia & Ellison (2009) showed in well-fed Toba women that
amenorrhoea (10.2 ± 4.3 months) ended when the mother's energy balance
turned positive, whatever the nursing (the metabolic load model). So
here the child's demand for milk (how often and how much it lives on
milk, not the length of a bout) raises prolactin, and the mother's energy
sets how much of it holds the cycle back.

What comes out with the base pack's milk curve (all of a child's food
from milk to half a year, 30 % at two years, none at three): a well-fed
mother cycles again after 300–360 days, a lean one after 560–640; a
child weaned at three months lets the cycle return within four months.

## Men

Testosterone = puberty × the energy-scaled factor (`body.lean_floor` at
no energy, 1000 at full energy). A man past spermarche can father a
child; no male age table limits it.

## Sexual interest and the brain

`libido` (‰) is 0 before maturity. In a woman it is
estradiol − progesterone / 2: it rises with estradiol toward ovulation
and falls in the luteal phase (Roney & Simmons 2013); it is low in
lactational amenorrhoea and after menopause. In a man it follows
testosterone.

The observation carries `hormones`: puberty, estradiol, progesterone,
testosterone, prolactin, libido and balance, each ‰
(`genesis_core::HormoneObs`). They are interoceptive signals: the core
does not tell the brain what to do with them.

Brain v0 (version 19) only courts while `hormones.libido` is at least
`LIBIDO_MIN` (300) in `crates/genesis-brain/src/v0/kin.rs`: before
puberty, in a woman's luteal days, while nursing and after menopause the
mating urge leads to nothing. This is the owner's decision that there is
no mating before hormonal readiness. Mind v1 (`docs/design/mind-v1.md`,
6.7) will use the same signals as the sensitivity term of sexual
interest.

The core rule of mating also asks for a mature body of both partners
(`reproduction::can_mate`), whatever the brain chooses.

## Determinism

Everything is integer. The daily update of an agent runs at its daily
minute (`lifecycle::hazard_minute`), so the order of agents never matters;
the cycle's draws come from a stream keyed by agent and tick. The state
is part of `Reproduction` and of the state hash, and survives a reload
(test `hormones_are_deterministic_and_survive_a_reload`).

## What changed in the world

`genesis lab run` of the default world, preset «Group», 6 seeds × 5
years, before (rules v7) and after (the hormones alone, measured before
the merge with matter, #36, rules v8: brain v0 picks nothing up, so
matter does not change these numbers); mean over the seeds (range).
A record, not a gate: five years are too short for a child born in the
world to reach puberty, so it shows the cycle and lactation, not menarche.

| Indicator | Before | After |
|---|---|---|
| births | 8.7 (7–10) | 6.5 (5–8) |
| conceptions | 10.0 (8–13) | 8.0 (5–10) |
| mother's age at first birth, years | 26.8 (25.1–29.1) | 27.8 (25.0–31.8) |
| birth interval (previous child lived to 2), years | 2.52 (2.31–2.95) | 3.17 (3.05–3.27), 5 seeds |
| died before 1 year, % of births | 23.0 (0–50) | 2.8 (0–16.7) |
| deaths, all | 8.5 (5–14) | 5.2 (3–8) |
| deaths: hunger / thirst / cold | 0.8 / 1.7 / 0.8 | 1.3 / 0.3 / 0.3 |
| deaths: illness / wound | 5.2 / 0 | 3.0 / 0.2 |
| alive at the end | 10.2 (6–13) | 11.3 (8–15) |

Births are spaced further apart (lactational amenorrhoea and the fertile
window instead of a flat 4 % chance and 18 fixed months), closer to the
three to four years of foragers (!Kung 44 months, Konner & Worthman 1980).

## Not done

- The ovulatory ramp after menarche does not depend on the age at
  menarche (Apter & Vihko 1983 found it slower after a late menarche).
- No body fat or weight: the energy balance is smoothed hunger.
- Libido is a fixed formula of the levels; it has no learning, mood or
  partner term (that is mind v1, 6.7).
- Male fertility does not fall with age; no andropause.
- The unused age tables stay in the pack format.

## Sources

- Apter D., Vihko R. (1983). Early menarche, a risk factor for breast
  cancer, indicates early onset of ovulatory cycles. *J Clin Endocrinol
  Metab* 57(1):82–86. doi:10.1210/jcem-57-1-82
- Bull J. R. et al. (2019). Real-world menstrual cycle characteristics of
  more than 600,000 menstrual cycles. *npj Digital Medicine* 2:83.
  doi:10.1038/s41746-019-0152-7
- Ellison P. T. (2001). *On Fertile Ground: A Natural History of Human
  Reproduction*. Harvard University Press.
- Ellison P. T. (2008). Energetics, reproductive ecology, and human
  evolution. *PaleoAnthropology* 2008:172–200.
- Hawkes K., Smith K. R. (2010). Do women stop early? Similarities in
  fertility decline in humans and chimpanzees. *Ann N Y Acad Sci*
  1204:43–53.
- Jackson E., Glasier A. (2011). Return of ovulation and menses in
  postpartum nonlactating women: a systematic review. *Obstet Gynecol*
  117(3):657–662.
- Konner M., Worthman C. (1980). Nursing frequency, gonadal function, and
  birth spacing among !Kung hunter-gatherers. *Science* 207:788–790.
- Nielsen C. T. et al. (1986). Onset of the release of spermatozoa
  (spermarche) in boys in relation to age, testicular growth, pubic hair,
  and height. *J Clin Endocrinol Metab* 62(3):532–535.
- Roney J. R., Simmons Z. L. (2013). Hormonal predictors of sexual
  motivation in natural menstrual cycles. *Horm Behav* 63(4):636–645.
- Valeggia C., Ellison P. T. (2009). Interactions between metabolic and
  reproductive functions in the resumption of postpartum fecundity.
  *Am J Hum Biol* 21(4):559–566.
- Walker R. et al. (2006). Growth rates and life histories in twenty-two
  small-scale societies. *Am J Hum Biol* 18:295–311.
- Wilcox A. J., Weinberg C. R., Baird D. D. (1995). Timing of sexual
  intercourse in relation to ovulation: effects on the probability of
  conception, survival of the pregnancy, and sex of the baby. *N Engl J
  Med* 333:1517–1521.
