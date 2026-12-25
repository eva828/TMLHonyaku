use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

use crate::external::{run_text, succeeds};

pub fn has_commit(root: &Path, commit: &str) -> bool {
    succeeds(
        "git",
        &["cat-file", "-e", &format!("{commit}^{{commit}}")],
        Some(root),
    )
}

pub fn ensure_files_available(
    root: &Path,
    pr: u64,
    base_sha: &str,
    base_ref_name: &str,
    head_sha: &str,
) -> Result<()> {
    if !has_commit(root, head_sha) {
        let pr_ref = format!("refs/pull/{pr}/head");
        let _ = run_text(
            "git",
            &["fetch", "--no-tags", "origin", &pr_ref],
            Some(root),
        )
        .with_context(|| format!("failed to fetch {pr_ref}"))?;
    }
    if !has_commit(root, head_sha) {
        bail!("PR head commit {head_sha} を取得できませんでした");
    }

    if !has_commit(root, base_sha) {
        let base_ref = format!("refs/heads/{base_ref_name}");
        let _ = run_text(
            "git",
            &["fetch", "--no-tags", "origin", &base_ref],
            Some(root),
        )
        .with_context(|| format!("failed to fetch {base_ref}"))?;
    }
    if !has_commit(root, base_sha) {
        bail!("PR base commit {base_sha} を取得できませんでした");
    }
    Ok(())
}

fn worktree_head(path: &Path) -> Option<String> {
    run_text("git", &["rev-parse", "HEAD"], Some(path))
        .ok()
        .map(|value| value.trim().to_string())
}

fn worktree_is_clean(path: &Path) -> Result<bool> {
    let status = run_text("git", &["status", "--porcelain"], Some(path))?;
    Ok(status.trim().is_empty())
}

pub fn ensure_worktree(root: &Path, path: &Path, commit: &str, refresh: bool) -> Result<()> {
    if path.exists() {
        if let Some(head) = worktree_head(path) {
            if head == commit && !refresh {
                if worktree_is_clean(path)? {
                    return Ok(());
                }
                bail!("worktree {} に未コミットの変更があります", path.display());
            }
        }

        if !refresh {
            bail!(
                "{} に別のworktreeまたはディレクトリが存在します（--refresh で作り直せます）",
                path.display()
            );
        }

        let path_arg = path.to_string_lossy().to_string();
        let _ = run_text(
            "git",
            &["worktree", "remove", "--force", &path_arg],
            Some(root),
        )
        .with_context(|| format!("failed to remove worktree {}", path.display()))?;
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    let path_arg = path.to_string_lossy().to_string();
    let _ = run_text(
        "git",
        &["worktree", "add", "--detach", &path_arg, commit],
        Some(root),
    )
    .with_context(|| format!("failed to create worktree {}", path.display()))?;
    Ok(())
}

pub fn changed_files(root: &Path, base_sha: &str, head_sha: &str) -> Result<Vec<String>> {
    let merge_base = run_text("git", &["merge-base", base_sha, head_sha], Some(root))
        .with_context(|| format!("failed to find merge-base of {base_sha} and {head_sha}"))?;
    let merge_base = merge_base.trim();
    let output = run_text(
        "git",
        &["diff", "--name-only", "--no-renames", merge_base, head_sha],
        Some(root),
    )?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

pub fn repo_root() -> Result<PathBuf> {
    let output = run_text("git", &["rev-parse", "--show-toplevel"], None)?;
    Ok(PathBuf::from(output.trim()))
}
