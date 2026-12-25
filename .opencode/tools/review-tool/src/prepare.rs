use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use crate::changes::{compute_file_changes, ChangesOutput};
use crate::csvmod::{rows_by_mod, TranslatedModRow};
use crate::github;
use crate::gitops;
use crate::localization::load_entries;
use crate::original::download_original_to_paths;
use crate::paths;

fn read_if_exists(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("failed to read {}", path.display())),
    }
}

fn step1_worktrees(root: &Path, pr: u64, info: &github::PrInfo, refresh: bool) -> Result<()> {
    gitops::ensure_files_available(
        root,
        pr,
        &info.base_ref_oid,
        &info.base_ref_name,
        &info.head_ref_oid,
    )?;
    let base_dir = paths::tmlhonyaku_base(root, pr);
    let head_dir = paths::tmlhonyaku_head(root, pr);
    gitops::ensure_worktree(root, &base_dir, &info.base_ref_oid, refresh)?;
    gitops::ensure_worktree(root, &head_dir, &info.head_ref_oid, refresh)?;
    Ok(())
}

fn group_mods(changed_files: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut mods: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in changed_files {
        if path == "TranslatedMods.csv" {
            continue;
        }
        let Some((top, _)) = path.split_once('/') else {
            continue;
        };
        if top.starts_with('.') {
            continue;
        }
        mods.entry(top.to_string()).or_default().push(path.clone());
    }
    for files in mods.values_mut() {
        files.sort();
    }
    mods
}

fn prepare_originals(
    root: &Path,
    pr: u64,
    mod_name: &str,
    base_row: Option<&TranslatedModRow>,
    head_row: Option<&TranslatedModRow>,
) -> Result<(HashMap<String, String>, HashMap<String, String>)> {
    let base_path = paths::original_base_dir(root, pr)
        .join(mod_name)
        .join("en-US.json");
    let head_path = paths::original_head_dir(root, pr)
        .join(mod_name)
        .join("en-US.json");

    if mod_name == "Terraria" {
        return Ok((HashMap::new(), HashMap::new()));
    }

    if base_row.is_none() && head_row.is_none() {
        eprintln!(
            "warning: {mod_name}: TranslatedMods.csv に該当行がないため original をスキップします"
        );
        return Ok((HashMap::new(), HashMap::new()));
    }

    if let Some(base) = base_row {
        base.validate()
            .with_context(|| format!("{mod_name} (base)"))?;
    }
    if let Some(head) = head_row {
        head.validate()
            .with_context(|| format!("{mod_name} (head)"))?;
    }

    match (base_row, head_row) {
        (Some(base), Some(head))
            if base.steam_id == head.steam_id && base.version == head.version =>
        {
            download_original_to_paths(
                &base.steam_id,
                &base.version,
                &[base_path.as_path(), head_path.as_path()],
            )?;
        }
        (base, head) => {
            if let Some(base) = base {
                download_original_to_paths(&base.steam_id, &base.version, &[base_path.as_path()])?;
            }
            if let Some(head) = head {
                download_original_to_paths(&head.steam_id, &head.version, &[head_path.as_path()])?;
            }
        }
    }

    let base_entries = if base_path.exists() {
        load_entries(&base_path)?
    } else {
        HashMap::new()
    };
    let head_entries = if head_path.exists() {
        load_entries(&head_path)?
    } else {
        HashMap::new()
    };
    Ok((base_entries, head_entries))
}

fn prepare_mod(
    root: &Path,
    pr: u64,
    mod_name: &str,
    files: &[String],
    base_rows: &HashMap<String, TranslatedModRow>,
    head_rows: &HashMap<String, TranslatedModRow>,
) -> Result<()> {
    let base_row = base_rows.get(mod_name);
    let head_row = head_rows.get(mod_name);
    let (base_original, head_original) = prepare_originals(root, pr, mod_name, base_row, head_row)?;

    let base_dir = paths::tmlhonyaku_base(root, pr);
    let head_dir = paths::tmlhonyaku_head(root, pr);
    let mut file_changes = Vec::new();

    for path in files {
        if !path.ends_with(".hjson") {
            continue;
        }
        let base_content = read_if_exists(&base_dir.join(path))?;
        let head_content = read_if_exists(&head_dir.join(path))?;
        file_changes.push(compute_file_changes(
            path,
            base_content.as_deref(),
            head_content.as_deref(),
            &base_original,
            &head_original,
        )?);
    }

    let output = ChangesOutput {
        mod_name: mod_name.to_string(),
        files: file_changes,
    };
    let changes_dir = paths::changes_dir(root, pr);
    fs::create_dir_all(&changes_dir)
        .with_context(|| format!("failed to create {}", changes_dir.display()))?;
    let output_path = changes_dir.join(format!("{mod_name}.json"));
    let mut serialized = serde_json::to_string_pretty(&output)?;
    serialized.push('\n');
    fs::write(&output_path, serialized)
        .with_context(|| format!("failed to write {}", output_path.display()))?;

    println!(
        "{mod_name}: changes={} original_base={} original_head={}",
        paths::display_path(root, &output_path),
        if mod_name == "Terraria" || base_row.is_none() {
            "-"
        } else {
            "ready"
        },
        if mod_name == "Terraria" || head_row.is_none() {
            "-"
        } else {
            "ready"
        }
    );
    Ok(())
}

pub fn run(root: &Path, pr: u64, refresh: bool) -> Result<()> {
    let info = github::get_pr(root, pr)?;
    println!("Preparing PR #{}: {}", info.number, info.title);
    step1_worktrees(root, pr, &info, refresh)?;

    let base_csv = fs::read_to_string(paths::tmlhonyaku_base(root, pr).join("TranslatedMods.csv"))
        .context("base の TranslatedMods.csv を読めません")?;
    let head_csv = fs::read_to_string(paths::tmlhonyaku_head(root, pr).join("TranslatedMods.csv"))
        .context("head の TranslatedMods.csv を読めません")?;
    let base_rows = rows_by_mod(&base_csv)?;
    let head_rows = rows_by_mod(&head_csv)?;

    let changed = gitops::changed_files(root, &info.base_ref_oid, &info.head_ref_oid)?;
    let mods = group_mods(&changed);

    let mut errors = Vec::new();
    for (mod_name, files) in &mods {
        if let Err(error) = prepare_mod(root, pr, mod_name, files, &base_rows, &head_rows) {
            errors.push(format!("{mod_name}: {error:#}"));
        }
    }

    let target = paths::target_dir(root, pr);
    println!(
        "Prepared {}: {} (base={}, head={})",
        paths::display_path(root, &target),
        info.number,
        info.base_ref_oid,
        info.head_ref_oid
    );

    if !errors.is_empty() {
        anyhow::bail!(
            "{} 件の Mod で準備に失敗しました:\n{}",
            errors.len(),
            errors.join("\n")
        );
    }
    Ok(())
}
