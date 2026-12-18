use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DEFAULT_UPDATE_URL: &str = "https://github.com/takoyaki150141/extension_change/releases/latest/download/ExtensionChange.appinstaller";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub disabled: BTreeSet<String>,
    #[serde(default)]
    pub output_dir: Option<String>,
    #[serde(default = "default_true")]
    pub update_check: bool,
    #[serde(default)]
    pub update_url: Option<String>,
    /// Last used option values per action key (`plugin/action` -> `{id: value}`).
    #[serde(default)]
    pub options: BTreeMap<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            disabled: BTreeSet::new(),
            output_dir: None,
            update_check: true,
            update_url: None,
            options: BTreeMap::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let raw = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, raw)?;
        std::fs::rename(&tmp, path)
    }

    pub fn is_enabled(&self, key: &str) -> bool {
        !self.disabled.contains(key)
    }

    pub fn set_enabled(&mut self, key: &str, enabled: bool) {
        if enabled {
            self.disabled.remove(key);
        } else {
            self.disabled.insert(key.to_string());
        }
    }

    pub fn update_source(&self) -> String {
        self.update_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_UPDATE_URL)
            .to_string()
    }
}
