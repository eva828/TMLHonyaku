mod changes;
mod csvmod;
mod download;
mod external;
mod github;
mod gitops;
mod localization;
mod original;
mod paths;
mod prepare;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "review-tool",
    version,
    about = "TMLHonyaku 翻訳レビュー用データ準備ツール"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// PR のレビュー入力を一括準備する
    Prepare {
        /// PR 番号
        pr: u64,
        /// 既存の base/head worktree を作り直す
        #[arg(long)]
        refresh: bool,
    },
    /// 指定 Mod の原文を base/head 両方について取得する
    Download {
        /// PR 番号
        pr: u64,
        /// Mod 名（TranslatedMods.csv の internal_name）
        mod_name: String,
    },
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = gitops::repo_root()?;
    match cli.command {
        Commands::Prepare { pr, refresh } => prepare::run(&root, pr, refresh),
        Commands::Download { pr, mod_name } => download::run(&root, pr, &mod_name),
    }
}
