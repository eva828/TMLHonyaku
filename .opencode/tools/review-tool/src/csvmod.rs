use anyhow::{bail, Context, Result};
use csv::ReaderBuilder;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslatedModRow {
    pub steam_id: String,
    pub display_name: String,
    pub internal_name: String,
    pub version: String,
}

impl TranslatedModRow {
    pub fn validate(&self) -> Result<()> {
        let steam_id = self.steam_id.trim();
        if steam_id.is_empty() || !steam_id.chars().all(|c| c.is_ascii_digit()) {
            bail!(
                "{} の steam_id が不正です: {:?}",
                self.internal_name,
                self.steam_id
            );
        }
        if self.steam_id.parse::<u64>().unwrap_or(0) == 0 {
            bail!(
                "{} の steam_id が不正です: {:?}",
                self.internal_name,
                self.steam_id
            );
        }
        if self.version.trim().is_empty() {
            bail!("{} の version が空です", self.internal_name);
        }
        Ok(())
    }
}

pub fn parse_rows(content: &str) -> Result<Vec<TranslatedModRow>> {
    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(content.as_bytes());
    let headers = reader
        .headers()
        .context("CSV ヘッダーを読めません")?
        .clone();
    let find = |name: &str| -> Result<usize> {
        headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| anyhow::anyhow!("TranslatedMods.csv に {name} 列がありません"))
    };
    let steam_id = find("steam_id")?;
    let display_name = find("display_name")?;
    let internal_name = find("internal_name")?;
    let version = find("version")?;

    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.context("CSV レコードを読めません")?;
        let get = |index: usize| record.get(index).unwrap_or("").trim().to_string();
        rows.push(TranslatedModRow {
            steam_id: get(steam_id),
            display_name: get(display_name),
            internal_name: get(internal_name),
            version: get(version),
        });
    }
    Ok(rows)
}

pub fn rows_by_mod(content: &str) -> Result<HashMap<String, TranslatedModRow>> {
    let mut rows = HashMap::new();
    for row in parse_rows(content)? {
        rows.insert(row.internal_name.clone(), row);
    }
    Ok(rows)
}

pub fn find_row(content: &str, mod_name: &str) -> Result<Option<TranslatedModRow>> {
    Ok(parse_rows(content)?
        .into_iter()
        .find(|row| row.internal_name == mod_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "steam_id,display_name,internal_name,version,translators,internal_note,display_note\n2909886416,Thorium Mod,ThoriumMod,1.7.3.0,Hurugitune,全て翻訳済み。,\n2864843929,Consolaria,Consolaria,2.3.5,Hurugitune,,\n";

    #[test]
    fn finds_row_by_internal_name() {
        let row = find_row(CSV, "ThoriumMod").unwrap().unwrap();
        assert_eq!(row.steam_id, "2909886416");
        assert_eq!(row.version, "1.7.3.0");
        assert_eq!(row.display_name, "Thorium Mod");
        assert!(find_row(CSV, "Unknown").unwrap().is_none());
    }

    #[test]
    fn validates_steam_id_and_version() {
        let row = find_row(CSV, "ThoriumMod").unwrap().unwrap();
        row.validate().unwrap();

        let mut bad = row.clone();
        bad.steam_id = "abc".to_string();
        assert!(bad.validate().is_err());
        bad.steam_id = "0".to_string();
        assert!(bad.validate().is_err());
        let mut bad_version = row;
        bad_version.version = "".to_string();
        assert!(bad_version.validate().is_err());
    }
}
