use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::Path;

use crate::external::run_text;

#[derive(Debug, Clone, Deserialize)]
pub struct PrInfo {
    pub number: u64,
    pub title: String,
    #[serde(rename = "baseRefOid")]
    pub base_ref_oid: String,
    #[serde(rename = "headRefOid")]
    pub head_ref_oid: String,
    #[serde(rename = "baseRefName")]
    pub base_ref_name: String,
}

pub fn get_repo(root: &Path) -> Result<String> {
    let value = run_text(
        "gh",
        &[
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "--jq",
            ".nameWithOwner",
        ],
        Some(root),
    )?;
    let repo = value.trim().to_string();
    if repo.is_empty() {
        bail!("failed to resolve repository name");
    }
    Ok(repo)
}

pub fn get_pr(root: &Path, pr: u64) -> Result<PrInfo> {
    let pr_arg = pr.to_string();
    let output = run_text(
        "gh",
        &[
            "pr",
            "view",
            &pr_arg,
            "--json",
            "number,title,baseRefOid,headRefOid,baseRefName",
        ],
        Some(root),
    )?;
    serde_json::from_str(&output).context("failed to parse gh pr view output")
}

pub fn raw_file_at_ref(root: &Path, repo: &str, path: &str, sha: &str) -> Result<String> {
    let endpoint = format!("repos/{repo}/contents/{path}?ref={sha}");
    run_text(
        "gh",
        &["api", &endpoint, "-H", "Accept: application/vnd.github.raw"],
        Some(root),
    )
}
