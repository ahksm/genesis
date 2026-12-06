//! The signal grid: sound, odour, smoke and light around the agents.
//!
//! Every sense of an agent is built the same way: a source emits a
//! signal, the environment attenuates it (and the wind carries odour and
//! smoke), a sense organ reads the field at its own point with a threshold
//! and noise, and the brain gets only what was caught. This module is the
//! shared middle part: sources and the field. Sense organs (sight #46,
//! hearing #47, smell and taste #48) read it through the methods of
//! [`SignalField`]; they add their own thresholds and errors.
//!
//! What it holds, for the tick that is running:
//! - sound sources ([`SoundSource`]) — instantaneous, levels computed at a
//!   listener on demand (spreading, ISO 9613-1 air absorption, forest);
//! - background noise per patch (quiet air, wind, rain, water);
//! - odour and smoke ([`Plume`]) — a mean field per kind that persists,
//!   drifts with the [`Wind`], spreads and fades; read raw or as puffs;
//! - light sources ([`LightSource`]) — 1/d² from points (fire later).
//!
//! Levels are computed for a patch when asked, not stored for every
//! patch: there are few sources and few listeners, and an empty grid then
//! costs nothing. All numbers live in [`params`].
//!
//! Determinism: the field is not part of the hashed world state. Nothing
//! emits into it yet, so it is always empty and every run, replay and
//! reload sees the same (empty) field; the golden hash is unchanged.
//! Sound and light last one tick and are rebuilt by the systems that make
//! them, so they never need storing. The plume does persist across ticks:
//! when the first emitter is wired (#48), the plume must become part of
//! the saved and hashed state (with a `RULES_VERSION` bump), or a reload
//! would lose the odour in the air.

pub mod cover;
pub mod math;
pub mod params;
pub mod plume;
pub mod sound;
pub mod wind;

#[cfg(test)]
mod tests;

pub use cover::{Cover, CoverMap, GroundCover, WorldCover, cover_of};
pub use params::Db10;
pub use plume::{OdourKind, Plume};
pub use sound::{Air, Band, Heard, SoundSource};
pub use wind::{Wind, WindModel};

use crate::chunk::ChunkPos;
use crate::climate::Now;
use crate::input::Dir;
use crate::time::Tick;
use crate::world::Pos;
use math::{bearing, dir_of};
use params::*;

/// A light made during this tick (a fire, later).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightSource {
    pub emitter: u64,
    pub pos: Pos,
    /// Luminous intensity, candela.
    pub candela: u32,
}

/// Signals of the running tick. See the module documentation.
#[derive(Clone, Debug)]
pub struct SignalField {
    seed: u64,
    salt: u64,
    tick: Tick,
    air: Air,
    wind_model: WindModel,
    sounds: Vec<SoundSource>,
    lights: Vec<LightSource>,
    plume: Plume,
}

impl SignalField {
    /// An empty field of a world with this seed and branch salt.
    pub fn new(seed: u64, salt: u64) -> Self {
        Self {
            seed,
            salt,
            tick: 0,
            air: Air::default(),
            wind_model: WindModel::new(seed, salt),
            sounds: Vec::new(),
            lights: Vec::new(),
            plume: Plume::default(),
        }
    }

    /// Nothing emitted and nothing in the air.
    pub fn is_quiet(&self) -> bool {
        self.sounds.is_empty() && self.lights.is_empty() && self.plume.is_empty()
    }

    /// Starts a tick: forgets the sounds and lights of the last one, and
    /// moves the plume one tick on with the wind of `now`. Patches outside
    /// the chunks for which `active` is true lose their odour.
    ///
    /// With nothing emitted and nothing in the air it only notes the time
    /// and the weather (the wind is worked out from a cache that changes
    /// every half hour of simulated time).
    pub fn begin_tick(&mut self, now: &Now, active: impl Fn(ChunkPos) -> bool) {
        self.tick = now.tick;
        let wind = self.wind_model.at(now);
        self.air = Air::of(now, wind);
        if self.is_quiet() {
            return;
        }
        self.sounds.clear();
        self.lights.clear();
        self.plume.advance(wind, active);
    }

    /// Works out the air (temperature, rain, wind) of `now` without
    /// starting a tick: the world calls it once a step is over and when it
    /// is built, so that what is heard between steps belongs to the time
    /// of the observation, also after a reload.
    pub fn set_air(&mut self, now: &Now) {
        let wind = self.wind_model.at(now);
        self.air = Air::of(now, wind);
    }

    // --- emission (rule systems) -------------------------------------------

