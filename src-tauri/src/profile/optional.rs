//! Modpack Edition: optional (greylisted) modpack mods.
//!
//! A modpack can mark some of the mods it lists as optional by adding an
//! `optional_dependencies` list to its manifest.json, next to `dependencies`:
//!
//! ```json
//! "dependencies": ["shudnal-Seasons-1.11.0", "Therzie-Monstrum-1.6.1"],
//! "optional_dependencies": ["shudnal-Seasons"]
//! ```
//!
//! Entries are `Owner-Name`, with or without a version. The mods stay in
//! `dependencies`, so every mod manager still installs them; this build shows
//! them as optional and doesn't put one back once the user has removed it.
//!
//! The list is read from the pack's zip when it's downloaded (the manifest
//! isn't kept in the cache) and stored per pack version in
//! `<data dir>/modpack-optional.json`.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::Mutex,
};

use tracing::{info, warn};
use zip::ZipArchive;

use crate::thunderstore::VersionIdent;

const FILE_NAME: &str = "modpack-optional.json";
const MANIFEST_KEY: &str = "optional_dependencies";

/// Pack version (`Owner-Name-1.2.3`) → lowercase `owner-name` of its optional mods.
type Lists = HashMap<String, Vec<String>>;

static STORE: Mutex<Option<(PathBuf, Lists)>> = Mutex::new(None);

fn with_lists<R>(data_dir: &Path, f: impl FnOnce(&mut Lists) -> R) -> R {
    let path = data_dir.join(FILE_NAME);
    let mut store = STORE.lock().unwrap_or_else(|poison| poison.into_inner());

    if store.as_ref().is_none_or(|(loaded, _)| *loaded != path) {
        let lists = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        *store = Some((path, lists));
    }

    let (_, lists) = store.as_mut().unwrap();
    f(lists)
}

/// `Owner-Name` or `Owner-Name-1.2.3` → lowercase `owner-name`.
fn normalize(entry: &str) -> Option<String> {
    let entry = entry.trim();
    let name = match entry.rsplit_once('-') {
        Some((rest, version)) if semver::Version::parse(version).is_ok() => rest,
        _ => entry,
    };

    name.contains('-').then(|| name.to_lowercase())
}

/// Reads the optional list from a downloaded package's manifest.json and
/// stores it for this version. Packages without one are forgotten.
pub fn record<R: Read + Seek>(ident: &VersionIdent, archive: &mut ZipArchive<R>, data_dir: &Path) {
    let listed = read_manifest(archive).unwrap_or_default();
    let key = ident.to_string();

    if !listed.is_empty() {
        info!(pack = %ident, optional = ?listed, "modpack marks mods optional");
    }

    with_lists(data_dir, |lists| {
        let changed = if listed.is_empty() {
            lists.remove(&key).is_some()
        } else {
            lists.insert(key, listed.clone()).as_ref() != Some(&listed)
        };

        if changed {
            let saved = serde_json::to_string_pretty(lists)
                .map_err(eyre::Report::from)
                .and_then(|json| Ok(fs::write(data_dir.join(FILE_NAME), json)?));
            if let Err(err) = saved {
                warn!("failed to save optional modpack mods: {err:#}");
            }
        }
    });
}

fn read_manifest<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Option<Vec<String>> {
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .ok()?
        .read_to_string(&mut text)
        .ok()?;

    let manifest: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;

    let listed = manifest
        .get(MANIFEST_KEY)?
        .as_array()?
        .iter()
        .filter_map(|entry| entry.as_str().and_then(normalize))
        .collect();

    Some(listed)
}

/// The lowercase `owner-name` of the mods this pack version marks optional.
/// Empty if it marks none, or if it was downloaded before this build read them.
pub fn listed(ident: &VersionIdent, data_dir: &Path) -> HashSet<String> {
    with_lists(data_dir, |lists| {
        lists
            .get(&ident.to_string())
            .map(|names| names.iter().cloned().collect())
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalizes_entries() {
        assert_eq!(normalize("shudnal-Seasons").as_deref(), Some("shudnal-seasons"));
        assert_eq!(normalize("shudnal-Seasons-1.11.0").as_deref(), Some("shudnal-seasons"));
        assert_eq!(normalize(" Azumatt-Azu_Clock-2.0.0 ").as_deref(), Some("azumatt-azu_clock"));
        assert_eq!(normalize("Some-Mod-Name").as_deref(), Some("some-mod-name"));
        assert_eq!(normalize("NoDash"), None);
    }
}
