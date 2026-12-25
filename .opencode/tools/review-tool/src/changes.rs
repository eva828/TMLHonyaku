use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::HashMap;

use crate::localization::{LocalizationFile, LocatedEntry};

#[derive(Debug, Clone, Serialize)]
pub struct ChangesOutput {
    pub mod_name: String,
    pub files: Vec<FileChanges>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileChanges {
    pub path: String,
    pub entries: Vec<EntryChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    Modified,
    Added,
    Removed,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryChange {
    pub key: String,
    pub status: ChangeStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_original: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_original: Option<String>,
}

fn by_key(entries: Vec<LocatedEntry>) -> (Vec<LocatedEntry>, HashMap<String, usize>) {
    let index = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| (entry.key.clone(), i))
        .collect();
    (entries, index)
}

pub fn compute_file_changes(
    path: &str,
    base_content: Option<&str>,
    head_content: Option<&str>,
    base_original: &HashMap<String, String>,
    head_original: &HashMap<String, String>,
) -> Result<FileChanges> {
    let base_entries = if let Some(content) = base_content {
        LocalizationFile::parse_ja(path, content)
            .with_context(|| format!("base の解析に失敗: {path}"))?
            .flatten_with_locations()
    } else {
        Vec::new()
    };
    let head_entries = if let Some(content) = head_content {
        LocalizationFile::parse_ja(path, content)
            .with_context(|| format!("head の解析に失敗: {path}"))?
            .flatten_with_locations()
    } else {
        Vec::new()
    };
    let (base_entries, base_index) = by_key(base_entries);
    let (head_entries, head_index) = by_key(head_entries);

    let mut entries = Vec::new();

    for head in &head_entries {
        let base = base_index.get(&head.key).map(|&i| &base_entries[i]);
        match base {
            None => entries.push(EntryChange {
                key: head.key.clone(),
                status: ChangeStatus::Added,
                base_value: None,
                head_value: Some(head.value.clone()),
                base_line: None,
                head_line: Some(head.key_line),
                base_original: base_original.get(&head.key).cloned(),
                head_original: head_original.get(&head.key).cloned(),
            }),
            Some(base) if base.value != head.value => entries.push(EntryChange {
                key: head.key.clone(),
                status: ChangeStatus::Modified,
                base_value: Some(base.value.clone()),
                head_value: Some(head.value.clone()),
                base_line: Some(base.key_line),
                head_line: Some(head.key_line),
                base_original: base_original.get(&head.key).cloned(),
                head_original: head_original.get(&head.key).cloned(),
            }),
            Some(_) => {}
        }
    }

    for base in &base_entries {
        if !head_index.contains_key(&base.key) {
            entries.push(EntryChange {
                key: base.key.clone(),
                status: ChangeStatus::Removed,
                base_value: Some(base.value.clone()),
                head_value: None,
                base_line: Some(base.key_line),
                head_line: None,
                base_original: base_original.get(&base.key).cloned(),
                head_original: head_original.get(&base.key).cloned(),
            });
        }
    }

    Ok(FileChanges {
        path: path.to_string(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_reordered_unchanged_keys_and_reports_changes() {
        let base = "Items: {\n  A: \"old\"\n  B: \"same\"\n  C: \"removed\"\n}\n";
        let head = "Items: {\n  B: \"same\"\n  A: \"new\"\n  D: \"added\"\n}\n";
        let mut base_original = HashMap::new();
        base_original.insert("Mods.Example.Items.A".to_string(), "A original".to_string());
        let mut head_original = HashMap::new();
        head_original.insert("Mods.Example.Items.A".to_string(), "A head".to_string());
        head_original.insert("Mods.Example.Items.D".to_string(), "D original".to_string());

        let file = compute_file_changes(
            "Example/ja-JP_Mods.Example.hjson",
            Some(base),
            Some(head),
            &base_original,
            &head_original,
        )
        .unwrap();
        let statuses: Vec<_> = file
            .entries
            .iter()
            .map(|entry| (entry.key.as_str(), entry.status, entry.head_line))
            .collect();
        assert_eq!(
            statuses,
            vec![
                ("Mods.Example.Items.A", ChangeStatus::Modified, Some(3)),
                ("Mods.Example.Items.D", ChangeStatus::Added, Some(4)),
                ("Mods.Example.Items.C", ChangeStatus::Removed, None),
            ]
        );
        assert_eq!(file.entries[0].base_original.as_deref(), Some("A original"));
        assert_eq!(file.entries[0].head_original.as_deref(), Some("A head"));
        assert_eq!(file.entries[1].head_value.as_deref(), Some("added"));
        assert_eq!(file.entries[2].base_line, Some(4));
    }

    #[test]
    fn added_and_removed_files_are_supported() {
        let added = compute_file_changes(
            "Example/ja-JP_Mods.Example.hjson",
            None,
            Some("{ A: \"x\" }"),
            &HashMap::new(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(added.entries.len(), 1);
        assert_eq!(added.entries[0].status, ChangeStatus::Added);

        let removed = compute_file_changes(
            "Example/ja-JP_Mods.Example.hjson",
            Some("{ A: \"x\" }"),
            None,
            &HashMap::new(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(removed.entries.len(), 1);
        assert_eq!(removed.entries[0].status, ChangeStatus::Removed);
    }
}
