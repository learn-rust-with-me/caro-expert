//! Persistent display preferences.
use std::path::PathBuf;

use crate::{arena_theme::Appearance, ui_board::Placement};

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct DisplaySettings {
    pub(super) appearance: Appearance,
    pub(super) placement: Placement,
}
impl DisplaySettings {
    fn path() -> Option<PathBuf> {
        let base = if cfg!(target_os = "windows") {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            std::env::home_dir().map(|home| home.join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .or_else(|| std::env::home_dir().map(|home| home.join(".config")))
        };
        Some(base?.join("Caro").join("display.json"))
    }

    pub(super) fn load() -> Self {
        Self::path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(super) fn save(&self) {
        let Some(path) = Self::path() else { return };
        let Some(parent) = path.parent() else { return };
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let result = std::fs::create_dir_all(parent)
            .and_then(|()| std::fs::write(&tmp, serde_json::to_vec(self)?))
            .and_then(|()| std::fs::rename(&tmp, &path));
        if let Err(error) = result {
            let _ = std::fs::remove_file(tmp);
            eprintln!("Could not save CARO display settings: {error}");
        }
    }
}
