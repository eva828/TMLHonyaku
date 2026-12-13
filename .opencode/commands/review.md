---
description: 翻訳データ（hjson / TranslatedMods.csv）の変更をレビューします
agent: translation-reviewer
subagent: false
---
翻訳データの変更をレビューします。

> **レビュー専用**: 翻訳データの編集・作成、コミット、`gh pr review` の投稿、変更の適用確認は行わない。例外として、`.opencode/reviews/` へのレポート保存とDiscord送信（`review-report` スキル）のみ行う。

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

**サブエージェントを起動する前に `nix run .#tml-workshop -- --help` が終了コード0で成功することを確認する（stderr の警告は無視する）。失敗した場合はサブエージェントを起動せず、保存・送信も行わず、エラーと修正依頼を提示して終了する。**

**メインエージェント（自身）はファイルの全文読み・`nix run .#tml-workshop` の実行をしない（例外: 上記の起動前チェック）。** 以下でModをグループ化し、レビューはサブエージェントに委譲する。

1. 変更ファイル一覧を上表のコマンドで取得する
2. ファイルを**Modディレクトリ単位**（リポジトリ直下のディレクトリ）でグループ化する
   - `TranslatedMods.csv` は手順5で扱う
   - `Terraria/` は手順6で扱う
3. 各Modについて、**translation-reviewer サブエージェント**にレビューを依頼する
   - 依頼内容: Mod名（ディレクトリ名）、変更ファイル一覧、**レビュー対象種別（PR番号 / コミットハッシュ / ブランチ名 / 未コミット変更）**、レビュー指示（「レビュー手順・チェック項目・出力形式はエージェントのワークフローに従う。このModの変更分をレビューして指摘を返せ」）
   - 新規Mod・既存Modの区別なく依頼する
4. サブエージェントの結果を**Modごとに集約して提示**する
   - 追加の作業提案・修正計画を出さない
   - 結果に `TML-WORKSHOP-ERROR` または tml-workshop の不具合記述があれば、集約・保存・送信せず中断し、実行コマンドとエラーを提示して修正を求める
   - それ以外のエラー報告は再試行・推測補完せず、そのまま集約して提示する
5. `TranslatedMods.csv` が変更された場合: **自身が Read / Grep でCSVチェック**する（列の妥当性・`display_name`昇順・`internal_name`=ディレクトリ名一致・新規/更新Modの行更新有無）。**PRレビューでは `gh api` でPRのCSV patchを取得し、PR適用後の状態で確認する**
6. `Terraria/` が変更された場合: サブエージェントにレビューを依頼する（バニラ翻訳のため **原文照合はスキップ**）
7. **保存と送信**: 集約結果が確定したら `review-report` スキルをロードし、手順に従って `.opencode/reviews/` へ保存しDiscordへ送信する
   - 送信対象はPRのみ。コミット・ブランチ・未コミットは保存のみ
   - webhook未設定（終了コード3）の場合は送信せず、`review-report` スキルの案内に従って設定方法を提示して終了する。設定完了を伝えられたら再送する
   - 保存に成功していれば、送信に失敗してもレビュー結果は失わない。エラー内容を明記して終了する

レビュー手順・チェック項目・出力形式は translation-reviewer エージェントのワークフローに従う。
