//! Publication profiles: which features a world may use. A world keeps
//! its profile in `profile.json`; the hash of that file is part of the
//! world passport (`manifest.json`).

use crate::canonical::hash_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Feature names a profile can switch. Profiles may name only these.
pub const FEATURES: [&str; 14] = [
    "console.add_food",
    "console.clear_food",
    "console.set_regrowth",
    "console.spawn_agent",
    "console.tend_agent",
    "console.infect_agent",
    "console.heal_agent",
    "console.give_ideas",
    "preset.P1",
    "preset.P2",
    "preset.P3",
    "preset.P4",
    "ui.agent_faces",
    // «Показать всю местность»: ground nobody has seen yet, on the map routes.
    "ui.reveal_terrain",
];

/// Scenario presets a profile can allow.
pub const PRESETS: [&str; 4] = ["P1", "P2", "P3", "P4"];

/// Version of the program that introduced profiles.
const FIRST_CORE_VERSION: &str = "0.1.0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileClass {
    /// The owner's own worlds.
    Personal,
    Research,
    /// Worlds meant to be shown to others.
    Public,
}

impl ProfileClass {
    pub fn as_str(self) -> &'static str {
        match self {
            ProfileClass::Personal => "personal",
            ProfileClass::Research => "research",
            ProfileClass::Public => "public",
        }
    }
}

/// `gated` is allowed for now; later it will mean "allowed after a
/// separate confirmation".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeatureState {
    Off,
    Gated,
    On,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub profile_id: String,
    pub class: ProfileClass,
    pub version: u32,
    /// Oldest program version that understands this profile, "X.Y.Z".
    pub min_core_version: String,
    /// Key that signed the profile; `None` for an unsigned profile.
    pub key_id: Option<String>,
    pub features: BTreeMap<String, FeatureState>,
    pub presets_allowed: Vec<String>,
    pub innate_packages_allowed: Vec<String>,
    pub lineage_requirements: Vec<String>,
    /// Actions this profile forbids, by name (see [`crate::FORBIDDABLE`]).
    pub forbids: Vec<String>,
    /// Last day the profile is valid, "YYYY-MM-DD".
    pub not_after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileError {
    BadId,
    BadVersion,
    BadCoreVersion(String),
    NeedsNewerCore { required: String, current: String },
    UnknownFeature(String),
    UnknownPreset(String),
    UnknownForbid(String),
    BadKeyId,
    BadDate(String),
    UnknownBuiltin(String),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::BadId => write!(
                f,
                "имя профиля должно состоять из латинских букв, цифр, точек, дефисов и подчёркиваний \
                 (от 1 до 64 знаков)"
            ),
            ProfileError::BadVersion => write!(f, "версия профиля должна быть не меньше 1"),
            ProfileError::BadCoreVersion(v) => {
                write!(f, "min_core_version должна быть вида 0.1.0, а указано «{v}»")
            }
            ProfileError::NeedsNewerCore { required, current } => {
                write!(f, "профиль требует Genesis версии {required} или новее, а у вас версия {current}")
            }
            ProfileError::UnknownFeature(n) => write!(f, "неизвестная возможность «{n}»"),
            ProfileError::UnknownPreset(n) => write!(f, "неизвестный пресет «{n}»"),
            ProfileError::UnknownForbid(n) => write!(f, "неизвестное действие в списке запретов: «{n}»"),
            ProfileError::BadKeyId => write!(f, "key_id не может быть пустой строкой: для профиля без подписи — null"),
            ProfileError::BadDate(d) => write!(f, "not_after должна быть датой вида 2027-12-31, а указано «{d}»"),
            ProfileError::UnknownBuiltin(n) => {
                write!(f, "нет встроенного профиля «{n}»: есть personal и public")
            }
        }
    }
}

impl std::error::Error for ProfileError {}

fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.split('.').map(|p| {
        if p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit()) { None } else { p.parse().ok() }
    });
    let out = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(out)
}

