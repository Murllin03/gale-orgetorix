//! Modpack Edition: this build keeps its own data, separate from official Gale.
//! On the first launch it offers to copy official Gale's profiles over.
//!
//! Official Gale's files are only read, never changed: its database is read
//! through a read-only connection and its files are copied or hard-linked.

use std::{
    collections::HashSet,
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
};

use eyre::{Context, OptionExt, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use tauri::{AppHandle, Manager};
use tracing::{info, warn};
use walkdir::WalkDir;

use crate::{db, logger, util};

const COPY_LABEL: &str = "Copy profiles";
const SKIP_LABEL: &str = "Start empty";

/// Files at least this large are hard-linked rather than copied: they're mod
/// files that are replaced, never edited, so sharing them is safe and saves
/// the disk space. Smaller files (and everything in a config folder) are copied,
/// so changing a setting in one app never changes it in the other.
const LINK_MIN_SIZE: u64 = 1024 * 1024;

/// Offers the copy if this build has no data yet and official Gale has some.
pub fn offer(app: &AppHandle) {
    let new_dir = util::path::default_app_data_dir();
    if new_dir.join(db::FILE_NAME).exists() {
        return;
    }

    let Some(old_dir) = util::path::official_app_data_dir() else {
        return;
    };
    if !old_dir.join(db::FILE_NAME).exists() {
        return;
    }

    // Linux dialogs often hang before the event loop starts (see lib.rs), and
    // this build only ships for Windows.
    if !cfg!(target_os = "windows") {
        return;
    }

    if !ask(app) {
        info!("not copying profiles from official Gale");
        return;
    }

    // The copy runs here, before the app has started, so the window can't
    // redraw meanwhile and Windows would call it "Not responding". Hide it
    // and show Windows' own progress dialog, which runs on its own thread.
    let window = app.get_webview_window("main");
    if let Some(window) = &window {
        window.hide().ok();
    }

    let progress = Progress::start();
    let result = copy_from(&old_dir, &new_dir, &progress);
    drop(progress);

    if let Some(window) = &window {
        window.show().ok();
        window.set_focus().ok();
    }

    match result {
        Ok(count) => info!(count, "copied profiles from official Gale"),
        Err(err) => {
            warn!("failed to copy profiles from official Gale: {err:?}");
            show(
                app,
                format!(
                    "Couldn't copy your profiles from Gale, so Modpack Edition for Gale \
                     will start without them. Official Gale's data wasn't changed.\n\n{err:#}"
                ),
            );
        }
    }
}

fn ask(app: &AppHandle) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};

    let result = app
        .dialog()
        .message(
            "Modpack Edition for Gale keeps its own profiles, separate from official Gale, \
             so the two never get in each other's way.\n\n\
             Copy your profiles, mods and settings from Gale now? It takes a few seconds \
             and uses almost no extra disk space. Official Gale's data isn't changed.\n\n\
             If you start empty, you can install your modpacks again from the \
             mod browser.",
        )
        .title("Copy your Gale profiles?")
        .buttons(MessageDialogButtons::OkCancelCustom(
            COPY_LABEL.into(),
            SKIP_LABEL.into(),
        ))
        .blocking_show_with_result();

    match result {
        MessageDialogResult::Custom(label) => label == COPY_LABEL,
        MessageDialogResult::Ok | MessageDialogResult::Yes => true,
        _ => false,
    }
}

fn show(app: &AppHandle, message: String) {
    use tauri_plugin_dialog::DialogExt;

    app.dialog()
        .message(message)
        .title("Modpack Edition for Gale")
        .blocking_show();
}

/// Returns the number of profiles copied.
fn copy_from(old_dir: &Path, new_dir: &Path, progress: &Progress) -> Result<usize> {
    fs::create_dir_all(new_dir).context("failed to create the data folder")?;

    // Built under a temporary name and only renamed into place once everything
    // else worked, so a failed copy leaves this build starting empty.
    let temp_db = new_dir.join("data.sqlite3.importing");
    remove_if_exists(&temp_db)?;

    let result = copy_into(old_dir, new_dir, &temp_db, progress);

    match result {
        Ok((count, _)) => {
            fs::rename(&temp_db, new_dir.join(db::FILE_NAME))
                .context("failed to move the copied database into place")?;
            Ok(count)
        }
        Err((err, created)) => {
            remove_if_exists(&temp_db).ok();
            for path in created {
                if let Err(err) = fs::remove_dir_all(&path).or_else(|_| fs::remove_file(&path)) {
                    warn!(path = %path.display(), "failed to clean up after failed copy: {err}");
                }
            }
            Err(err)
        }
    }
}

