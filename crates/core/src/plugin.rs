use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    #[default]
    Js,
    Native,
    Csharp,
    Rust,
}

impl Runtime {
    pub fn is_native(self) -> bool {
        !matches!(self, Runtime::Js)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub menu: Option<String>,
    #[serde(default)]
    pub runtime: Runtime,
    pub entry: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Action {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub menu: Option<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub options: Vec<OptionSpec>,
}

/// One option a plugin declares for an action. The host renders it in the main
/// window and passes the chosen value to the plugin as `options`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionSpec {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(rename = "type", default = "default_option_kind")]
    pub kind: String,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub placeholder: Option<String>,
}

fn default_option_kind() -> String {
    "text".to_string()
}

impl OptionSpec {
    pub fn title(&self) -> String {
        self.label
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&self.id)
            .to_string()
    }

    pub fn kind(&self) -> &str {
        match self.kind.trim().to_ascii_lowercase().as_str() {
            "bool" | "checkbox" => "bool",
            "number" | "int" | "float" => "number",
            "select" | "choice" => "select",
            "folder" | "dir" | "directory" => "folder",
            "file" | "path" => "file",
            _ => "text",
        }
    }

    pub fn default_value(&self) -> serde_json::Value {
        if let Some(value) = &self.default {
            return value.clone();
        }
        match self.kind() {
            "bool" => serde_json::Value::Bool(false),
            "number" => serde_json::Value::from(0),
            "select" => self
                .choices
                .first()
                .map(|choice| serde_json::Value::String(choice.clone()))
                .unwrap_or(serde_json::Value::Null),
            _ => serde_json::Value::String(String::new()),
        }
    }

    /// Current value as text for the GUI.
    pub fn text_value(&self, value: &serde_json::Value) -> String {
        match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Null => String::new(),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Plugin {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

#[derive(Debug, Clone)]
pub struct ActionEntry {
    pub plugin: Plugin,
    pub action: Action,
}

impl ActionEntry {
    pub fn key(&self) -> String {
        format!("{}/{}", self.plugin.manifest.id, self.action.id)
    }

    pub fn label(&self) -> &str {
        &self.action.name
    }

    pub fn category(&self) -> String {
        let category = self
            .action
            .category
            .as_deref()
            .or(self.plugin.manifest.category.as_deref())
            .unwrap_or(&self.plugin.manifest.name)
            .trim();
        if category.is_empty() {
            self.plugin.manifest.name.clone()
        } else {
            category.to_string()
        }
    }

    /// Top-level right-click menu the action belongs to. Plugins can set
    /// `menu`, otherwise categories starting with "アップロード" go to the
    /// upload menu and everything else goes to "変換".
    pub fn menu(&self) -> String {
        if let Some(menu) = self
            .action
            .menu
            .as_deref()
            .or(self.plugin.manifest.menu.as_deref())
        {
            let menu = menu.trim();
            if !menu.is_empty() {
                return menu.to_string();
            }
        }
        if self.category().starts_with("アップロード") {
            "アップロード".to_string()
        } else {
            "変換".to_string()
        }
    }

    /// Extensions this action accepts. An action-level `extensions` list
    /// overrides the plugin-level one.
    pub fn extensions(&self) -> &[String] {
        if self.action.extensions.is_empty() {
            &self.plugin.manifest.extensions
        } else {
            &self.action.extensions
        }
    }

    pub fn matches_extension(&self, ext: &str) -> bool {
        if self.extensions().iter().any(|value| value == "*") {
            return true;
        }
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        self.extensions()
            .iter()
            .any(|e| e.trim_start_matches('.').eq_ignore_ascii_case(&ext))
    }

    pub fn options(&self) -> &[OptionSpec] {
        &self.action.options
    }
}

impl Plugin {
    pub fn entry_path(&self) -> PathBuf {
        self.dir.join(&self.manifest.entry)
    }

    pub fn is_native(&self) -> bool {
        self.manifest.runtime.is_native()
    }

    pub fn actions(&self) -> Vec<Action> {
        if self.manifest.actions.is_empty() {
            vec![Action {
                id: "default".to_string(),
                name: self.manifest.name.clone(),
                description: None,
                category: None,
                menu: None,
                extensions: Vec::new(),
                options: Vec::new(),
            }]
        } else {
            self.manifest.actions.clone()
        }
    }
}

pub fn load_plugin(dir: &Path) -> Result<Plugin, String> {
    let manifest_path = dir.join("plugin.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let manifest: Manifest =
        serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", manifest_path.display()))?;

    let id = manifest.id.trim();
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "{}: id must be non-empty and use only a-z, 0-9, '-' or '_'",
            manifest_path.display()
        ));
    }

    let entry = Path::new(&manifest.entry);
    if entry.is_absolute()
        || entry
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "{}: entry must be a relative path inside the plugin directory",
            manifest_path.display()
        ));
    }
    if !dir.join(entry).is_file() {
        return Err(format!(
            "{}: entry file does not exist",
            dir.join(entry).display()
        ));
    }

    let mut manifest = manifest;
    manifest.extensions = manifest
        .extensions
        .into_iter()
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();
    manifest.actions = manifest
        .actions
        .into_iter()
        .filter(|a| !a.id.trim().is_empty())
        .map(|mut action| {
            action.extensions = action
                .extensions
                .into_iter()
                .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                .filter(|e| !e.is_empty())
                .collect();
            action.options = action
                .options
                .into_iter()
                .filter(|option| !option.id.trim().is_empty())
                .map(|mut option| {
                    option.id = option.id.trim().to_string();
                    option.kind = option.kind().to_string();
                    option
                })
                .collect();
            action
        })
        .collect();

    Ok(Plugin {
        dir: dir.to_path_buf(),
        manifest,
    })
}

