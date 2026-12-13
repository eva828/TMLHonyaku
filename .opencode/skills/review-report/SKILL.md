---
name: Review Report
description: TMLHonyakuの翻訳レビュー結果をMarkdownで保存し、Discordへ送信する。統括エージェントがレビューを集約した後に使う（レビュー担当サブエージェントは使用しない）。
---

# Review Report

レビュー結果を成果物として保存し、Discordのレビュー通知チャンネルへ送信する。このスキルは統括エージェントのみが使う。レビュー担当サブエージェントは読み取り専用で、保存・送信・スキルロードを行わない。

## 保存

- 保存先: `.opencode/reviews/`
- ファイル名:
  - PR: `pr-<番号>.md`
  - コミット: `commit-<short-hash>.md`
  - ブランチ: `branch-<ブランチ名>.md`
  - 未コミット: `uncommitted-<YYYYMMDD-HHMM>.md`
- 本文は集約済みのレビュー全文をそのまま使う
- 先頭にJSON front-matterを付ける

### front-matter

```markdown
---
{
  "target": "pr-238",
  "pr": 238,
  "head": "6c22570",
  "base": "facc82c",
  "summary": [
    "WaasephisFishingPlus: 重要6 / 軽微4 — base の正しい訳を退行",
    "WeaponOutLite: 重要4 / 軽微10 — 多くは既存の不整合"
  ]
}
---
```

| フィールド | 必須 | 内容 |
|---|---|---|
| `target` | ○ | 拡張子を除いたファイル名（例: `pr-238`） |
| `pr` | PRのみ | PR番号（数値） |
| `head` | ○ | レビュー対象のheadコミット（7〜40桁） |
| `base` | 任意 | 比較元コミット |
| `summary` | ○ | Discord本文に載せる概要 |

### summary の書き方

- 3〜8項目
- `Mod名: 重要N / 軽微N — 補足` を基本形にする
- 致命的な指摘・レビュー中断・原文取得失敗は先頭に書く
- 表やMarkdown記法は使わず、1項目1行のプレーンテキストにする

## 送信

PRレビューのみ送信する。PR以外は保存のみで送信しない。

```sh
node .opencode/skills/review-report/scripts/discord-post.mjs --file .opencode/reviews/pr-238.md
```

- 成功すると `message_id` が返り、`.opencode/reviews/send-log.json` に記録される
- 同じ `target` と `head` の組み合わせは送信済みとしてスキップする。再送は `--force`
- `--dry-run` は本文と添付サイズを表示し、送信しない
- 失敗時は別経路で送信せず、エラーをそのまま報告する

## セットアップ

`~/.config/tmlhonyaku/webhook.local` にDiscord Webhook URLを1行で置く。リポジトリ外に置くことで、レビュー担当サブエージェントから読めないようにする。

```sh
mkdir -p ~/.config/tmlhonyaku
echo '<webhook-url>' > ~/.config/tmlhonyaku/webhook.local
chmod 600 ~/.config/tmlhonyaku/webhook.local
```

`TMLHONYAKU_WEBHOOK_FILE` 環境変数でパスを変更できる。

URLは会話・レポート・ログに出さない。

## webhook未設定時

スクリプトが終了コード3で止まった場合、送信は行わず、次のとおり案内して終了する。`<target>` は実際のファイル名に置き換える。

```text
Discordへの送信設定がありません。

`~/.config/tmlhonyaku/webhook.local` にWebhook URLを1行で保存してください。

  mkdir -p ~/.config/tmlhonyaku
  echo '<Webhook URL>' > ~/.config/tmlhonyaku/webhook.local
  chmod 600 ~/.config/tmlhonyaku/webhook.local

URLはチャットに貼らず、ファイルへ直接保存してください（セッションに残るため）。

レビュー結果は `.opencode/reviews/<target>.md` に保存済みです。
設定が終わったら「設定しました」と伝えてください。送信を再実行します。
```

- `webhook.local` を自分で作成しない
- 再送はユーザーが設定完了を伝えてから実行する

## テスト

```sh
node --test .opencode/skills/review-report/scripts/discord-post.test.mjs
```

## 禁止事項

- `webhook.local` を読まない・表示しない・本文へ転記しない
- 送信失敗時にWebhook URLや秘密情報を出力しない
- レビュー対象の翻訳データを編集しない
- tml-workshop の異常・中断時はレポートを作成・保存・送信しない
