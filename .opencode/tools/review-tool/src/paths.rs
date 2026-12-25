use std::path::{Path, PathBuf};

pub fn target_dir(root: &Path, pr: u64) -> PathBuf {
    root.join(".opencode/reviews/tmp").join(format!("pr-{pr}"))
}

pub fn tmlhonyaku_base(root: &Path, pr: u64) -> PathBuf {
    target_dir(root, pr).join("tmlhonyaku/base")
}

pub fn tmlhonyaku_head(root: &Path, pr: u64) -> PathBuf {
    target_dir(root, pr).join("tmlhonyaku/head")
}

pub fn original_base_dir(root: &Path, pr: u64) -> PathBuf {
    target_dir(root, pr).join("original/base")
}

pub fn original_head_dir(root: &Path, pr: u64) -> PathBuf {
    target_dir(root, pr).join("original/head")
}

pub fn changes_dir(root: &Path, pr: u64) -> PathBuf {
    target_dir(root, pr).join("changes")
}

pub fn display_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string()
}
