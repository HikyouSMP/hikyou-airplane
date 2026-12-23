//! Core entry points. Feature modules own behavior; the facade preserves caller paths.

pub(crate) mod api_cache;
pub mod crash;
pub mod hosted_server;
pub mod java;
pub mod launcher;
pub mod loaders;
pub mod main_client;
pub mod mods;
#[cfg(test)]
mod test_support;

mod storage;
pub(crate) use storage::{account_directory, atomic_file, settings_store};
use storage::{archive, managed_fs};
pub use storage::{cache, launcher_state, paths};

mod minecraft;
use minecraft::manifest_artifact;
pub use minecraft::{assets, datapacks, downloader, manifest, servers, worlds};

mod profiles;
pub use profiles::{profile, profile_content, profile_creation, profile_lifecycle};

mod social;
pub use social::{groups, invite};

mod media;
use media::skin_head;
pub use media::{icon_cache, player_faces};

mod execution;
use execution::{jvm_policy, jvm_probe, native_cache};
pub use execution::{launch_report, running_processes};