type CopyResult = std::result::Result<(usize, Vec<PathBuf>), (eyre::Report, Vec<PathBuf>)>;

/// On failure, also returns the files and folders it created, for cleanup.
fn copy_into(
    old_dir: &Path,
    new_dir: &Path,
    temp_db: &Path,
    progress: &Progress,
) -> CopyResult {
    let mut created = Vec::new();

    let result = (|| -> Result<usize> {
        // A consistent snapshot of official Gale's database, even while it's open.
        let old = Connection::open_with_flags(
            old_dir.join(db::FILE_NAME),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .context("failed to open Gale's database")?;

        let version: usize = old
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .context("failed to read Gale's database version")?;
        ensure!(
            version <= db::latest_schema_version(),
            "official Gale is newer than this build. Update Modpack Edition for Gale \
             (it updates itself within a day of a new Gale release), then restart it."
        );

        old.execute("VACUUM INTO ?1", params![temp_db.to_string_lossy()])
            .context("failed to copy Gale's database")?;
        drop(old);

        let conn = Connection::open(temp_db).context("failed to open the copied database")?;

        let old_data_dir = conn
            .query_row(
                "SELECT json_extract(data, '$.dataDir') FROM prefs WHERE id = 1",
                [],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()
            .context("failed to read Gale's settings")?
            .flatten()
            .map(PathBuf::from)
            .unwrap_or_else(|| old_dir.to_path_buf());

        // Profiles in Gale's default folder go to this build's default folder.
        // A custom folder (say D:\Gale) gets a sibling (D:\Gale (Modpack Edition)),
        // so the files stay on the same drive and can be hard-linked.
        let new_data_dir = if old_data_dir == old_dir {
            new_dir.to_path_buf()
        } else {
            let mut name = old_data_dir
                .file_name()
                .ok_or_eyre("Gale's data folder has no name")?
                .to_owned();
            name.push(" (Modpack Edition)");
            let dir = old_data_dir.with_file_name(name);
            ensure!(
                !dir.exists(),
                "{} already exists. Move or delete it, then restart Modpack Edition for Gale.",
                dir.display()
            );
            dir
        };

        copy_files(&old_data_dir, &new_data_dir, &mut created, progress)?;

        conn.execute(
            "UPDATE prefs SET data = json_set(data, '$.dataDir', ?1) WHERE id = 1",
            params![new_data_dir.to_string_lossy()],
        )
        .context("failed to update the data folder setting")?;

        let profiles = {
            let mut stmt = conn.prepare("SELECT id, path FROM profiles")?;
            stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };

        for (id, path) in &profiles {
            match Path::new(path).strip_prefix(&old_data_dir) {
                Ok(rest) => {
                    let new_path = new_data_dir.join(rest);
                    conn.execute(
                        "UPDATE profiles SET path = ?1 WHERE id = ?2",
                        params![new_path.to_string_lossy(), id],
                    )?;
                }
                // a profile kept somewhere else isn't copied; both apps will use it
                Err(_) => warn!(path, "profile is outside Gale's data folder, not copied"),
            }
        }

        Ok(profiles.len())
    })();

    match result {
        Ok(count) => Ok((count, created)),
        Err(err) => Err((err, created)),
    }
}

/// Copies official Gale's data folder, except its database, log and temp files.
fn copy_files(
    from: &Path,
    to: &Path,
    created: &mut Vec<PathBuf>,
    progress: &Progress,
) -> Result<()> {
    ensure!(from.is_dir(), "Gale's data folder {} doesn't exist", from.display());
    ensure!(!to.starts_with(from), "can't copy Gale's data into itself");

    let skip_top: HashSet<OsString> = [
        db::FILE_NAME,
        db::SHM_FILE_NAME,
        db::WAL_FILE_NAME,
        "data.sqlite3.bak",
        logger::FILE_NAME,
        "temp",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();

    // For cleanup after a failure: the folder itself if this created it,
    // otherwise everything this adds to it.
    let to_existed = to.exists();
    fs::create_dir_all(to).with_context(|| format!("failed to create {}", to.display()))?;
    if !to_existed {
        created.push(to.to_path_buf());
    }

    let total = count_files(from, &skip_top);
    let mut done = 0;

    let mut walker = WalkDir::new(from).min_depth(1).follow_links(false).into_iter();
    while let Some(entry) = walker.next() {
        let entry = entry.context("failed to read Gale's data folder")?;
        let rel = entry.path().strip_prefix(from)?;

        if entry.depth() == 1 && skip_top.contains(entry.file_name()) {
            if entry.file_type().is_dir() {
                walker.skip_current_dir();
            }
            continue;
        }

        if entry.file_type().is_file() {
            done += 1;
            // shows the profile it's on (game/profiles/name)
            if done % 20 == 1 || done == total {
                let place: PathBuf = rel.components().take(3).collect();
                progress.set(done, total, &place.to_string_lossy());
            }
        }

        let target = to.join(rel);
        if to_existed && entry.depth() == 1 && !target.exists() {
            created.push(target.clone());
        }

        let file_type = entry.file_type();
        if file_type.is_dir() {
            fs::create_dir_all(&target)
                .with_context(|| format!("failed to create {}", target.display()))?;
        } else if file_type.is_file() {
            let size = entry.metadata()?.len();
            let in_config = rel.components().any(|part| match part {
                Component::Normal(name) => name.eq_ignore_ascii_case("config"),
                _ => false,
            });

            if size >= LINK_MIN_SIZE && !in_config && fs::hard_link(entry.path(), &target).is_ok() {
                continue;
            }

            fs::copy(entry.path(), &target).with_context(|| {
                format!("failed to copy {}", entry.path().display())
            })?;
        } else {
            warn!(path = %entry.path().display(), "skipping link in Gale's data folder");
        }
    }

    Ok(())
}

/// The number of files [`copy_files`] goes through, for its progress bar.
fn count_files(from: &Path, skip_top: &HashSet<OsString>) -> u64 {
    WalkDir::new(from)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| !(entry.depth() == 1 && skip_top.contains(entry.file_name())))
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .count() as u64
}

/// Windows' own progress dialog (the one Explorer shows when copying). It runs
/// on a thread of its own, so it keeps drawing while the copy blocks this one.
/// Closes when dropped. Does nothing if it can't be shown, or off Windows.
struct Progress {
    #[cfg(target_os = "windows")]
    dialog: Option<windows::Win32::UI::Shell::IProgressDialog>,
}

impl Progress {
    #[cfg(target_os = "windows")]
    fn start() -> Self {
        use windows::{
            Win32::{
                System::Com::{
                    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
                    CoInitializeEx,
                },
                UI::Shell::{
                    CLSID_ProgressDialog, IProgressDialog, PROGDLG_NOCANCEL, PROGDLG_NOMINIMIZE,
                },
            },
            core::HSTRING,
        };

        let dialog = unsafe {
            // the window already set COM up on this thread; this only makes sure
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

            CoCreateInstance::<_, IProgressDialog>(&CLSID_ProgressDialog, None, CLSCTX_INPROC_SERVER)
                .and_then(|dialog| {
                    dialog.SetTitle(&HSTRING::from("Modpack Edition for Gale"))?;
                    dialog.SetLine(
                        1,
                        &HSTRING::from("Copying your profiles from Gale"),
                        false,
                        None,
                    )?;
                    dialog.SetLine(2, &HSTRING::from("Getting ready..."), false, None)?;
                    dialog.StartProgressDialog(
                        None,
                        None,
                        PROGDLG_NOCANCEL | PROGDLG_NOMINIMIZE,
                        None,
                    )?;
                    Ok(dialog)
                })
        };

        match dialog {
            Ok(dialog) => Self {
                dialog: Some(dialog),
            },
            Err(err) => {
                warn!("failed to show the copy progress: {err}");
                Self { dialog: None }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn start() -> Self {
        Self {}
    }

    /// `done` of `total` files, on the profile folder `place`.
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
    fn set(&self, done: u64, total: u64, place: &str) {
        #[cfg(target_os = "windows")]
        if let Some(dialog) = &self.dialog {
            use windows::core::HSTRING;

            unsafe {
                dialog.SetProgress64(done, total.max(1)).ok();
                dialog.SetLine(2, &HSTRING::from(place), true, None).ok();
            }
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if let Some(dialog) = &self.dialog {
            unsafe {
                dialog.StopProgressDialog().ok();
            }
        }
    }
}

fn remove_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => bail!("failed to remove {}: {err}", path.display()),
    }
}

/// Points local mods' icons back into their own profile folder.
///
/// A local mod stores its icon as an absolute path, so a profile copied from
/// official Gale (or a data folder that moved) keeps pointing at the old
/// place. The part from `BepInEx` on is the same in the new folder, so the
/// path is rebuilt from there; an icon that can't be found is dropped. (A
/// disabled mod's icon is renamed to `icon.png.old`, which counts as found.)
pub fn repair_local_icons(profile_dir: &Path, mods: &mut [crate::profile::ProfileMod]) {
    for profile_mod in mods {
        let crate::profile::ProfileModKind::Local(local) = &mut profile_mod.kind else {
            continue;
        };
        let Some(icon) = &local.icon else { continue };
        if icon.starts_with(profile_dir) {
            continue;
        }

        let components: Vec<Component> = icon.components().collect();
        let fixed = components
            .iter()
            .position(|part| part.as_os_str().eq_ignore_ascii_case("BepInEx"))
            .map(|start| {
                profile_dir.join(components[start..].iter().collect::<PathBuf>())
            })
            .filter(|path| {
                let mut old = path.clone().into_os_string();
                old.push(".old");
                path.exists() || Path::new(&old).exists()
            });

        info!(
            name = local.name,
            from = %icon.display(),
            to = ?fixed,
            "repairing local mod icon path"
        );
        local.icon = fixed;
    }
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn rebases_icon_into_profile() {
        let dir = tempfile::tempdir().unwrap();
        let profile_dir = dir.path().join("Example Server");
        let plugin = profile_dir.join("BepInEx").join("plugins").join("Upscaler");
        fs::create_dir_all(&plugin).unwrap();
        fs::write(plugin.join("icon.png"), b"png").unwrap();

        let local = crate::profile::LocalMod {
            name: "Upscaler".into(),
            icon: Some(PathBuf::from(
                r"C:\old\com.kesomannen.gale\valheim\profiles\Example Server\BepInEx/plugins\Upscaler\icon.png",
            )),
            ..serde_json::from_value(serde_json::json!({
                "name": "Upscaler",
                "uuid": "00000000-0000-0000-0000-000000000001"
            }))
            .unwrap()
        };
        let mut mods = vec![crate::profile::ProfileMod {
            enabled: true,
            install_time: chrono::Utc::now(),
            kind: crate::profile::ProfileModKind::Local(Box::new(local)),
        }];

        repair_local_icons(&profile_dir, &mut mods);

        let crate::profile::ProfileModKind::Local(local) = &mods[0].kind else { unreachable!() };
        assert_eq!(local.icon.as_deref(), Some(plugin.join("icon.png").as_path()));

        // a disabled mod's icon (icon.png.old) is kept too
        fs::rename(plugin.join("icon.png"), plugin.join("icon.png.old")).unwrap();
        if let crate::profile::ProfileModKind::Local(local) = &mut mods[0].kind {
            local.icon = Some(PathBuf::from("C:/old/profiles/Example Server/BepInEx/plugins/Upscaler/icon.png"));
        }
        repair_local_icons(&profile_dir, &mut mods);
        let crate::profile::ProfileModKind::Local(local) = &mods[0].kind else { unreachable!() };
        assert_eq!(local.icon.as_deref(), Some(plugin.join("icon.png").as_path()));
    }
}
