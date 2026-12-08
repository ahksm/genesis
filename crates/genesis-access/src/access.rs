//! The one access check: may this actor do this action under this
//! profile? Every shell (command line, local server) asks [`authorize`]
//! and nothing else.

use crate::profile::{FeatureState, Profile};

/// Who is asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// Holds the key: the person who runs the program.
    Owner,
    /// Anyone else: may look, not change.
    Viewer,
}

/// Operator commands of the world console.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    AddFood,
    ClearFood,
    SetRegrowth,
    SpawnAgent,
    TendAgent,
    InfectAgent,
    HealAgent,
}

impl CommandKind {
    pub const ALL: [CommandKind; 7] = [
        CommandKind::AddFood,
        CommandKind::ClearFood,
        CommandKind::SetRegrowth,
        CommandKind::SpawnAgent,
        CommandKind::TendAgent,
        CommandKind::InfectAgent,
        CommandKind::HealAgent,
    ];

    /// Machine name, as in the API: `add_food`.
    pub fn name(self) -> &'static str {
        match self {
            CommandKind::AddFood => "add_food",
            CommandKind::ClearFood => "clear_food",
            CommandKind::SetRegrowth => "set_regrowth",
            CommandKind::SpawnAgent => "spawn_agent",
            CommandKind::TendAgent => "tend_agent",
            CommandKind::InfectAgent => "infect_agent",
            CommandKind::HealAgent => "heal_agent",
        }
    }

    /// The profile feature that switches the command: `console.add_food`.
    pub fn feature(self) -> &'static str {
        match self {
            CommandKind::AddFood => "console.add_food",
            CommandKind::ClearFood => "console.clear_food",
            CommandKind::SetRegrowth => "console.set_regrowth",
            CommandKind::SpawnAgent => "console.spawn_agent",
            CommandKind::TendAgent => "console.tend_agent",
            CommandKind::InfectAgent => "console.infect_agent",
            CommandKind::HealAgent => "console.heal_agent",
        }
    }

    fn title(self) -> &'static str {
        match self {
            CommandKind::AddFood => "add food",
            CommandKind::ClearFood => "remove food",
            CommandKind::SetRegrowth => "change plant regrowth",
            CommandKind::SpawnAgent => "new agent",
            CommandKind::TendAgent => "tend an agent",
            CommandKind::InfectAgent => "infect an agent",
            CommandKind::HealAgent => "cure an agent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Read anything about a world.
    ViewWorld,
    /// Pause, resume, change speed, step.
    ControlClock,
    /// Turn a console command into a proposal.
    Propose(CommandKind),
    /// Confirm a proposal: the command goes to the world.
    Confirm(CommandKind),
    /// Cancel a proposal.
    Reject,
    CreateWorld {
        preset: Option<String>,
    },
    RunWorld,
    /// Replay a world's history and compare hashes.
    VerifyWorld,
    /// Look at ground nobody in the world has seen yet («Показать всю
    /// местность»): the owner, where the profile leaves
    /// `ui.reveal_terrain` on.
    RevealTerrain,
}

/// The profile feature behind [`Action::RevealTerrain`].
pub const REVEAL_TERRAIN: &str = "ui.reveal_terrain";

/// Action names a profile can list in `forbids`.
pub const FORBIDDABLE: [&str; 5] = ["control_clock", "propose", "confirm", "create_world", "run_world"];

