---
name: Review Tool
description: PRレビュー用のbase/head/original/changes入力をreview-toolで準備する
---

# Review Tool

`ExternalLocalizer/TMLHonyaku` の PR レビュー入力を準備する CLI。翻訳レビュー統括のみが使う。

## コマンド

```sh
nix run .#review-tool -- prepare <pr番号>
nix run .#review-tool -- download <pr番号> <Mod名>
```

### prepare

PR の変更された全 Mod について、入力を一括準備する。

生成先: `.opencode/reviews/tmp/pr-<num>/`

```text
tmlhonyaku/
├── base/                         # PR base のスナップショット
└── head/                         # PR head のスナップショット
original/
├── base/<Mod>/en-US.json         # base 版の原文
└── head/<Mod>/en-US.json         # head 版の原文
changes/
└── <Mod>.json                    # 構造化された変更エントリ一覧
```

- `changes/<Mod>.json` には `modified` / `added` / `removed` のキー、base/headの訳文、base/headの原文、行番号が入る
- `Terraria/` は原文照合対象外のため `original` を準備しない
- `TranslatedMods.csv` は `tmlhonyaku/head/TranslatedMods.csv` を参照する
- 失敗時はフォールバックせずエラーとして中断する
- `--refresh` を付けると既存の base/head worktree を作り直す

### download

変更された Mod 以外の原文が追加で必要な場合に、指定 Mod の原文を base/head 両方について取得する。

```sh
nix run .#review-tool -- download 265 CalamityMod
```

- PR head/base の `TranslatedMods.csv` から `steam_id` / `version` を取得する
- 出力先: `.opencode/reviews/tmp/pr-<num>/original/{base,head}/<Mod>/en-US.json`
- 同じ version なら1回だけ取得して両方に配置する
- 失敗時はフォールバックせずエラーとして中断する
