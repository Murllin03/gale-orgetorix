use eyre::Context;
use tauri::{AppHandle, command};
use uuid::Uuid;

use super::{InstallOptions, ModInstall};
use crate::{
    profile::{install::InstallResultExt, server},
    state::ManagerExt,
    thunderstore::ModId,
    util::{self, cmd::Result},
};

#[command]
pub async fn install_mod(id: ModId, app: AppHandle) -> Result<()> {
    server::ensure_active_profile_unlocked(&app)?;

    let data_dir = app.lock_prefs().data_dir.to_path_buf();

    let (profile_id, installs, held) = {
        let manager = app.lock_manager();
        let thunderstore = app.lock_thunderstore();
        let profile = manager.active_profile();

        let install = ModInstall::try_from_id(id, &thunderstore)?;
        if profile.has_mod(install.uuid()) {
            return Err(eyre::eyre!("mod is already installed").into());
        }

        // installing a modpack sets its mods to exactly the pinned versions,
        // even if some are already in the profile at other versions
        let mut installs = vec![install];
        // (a pack that isn't installed yet leaves no optional mods out)
        let pins = profile.add_modpack_pins(&mut installs, &thunderstore, &data_dir)?;

        (profile.id, installs, pins.held)
    };

    app.install_queue()
        .install_with_deps(
            installs,
            profile_id,
            InstallOptions::default()
                .upgrade_outdated_deps()
                .hold(held)
                .before_install(Box::new(|install, profile| {
                    // the mod itself is never installed here (checked above), so this
                    // only removes the old version of an outdated or pinned dependency
                    if profile.has_mod(install.uuid()) {
                        profile
                            .force_remove_mod(install.uuid())
                            .context("failed to remove outdated dependency")?;
                    }

                    Ok(())
                })),
            false,
            &app,
        )?
        .await
        .ignore_cancel()?;

    Ok(())
}

#[command]
pub fn cancel_all_installs(app: AppHandle) -> Result<()> {
    app.install_queue().cancel_all();

    Ok(())
}

#[command]
pub fn has_pending_installations(app: AppHandle) -> Result<bool> {
    let profile_id = app.lock_manager().active_profile().id;

    let result = app.install_queue().lock().has_any_for_profile(profile_id);

    Ok(result)
}

#[command]
pub fn is_installing(package_uuid: Uuid, app: AppHandle) -> Result<bool> {
    let profile_id = app.lock_manager().active_profile().id;

    let result = app.install_queue().lock().has_mod(package_uuid, profile_id);

    Ok(result)
}

#[command]
pub async fn clear_download_cache(soft: bool, app: AppHandle) -> Result<u64> {
    if soft {
        let paths = super::cache::prepare_soft_clear(app)?;

        let size = paths.iter().map(util::fs::directory_size).sum();

        tauri::async_runtime::spawn_blocking(|| super::cache::do_soft_clear(paths)).await??;

        Ok(size)
    } else {
        let path = app.lock_prefs().cache_dir();

        let size = util::fs::directory_size(&path);

        tauri::async_runtime::spawn_blocking(|| super::cache::clear(path)).await??;

        Ok(size)
    }
}

#[command]
pub fn get_download_size(mod_ref: ModId, app: AppHandle) -> Result<u64> {
    let prefs = app.lock_prefs();
    let manager = app.lock_manager();
    let thunderstore = app.lock_thunderstore();
    let queue = app.install_queue().lock();

    let size = super::total_download_size(
        mod_ref.borrow(&thunderstore)?,
        manager.active_profile(),
        &prefs,
        &thunderstore,
        &queue,
    );

    Ok(size)
}
