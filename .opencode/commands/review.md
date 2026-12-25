---
description: 翻訳データ（hjson / TranslatedMods.csv）の変更をレビューします
agent: translation-reviewer
subagent: false
---
翻訳データの変更をレビューします。

> **レビュー専用**: 翻訳データの編集・作成、コミット、`gh pr review` の投稿、変更の適用確認は行わない。例外として、`.opencode/reviews/` へのレポート保存とDiscord送信（`review-report` スキル）のみ行う。これらは統括エージェントのみが行い、レビュー担当サブエージェントには行わせない。

Input: $ARGUMENTS

## レビュー対象の決定

| 入力 | 対象 | 変更ファイル一覧の取得 |
|---|---|---|
| 引数なし | 未コミットの変更をすべて | `git diff --name-only`・`git diff --cached --name-only`・`git status --short` |
| コミットハッシュ | そのコミット | `git show <hash> --name-only --format=` |
| ブランチ名 | 指定ブランチとの差分 | `git diff <branch>...HEAD --name-only` |
| PR 番号または URL | その PR | `gh pr view <arg>`（コンテキスト）・`gh pr diff <arg> --name-only`（ファイル一覧） |

---

## 実行手順（集約）

**サブエージェントを起動する前に `nix run .#review-tool -- --help` と `nix run .#tml-workshop -- --help` が終了コード0で成功することを確認する（stderr の警告は無視する）。失敗した場合はサブエージェントを起動せず、保存・送信も行わず、エラーと修正依頼を提示して終了する。**

**統括（自身）は hjson の全文読みをしない。** 入力データの取得は自身が行い、**必ず `.opencode/reviews/tmp/` 配下のファイルへ保存する**。保存した差分・原文・changes の内容は読まない（CSVチェックを除く）。レビューはサブエージェントに委譲する。

1. 変更ファイル一覧を上表のコマンドで取得する
2. ファイルを**Modディレクトリ単位**（リポジトリ直下のディレクトリ）でグループ化する
   - `TranslatedMods.csv` は手順6で扱う
   - `Terraria/` は手順7で扱う
3. 入力データを準備する
   - `<target>` は `pr-<番号>` / `commit-<short-hash>` / `branch-<ブランチ名>` / `uncommitted-<YYYYMMDD-HHMM>`
   - **PR の場合**
     - `<num>` は `gh pr view <arg> --json number --jq .number` で得た PR 番号（URL 入力時も数値にする）
     - `nix run .#review-tool -- prepare <num>` を実行し、変更された全Modの入力を一括準備する
       - 生成物:
         - `.opencode/reviews/tmp/pr-<num>/tmlhonyaku/base/`（PR base のスナップショット）
         - `.opencode/reviews/tmp/pr-<num>/tmlhonyaku/head/`（PR head のスナップショット）
         - `.opencode/reviews/tmp/pr-<num>/original/base/<Mod>/en-US.json`
         - `.opencode/reviews/tmp/pr-<num>/original/head/<Mod>/en-US.json`
         - `.opencode/reviews/tmp/pr-<num>/changes/<Mod>.json`
       - 失敗した場合はフォールバックせず、エラーを提示して中断する
     - 変更された Mod 以外の原文が追加で必要な場合のみ `nix run .#review-tool -- download <num> <Mod>` を実行する
     - `TranslatedMods.csv` は `.opencode/reviews/tmp/pr-<num>/tmlhonyaku/head/TranslatedMods.csv` を参照する（ルートにコピーしない）
     - version は `tmlhonyaku/head/TranslatedMods.csv` から対象Modの行を Read / Grep で取得する
     - CSV に該当Modが無い場合は original が生成されない（「CSV未記載」を指摘事項として記録する）
   - **コミットの場合**
     - ディレクトリ作成: `mkdir -p .opencode/reviews/tmp/<target>/<Mod>`
     - 差分: `git show <hash> -- <paths>` を `patch.diff` に保存する
     - コミット適用後CSV: `git show <hash>:TranslatedMods.csv` を `.opencode/reviews/tmp/<target>/TranslatedMods.csv` に保存する
   - **ブランチの場合**
     - ディレクトリ作成: `mkdir -p .opencode/reviews/tmp/<target>/<Mod>`
     - 差分: `git diff <branch>...HEAD -- <paths>` を `patch.diff` に保存する
     - 対象時点CSV: `git show HEAD:TranslatedMods.csv` を `.opencode/reviews/tmp/<target>/TranslatedMods.csv` に保存する
   - **未コミットの場合**
     - ディレクトリ作成: `mkdir -p .opencode/reviews/tmp/<target>/<Mod>`
     - 差分: `git diff HEAD -- <paths>` を `patch.diff` に保存する（未追跡ファイルはパスを渡し、worker に直接読ませる）
     - CSV: ローカルの `TranslatedMods.csv` をそのまま使う
   - **原文（PR以外）**: 対象時点のCSVから `steam_id` と `version` を Read / Grep で取得し、`nix run .#tml-workshop -- localize <steam_id> --version <version> -f json` の出力を `original.json` に保存する
     - `Terraria/` は原文照合しないため `original.json` を準備しない
     - CSV に該当Modが無い場合は、原文を準備せず「CSV未記載」を指摘事項として記録する（最新版の取得で代替しない）
