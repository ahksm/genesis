//! What an agent perceives. Observations are built from the state and
//! given to the brain; the brain never reads the state directly.

use crate::ids::EntityId;
use crate::life::Sex;
use crate::lifecycle::LifeStage;
use crate::time::Tick;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub agent: EntityId,
    pub tick: Tick,
    /// Where the agent is. A stand-in for path integration (the sense of
    /// one's own position), until agents build their own maps.
    pub x: i32,
    pub y: i32,
    /// Height of the patch it stands on, dm above sea level.
    pub elevation: i32,
    pub hunger: u32,
    pub thirst: u32,
    pub energy: u32,
    pub health: u32,
    /// Core body temperature, deci-°C (370 is normal).
    pub core_temp: i16,
    /// What the skin felt in the last tick, deci-°C (air, wet, wind,
    /// shade, others nearby, moving).
    pub felt_temp: i16,
    /// How wet the body is, ‰: 1000 soaked, 0 dry.
    pub wet: u16,
    /// How light it is, 0 (dark night) ..= 1000 (full daylight). At night
    /// sight is shorter: below 100 one cell, below 300 two.
    pub light: u16,
    pub asleep: bool,
    /// How unwell the agent feels (interoception), 0 (well) ..= 1000.
    pub malaise: u16,
    /// Pain from an injury, 0 ..= 1000.
    pub pain: u16,
    /// The agent has a fever.
    pub fever: bool,
    /// A sick stomach, 0 ..= 1000 (poisoning, a gut infection). Which food
    /// or water caused it the agent is not told.
    pub nausea: u16,
    /// Own sex and life stage, and body size, ‰ of an adult.
    pub sex: Sex,
    pub life_stage: LifeStage,
    pub size: u16,
    /// Feels pregnant (from about day 60).
    pub pregnant: bool,
    /// Has milk (from a birth until no child has nursed for some days).
    pub lactating: bool,
    /// The body's hormones as it feels them (interoception, #66).
    pub hormones: HormoneObs,
    /// The child it carries, and who carries it.
    pub carrying: Option<EntityId>,
    pub carried_by: Option<EntityId>,
    /// Who nursed it in the last tick.
    pub nursed_by: Option<EntityId>,
    /// Who gave it a bite in the last tick, and of what.
    pub fed: Option<FedObs>,
    /// It mated in the last tick (with the one it chose `Mate` toward).
    pub mated: bool,
    /// Temperament from its genes (0..=1000, 500 average), for the brain.
    pub temperament: Temperament,
    /// Patches in sight, row by row (ascending `dy`, then `dx`), within the
    /// square of the sight radius: only those whose ground the eyes reach
    /// over the hills and through the trees (`sight.rs`). The agent's own
    /// patch and its eight neighbours are always there; the rest of the
    /// square may have holes. Far patches show the ground, water and trees
    /// but not the food on them, nor the species of small plants. Empty
    /// while asleep.
    pub cells: Vec<CellObs>,
    /// Other agents in sight: in the line of sight and large enough at
    /// their distance (moving ones are noticed farther than still ones,
    /// adults farther than children). While asleep, and out of sight, only
    /// young children crying within the cry radius (they wake a sleeper
    /// who hears them).
    pub others: Vec<AgentObs>,
    /// Smoke columns and fires seen beyond the patches in sight (up to
    /// [`crate::sight::FAR_SIGHT`] patches): a smoke column by day when
    /// its top shows over the ground between, a fire's light in the dark.
    pub far: Vec<FarObs>,
    /// Sounds heard this tick, loudest first (at most
    /// [`crate::hearing::HEARD_MAX`]; from rules v13 voices, a moan, are
    /// listed after them, at most as many again): a coarse kind, the level at the ear
    /// and a bearing with the ear's error. Never who made it: a sound
    /// tells its maker only when the maker is also seen. Asleep, only
    /// what is loud enough to wake (see `docs/living-world.md`, «Слух»).
    pub heard: Vec<HeardObs>,
    /// What the agent holds: left hand, right hand. Felt, so known in sleep.
    pub hands: [Option<PieceObs>; 2],
    /// Pieces lying on its own patch (`docs/design/material-culture.md`).
    /// Empty while asleep.
    pub pieces_here: Vec<PieceObs>,
    /// Stocks of loose matter on its own patch that still hold pieces
    /// (indices in the catalog's stocks): "there are pebbles here". Which
    /// piece a `Pick` from a stock brings is not known before. Empty while
    /// asleep.
    pub stocks_here: Vec<u16>,
    /// Pieces placed on the site lattice of its own patch, with their ends
    /// (`crate::site`). Empty while asleep.
    pub placed_here: Vec<(PieceObs, crate::site::Spot, crate::site::Spot)>,
    /// Those seen to die in the last tick (rules v13): in sight as a
    /// lying body would be. Empty while asleep.
    pub deaths_seen: Vec<DeathSeen>,
}

