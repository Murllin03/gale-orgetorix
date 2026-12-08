use std::path::PathBuf;

// Modpack Edition: its own id, so it installs next to official Gale and keeps
// its own data instead of sharing (and fighting over) official Gale's.
// Keep in step with "identifier" in tauri.conf.json.
pub const APP_GUID: &str = "com.modpackedition.gale";

/// Official Gale's id, used to find its data for the first-launch profile copy.
pub const OFFICIAL_APP_GUID: &str = "com.kesomannen.gale";

pub fn default_app_config_dir() -> PathBuf {
    app_dir("config", dirs_next::config_dir())
}

pub fn default_app_data_dir() -> PathBuf {
    app_dir("data", dirs_next::data_dir())
}

pub fn default_app_cache_dir() -> PathBuf {
    app_dir("cache", dirs_next::cache_dir())
}

/// Where official Gale keeps its database (and, by default, its profiles).
pub fn official_app_data_dir() -> Option<PathBuf> {
    dirs_next::data_dir().map(|dir| dir.join(OFFICIAL_APP_GUID))
}

fn app_dir(id: &str, base: Option<PathBuf>) -> PathBuf {
    let mut path = base.unwrap_or_else(|| panic!("failed to resolve {id} dir"));
    path.push(APP_GUID);
    path
}
