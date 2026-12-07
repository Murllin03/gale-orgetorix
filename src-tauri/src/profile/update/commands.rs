use tauri::{AppHandle, command};
use uuid::Uuid;

use crate::{profile::server, state::ManagerExt, thunderstore::ModId, util::cmd::Result};

/// `remove`: mods to remove once the change has finished, because the modpack
/// being changed no longer includes them (see `modpack_dropped_by_version_change`).
#[command]
pub async fn change_mod_version(
    id: ModId,
    remove: Option<Vec<Uuid>>,
    app: AppHandle,
) -> Result<()> {
    server::ensure_active_profile_unlocked(&app)?;

    super::change_version(id, remove.unwrap_or_default(), &app).await?;

    Ok(())
}

/// `remove`: as for `change_mod_version` (see `modpack_dropped_by_update`).
#[command]
pub async fn update_mods(
    uuids: Vec<Uuid>,
    respect_ignored: bool,
    remove: Option<Vec<Uuid>>,
    app: AppHandle,
) -> Result<()> {
    server::ensure_active_profile_unlocked(&app)?;

    super::update_mods(uuids, respect_ignored, remove.unwrap_or_default(), &app).await?;

    Ok(())
}

#[command]
pub fn modpack_dropped_by_version_change(
    id: ModId,
    app: AppHandle,
) -> Result<Vec<super::DroppedMod>> {
    Ok(super::dropped_by_version_change(id, &app)?)
}

#[command]
pub fn modpack_dropped_by_update(
    uuids: Vec<Uuid>,
    respect_ignored: bool,
    app: AppHandle,
) -> Result<Vec<super::DroppedMod>> {
    Ok(super::dropped_by_update(uuids, respect_ignored, &app)?)
}

#[command]
pub async fn resync_modpack(uuid: Uuid, app: AppHandle) -> Result<usize> {
    server::ensure_active_profile_unlocked(&app)?;

    let count = super::resync_modpack(uuid, &app).await?;

    Ok(count)
}

#[command]
pub fn ignore_update(version_uuid: Uuid, app: AppHandle) -> Result<()> {
    let mut manager = app.lock_manager();

    let profile = manager.active_profile_mut();
    profile.ignored_version_updates.insert(version_uuid);
    profile.save(&app, true)?;

    Ok(())
}

#[command]
pub fn ignore_package_updates(package_uuid: Uuid, app: AppHandle) -> Result<()> {
    let mut manager = app.lock_manager();

    let profile = manager.active_profile_mut();
    profile.ignored_package_updates.insert(package_uuid);
    profile.save(&app, true)?;

    Ok(())
}

#[command]
pub fn resume_updates(id: ModId, app: AppHandle) -> Result<()> {
    let mut manager = app.lock_manager();

    let profile = manager.active_profile_mut();
    profile.ignored_version_updates.remove(&id.version_uuid);
    profile.ignored_package_updates.remove(&id.package_uuid);
    profile.save(&app, true)?;

    Ok(())
}