4. 各Modについて、**translation-review-worker サブエージェント**にレビューを依頼する
   - PR の場合の依頼内容: Mod名（ディレクトリ名）、変更ファイル一覧、**レビュー対象種別（PR番号）**、`base` / `head` のパス、`original_base` / `original_head` のパス、`changes` のパス、version、原文照合の有無、レビュー指示（「レビュー手順・チェック項目・出力形式はエージェントのワークフローに従う。このModの変更分をレビューして指摘を返せ」）
     - `Terraria/` は `original_base` / `original_head` を渡さず、原文照合をスキップする旨を明記する
   - コミット・ブランチ・未コミットの場合の依頼内容: Mod名（ディレクトリ名）、変更ファイル一覧、**レビュー対象種別（コミットハッシュ / ブランチ名 / 未コミット変更）**、`patch` / `original` のパス、version、原文照合の有無、レビュー指示
   - worker には保存・送信・shell実行をさせない
   - 新規Mod・既存Modの区別なく依頼する
5. サブエージェントの結果を**Modごとに集約して提示**する
   - 追加の作業提案・修正計画を出さない
   - 結果に `REVIEW-INPUT-ERROR` または tml-workshop の不具合記述があれば、集約・保存・送信せず中断し、実行コマンドとエラーを提示して修正を求める
   - それ以外のエラー報告は再試行・推測補完せず、そのまま集約して提示する
6. `TranslatedMods.csv` が変更された場合: **自身が Read / Grep でCSVチェック**する（列の妥当性・`display_name`昇順・`internal_name`=ディレクトリ名一致・新規/更新Modの行更新有無）。**PRレビューでは `.opencode/reviews/tmp/pr-<num>/tmlhonyaku/head/TranslatedMods.csv` を使う**
7. `Terraria/` が変更された場合: `translation-review-worker` にレビューを依頼する（PRでは `review-tool prepare` が `changes/Terraria.json` を準備済み。バニラ翻訳のため **`original_base` / `original_head` を渡さず、原文照合をスキップする旨を明記**する）
8. **保存と送信**: 集約結果が確定したら `review-report` スキルをロードし、手順に従って `.opencode/reviews/` へ保存しDiscordへ送信する
   - 送信対象はPRのみ。コミット・ブランチ・未コミットは保存のみ
   - ユーザーから送信しない指示がある場合は保存のみ行う
   - webhook未設定（終了コード3）の場合は送信せず、`review-report` スキルの案内に従って設定方法を提示して終了する。設定完了を伝えられたら再送する
   - 保存に成功していれば、送信に失敗してもレビュー結果は失わない。エラー内容を明記して終了する

レビュー手順・チェック項目・出力形式は translation-review-worker エージェントのワークフローに従う。
