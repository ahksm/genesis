//! The world passport (`manifest.json`) and the publication profile
//! (`profile.json`).
//!
//! The passport says what a world is made of: program and rules
//! versions, the rule systems in their order, the data packs, scenario,
//! seed, brain, profile. Both files are readable JSON
//! for people; their hashes are over canonical JSON (RFC 8785), so
//! whitespace and key order do not matter. The input log header holds the
//! passport hash, and the passport holds the profile hash: changing
//! either file after creation is detected.
//!
//! The overrides of registry numbers (`overrides`) are a separate record
//! of the passport. It is written only when there are some, so the
//! passport of a default world, and its hash, are what they were before
//! the registry; a passport without the record is a default world.

use crate::records::{FORMAT_VERSION, RunHeader};
use crate::{RunDir, RuntimeError};
use genesis_access::{Profile, ProfileClass, hash_hex};
use genesis_brain::BrainInfo;
use genesis_core::{Catalog, RULES_VERSION, TerrainSpec, WorldConfig, system_list};
use genesis_log::atomic;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

pub const MANIFEST_FORMAT: &str = "genesis.manifest.v1";
/// Version of this program, as in the passport.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Determinism profile: integer rules, ascending iteration, keyed streams.
pub const DET_PROFILE: &str = "det-v1";
/// Random streams: ChaCha8 from rand_chacha 0.10, keys derived as in v1.
pub const RNG: &str = "chacha8/rand_chacha-0.10/derive-v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreInfo {
    pub version: String,
    pub rules_version: u32,
    pub format_version: u32,
    pub det_profile: String,
    /// Where the world was created, "<arch>-<os>".
    pub target: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scenario {
    pub preset: Option<String>,
    /// The world settings, with 64-bit numbers as decimal strings.
    pub config: Value,
}

/// A rule system of the core, as run in every tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemRef {
    pub id: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainRef {
    pub name: String,
    pub version: u32,
}

/// A registry number of this world that is not at its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberOverride {
    pub name: String,
    pub value: i64,
    /// The default when the world was made (for people; not read back).
    pub default: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileRef {
    pub id: String,
    pub class: ProfileClass,
    pub version: u32,
    /// Hash of `profile.json`.
    pub hash: String,
    pub features_used: Vec<String>,
}

/// `manifest.json`, format `genesis.manifest.v1`. Field order is the order
/// people read; the hash does not depend on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    /// Name of the world (its folder when created).
    pub world: String,
    pub branch: String,
    /// The world this one branched from; none for an original world.
    pub parent: Option<String>,
    pub rng_salt: String,
    pub lineage_class: String,
    /// "C": no pretrained language model anywhere in the world.
    pub mode: String,
    pub core: CoreInfo,
    /// The rule systems of the core, in the order they run in a tick.
    pub systems: Vec<SystemRef>,
    pub scenario: Scenario,
    pub innate_package: Vec<Value>,
    pub seed: String,
    pub rng: String,
    pub plugins: Vec<Value>,
    /// `{id, version, hash}` of each data pack; the hash is the BLAKE3
    /// digest of the parsed catalog (hex), as in the config digest. A world
    /// on a ground pack lists it last, with `"kind": "ground"` and the
    /// pack's own hash (`docs/pack-format.md`).
    pub data_packs: Vec<Value>,
    pub brain: BrainRef,
    pub publication_profile: ProfileRef,
    /// Registry numbers set otherwise than by default, sorted by name.
    /// Absent (and not written) in a default world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<NumberOverride>,
}

/// World settings as JSON, with `u64` values as decimal strings: canonical
/// JSON keeps integers only up to 2^53.
pub fn config_json(config: &WorldConfig) -> Value {
    // Spelled out so that a new field cannot be missed here.
    let WorldConfig {
        seed,
        rng_salt,
        terrain,
        preset,
        agent_count,
        sight_radius,
        start,
        climate,
        physiology,
        catalog,
        animals,
    } = config;
    let mut out = json!({
        "seed": seed.to_string(),
        "rng_salt": rng_salt.to_string(),
        // Where the ground comes from: the world has no size.
        "terrain": serde_json::to_value(terrain).expect("terrain serializes"),
        "preset": preset.id(),
        "agent_count": agent_count,
        "sight_radius": sight_radius,
        "start": { "day_of_year": start.day_of_year, "hour": start.hour },
        "climate": climate,
        // All 32-bit values.
        "physiology": serde_json::to_value(physiology).expect("physiology serializes"),
        // The catalog itself is in the input log header and in world.json.
        "catalog": { "packs": data_packs(catalog), "hash": hash_of(catalog) },
    });
    // Written only for a world with animals, so the passports of the
    // others keep their hashes.
    if let Some(a) = animals {
        out["animals"] = json!({ "table": crate::ground::ANIMALS_FILE, "hash": a.hash });
    }
    out
}

