use chrono::{DateTime, Utc};
use eyre::{Context, OptionExt, ensure};
use itertools::Itertools;
use serde::Serialize;
use tauri::AppHandle;
use tracing::{info, warn};
use uuid::Uuid;

use super::install::{InstallOptions, ModInstall};
use crate::{
    profile::{
        Profile, Result,
        install::{InstallResultExt, queue::InstallQueueLock},
    },
    state::ManagerExt,
    thunderstore::{BorrowedMod, FromBackend, ModId, Thunderstore},
};

pub mod commands;

pub struct AvailableUpdate<'a> {
    pub enabled: bool,
    pub index: usize,
    pub install_time: DateTime<Utc>,
    pub current: BorrowedMod<'a>,
    pub latest: BorrowedMod<'a>,
}

impl From<AvailableUpdate<'_>> for ModInstall {
    fn from(value: AvailableUpdate<'_>) -> Self {
        ModInstall::new(value.latest)
            .with_state(value.enabled)
            .with_index(value.index)
            .with_time(value.install_time)
    }
}

impl Profile {
    pub fn is_update_ignored(&self, update: &AvailableUpdate<'_>) -> bool {
        let latest = &update.latest;

        self.ignored_version_updates.contains(&latest.version.uuid)
            || self.ignored_package_updates.contains(&latest.package.uuid)
    }

    pub fn check_update<'a>(
        &'a self,
        uuid: Uuid,
        thunderstore: &'a Thunderstore,
        install_queue: &InstallQueueLock,
    ) -> Result<Option<AvailableUpdate<'a>>> {
        if install_queue.has_mod(uuid, self.id) {
            return Ok(None); // a new version of this mod is installing or pending
        }

        let index = self.index_of(uuid)?;
        let profile_mod = &self.mods[index];

        let Some((ts_mod, _)) = profile_mod.as_thunderstore() else {
            return Ok(None); // local mods can't be updated
        };

        let Ok(current) = ts_mod.id.borrow(thunderstore) else {
            return Ok(None); // ignore missing mods
        };

        let package = thunderstore.get_package(
            current.package.uuid,
            FromBackend::PreferIfEqual(current.package.backend),
        )?;
        let current_version = current.version.parsed_version();

        let latest = BorrowedMod {
            package,
            version: if current_version.pre.is_empty() {
                package.latest_released()
            } else {
                package.latest()
            },
        };

        if current_version >= latest.version.parsed_version() {
            return Ok(None);
        }

        Ok(Some(AvailableUpdate {
            index,
            enabled: profile_mod.enabled,
            install_time: profile_mod.install_time,
            current,
            latest,
        }))
    }
}

/// A mod that a modpack update would remove because the new pack version no
/// longer includes it.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DroppedMod {
    pub uuid: Uuid,
    pub name: String,
    pub version: String,
}

fn version_change_install(mod_id: ModId, app: &AppHandle) -> Result<(i64, ModInstall)> {
    let manager = app.lock_manager();
    let thunderstore = app.lock_thunderstore();

    let profile = manager.active_profile();

    let index = profile.index_of(mod_id.package_uuid)?;
    let enabled = profile.mods[index].enabled;
    let install_time = profile.mods[index].install_time;

    Ok((
        profile.id,
        ModInstall::try_from_id(mod_id, &thunderstore)?
            .with_state(enabled)
            .with_index(index)
            .with_time(install_time),
    ))
}

fn update_installs(
    uuids: Vec<Uuid>,
    respect_ignored: bool,
    app: &AppHandle,
) -> Result<(i64, Vec<ModInstall>)> {
    let manager = app.lock_manager();
    let thunderstore = app.lock_thunderstore();
    let install_queue = app.install_queue().lock();

    let profile = manager.active_profile();

    let installs = uuids
        .into_iter()
        .filter_map(|uuid| {
            profile
                .check_update(uuid, &thunderstore, &install_queue)
                .transpose()
        })
        .filter_ok(|update| !respect_ignored || !profile.is_update_ignored(update))
        .map_ok(ModInstall::from)
        .collect::<Result<Vec<_>>>()?;

    Ok((profile.id, installs))
}

fn dropped_mods(installs: &[ModInstall], profile_id: i64, app: &AppHandle) -> Result<Vec<DroppedMod>> {
    let manager = app.lock_manager();
    let thunderstore = app.lock_thunderstore();
    let (_, profile) = manager.profile_by_id(profile_id)?;

    Ok(profile
        .modpack_dropped(installs, &thunderstore)?
        .into_iter()
        .map(|profile_mod| {
            let ident = profile_mod.ident();
            DroppedMod {
                uuid: profile_mod.uuid(),
                name: ident.name().replace('_', " "),
                version: ident.version().to_owned(),
            }
        })
        .collect())
}

/// The mods that changing to this version would remove (see [`DroppedMod`]).
pub fn dropped_by_version_change(mod_id: ModId, app: &AppHandle) -> Result<Vec<DroppedMod>> {
    let (profile_id, install) = version_change_install(mod_id, app)?;
    dropped_mods(&[install], profile_id, app)
}