pub fn discover(plugin_root: &Path) -> (Vec<Plugin>, Vec<String>) {
    let mut plugins = Vec::new();
    let mut errors = Vec::new();

    let entries = match std::fs::read_dir(plugin_root) {
        Ok(entries) => entries,
        Err(e) => {
            errors.push(format!("{}: {e}", plugin_root.display()));
            return (plugins, errors);
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if !path.join("plugin.json").is_file() {
            continue;
        }
        match load_plugin(&path) {
            Ok(plugin) => plugins.push(plugin),
            Err(e) => errors.push(e),
        }
    }

    plugins.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    (plugins, errors)
}

pub fn discover_many(dirs: &[PathBuf]) -> (Vec<Plugin>, Vec<String>) {
    let mut plugins: BTreeMap<String, Plugin> = BTreeMap::new();
    let mut errors = Vec::new();
    for dir in dirs {
        let (found, errs) = discover(dir);
        for plugin in found {
            plugins.insert(plugin.manifest.id.clone(), plugin);
        }
        errors.extend(errs);
    }
    let mut plugins: Vec<Plugin> = plugins.into_values().collect();
    plugins.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    (plugins, errors)
}

pub fn actions_many(dirs: &[PathBuf]) -> Vec<ActionEntry> {
    let (plugins, _) = discover_many(dirs);
    let mut out = Vec::new();
    for plugin in plugins {
        for action in plugin.actions() {
            out.push(ActionEntry {
                plugin: plugin.clone(),
                action,
            });
        }
    }
    out
}

pub fn find_action_many(dirs: &[PathBuf], key: &str) -> Option<ActionEntry> {
    actions_many(dirs).into_iter().find(|a| a.key() == key)
}

pub fn actions(plugin_root: &Path) -> Vec<ActionEntry> {
    let (plugins, _) = discover(plugin_root);
    let mut out = Vec::new();
    for plugin in plugins {
        for action in plugin.actions() {
            out.push(ActionEntry {
                plugin: plugin.clone(),
                action,
            });
        }
    }
    out
}

pub fn find_action(plugin_root: &Path, key: &str) -> Option<ActionEntry> {
    actions(plugin_root).into_iter().find(|a| a.key() == key)
}