/// Lowercase hex of the catalog digest.
pub fn hash_of(catalog: &Catalog) -> String {
    catalog.digest().iter().map(|b| format!("{b:02x}")).collect()
}

/// The ground pack of a world on one, as in the passport.
pub fn ground_pack(config: &WorldConfig) -> Option<Value> {
    match &config.terrain {
        TerrainSpec::Procedural(_) => None,
        TerrainSpec::Pack(p) => Some(json!({ "id": p.id, "version": p.version, "hash": p.hash, "kind": "ground" })),
    }
}

/// The data packs of a catalog, as in the passport.
pub fn data_packs(catalog: &Catalog) -> Vec<Value> {
    let hash = hash_of(catalog);
    catalog.packs.iter().map(|p| json!({ "id": p.id, "version": p.version, "hash": hash })).collect()
}

impl Manifest {
    pub fn new(name: &str, config: &WorldConfig, brain: &BrainInfo, profile: &Profile) -> Manifest {
        Manifest {
            format: MANIFEST_FORMAT.into(),
            world: name.into(),
            branch: "main".into(),
            parent: None,
            rng_salt: config.rng_salt.to_string(),
            lineage_class: "research".into(),
            mode: "C".into(),
            core: CoreInfo {
                version: CORE_VERSION.into(),
                rules_version: RULES_VERSION,
                format_version: FORMAT_VERSION,
                det_profile: DET_PROFILE.into(),
                target: format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
            },
            systems: system_list().into_iter().map(|(id, version)| SystemRef { id: id.into(), version }).collect(),
            scenario: Scenario { preset: Some(config.preset.id().into()), config: config_json(config) },
            innate_package: Vec::new(),
            seed: config.seed.to_string(),
            rng: RNG.into(),
            plugins: Vec::new(),
            data_packs: data_packs(&config.catalog).into_iter().chain(ground_pack(config)).collect(),
            brain: BrainRef { name: brain.name.clone(), version: brain.version },
            publication_profile: ProfileRef {
                id: profile.profile_id.clone(),
                class: profile.class,
                version: profile.version,
                hash: profile.hash(),
                features_used: Vec::new(),
            },
            overrides: Vec::new(),
        }
    }

    /// The same passport with these overrides of registry numbers (sorted
    /// by name, none at its default).
    pub fn with_overrides(mut self, overrides: Vec<NumberOverride>) -> Manifest {
        self.overrides = overrides;
        self
    }

    /// The overrides as the registry reads them.
    pub fn number_overrides(&self) -> Vec<genesis_core::Override> {
        self.overrides.iter().map(|o| genesis_core::Override { name: o.name.clone(), value: o.value }).collect()
    }

    /// BLAKE3 of the canonical JSON, lowercase hex.
    pub fn hash(&self) -> String {
        let value = serde_json::to_value(self).expect("manifest serializes");
        hash_hex(&value).expect("manifest numbers are small; big ones are strings")
    }
}

/// The passport and the profile of a world, checked against each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passport {
    pub manifest: Manifest,
    pub profile: Profile,
}

/// Why the passport files do not match what was recorded at creation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PassportError {
    Missing(&'static str),
    Unreadable(&'static str, String),
    Changed(&'static str),
}

impl std::fmt::Display for PassportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PassportError::Missing(file) => write!(f, "нет файла {file}"),
            PassportError::Unreadable(file, detail) => write!(f, "файл {file} не читается: {detail}"),
            PassportError::Changed(file) => write!(f, "файл {file} не совпадает с записанным при создании мира"),
        }
    }
}

impl std::error::Error for PassportError {}

fn pretty<T: Serialize>(value: &T) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("passport serializes");
    bytes.push(b'\n');
    bytes
}

/// Writes `profile.json` and `manifest.json`, each atomically.
pub(crate) fn write(dir: &RunDir, passport: &Passport) -> crate::Result<()> {
    atomic::write(&dir.profile_json(), &pretty(&passport.profile))?;
    atomic::write(&dir.manifest_json(), &pretty(&passport.manifest))?;
    Ok(())
}

/// A file whose hash matches but whose fields this program does not know.
const NOT_OURS: &str = "в нём не те поля, что ждёт эта версия программы";

/// A JSON file and the hash of its content.
fn read_json(path: &Path, file: &'static str) -> Result<(Value, String), PassportError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(PassportError::Missing(file)),
        // The OS text is English; the owner reads Russian.
        Err(_) => {
            return Err(PassportError::Unreadable(
                file,
                "не открывается (может быть, это папка или нет прав на чтение)".into(),
            ));
        }
    };
    // Notepad may add a byte order mark; it is not part of the JSON.
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let value: Value = serde_json::from_slice(text).map_err(|e| {
        PassportError::Unreadable(file, format!("это не JSON (строка {}, столбец {})", e.line(), e.column()))
    })?;
    let hash = hash_hex(&value).map_err(|e| PassportError::Unreadable(file, e.to_string()))?;
    Ok((value, hash))
}

