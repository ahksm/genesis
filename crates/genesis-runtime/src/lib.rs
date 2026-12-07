//! The shell around the world core.
//!
//! The shell owns everything the core must not do: files, clocks, the
//! brain. One tick goes like this:
//!
//! 1. the brain looks at the world and decides (for this tick);
//! 2. the decisions and operator commands are written to the input log
//!    (`input.wal`) *before* they are applied;
//! 3. the core applies them and returns events;
//! 4. the state hash of the tick goes to `state_hashes.log`;
//! 5. at the end of each simulated hour the segment is closed: its events
//!    go to `events.log` and a link is added to the hash chain
//!    (`chain.log`); once a simulated day a snapshot is written.
//!
//! Switching the computer off is a normal event: on the next start the
//! shell loads the newest valid snapshot and replays the input log from
//! there, so the world continues exactly where the log ends.

#![forbid(unsafe_code)]

pub mod decisions;
mod derived;
pub mod ground;
pub mod numbers;
pub mod passport;
pub mod records;
pub mod rundir;
pub mod runtime;
pub mod verify;

pub use decisions::{Recorded, read_decisions};
pub use genesis_core::DayStats;
pub use ground::Ground;
pub use passport::{Manifest, NumberOverride, Passport, PassportError, read_passport};
pub use records::{EventBatch, RunHeader, Snapshot, TickHash, TickWhy, WalRecord};
pub use rundir::RunDir;
pub use runtime::{Durability, Options, Pace, Pacer, RecoveryReport, RunStats, Runtime, read_run_header};
pub use verify::{
    Inspection, Problem, VerifyReport, inspect, inspect_with, read_events, read_stats, verify, verify_with,
};

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Log(#[from] genesis_log::LogError),
    #[error("{0}")]
    World(#[from] genesis_core::world::WorldError),
    #[error(transparent)]
    Brain(#[from] genesis_brain::BrainError),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("в папке {0} уже есть мир")]
    AlreadyExists(PathBuf),
    #[error("в папке {0} нет мира (нет файла input.wal)")]
    NotFound(PathBuf),
    #[error("мир в папке {0} уже открыт другим процессом Genesis")]
    Locked(PathBuf),
    #[error("запись не читается ({what}): {detail}")]
    Decode { what: &'static str, detail: String },
    #[error("журнал ввода не начинается с заголовка мира")]
    NoHeader,
    #[error("мир записан в формате v{found}, эта версия понимает v{expected}; нужна более новая версия программы")]
    Format { found: u32, expected: u32 },
    #[error(
        "мир создан более старой версией Genesis (формат файлов v{found}), а эта версия открывает только формат \
         v{expected}. Создайте новый мир командой «genesis new» в новой папке или откройте этот мир прежней версией \
         программы"
    )]
    OldFormat { found: u32, expected: u32 },
    #[error("{0}")]
    Ground(String),
    #[error("{0}")]
    Numbers(String),
    #[error("паспорт мира или профиль изменены после создания: {0}")]
    Passport(passport::PassportError),
    #[error("профиль публикации не подходит: {0}")]
    Profile(genesis_access::ProfileError),
    #[error("мир создан по правилам v{found}, эта версия считает по правилам v{expected}; нужна та версия программы")]
    Rules { found: u32, expected: u32 },
    #[error(
        "мир создан старой версией правил (v{found}); создайте новый мир командой genesis new (эта версия программы \
         считает по правилам v{expected})"
    )]
    OldRules { found: u32, expected: u32 },
    #[error("повтор разошёлся с файлом {log} на записи {key}: файл изменён или программа считает иначе")]
    Divergence { log: &'static str, key: u64 },
    #[error("в журнале ввода пропуск: ожидался такт {expected}, найден {found}")]
    Gap { expected: u64, found: u64 },
    #[error(
        "снимок мира на такте {tick} занял {bytes} байт: это больше предела одной записи ({limit} байт), такой файл \
         не прочитает ни одна версия программы. Мир остановлен; журнал ввода цел, всё прожитое сохранено"
    )]
    SnapshotTooLarge { tick: u64, bytes: u64, limit: u64 },
}

pub type Result<T> = std::result::Result<T, RuntimeError>;

/// The console command a world command is, for [`genesis_access::authorize`].
pub fn command_kind(command: &genesis_core::WorldCommand) -> genesis_access::CommandKind {
    use genesis_access::CommandKind;
    use genesis_core::WorldCommand;
    match command {
        WorldCommand::AddFood { .. } => CommandKind::AddFood,
        WorldCommand::SetRegrowth { .. } => CommandKind::SetRegrowth,
        WorldCommand::ClearFood { .. } => CommandKind::ClearFood,
        WorldCommand::SpawnAgent { .. } => CommandKind::SpawnAgent,
        WorldCommand::TendAgent { .. } => CommandKind::TendAgent,
        WorldCommand::InfectAgent { .. } => CommandKind::InfectAgent,
        WorldCommand::HealAgent { .. } => CommandKind::HealAgent,
    }
}

pub(crate) fn decode<T: serde::de::DeserializeOwned>(what: &'static str, bytes: &[u8]) -> Result<T> {
    postcard::from_bytes(bytes).map_err(|e| RuntimeError::Decode { what, detail: e.to_string() })
}

pub(crate) fn encode<T: serde::Serialize>(value: &T) -> Vec<u8> {
    postcard::to_allocvec(value).expect("records serialize")
}