/// A piece as seen and handled. The substance index stands for what the
/// eye and hand tell (colour, gloss, weight), as a plant's species does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceObs {
    pub id: EntityId,
    pub substance: u16,
    pub mass_g: u32,
    pub dims_mm: [u16; 3],
    /// Cutting edges, and the sharpest one's radius, µm (0 with no edge).
    pub edges: u8,
    pub sharpest_um: u16,
    /// Depth of a groove cut across it, µm: seen on a piece being cut.
    pub groove_um: u32,
}

impl PieceObs {
    pub fn of(id: EntityId, p: &crate::matter::Piece) -> Self {
        PieceObs {
            id,
            substance: p.substance,
            mass_g: p.mass_g,
            dims_mm: p.dims_mm,
            edges: p.edges.len().min(255) as u8,
            sharpest_um: p.edges.iter().map(|e| e.radius_um).min().unwrap_or(0),
            groove_um: p.groove_um,
        }
    }
}

/// Hormone levels, interoceptive signals for the brain: each ‰ of the
/// level a healthy adult reaches (`docs/body-reproduction.md`). They tell
/// how the body is, never a rule: the brain decides what to make of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HormoneObs {
    /// Progress of puberty, ‰ (1000: complete).
    pub puberty: u16,
    pub estradiol: u16,
    pub progesterone: u16,
    pub testosterone: u16,
    /// Prolactin from suckling.
    pub prolactin: u16,
    /// Sexual interest the hormones allow, ‰: 0 before puberty; in a woman
    /// it rises with estradiol and falls with progesterone, in a man it
    /// follows testosterone.
    pub libido: u16,
    /// Energy balance of the last weeks, ‰ (1000 well fed).
    pub balance: u16,
}

/// A sound as the ear gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeardObs {
    pub kind: SoundKind,
    /// Level at the ear, tenths of a dB (re 20 µPa).
    pub level: i32,
    /// Bearing toward the sound as heard, degrees clockwise from north
    /// (north is −y), with an error that grows in noise; `None` when it
    /// comes from all around (its own patch).
    pub bearing: Option<u16>,
}

/// What a sound sounds like, coarsely. A sound only just above what the
/// ear can catch is `Unknown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SoundKind {
    /// A crying child (or anything that sounds like one).
    CryLike,
    /// Footsteps.
    Steps,
    /// A loud boom: thunder.
    Boom,
    /// Running or lapping water.
    Water,
    /// A human voice (a hook: nobody speaks yet).
    Voice,
    /// An animal call (a hook: there are no animals yet).
    Call,
    Unknown,
}

/// Something seen far away: a smoke column or a fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarObs {
    pub dx: i8,
    pub dy: i8,
    pub kind: FarKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FarKind {
    Smoke,
    Fire,
}

/// A bite given by another agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FedObs {
    pub by: EntityId,
    /// Plant species index, `u16::MAX` for food the operator left.
    pub species: u16,
}

/// Phenotypes of the temperament genes, 0..=1000 (500 average).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temperament {
    pub curiosity: u16,
    pub sociability: u16,
    pub fearfulness: u16,
}