/// The mods that these updates would remove (see [`DroppedMod`]).
pub fn dropped_by_update(
    uuids: Vec<Uuid>,
    respect_ignored: bool,
    app: &AppHandle,
) -> Result<Vec<DroppedMod>> {
    let (profile_id, installs) = update_installs(uuids, respect_ignored, app)?;
    dropped_mods(&installs, profile_id, app)
}

/// `remove`: mods the user agreed to remove because the modpack being changed
/// drops them. They're removed once the change has finished.
pub async fn change_version(mod_id: ModId, remove: Vec<Uuid>, app: &AppHandle) -> Result<()> {
    let (profile_id, install) = version_change_install(mod_id, app)?;
    install_updates(vec![install], profile_id, remove, app).await
}

/// `remove`: as for [`change_version`].
pub async fn update_mods(
    uuids: Vec<Uuid>,
    respect_ignored: bool,
    remove: Vec<Uuid>,
    app: &AppHandle,
) -> Result<()> {
    let (profile_id, installs) = update_installs(uuids, respect_ignored, app)?;
    install_updates(installs, profile_id, remove, app).await
}

/// Brings the profile's mods to exactly the versions the given modpack pins
/// (installs missing ones, upgrades or downgrades the rest). Returns how many
/// mods were changed.
pub async fn resync_modpack(uuid: Uuid, app: &AppHandle) -> Result<usize> {
    let (profile_id, installs) = {
        let manager = app.lock_manager();
        let thunderstore = app.lock_thunderstore();

        let profile = manager.active_profile();
        let (ts_mod, _) = profile
            .get_mod(uuid)?
            .as_thunderstore()
            .ok_or_eyre("local mods can't be resynced")?;

        let pack = ts_mod.id.borrow(&thunderstore)?;
        ensure!(pack.package.is_modpack(), "{} is not a modpack", pack.ident());

        (profile.id, profile.modpack_pin_installs(pack, &thunderstore))
    };

    let count = installs.len();
    if count > 0 {
        install_updates(installs, profile_id, Vec::new(), app).await?;
    }

    Ok(count)
}

async fn install_updates(
    mut installs: Vec<ModInstall>,
    profile_id: i64,
    remove: Vec<Uuid>,
    app: &AppHandle,
) -> Result<()> {
    // the modpacks being changed and the versions they're changed to, to check
    // the change went through before removing what they dropped
    let pack_targets = {
        let manager = app.lock_manager();
        let thunderstore = app.lock_thunderstore();
        let (_, profile) = manager.profile_by_id(profile_id)?;

        let pack_targets = installs
            .iter()
            .filter(|install| {
                install
                    .mod_id()
                    .borrow(&thunderstore)
                    .is_ok_and(|borrowed| borrowed.package.is_modpack())
            })
            .map(|install| (install.uuid(), install.mod_id().version_uuid))
            .collect_vec();

        profile.add_modpack_pins(&mut installs, &thunderstore)?;

        pack_targets
    };

    app.install_queue()
        .install_with_deps(
            installs,
            profile_id,
            InstallOptions::default()
                .cancel_individually()
                .upgrade_outdated_deps()
                .before_install(Box::new(|install, profile| {
                    // remove the old version
                    // check since it could be a new dependency being installed, not an update itself
                    if profile.has_mod(install.uuid()) {
                        profile
                            .force_remove_mod(install.uuid())
                            .context("failed to remove existing version")?;
                    }

                    Ok(())
                })),
            true,
            app,
        )?
        .await
        .ignore_cancel()?;

    if !remove.is_empty() {
        remove_dropped(profile_id, &pack_targets, &remove, app)?;
    }

    Ok(())
}

/// Removes mods a modpack dropped, but only if every modpack in the change
/// actually reached its new version (not if the update was cancelled or failed).
fn remove_dropped(
    profile_id: i64,
    pack_targets: &[(Uuid, Uuid)],
    remove: &[Uuid],
    app: &AppHandle,
) -> Result<()> {
    let mut manager = app.lock_manager();
    let (_, profile) = manager.profile_by_id_mut(profile_id)?;

    let changed = !pack_targets.is_empty()
        && pack_targets.iter().all(|(pack, version)| {
            profile
                .get_mod_ok(*pack)
                .and_then(|profile_mod| profile_mod.as_thunderstore())
                .is_some_and(|(ts_mod, _)| ts_mod.id.version_uuid == *version)
        });

    if !changed {
        info!("modpack change didn't finish, not removing the mods it dropped");
        return Ok(());
    }

    for uuid in remove {
        if !profile.has_mod(*uuid) {
            continue;
        }
        info!(%uuid, "removing mod the modpack dropped");
        if let Err(err) = profile.force_remove_mod(*uuid) {
            warn!(%uuid, "failed to remove mod the modpack dropped: {err:#}");
        }
    }

    profile.save(app, true)?;

    Ok(())
}
