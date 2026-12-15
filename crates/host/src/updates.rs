use std::os::windows::process::CommandExt;
use std::process::Command;

pub const RELEASES_URL: &str = "https://github.com/takoyaki150141/extension_change/releases/latest";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Fetch the appinstaller and return the published version if it is newer than ours.
pub fn check(source: &str) -> Result<Option<String>, String> {
    let output = Command::new("curl.exe")
        .args(["-sSL", "--max-time", "15", "-A", "ExtensionChange"])
        .arg(source)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("curl.exe を起動できません: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "更新情報を取得できません".to_string()
        } else {
            stderr
        });
    }

    let xml = String::from_utf8_lossy(&output.stdout);
    let latest = version_from_appinstaller(&xml)
        .ok_or_else(|| "更新情報にバージョンがありません".to_string())?;

    if is_newer(&latest, &current_version()) {
        Ok(Some(latest))
    } else {
        Ok(None)
    }
}

/// Open the App Installer with the update source so the package updates in place.
pub fn install(source: &str) -> Result<(), String> {
    let target = format!("ms-appinstaller:?source={source}");
    Command::new("cmd.exe")
        .args(["/C", "start", "", &target])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("App Installer を開けません: {error}"))
}

pub fn open_release_page() -> Result<(), String> {
    Command::new("cmd.exe")
        .args(["/C", "start", "", RELEASES_URL])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("ページを開けません: {error}"))
}

fn version_from_appinstaller(xml: &str) -> Option<String> {
    let start = xml.find("<MainPackage")?;
    let rest = &xml[start..];
    let end = rest.find('>')?;
    let tag = &rest[..end];
    let value_start = tag.find("Version=\"")? + "Version=\"".len();
    let value_len = tag[value_start..].find('"')?;
    let value = tag[value_start..value_start + value_len].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
        })
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let latest = numbers(latest);
    let current = numbers(current);
    let length = latest.len().max(current.len()).max(3);
    for index in 0..length {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.13.1", "0.13.0"));
        assert!(is_newer("0.13.0.0", "0.12.9"));
        assert!(is_newer("1.0", "0.99.99"));
        assert!(!is_newer("0.12.0", "0.12.0"));
        assert!(!is_newer("0.12.0.0", "0.12.0"));
        assert!(!is_newer("0.9.9", "0.10.0"));
    }

    #[test]
    fn reads_appinstaller_version() {
        let xml = r#"<AppInstaller Version="0.13.0.0"><MainPackage Name="ExtensionChange" Version="0.13.0.0" Publisher="CN=ExtensionChange" /></AppInstaller>"#;
        assert_eq!(version_from_appinstaller(xml).as_deref(), Some("0.13.0.0"));
    }
}
