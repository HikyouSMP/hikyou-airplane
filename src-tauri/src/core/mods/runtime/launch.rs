use super::{EditGuard, PreparedProfile};
use crate::core::{paths::LauncherPaths, profile, running_processes::LaunchGuard};
use std::{fs::File, sync::Arc};

pub struct Reservation {
    pub prepared: PreparedProfile,
    play: Arc<File>,
    edit: Option<EditGuard>,
}

impl Reservation {
    pub fn leases(&self) -> impl Iterator<Item = Arc<File>> {
        std::iter::once(self.play.clone()).chain(self.edit.as_ref().map(EditGuard::lease))
    }
}

/// Retain the edit guard through process handoff for mutable mod folders.
/// A sealed Fabric revision needs only the play lease.
pub async fn reserve_launch(
    paths: &LauncherPaths,
    id: &str,
    owner: &LaunchGuard,
) -> Result<Reservation, String> {
    let play = super::play_lease(paths, id)?;
    let cancel = owner.cancellation();
    if cancel.run(super::surviving_game(paths, id, false)).await? {
        return Err("This profile already has a running game".to_string());
    }
    let mut edit = None;
    let prepared = match cancel.run(super::cached_for_launch(paths, id)).await? {
        Some(value) => value,
        None => {
            cancel
                .run(super::prepare_for_owned_launch(paths, id, owner))
                .await?;
            if !profile::is_smart_profile_ref(id) {
                edit = Some(cancel.run(super::edit_guard(paths, id)).await?);
            }
            // Preparation can publish a new revision. Re-read under the lease.
            cancel.run(super::for_launch(paths, id)).await?
        }
    };
    if prepared.loader() == "fabric" {
        edit = None;
    }
    Ok(Reservation {
        prepared,
        play,
        edit,
    })
}
