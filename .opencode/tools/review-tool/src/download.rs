use anyhow::{bail, Context, Result};
use std::path::Path;

use crate::csvmod::{find_row, TranslatedModRow};
use crate::github;
use crate::original::download_original_to_paths;
use crate::paths;

fn download_side(
    row: Option<TranslatedModRow>,
    mod_name: &str,
    path: &Path,
) -> Result<Option<String>> {
    let Some(row) = row else {
        return Ok(None);
    };
    row.validate()
        .with_context(|| format!("{mod_name} の CSV 行が不正です"))?;
    download_original_to_paths(&row.steam_id, &row.version, &[path])?;
    Ok(Some(format!(
        "{} (steam_id={}, version={})",
        row.display_name, row.steam_id, row.version
    )))
}

pub fn run(root: &Path, pr: u64, mod_name: &str) -> Result<()> {
    let repo = github::get_repo(root)?;
    let info = github::get_pr(root, pr)?;
    let base_csv = github::raw_file_at_ref(root, &repo, "TranslatedMods.csv", &info.base_ref_oid)?;
    let head_csv = github::raw_file_at_ref(root, &repo, "TranslatedMods.csv", &info.head_ref_oid)?;

    let base_row = find_row(&base_csv, mod_name)?;
    let head_row = find_row(&head_csv, mod_name)?;
    if base_row.is_none() && head_row.is_none() {
        bail!(
            "PR #{} の TranslatedMods.csv に {mod_name} の行がありません",
            pr
        );
    }

    let base_path = paths::original_base_dir(root, pr)
        .join(mod_name)
        .join("en-US.json");
    let head_path = paths::original_head_dir(root, pr)
        .join(mod_name)
        .join("en-US.json");

    println!(
        "Downloading original for {mod_name} (PR #{}): {}",
        info.number, info.title
    );

    match (&base_row, &head_row) {
        (Some(base), Some(head))
            if base.steam_id == head.steam_id && base.version == head.version =>
        {
            base.validate()?;
            download_original_to_paths(
                &base.steam_id,
                &base.version,
                &[base_path.as_path(), head_path.as_path()],
            )?;
            println!(
                "  base/head: {} (steam_id={}, version={})",
                paths::display_path(root, &base_path),
                base.steam_id,
                base.version
            );
        }
        _ => {
            let base = download_side(base_row, mod_name, &base_path)?;
            let head = download_side(head_row, mod_name, &head_path)?;
            if let Some(desc) = base {
                println!(
                    "  base: {} — {}",
                    paths::display_path(root, &base_path),
                    desc
                );
            }
            if let Some(desc) = head {
                println!(
                    "  head: {} — {}",
                    paths::display_path(root, &head_path),
                    desc
                );
            }
        }
    }
    Ok(())
}
