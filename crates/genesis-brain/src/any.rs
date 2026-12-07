//! A brain chosen by name: brain v0 (the default) or mind v1. A world
//! records its brain's name and version in its passport and run header,
//! so opening it picks the same brain again.

use crate::v0::BrainV0;
use crate::v1::BrainV1;
use crate::{Brain, BrainError, BrainInfo, CampMemory, Cause, MemorySummary};
use genesis_core::numbers::{NumberDef, Override};
use genesis_core::{Decision, EntityId, Observation, Tick};

/// Which brain. Brain v0 is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    #[default]
    V0,
    V1,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::V0, Kind::V1];

    /// The short name used on the command line and in lab files.
    pub fn id(self) -> &'static str {
        match self {
            Kind::V0 => "v0",
            Kind::V1 => "v1",
        }
    }

    /// `v0` or `v1`.
    pub fn parse(s: &str) -> Result<Kind, String> {
        Kind::ALL
            .into_iter()
            .find(|k| k.id() == s.trim())
            .ok_or_else(|| format!("unknown brain «{s}»: v0 (brain v0, the default) or v1 (mind v1)"))
    }

    /// The brain whose `describe().name` is `name`.
    pub fn of_name(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| AnyBrain::new(*k, 0, 0).describe().name == name)
    }

    /// The registry numbers of this brain.
    pub fn numbers(self) -> &'static [NumberDef] {
        match self {
            Kind::V0 => crate::v0::NUMBERS,
            Kind::V1 => crate::v1::numbers::NUMBERS.as_slice(),
        }
    }
}

/// Brain v0 or mind v1, behind one type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnyBrain {
    V0(BrainV0),
    V1(Box<BrainV1>),
}

impl AnyBrain {
    /// `seed` and `salt` key the brain's own random streams.
    pub fn new(kind: Kind, seed: u64, salt: u64) -> Self {
        match kind {
            Kind::V0 => AnyBrain::V0(BrainV0::new(seed, salt)),
            Kind::V1 => AnyBrain::V1(Box::new(BrainV1::new(seed, salt))),
        }
    }

    /// The brain of a world whose header names `name`.
    pub fn for_name(name: &str, seed: u64, salt: u64) -> Result<Self, BrainError> {
        let kind = Kind::of_name(name).ok_or_else(|| BrainError::WrongBrain(name.to_string()))?;
        Ok(Self::new(kind, seed, salt))
    }

    pub fn kind(&self) -> Kind {
        match self {
            AnyBrain::V0(_) => Kind::V0,
            AnyBrain::V1(_) => Kind::V1,
        }
    }

    /// The camp of an agent, if it has one.
    pub fn camp(&self, agent: EntityId) -> Option<CampMemory> {
        match self {
            AnyBrain::V0(b) => b.camp(agent),
            AnyBrain::V1(b) => b.camp(agent),
        }
    }

    fn inner(&self) -> &dyn Brain {
        match self {
            AnyBrain::V0(b) => b,
            AnyBrain::V1(b) => b.as_ref(),
        }
    }

    fn inner_mut(&mut self) -> &mut dyn Brain {
        match self {
            AnyBrain::V0(b) => b,
            AnyBrain::V1(b) => b.as_mut(),
        }
    }
}

impl Brain for AnyBrain {
    fn describe(&self) -> BrainInfo {
        self.inner().describe()
    }

    fn number_defs(&self) -> &'static [NumberDef] {
        self.inner().number_defs()
    }

    fn set_numbers(&mut self, overrides: &[Override]) -> Result<(), BrainError> {
        self.inner_mut().set_numbers(overrides)
    }

    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision> {
        self.inner_mut().decide_batch(tick, observations)
    }

    fn decide_batch_explained(&mut self, tick: Tick, observations: &[Observation]) -> (Vec<Decision>, Vec<Cause>) {
        self.inner_mut().decide_batch_explained(tick, observations)
    }

    fn checkpoint(&self) -> Vec<u8> {
        self.inner().checkpoint()
    }

    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError> {
        self.inner_mut().restore(checkpoint)
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        self.inner().memory_summary(agent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brains_are_found_by_short_name_and_by_their_own_name() {
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.id()), Ok(k));
            let b = AnyBrain::new(k, 1, 0);
            assert_eq!(Kind::of_name(&b.describe().name), Some(k));
            assert_eq!(b.number_defs().len(), k.numbers().len());
        }
        assert_eq!(Kind::default(), Kind::V0);
        assert!(Kind::parse("v2").is_err());
        assert!(AnyBrain::for_name("other", 1, 0).is_err());
        assert_ne!(AnyBrain::new(Kind::V0, 1, 0).describe(), AnyBrain::new(Kind::V1, 1, 0).describe());
    }
}