impl Default for Temperament {
    fn default() -> Self {
        Self { curiosity: 500, sociability: 500, fearfulness: 500 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellObs {
    pub dx: i8,
    pub dy: i8,
    /// Height of the patch, dm above sea level.
    pub elevation: i32,
    /// How broken the ground of the patch is: the largest abrupt drop a
    /// walker meets inside it, dm (255: 25.5 m or more).
    pub rugged: u8,
    /// There is water here today (`water_depth_dm > 0`), frozen or not.
    pub water: bool,
    /// Depth of today's water, dm; 0 is dry. Up to 3 dm can be waded,
    /// deeper water cannot be entered.
    pub water_depth_dm: u8,
    /// The water is frozen: it cannot be drunk or entered.
    pub frozen: bool,
    /// Shallow warm water that stands still.
    pub stagnant: bool,
    /// Snow lies here; it can be eaten for a little water.
    pub snow: bool,
    /// Trees here give shade.
    pub shade: bool,
    /// Plant species index in the catalog, `u16::MAX` for none, and also
    /// when the patch is too far to tell the species (a tree's is told
    /// across the whole sight, a bush's or herb's within about 270 m).
    pub species: u16,
    /// Edible units here now (the plant plus food left by the operator),
    /// when `food_seen`; 0 otherwise.
    pub food: u16,
    /// Near enough to make out the food items: one's own patch and the
    /// eight beside it. Farther, how much food there is is not known and
    /// `food` is 0.
    pub food_seen: bool,
}

impl CellObs {
    /// Can be walked into: dry land, or water shallow enough to wade.
    pub fn passable(&self) -> bool {
        !self.frozen && self.water_depth_dm <= crate::env::WADE_DEPTH_DM
    }

    /// Water that can be drunk.
    pub fn drinkable(&self) -> bool {
        self.water && !self.frozen
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentObs {
    pub id: EntityId,
    pub dx: i8,
    pub dy: i8,
    pub asleep: bool,
    /// Looks ill (coughing, limping, feverish): sick with a noticeable
    /// severity, or injured.
    pub visibly_ill: bool,
    /// Infant, child, adolescent, adult or elder, as one can see.
    pub life_stage: LifeStage,
    pub sex: Sex,
    /// Carried by someone.
    pub carried: bool,
    /// A child under 3 whose hunger, thirst or cold is above the catalog's
    /// distress level: it cries, heard within the cry radius even out of sight.
    pub distress: bool,
    /// Visibly pregnant (from about day 120).
    pub pregnant_visible: bool,
    /// A young one at the breast: nursed in the last tick (by whom is not
    /// shown; the one nursing it is beside it).
    pub nursed: bool,
    /// What can be seen of the body's harm (rules v13), each only as far
    /// as a human eye or ear makes it out (`crate::harm`):
    pub harm: HarmSeen,
}

/// What others see and hear of an agent's harm, at the distance they are
/// from it (`crate::harm`). Zero where it cannot be made out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmSeen {
    /// It took a step in the last tick (motion is seen farther than a
    /// still body: `crate::sight`).
    pub moving: bool,
    /// A limp: the gait of a body walking on a wound, graded by the
    /// wound's severity now, ‰. Seen while it walks, as far as a person's
    /// action can be recognised.
    pub limp: u16,
    /// Lying (asleep or resting) and not walking.
    pub lying: bool,
    /// The wound itself, severity now ‰: seen only close (as food items
    /// are: its own patch and the eight beside).
    pub wound: u16,
    /// Signs of illness close by (a flushed face, vomiting, shivering):
    /// the worst illness's severity, ‰, from the level at which it shows.
    pub ill: u16,
    /// Its moaning is heard (pain at the moaning level) and it is seen:
    /// a sound tells its maker only when the maker is also seen.
    pub moaning: bool,
    /// It was hurt in the last tick (a fall): the severity of the new
    /// injury, ‰. A fall is a gross movement, seen wherever it is seen.
    pub hurt: u16,
    /// It was given a bite in the last tick (seen close).
    pub fed: bool,
    /// It ate in the last tick (seen close).
    pub ate: bool,
}

/// Someone seen to die in the last tick, where it fell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeathSeen {
    pub id: EntityId,
    pub dx: i8,
    pub dy: i8,
}
