//! Modpack Edition: removals a modpack update still owes.
//!
//! When a modpack update drops mods and the user agrees to remove them, the
//! removal happens after every download has finished. If the app is closed
//! before then, the choice would be lost and the dropped mods would stay.
//! So the choice is written to `<data dir>/modpack-pending-removals.json`
//! before downloading starts, and cleared once the update has dealt with it.
//! An entry still there when the app starts is finished then: the mods are
//! removed if the modpacks did reach their new versions, and the entry is
//! dropped either way.

use std::{collections::HashMap, fs, path::Path};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{profile::Profile, state::ManagerExt};

const FILE_NAME: &str = "modpack-pending-removals.json";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub(super) struct Pending {
    /// Each modpack being changed and the version it's changed to.
    pub packs: Vec<(Uuid, Uuid)>,
    /// Mods to remove once all of them got there.
    pub remove: Vec<Uuid>,
}

/// Profile id → what its unfinished update still has to remove.
type Entries = HashMap<i64, Pending>;

fn read(data_dir: &Path) -> Entries {
    fs::read_to_string(data_dir.join(FILE_NAME))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write(data_dir: &Path, entries: &Entries) {
    let path = data_dir.join(FILE_NAME);
    let result = if entries.is_empty() {
        match fs::remove_file(&path) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    } else {
        serde_json::to_string_pretty(entries)
            .map_err(std::io::Error::other)
            .and_then(|text| fs::write(&path, text))
    };

    if let Err(err) = result {
        warn!("failed to save pending modpack removals: {err:#}");
    }
}

/// Remembers the removals before the update starts downloading.
pub(super) fn save(data_dir: &Path, profile_id: i64, pending: Pending) {
    let mut entries = read(data_dir);
    entries.insert(profile_id, pending);
    write(data_dir, &entries);
}

/// Forgets them once the update has finished (or decided not to remove).
pub(super) fn clear(data_dir: &Path, profile_id: i64) {
    let mut entries = read(data_dir);
    if entries.remove(&profile_id).is_some() {
        write(data_dir, &entries);
    }
}

/// Whether every modpack in the change is at the version it was changed to.
pub(super) fn packs_reached(profile: &Profile, packs: &[(Uuid, Uuid)]) -> bool {
    !packs.is_empty()
        && packs.iter().all(|(pack, version)| {
            profile
                .get_mod_ok(*pack)
                .and_then(|profile_mod| profile_mod.as_thunderstore())
                .is_some_and(|(ts_mod, _)| ts_mod.id.version_uuid == *version)
        })
}

/// Removes the mods, if the modpacks reached their new versions. Returns how
/// many were removed, or None if the change didn't finish.
pub(super) fn apply(profile: &mut Profile, pending: &Pending) -> Option<usize> {
    if !packs_reached(profile, &pending.packs) {
        return None;
    }

    let mut removed = 0;
    for uuid in &pending.remove {
        if !profile.has_mod(*uuid) {
            continue;
        }
        info!(%uuid, "removing mod the modpack dropped");
        match profile.force_remove_mod(*uuid) {
            Ok(_) => removed += 1,
            Err(err) => warn!(%uuid, "failed to remove mod the modpack dropped: {err:#}"),
        }
    }

    Some(removed)
}

/// At startup: finishes removals left over from an update the app was closed
/// during.
pub fn finish_leftover(app: &AppHandle) {
    let data_dir = app.lock_prefs().data_dir.to_path_buf();
    let entries = read(&data_dir);
    if entries.is_empty() {
        return;
    }

    let mut manager = app.lock_manager();
    for (profile_id, pending) in &entries {
        let Ok((_, profile)) = manager.profile_by_id_mut(*profile_id) else {
            continue; // the profile was deleted
        };

        match apply(profile, pending) {
            Some(removed) => {
                info!(
                    profile = %profile.name, removed,
                    "finished removing mods a modpack update dropped before the app was closed"
                );
                if let Err(err) = profile.save(app, true) {
                    warn!("failed to save profile after removing dropped mods: {err:#}");
                }
            }
            None => info!(
                profile = %profile.name,
                "modpack update didn't finish before the app was closed, not removing the mods it dropped"
            ),
        }
    }

    write(&data_dir, &Entries::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_clear_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let pending = Pending {
            packs: vec![(Uuid::from_u128(1), Uuid::from_u128(2))],
            remove: vec![Uuid::from_u128(3)],
        };

        save(dir.path(), 7, pending.clone());
        save(dir.path(), 8, pending.clone());
        assert_eq!(read(dir.path()).get(&7), Some(&pending));

        clear(dir.path(), 7);
        assert!(read(dir.path()).get(&7).is_none());
        assert!(read(dir.path()).get(&8).is_some());

        clear(dir.path(), 8);
        assert!(!dir.path().join(FILE_NAME).exists());
    }

    #[test]
    fn unreadable_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE_NAME), "not json").unwrap();
        assert!(read(dir.path()).is_empty());
    }
}
