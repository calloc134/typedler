# SQL Typecheck Agent Template

このテンプレートは、以下のようなプロジェクト向けに **Codex CLI** と **OpenCode** を少数精鋭の拡張だけで使い始めるための土台です。

- Rust 製の SQL 解析・型推論コア
- oxlint / Oxc 向けの JavaScript / TypeScript フロントエンド
- PostgreSQL 17 を使う DB-assisted analysis
- waddler 先行、postgres.js 後続の adapter 戦略

## 何を入れているか

- `AGENTS.md`
  - Codex / OpenCode に共通で読ませるリポジトリ運用ルール
- `.agents/skills/`
  - Codex / OpenCode の両方で見つけやすい共有 skill 置き場
- `.codex/config.toml`
  - Codex CLI 向けの最小構成
- `.opencode/opencode.jsonc`
  - OpenCode 向けの最小構成
- `.opencode/plugins/repo-guardrails.js`
  - OpenCode のローカル plugin。秘密情報読取りと破壊的コマンドを最小限だけガード
- `infra/docker-compose.pg17.yml`
  - PostgreSQL 17 のローカル describe / integration test 用
- `docs/`
  - 技術スタックと、なぜこの構成にしたかの分析メモ

## ねらい

このテンプレートは「何でも入れる」構成ではありません。

- skill は **3 個だけ**
- MCP は **1 個だけ**
- OpenCode plugin は **1 個だけ**

に絞っています。理由は、拡張を増やしすぎると agent に渡る discoverable context と tool surface が増え、かえって迷走しやすくなるからです。

## 導入順

### 1. Codex CLI

1. リポジトリ直下にこのテンプレートの `AGENTS.md`, `.agents/skills/`, `.codex/config.toml` を置く
2. trusted project として扱う
3. 必要なら `codex mcp add context7 -- npx -y @upstash/context7-mcp` でもよい
4. 起動後、必要に応じて `$implementation-strategy`, `$db-analysis-lab`, `$code-change-verification` を使う

### 2. OpenCode

1. リポジトリ直下に `AGENTS.md`, `.agents/skills/`, `.opencode/` を置く
2. `opencode` 起動時に `.opencode/plugins/repo-guardrails.js` は自動ロードされる
3. `context7` MCP は `opencode.jsonc` の設定を使う

## ローカル PostgreSQL 17

```bash
bash .agents/skills/db-analysis-lab/scripts/start_pg17.sh
```

停止:

```bash
bash .agents/skills/db-analysis-lab/scripts/stop_pg17.sh
```

接続情報は次です。

- host: `127.0.0.1`
- port: `55432`
- user: `sql_lint`
- password: `sql_lint`
- db: `sql_lint`

## skill の使い分け

- `$implementation-strategy`
  - 層分離、IR、adapter、unsupported 診断、N-API 境界を崩したくない作業の前
- `$db-analysis-lab`
  - parse / normalize / DB describe / provenance / nullability refinement / local PG を触る時
- `$code-change-verification`
  - コードを変えた後の最終検証

## 推奨しなかったもの

- GitHub MCP
  - 便利だが tool surface が大きく、token 消費も重くなりやすい
- Browser / Playwright MCP
  - 今回のコア実装には必須ではない
- 多数の sub-agent / mode / plugin
  - 先に増やすと運用が不安定になりやすい
- wasm bridge の先行採用
  - 初期段階は N-API のほうが実装とデバッグの負担が小さい

## 参考ファイル

- `docs/agent-stack-analysis.md`
- `docs/customization-rationale.md`