fn valid_date(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| d.get(r).filter(|s| s.bytes().all(|c| c.is_ascii_digit()))?.parse().ok();
    let (Some(year), Some(month), Some(day)) = (num(0..4), num(5..7), num(8..10)) else { return false };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days: u32 = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

impl Profile {
    fn builtin(id: &str, class: ProfileClass, off: &[&str], presets: &[&str]) -> Profile {
        let features = FEATURES
            .iter()
            .map(|f| (f.to_string(), if off.contains(f) { FeatureState::Off } else { FeatureState::On }))
            .collect();
        Profile {
            profile_id: id.into(),
            class,
            version: 1,
            min_core_version: FIRST_CORE_VERSION.into(),
            key_id: None,
            features,
            presets_allowed: presets.iter().map(|p| p.to_string()).collect(),
            innate_packages_allowed: Vec::new(),
            lineage_requirements: Vec::new(),
            forbids: Vec::new(),
            not_after: None,
        }
    }

    /// The owner's own worlds: everything is on.
    pub fn personal() -> Profile {
        Self::builtin("personal", ProfileClass::Personal, &[], &PRESETS)
    }

    /// Worlds meant to be shown to others.
    pub fn public() -> Profile {
        let off = ["preset.P2", "console.give_ideas", "console.infect_agent", "ui.agent_faces", "ui.reveal_terrain"];
        Self::builtin("public", ProfileClass::Public, &off, &["P1", "P3", "P4"])
    }

    /// A built-in profile by name: `personal` or `public`.
    pub fn by_name(name: &str) -> Result<Profile, ProfileError> {
        match name {
            "personal" => Ok(Self::personal()),
            "public" => Ok(Self::public()),
            other => Err(ProfileError::UnknownBuiltin(other.into())),
        }
    }

    /// State of a feature. A feature the profile does not name is on in a
    /// personal profile and off in the others, so a profile written before
    /// the feature existed keeps its intent.
    pub fn feature(&self, name: &str) -> FeatureState {
        match self.features.get(name) {
            Some(s) => *s,
            None if self.class == ProfileClass::Personal => FeatureState::On,
            None => FeatureState::Off,
        }
    }

    pub fn forbids(&self, action_name: &str) -> bool {
        self.forbids.iter().any(|f| f == action_name)
    }

    /// Hash of the profile as it is stored: BLAKE3 of its canonical JSON.
    pub fn hash(&self) -> String {
        let value = serde_json::to_value(self).expect("profile serializes");
        hash_hex(&value).expect("profile holds only small integers")
    }

    /// Checks the profile against this program (`core_version`, "X.Y.Z").
    pub fn validate(&self, core_version: &str) -> Result<(), ProfileError> {
        let id = &self.profile_id;
        let id_ok = (1..=64).contains(&id.len())
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        if !id_ok {
            return Err(ProfileError::BadId);
        }
        if self.version == 0 {
            return Err(ProfileError::BadVersion);
        }
        let required = parse_version(&self.min_core_version)
            .ok_or_else(|| ProfileError::BadCoreVersion(self.min_core_version.clone()))?;
        // A version this program cannot read (a suffix, say) counts as old.
        let current = parse_version(core_version).unwrap_or((0, 0, 0));
        if required > current {
            return Err(ProfileError::NeedsNewerCore {
                required: self.min_core_version.clone(),
                current: core_version.into(),
            });
        }
        if let Some(name) = self.features.keys().find(|n| !FEATURES.contains(&n.as_str())) {
            return Err(ProfileError::UnknownFeature(name.clone()));
        }
        if let Some(p) = self.presets_allowed.iter().find(|p| !PRESETS.contains(&p.as_str())) {
            return Err(ProfileError::UnknownPreset(p.clone()));
        }
        if let Some(a) = self.forbids.iter().find(|a| !crate::FORBIDDABLE.contains(&a.as_str())) {
            return Err(ProfileError::UnknownForbid(a.clone()));
        }
        if self.key_id.as_deref().is_some_and(str::is_empty) {
            return Err(ProfileError::BadKeyId);
        }
        if let Some(d) = self.not_after.as_deref().filter(|d| !valid_date(d)) {
            return Err(ProfileError::BadDate(d.into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORE: &str = "0.1.0";

    #[test]
    fn builtins_are_valid_and_differ() {
        let personal = Profile::personal();
        let public = Profile::public();
        personal.validate(CORE).unwrap();
        public.validate(CORE).unwrap();
        assert!(FEATURES.iter().all(|f| personal.feature(f) == FeatureState::On));
        assert_eq!(personal.presets_allowed, ["P1", "P2", "P3", "P4"]);
        assert_eq!(public.feature("preset.P2"), FeatureState::Off);
        assert_eq!(public.feature("console.give_ideas"), FeatureState::Off);
        assert_eq!(public.feature("ui.agent_faces"), FeatureState::Off);
        assert_eq!(public.feature("ui.reveal_terrain"), FeatureState::Off);
        assert_eq!(public.feature("console.add_food"), FeatureState::On);
        assert_eq!(public.feature("console.infect_agent"), FeatureState::Off);
        assert_eq!(public.feature("console.heal_agent"), FeatureState::On);
        assert_eq!(public.presets_allowed, ["P1", "P3", "P4"]);
        assert_ne!(personal.hash(), public.hash());
        assert_eq!(Profile::by_name("public").unwrap(), public);
        assert!(Profile::by_name("god").is_err());
    }

    #[test]
    fn json_shape() {
        let v = serde_json::to_value(Profile::public()).unwrap();
        assert_eq!(v["class"], "public");
        assert_eq!(v["key_id"], serde_json::Value::Null);
        assert_eq!(v["features"]["preset.P2"], "off");
        assert_eq!(v["features"]["preset.P1"], "on");
        let back: Profile = serde_json::from_value(v).unwrap();
        assert_eq!(back, Profile::public());
        let gated: FeatureState = serde_json::from_str("\"gated\"").unwrap();
        assert_eq!(gated, FeatureState::Gated);
    }

    #[test]
    fn unnamed_features_follow_the_class() {
        let mut p = Profile::personal();
        p.features.clear();
        assert_eq!(p.feature("console.spawn_agent"), FeatureState::On);
        let mut q = Profile::public();
        q.features.clear();
        assert_eq!(q.feature("console.spawn_agent"), FeatureState::Off);
    }

    #[test]
    fn validation_errors() {
        let check = |edit: fn(&mut Profile)| {
            let mut p = Profile::personal();
            edit(&mut p);
            p.validate(CORE).unwrap_err()
        };
        assert_eq!(check(|p| p.profile_id = "мой".into()), ProfileError::BadId);
        assert_eq!(check(|p| p.profile_id.clear()), ProfileError::BadId);
        assert_eq!(check(|p| p.version = 0), ProfileError::BadVersion);
        assert!(matches!(check(|p| p.min_core_version = "1.0".into()), ProfileError::BadCoreVersion(_)));
        assert!(matches!(check(|p| p.min_core_version = "0.2.0".into()), ProfileError::NeedsNewerCore { .. }));
        assert!(matches!(
            check(|p| {
                p.features.insert("console.make_rain".into(), FeatureState::On);
            }),
            ProfileError::UnknownFeature(_)
        ));
        assert!(matches!(check(|p| p.presets_allowed.push("P9".into())), ProfileError::UnknownPreset(_)));
        assert!(matches!(check(|p| p.forbids.push("delete_world".into())), ProfileError::UnknownForbid(_)));
        assert_eq!(check(|p| p.key_id = Some(String::new())), ProfileError::BadKeyId);
        for bad in ["2027-02-29", "2027-13-01", "27-01-01", "2027-1-01", "2027-01-0x"] {
            let mut p = Profile::personal();
            p.not_after = Some(bad.into());
            assert!(matches!(p.validate(CORE), Err(ProfileError::BadDate(_))), "{bad}");
        }
        let mut p = Profile::personal();
        p.not_after = Some("2028-02-29".into());
        p.forbids = vec!["run_world".into()];
        p.min_core_version = "0.0.9".into();
        p.validate(CORE).unwrap();
        p.validate("0.10.0").unwrap();
        assert!(
            ProfileError::NeedsNewerCore { required: "0.2.0".into(), current: CORE.into() }
                .to_string()
                .contains("0.2.0")
        );
    }
}
