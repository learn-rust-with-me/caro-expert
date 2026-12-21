//! Persistent display preferences.
use std::path::PathBuf;

use crate::{arena_theme::Appearance, locale::Language};
use caro_iced::board::{MAX_SIZE, MIN_SIZE, N};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct DisplaySettings {
    pub(super) appearance: Appearance,
    #[serde(
        deserialize_with = "read_language",
        skip_serializing_if = "default_language"
    )]
    pub(super) language: Language,
    #[serde(
        deserialize_with = "read_board_size",
        skip_serializing_if = "default_size"
    )]
    pub(super) board_size: usize,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            language: Language::default(),
            board_size: N,
        }
    }
}

fn default_language(language: &Language) -> bool {
    *language == Language::default()
}

fn read_language<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Language, D::Error> {
    use serde::Deserialize;
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn default_size(size: &usize) -> bool {
    *size == N
}

fn read_board_size<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
    use serde::Deserialize;
    // Keep the saved theme even when the size is corrupt or from a newer version.
    Ok(serde_json::Value::deserialize(deserializer)?
        .as_u64()
        .and_then(|size| usize::try_from(size).ok())
        .filter(|size| (MIN_SIZE..=MAX_SIZE).contains(size))
        .unwrap_or(N))
}

impl DisplaySettings {
    pub(super) fn path() -> Option<PathBuf> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn language_preference_round_trips_and_defaults_to_vietnamese() {
        let legacy = json!({ "appearance": "Classic", "board_size": 19 });
        let mut settings: DisplaySettings = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(settings.language, Language::Vi);
        assert_eq!(serde_json::to_value(&settings).unwrap(), legacy);

        settings.language = Language::En;
        let english = serde_json::to_value(&settings).unwrap();
        assert_eq!(english["language"], "en");
        let restored: DisplaySettings = serde_json::from_value(english).unwrap();
        assert_eq!(restored.language, Language::En);

        let unknown = json!({ "language": "fr", "appearance": "Classic", "board_size": 19 });
        let restored: DisplaySettings = serde_json::from_value(unknown).unwrap();
        assert_eq!(restored.language, Language::Vi);
        assert_eq!(restored.appearance, Appearance::Classic);
        assert_eq!(restored.board_size, 19);
    }

    #[test]
    fn size_preferences_round_trip_and_preserve_legacy_theme() {
        for size in MIN_SIZE..=MAX_SIZE {
            let settings = DisplaySettings {
                appearance: Appearance::Classic,
                board_size: size,
                ..DisplaySettings::default()
            };
            let value = serde_json::to_value(settings).unwrap();
            assert_eq!(value.get("board_size").is_some(), size != N);
            let restored: DisplaySettings = serde_json::from_value(value).unwrap();
            assert_eq!(restored.board_size, size);
            assert_eq!(restored.appearance, Appearance::Classic);
        }
        for invalid in [
            json!(MIN_SIZE - 1),
            json!(MAX_SIZE + 1),
            json!(-1),
            json!("9"),
            json!(null),
        ] {
            let settings: DisplaySettings = serde_json::from_value(json!({
                "appearance": Appearance::Classic, "board_size": invalid
            }))
            .unwrap();
            assert_eq!(settings.board_size, N);
            assert_eq!(settings.appearance, Appearance::Classic);
        }
    }
}