    pub fn emit_sound(&mut self, src: SoundSource) {
        self.sounds.push(src);
    }

    pub fn emit_light(&mut self, src: LightSource) {
        self.lights.push(src);
    }

    /// Releases `units` of an odour (or smoke) on a patch.
    pub fn emit_odour(&mut self, p: Pos, kind: OdourKind, units: u32) {
        self.plume.add(p, kind, units);
    }

    // --- reading (sense organs) ----------------------------------------------

    pub fn tick(&self) -> Tick {
        self.tick
    }

    pub fn wind(&self) -> Wind {
        self.air.wind
    }

    pub fn air(&self) -> &Air {
        &self.air
    }

    pub fn sounds(&self) -> &[SoundSource] {
        &self.sounds
    }

    pub fn plume(&self) -> &Plume {
        &self.plume
    }

    pub fn lights(&self) -> &[LightSource] {
        &self.lights
    }

    /// Total sound level on a patch: background and every source, `Db10`.
    pub fn sound_at(&self, p: Pos, cover: &mut impl CoverMap) -> Db10 {
        sound::total_at(&self.sounds, p, &self.air, cover)
    }

    /// Background noise on a patch (wind, rain, water), `Db10`.
    pub fn noise_at(&self, p: Pos, cover: &mut impl CoverMap) -> Db10 {
        sound::background_at(p, &self.air, cover)
    }

    /// Level of one source on a patch, `Db10` (`None` out of range).
    pub fn level_from(&self, src: &SoundSource, p: Pos, cover: &mut impl CoverMap) -> Option<Db10> {
        sound::level_at(src, p, &self.air, cover)
    }

    /// The sources heard on a patch, loudest first: at or above
    /// `threshold` and not masked by the background. Each comes with its
    /// level, how far above the noise it is and its true bearing.
    pub fn loudest_sources_heard(&self, p: Pos, threshold: Db10, cover: &mut impl CoverMap) -> Vec<Heard> {
        sound::heard_at(&self.sounds, p, threshold, &self.air, cover)
    }

    /// Mean units of an odour on a patch (what a perfect, slow nose would
    /// average to).
    pub fn odour_at(&self, p: Pos, kind: OdourKind) -> u32 {
        self.plume.at(p, kind)
    }

    /// What a nose gets this tick: puffs with gaps (0 between puffs).
    pub fn odour_sniff(&self, p: Pos, kind: OdourKind) -> u32 {
        self.plume.sniff(self.seed, self.salt, self.tick, p, kind)
    }

    /// Mean smoke on a patch (smoke is also an odour kind).
    pub fn smoke_at(&self, p: Pos) -> u32 {
        self.plume.at(p, OdourKind::SMOKE)
    }

    /// Where the mean odour is stronger: the neighbour with the most, if
    /// it has more than this patch. Animals mostly find a source by going
    /// upwind while they smell it ([`SignalField::upwind`]); the gradient
    /// of the mean is the slow, averaged cue.
    pub fn odour_toward(&self, p: Pos, kind: OdourKind) -> Option<Dir> {
        let here = self.plume.at(p, kind);
        let mut best: Option<(u32, Dir)> = None;
        for d in Dir::ALL {
            let (dx, dy) = d.delta();
            let v = self.plume.at(Pos { x: p.x + dx, y: p.y + dy }, kind);
            if v > here && best.is_none_or(|(b, _)| v > b) {
                best = Some((v, d));
            }
        }
        best.map(|(_, d)| d)
    }

    /// The direction the wind comes from (where odour comes from), `None`
    /// in dead calm.
    pub fn upwind(&self) -> Option<Dir> {
        (self.air.wind.speed_cm_s > 0).then(|| dir_of(self.air.wind.from_deg))
    }

    /// Light from point sources on a patch, millilux (1/d², no
    /// occlusion). Daylight is `Now::light`.
    pub fn light_at(&self, p: Pos) -> u32 {
        let mut total: u64 = 0;
        for l in &self.lights {
            let (dx, dy) = (p.x - l.pos.x, p.y - l.pos.y);
            if dx.abs().max(dy.abs()) > LIGHT_MAX_RANGE {
                continue;
            }
            let d_m = sound::distance_cm(l.pos, p) / 100;
            total += u64::from(l.candela) * 1000 / (d_m * d_m) as u64;
        }
        total.min(u64::from(u32::MAX)) as u32
    }

    /// The true bearing from `p` toward `q`, degrees clockwise from north.
    pub fn bearing(p: Pos, q: Pos) -> Option<u16> {
        bearing(q.x - p.x, q.y - p.y)
    }
}
