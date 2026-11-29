//! What the settings page remembers between launches.
use crate::files;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "settings.json";
/// `system` follows the language of the computer.
const LANGUAGES: &[&str] = &[
    "system", "en", "zh", "zh-TW", "ja", "ko", "ru", "es", "fr", "de", "pt",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Download new versions and install them without asking.
    pub auto_update: bool,
    pub language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_update: true,
            language: "system".into(),
        }
    }
}

pub fn supported_locale(locale: &str) -> bool {
    locale != "system" && LANGUAGES.contains(&locale)
}

impl Settings {
    pub fn valid(&self) -> bool {
        self.language == "system" || supported_locale(&self.language)
    }

    /// A missing or unreadable file means the defaults.
    pub fn load(dir: &Path) -> Self {
        files::read(&dir.join(FILE))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Self>(&text).ok())
            .map(|saved| Self {
                language: if saved.valid() {
                    saved.language
                } else {
                    Self::default().language
                },
                ..saved
            })
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        files::write(&dir.join(FILE), Some(&serde_json::to_string_pretty(self)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_fall_back_to_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        assert!(Settings::default().auto_update);

        for &language in LANGUAGES {
            let chosen = Settings {
                auto_update: false,
                language: language.into(),
            };
            assert!(chosen.valid());
            chosen.save(dir.path()).unwrap();
            assert_eq!(Settings::load(dir.path()), chosen);
        }

        // A file from a newer version, or one edited by hand.
        std::fs::write(dir.path().join(FILE), r#"{"language":"xx","later":true}"#).unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        std::fs::write(dir.path().join(FILE), "not json").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        assert!(!Settings {
            language: "xx".into(),
            ..Settings::default()
        }
        .valid());
    }
}
