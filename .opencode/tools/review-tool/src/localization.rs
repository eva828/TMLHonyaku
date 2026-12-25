use anyhow::{bail, Context, Result};
use hjson_edit::ast::{token_column, QuoteStyle};
use hjson_edit::{HjsonDocument, RedNode, RedToken, SyntaxKind};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

const JA_JP: &[&str] = &["ja-JP"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CulturePrefix {
    pub culture: String,
    pub prefix: String,
}

impl CulturePrefix {
    pub fn parse_with(path: &str, cultures: &[&str]) -> Option<Self> {
        let path = Path::new(path).with_extension("");
        let path = path.to_string_lossy();
        let path = path.replace('\\', "/");
        let mut culture: Option<String> = None;

        for path_part in path.split('/') {
            let segments: Vec<&str> = path_part.split('_').collect();
            for (i, segment) in segments.iter().enumerate() {
                if cultures
                    .iter()
                    .any(|candidate| candidate.eq_ignore_ascii_case(segment))
                {
                    culture = Some(segment.to_string());
                    continue;
                }
                if let Some(culture) = &culture {
                    let prefix = segments[i..].join("_");
                    return Some(CulturePrefix {
                        culture: culture.clone(),
                        prefix,
                    });
                }
            }
        }

        culture.map(|culture| CulturePrefix {
            culture,
            prefix: String::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatedEntry {
    pub key: String,
    pub value: String,
    pub key_line: u32,
    pub value_range: LineRange,
}

struct RawEntry {
    key: String,
    value: String,
    key_offset: usize,
    value_start: usize,
    value_end: usize,
}

pub struct LocalizationFile {
    source: Arc<str>,
    culture_prefix: CulturePrefix,
    doc: HjsonDocument,
}

impl LocalizationFile {
    pub fn parse_ja(path: &str, content: &str) -> Result<Self> {
        Self::parse_with(path, content, JA_JP)
    }

    pub fn parse_with(path: &str, content: &str, cultures: &[&str]) -> Result<Self> {
        let culture_prefix = CulturePrefix::parse_with(path, cultures)
            .ok_or_else(|| anyhow::anyhow!("カルチャーを判定できません: {path}"))?;
        let doc = HjsonDocument::parse(content)
            .with_context(|| format!("HJSON のパースに失敗しました: {path}"))?;
        Ok(Self {
            source: Arc::from(content),
            culture_prefix,
            doc,
        })
    }

    pub fn flatten_with_locations(&self) -> Vec<LocatedEntry> {
        let line_starts = line_starts(&self.source);
        let mut raw = Vec::new();
        for child in self.doc.syntax_root().children() {
            match child.kind() {
                SyntaxKind::Value => collect_value(
                    &child,
                    &self.culture_prefix.prefix,
                    &mut Vec::new(),
                    usize::from(child.text_range().start()),
                    &mut raw,
                ),
                SyntaxKind::Object => collect_object(
                    &child,
                    &self.culture_prefix.prefix,
                    &mut Vec::new(),
                    &mut raw,
                ),
                _ => {}
            }
        }
        dedupe_last(raw)
            .into_iter()
            .map(|entry| LocatedEntry {
                key: entry.key,
                value: entry.value,
                key_line: line_at(&line_starts, entry.key_offset),
                value_range: LineRange {
                    start: line_at(&line_starts, entry.value_start),
                    end: line_at(&line_starts, entry.value_end.saturating_sub(1)),
                },
            })
            .collect()
    }
}

fn collect_object(
    node: &RedNode,
    prefix: &str,
    path: &mut Vec<String>,
    entries: &mut Vec<RawEntry>,
) {
    for member in node.children() {
        if member.kind() != SyntaxKind::Member {
            continue;
        }
        let Some(key_node) = member
            .children()
            .find(|child| child.kind() == SyntaxKind::Key)
        else {
            continue;
        };
        let Some(key) = extract_key_from_node(&key_node) else {
            continue;
        };
        let Some(value) = member
            .children()
            .find(|child| child.kind() == SyntaxKind::Value)
        else {
            continue;
        };

        path.push(key);
        collect_value(
            &value,
            prefix,
            path,
            usize::from(key_node.text_range().start()),
            entries,
        );
        path.pop();
    }
}

fn collect_value(
    node: &RedNode,
    prefix: &str,
    path: &mut Vec<String>,
    key_offset: usize,
    entries: &mut Vec<RawEntry>,
) {
    if let Some(inner) = node.children().next() {
        match inner.kind() {
            SyntaxKind::Object => {
                collect_object(&inner, prefix, path, entries);
                return;
            }
            SyntaxKind::Array => {
                let mut index = 0usize;
                for item in inner.children() {
                    if item.kind() != SyntaxKind::Value {
                        continue;
                    }
                    let item_offset = usize::from(item.text_range().start());
                    path.push(index.to_string());
                    collect_value(&item, prefix, path, item_offset, entries);
                    path.pop();
                    index += 1;
                }
                return;
            }
            _ => {}
        }
    }

    let Some(token) = node.first_token() else {
        return;
    };
    let Some(value) = decode_token(&token) else {
        return;
    };

    let range = token.text_range();
    entries.push(RawEntry {
        key: build_key(prefix, path),
        value,
        key_offset,
        value_start: usize::from(range.start()),
        value_end: usize::from(range.end()),
    });
}

fn build_key(prefix: &str, path: &[String]) -> String {
    if prefix.is_empty() {
        path.join(".")
    } else {
        format!("{}.{}", prefix, path.join("."))
    }
}

fn dedupe_last(entries: Vec<RawEntry>) -> Vec<RawEntry> {
    let mut last_index: HashMap<String, usize> = HashMap::new();
    let mut slots: Vec<Option<RawEntry>> = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Some(previous) = last_index.insert(entry.key.clone(), slots.len()) {
            slots[previous] = None;
        }
        slots.push(Some(entry));
    }
    slots.into_iter().flatten().collect()
}

fn line_starts(source: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    starts.extend(
        source
            .bytes()
            .enumerate()
            .filter(|&(_, byte)| byte == b'\n')
            .map(|(index, _)| index + 1),
    );
    starts
}

fn line_at(starts: &[usize], offset: usize) -> u32 {
    starts.partition_point(|&start| start <= offset) as u32
}

fn extract_key_from_node(node: &RedNode) -> Option<String> {
    let token = node.first_token()?;
    match token.kind() {
        SyntaxKind::Integer
        | SyntaxKind::Float
        | SyntaxKind::True
        | SyntaxKind::False
        | SyntaxKind::Null => Some(token.text().to_string()),
        _ => decode_token(&token),
    }
}

fn decode_token(token: &RedToken) -> Option<String> {
    let text = token.text();
    let quote_style = match token.kind() {
        SyntaxKind::String => {
            if text.starts_with('\'') {
                QuoteStyle::SingleQuoted
            } else {
                QuoteStyle::DoubleQuoted
            }
        }
        SyntaxKind::BlockString => QuoteStyle::Block,
        SyntaxKind::UnquotedString => QuoteStyle::Unquoted,
        _ => return None,
    };
    let column = if quote_style == QuoteStyle::Block {
        token_column(token)
    } else {
        0
    };
    Some(quote_style.decode_body(text, column))
}

pub fn load_entries(path: &Path) -> Result<HashMap<String, String>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&content)
        .with_context(|| format!("invalid JSON: {}", path.display()))?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("JSON root is not an object: {}", path.display()))?;
    let mut entries = HashMap::new();
    for file in object.values() {
        let Some(file_entries) = file.get("entries").and_then(|value| value.as_object()) else {
            bail!("entries がありません: {}", path.display());
        };
        for (key, value) in file_entries {
            if let Some(text) = value.as_str() {
                entries.insert(key.clone(), text.to_string());
            }
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(content: &str) -> LocalizationFile {
        LocalizationFile::parse_with("ThoriumMod/ja-JP_Mods.Example.hjson", content, JA_JP)
            .expect("parse")
    }

    #[test]
    fn flatten_includes_arrays_and_objects() {
        let file = parse("{ A: [[\"x\"]], Items: [{ Name: \"a\" }, { Name: \"b\" }] }");
        let entries = file.flatten_with_locations();
        let map: HashMap<_, _> = entries
            .iter()
            .map(|entry| (entry.key.as_str(), entry.value.as_str()))
            .collect();
        assert_eq!(map.get("Mods.Example.A.0.0"), Some(&"x"));
        assert_eq!(map.get("Mods.Example.Items.0.Name"), Some(&"a"));
        assert_eq!(map.get("Mods.Example.Items.1.Name"), Some(&"b"));
    }

    #[test]
    fn flatten_ignores_non_string_scalars() {
        let file = parse("{\n  n: 1\n  f: 1.5\n  t: true\n  z: null\n  s: \"ok\"\n}");
        let entries = file.flatten_with_locations();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].key, "Mods.Example.s");
        assert_eq!(entries[0].value, "ok");
    }

    #[test]
    fn flatten_reads_braceless_root_and_numeric_keys() {
        let file = parse("Chat:\n{\n  0: \"Oink\"\n}\nItems: [\"a\", \"b\"]\n");
        let entries = file.flatten_with_locations();
        let map: HashMap<_, _> = entries
            .iter()
            .map(|entry| (entry.key.as_str(), entry.value.as_str()))
            .collect();
        assert_eq!(map.get("Mods.Example.Chat.0"), Some(&"Oink"));
        assert_eq!(map.get("Mods.Example.Items.1"), Some(&"b"));
    }

    #[test]
    fn duplicate_key_keeps_last_occurrence() {
        let file = parse("{ a: \"1\",\n  b: \"2\",\n  a: \"3\" }");
        let entries = file.flatten_with_locations();
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.key.as_str(), entry.value.as_str(), entry.key_line))
                .collect::<Vec<_>>(),
            vec![("Mods.Example.b", "2", 2), ("Mods.Example.a", "3", 3)]
        );
    }
}
