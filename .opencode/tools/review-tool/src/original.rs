use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

use crate::external::run_bytes;

pub fn fetch_original_bytes(steam_id: &str, version: &str) -> Result<Vec<u8>> {
    let output = run_bytes(
        "tml-workshop",
        &[
            "localize",
            steam_id,
            "--version",
            version,
            "--culture",
            "en-US",
            "-f",
            "json",
        ],
        None,
    )
    .with_context(|| format!("原文の取得に失敗しました: {steam_id} {version}"))?;
    let value: serde_json::Value =
        serde_json::from_slice(&output).context("tml-workshop の出力が JSON ではありません")?;
    if value.as_object().is_none_or(|object| object.is_empty()) {
        bail!("tml-workshop が空の原文を返しました: {steam_id} {version}");
    }
    Ok(output)
}

pub fn write_original_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("en-US.json");
    let temp = path.with_file_name(format!(".{file_name}.tmp-{}", std::process::id()));
    fs::write(&temp, bytes).with_context(|| format!("failed to write {}", temp.display()))?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(error).with_context(|| format!("failed to replace {}", path.display()));
    }
    Ok(())
}

pub fn download_original_to_paths(steam_id: &str, version: &str, paths: &[&Path]) -> Result<()> {
    let bytes = fetch_original_bytes(steam_id, version)?;
    for path in paths {
        write_original_atomically(path, &bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_replaces_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("original/ThoriumMod/en-US.json");
        write_original_atomically(&path, b"{\"a\":1}\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":1}\n");
        write_original_atomically(&path, b"{\"a\":2}\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":2}\n");
    }
}