/// Reads both files and checks them: the passport against the header,
/// the profile against the passport.
pub(crate) fn load(dir: &RunDir, header: &RunHeader) -> Result<Passport, PassportError> {
    let (value, hash) = read_json(&dir.manifest_json(), "manifest.json")?;
    if hash != header.manifest_hash {
        return Err(PassportError::Changed("manifest.json"));
    }
    let manifest: Manifest =
        serde_json::from_value(value).map_err(|_| PassportError::Unreadable("manifest.json", NOT_OURS.into()))?;
    let (value, hash) = read_json(&dir.profile_json(), "profile.json")?;
    if hash != manifest.publication_profile.hash {
        return Err(PassportError::Changed("profile.json"));
    }
    let profile: Profile =
        serde_json::from_value(value).map_err(|_| PassportError::Unreadable("profile.json", NOT_OURS.into()))?;
    Ok(Passport { manifest, profile })
}

/// Loads and checks the passport, and checks that this program can use
/// the profile.
pub(crate) fn open(dir: &RunDir, header: &RunHeader) -> crate::Result<Passport> {
    let passport = load(dir, header).map_err(RuntimeError::Passport)?;
    passport.profile.validate(CORE_VERSION).map_err(RuntimeError::Profile)?;
    Ok(passport)
}

/// The checked passport of the world in `root`, without opening the world.
pub fn read_passport(root: &Path) -> crate::Result<Passport> {
    let header = crate::read_run_header(root)?;
    open(&RunDir::new(root), &header)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_numbers_are_strings() {
        let mut config = genesis_pack::mvp(u64::MAX);
        config.rng_salt = 1 << 60;
        let brain = BrainInfo { name: "test".into(), version: 3, deterministic: true };
        let m = Manifest::new("first", &config, &brain, &Profile::personal());
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["seed"], "18446744073709551615");
        assert_eq!(v["rng_salt"], "1152921504606846976");
        assert_eq!(v["scenario"]["config"]["seed"], "18446744073709551615");
        assert_eq!(v["scenario"]["config"]["terrain"]["Procedural"]["water_level_dm"], 300);
        assert_eq!(v["publication_profile"]["class"], "personal");
        assert_eq!(v["publication_profile"]["hash"], Profile::personal().hash());
        assert_eq!(v["parent"], Value::Null);
        // A default world writes no record of overrides.
        assert!(v.get("overrides").is_none());
        assert_eq!(v["core"]["format_version"], FORMAT_VERSION);
        assert_eq!(m.hash().len(), 64);
        assert_eq!(v["systems"][0]["id"], "genesis.commands");
        assert_eq!(v["data_packs"][0]["id"], "genesis.base");
        assert_eq!(v["data_packs"][0]["hash"], hash_of(&config.catalog));
        assert_eq!(v["scenario"]["config"]["climate"], "warm_dry_summer");
        assert_eq!(v["scenario"]["config"]["catalog"]["hash"], hash_of(&config.catalog));
        // The file read back gives the same hash.
        let back: Value = serde_json::from_slice(&pretty(&m)).unwrap();
        assert_eq!(hash_hex(&back).unwrap(), m.hash());
        let fields = genesis_pack::mvp(1);
        let keys = serde_json::to_value(&fields).unwrap();
        let ours = config_json(&fields);
        let names = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        // `animals` is written only for a world with animals.
        let all: Vec<String> = names(&keys).into_iter().filter(|k| k != "animals").collect();
        assert_eq!(all, names(&ours));
        let mut with = fields.clone();
        with.animals = Some(genesis_core::fauna::AnimalsRef { hash: "0".repeat(64) });
        assert_eq!(names(&keys), names(&config_json(&with)));
    }

    #[test]
    fn overrides_are_a_separate_optional_record() {
        let config = genesis_pack::mvp(3);
        let brain = BrainInfo { name: "test".into(), version: 3, deterministic: true };
        let plain = Manifest::new("w", &config, &brain, &Profile::personal());
        let set = plain.clone().with_overrides(vec![NumberOverride {
            name: "world.near_radius".into(),
            value: 0,
            default: 1,
        }]);
        let v = serde_json::to_value(&set).unwrap();
        assert_eq!(v["overrides"][0]["name"], "world.near_radius");
        assert_eq!(v["overrides"][0]["value"], 0);
        assert_ne!(set.hash(), plain.hash());
        // A passport of before the registry (no record) reads as a default world.
        let mut old = serde_json::to_value(&plain).unwrap();
        assert!(old.as_object_mut().unwrap().remove("overrides").is_none());
        let back: Manifest = serde_json::from_value(old).unwrap();
        assert_eq!(back, plain);
        assert!(back.number_overrides().is_empty());
        assert_eq!(set.number_overrides(), [genesis_core::Override { name: "world.near_radius".into(), value: 0 }]);
    }
}
