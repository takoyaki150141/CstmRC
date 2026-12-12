use std::io::{Read, Write};
use std::path::Path;

use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    #[allow(dead_code)]
    action_id: String,
    plugin_dir: String,
    #[allow(dead_code)]
    output_dir: Option<String>,
    files: Vec<FileItem>,
}

#[derive(Deserialize)]
struct FileItem {
    name: String,
    path: String,
    #[serde(default)]
    size: u64,
}

fn emit(value: serde_json::Value) {
    println!("{value}");
    let _ = std::io::stdout().flush();
}

/// サービスに合わせてこの関数を実装する。
///
/// 返した URL はホストがクリップボードへコピーする。
fn upload(
    _path: &Path,
    _name: &str,
    _size: u64,
    _config: &serde_json::Value,
) -> Result<String, String> {
    Err("upload() を実装してください".to_string())
}

fn main() {
    if let Err(message) = run() {
        emit(json!({ "type": "error", "message": message }));
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| error.to_string())?;
    let request: Request = serde_json::from_str(&input).map_err(|error| error.to_string())?;

    let config_path = Path::new(&request.plugin_dir).join("config.json");
    let config: serde_json::Value = std::fs::read_to_string(config_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}));

    let total = request.files.len().max(1);
    for (index, file) in request.files.iter().enumerate() {
        let url = upload(
            Path::new(&file.path),
            &file.name,
            file.size,
            &config,
        )?;
        emit(json!({ "type": "url", "url": url }));
        emit(json!({ "type": "progress", "value": (index + 1) as f64 / total as f64 }));
    }
    Ok(())
}