impl Action {
    /// The name a profile uses to forbid this action, if it can be forbidden.
    pub fn forbid_name(&self) -> Option<&'static str> {
        match self {
            Action::ControlClock => Some("control_clock"),
            Action::Propose(_) => Some("propose"),
            Action::Confirm(_) => Some("confirm"),
            Action::CreateWorld { .. } => Some("create_world"),
            Action::RunWorld => Some("run_world"),
            Action::ViewWorld | Action::Reject | Action::VerifyWorld | Action::RevealTerrain => None,
        }
    }

    /// What the action does, after «не разрешает».
    fn verb(&self) -> &'static str {
        match self {
            Action::ViewWorld => "viewing the world",
            Action::ControlClock => "controlling the clock",
            Action::Propose(_) => "proposing world commands",
            Action::Confirm(_) => "confirming world commands",
            Action::Reject => "rejecting proposals",
            Action::CreateWorld { .. } => "creating a world",
            Action::RunWorld => "running a world",
            Action::VerifyWorld => "verifying a world",
            Action::RevealTerrain => "viewing unexplored terrain",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DenyCode {
    /// Only the owner may do this; the request came without the key.
    NeedKey,
    /// The owner may not do this in this world: its profile says so.
    DisabledByProfile,
}

impl DenyCode {
    /// Stable machine name, as in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            DenyCode::NeedKey => "need-key",
            DenyCode::DisabledByProfile => "disabled-by-publication-profile",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denied {
    pub code: DenyCode,
    /// For people, in Russian.
    pub message: String,
}

impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Denied {}

fn disabled(profile: &Profile, what: String) -> Denied {
    Denied {
        code: DenyCode::DisabledByProfile,
        message: format!("publication profile «{}» does not allow {what}", profile.profile_id),
    }
}

/// Decides whether `actor` may do `action` in a world with `profile`.
///
/// A viewer may only look and verify. The owner may do everything the
/// profile does not switch off or forbid. A `gated` feature counts as
/// allowed for now; later it will need a separate confirmation.
pub fn authorize(actor: Actor, action: &Action, profile: &Profile) -> Result<(), Denied> {
    if actor == Actor::Viewer {
        return match action {
            Action::ViewWorld | Action::VerifyWorld => Ok(()),
            _ => Err(Denied {
                code: DenyCode::NeedKey,
                message: "no access key: open the link shown by the genesis program".into(),
            }),
        };
    }
    if let Some(name) = action.forbid_name()
        && profile.forbids(name)
    {
        return Err(disabled(profile, action.verb().into()));
    }
    match action {
        Action::Propose(kind) | Action::Confirm(kind) => {
            if profile.feature(kind.feature()) == FeatureState::Off {
                return Err(disabled(profile, format!("the command «{}»", kind.title())));
            }
        }
        Action::CreateWorld { preset: Some(p) } => {
            let listed = profile.presets_allowed.iter().any(|a| a == p);
            if !listed || profile.feature(&format!("preset.{p}")) == FeatureState::Off {
                return Err(disabled(profile, format!("preset {p}")));
            }
        }
        Action::RevealTerrain if profile.feature(REVEAL_TERRAIN) == FeatureState::Off => {
            return Err(disabled(profile, action.verb().into()));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::FEATURES;

    fn every_action() -> Vec<Action> {
        let mut all = vec![Action::ViewWorld, Action::ControlClock, Action::Reject, Action::RunWorld];
        all.push(Action::VerifyWorld);
        all.push(Action::RevealTerrain);
        all.push(Action::CreateWorld { preset: None });
        for p in ["P1", "P2", "P3", "P4"] {
            all.push(Action::CreateWorld { preset: Some(p.into()) });
        }
        for k in CommandKind::ALL {
            all.push(Action::Propose(k));
            all.push(Action::Confirm(k));
        }
        all
    }

    #[test]
    fn viewer_only_looks() {
        for profile in [Profile::personal(), Profile::public()] {
            for a in every_action() {
                let r = authorize(Actor::Viewer, &a, &profile);
                match a {
                    Action::ViewWorld | Action::VerifyWorld => assert_eq!(r, Ok(())),
                    _ => assert_eq!(r.unwrap_err().code, DenyCode::NeedKey, "{a:?}"),
                }
            }
        }
    }

    #[test]
    fn owner_may_do_everything_in_a_personal_world() {
        for a in every_action() {
            assert_eq!(authorize(Actor::Owner, &a, &Profile::personal()), Ok(()), "{a:?}");
        }
    }

    #[test]
    fn public_profile_switches_off_preset_p2() {
        let p = Profile::public();
        let denied = authorize(Actor::Owner, &Action::CreateWorld { preset: Some("P2".into()) }, &p).unwrap_err();
        assert_eq!(denied.code, DenyCode::DisabledByProfile);
        assert_eq!(denied.message, "publication profile «public» does not allow preset P2");
        assert_eq!(authorize(Actor::Owner, &Action::CreateWorld { preset: Some("P1".into()) }, &p), Ok(()));
        assert_eq!(authorize(Actor::Owner, &Action::Propose(CommandKind::AddFood), &p), Ok(()));
        // Infecting agents is off in a world shown to others; healing is on.
        let denied = authorize(Actor::Owner, &Action::Confirm(CommandKind::InfectAgent), &p).unwrap_err();
        assert_eq!(denied.code, DenyCode::DisabledByProfile);
        assert_eq!(denied.message, "publication profile «public» does not allow the command «infect an agent»");
        assert_eq!(authorize(Actor::Owner, &Action::Confirm(CommandKind::HealAgent), &p), Ok(()));
    }

    #[test]
    fn off_features_and_forbids_disable() {
        let mut p = Profile::personal();
        p.features.insert(CommandKind::SpawnAgent.feature().into(), FeatureState::Off);
        p.features.insert(CommandKind::ClearFood.feature().into(), FeatureState::Gated);
        for a in [Action::Propose(CommandKind::SpawnAgent), Action::Confirm(CommandKind::SpawnAgent)] {
            let d = authorize(Actor::Owner, &a, &p).unwrap_err();
            assert_eq!(d.code, DenyCode::DisabledByProfile);
            assert_eq!(d.message, "publication profile «personal» does not allow the command «new agent»");
        }
        // Gated is allowed for now.
        assert_eq!(authorize(Actor::Owner, &Action::Confirm(CommandKind::ClearFood), &p), Ok(()));

        // A preset must be listed, not only switched on.
        p.presets_allowed.retain(|x| x != "P3");
        assert!(authorize(Actor::Owner, &Action::CreateWorld { preset: Some("P3".into()) }, &p).is_err());

        for name in FORBIDDABLE {
            let mut q = Profile::personal();
            q.forbids.push(name.into());
            q.validate("0.1.0").unwrap();
            let hit: Vec<Action> = every_action().into_iter().filter(|a| a.forbid_name() == Some(name)).collect();
            assert!(!hit.is_empty());
            for a in every_action() {
                let r = authorize(Actor::Owner, &a, &q);
                if hit.contains(&a) {
                    assert_eq!(r.unwrap_err().code, DenyCode::DisabledByProfile, "{a:?}");
                } else {
                    assert_eq!(r, Ok(()), "{a:?}");
                }
            }
        }
        let mut q = Profile::personal();
        q.forbids.push("run_world".into());
        let d = authorize(Actor::Owner, &Action::RunWorld, &q).unwrap_err();
        assert_eq!(d.to_string(), "publication profile «personal» does not allow running a world");
    }

    #[test]
    fn undiscovered_ground_is_for_the_owner_of_a_personal_world() {
        let personal = Profile::personal();
        let public = Profile::public();
        assert_eq!(authorize(Actor::Owner, &Action::RevealTerrain, &personal), Ok(()));
        let d = authorize(Actor::Owner, &Action::RevealTerrain, &public).unwrap_err();
        assert_eq!(d.code, DenyCode::DisabledByProfile);
        assert_eq!(d.message, "publication profile «public» does not allow viewing unexplored terrain");
        for p in [&personal, &public] {
            assert_eq!(authorize(Actor::Viewer, &Action::RevealTerrain, p).unwrap_err().code, DenyCode::NeedKey);
        }
        // A profile written before the feature existed keeps its intent.
        let mut old = Profile::personal();
        old.features.remove(REVEAL_TERRAIN);
        assert_eq!(authorize(Actor::Owner, &Action::RevealTerrain, &old), Ok(()));
        let mut old = Profile::public();
        old.features.remove(REVEAL_TERRAIN);
        assert!(authorize(Actor::Owner, &Action::RevealTerrain, &old).is_err());
        assert!(FEATURES.contains(&REVEAL_TERRAIN));
    }

    #[test]
    fn every_command_has_a_known_feature() {
        for k in CommandKind::ALL {
            assert!(FEATURES.contains(&k.feature()));
            assert_eq!(k.feature(), format!("console.{}", k.name()));
        }
        assert_eq!(DenyCode::DisabledByProfile.as_str(), "disabled-by-publication-profile");
    }
}
