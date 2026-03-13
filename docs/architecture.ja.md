# アーキテクチャ

> English version: [architecture.md](./architecture.md)

## 概要

typedler は `oxlint` 側を薄く保ち、SQL の本体解析を Rust core に集約する設計です。

## 役割分担

| 層 | 配置 | 役割 |
|---|---|---|
| Frontend | `packages/typedler` | SQL candidate の抽出、設定解釈、span 収集、request 組み立て、診断の report 変換 |
| Native Loader | `packages/typedler-native`、`packages/typedler/src/bridge.ts`、`crates/typedler-napi` | N-API addon を解決し、JSON を Rust core に受け渡す |
| Core | `crates/typedler-core` | lowering、parse/normalize、DB-assisted analysis、runtime 型変換、semantic refinement、diagnostics |

## Frontend の担当範囲

担当すること:

- `TaggedTemplateExpression`（`sql\`...\``）の収集
- `dbMode` / `targets` / `bridge` の設定解釈
- target ごとの `runtimeProfile` 解釈
- top-level const の浅い folding
- type argument span と既存 annotation 情報の収集
- Rust response の suggestion を oxlint fix に変換

担当しないこと:

- SQL parse
- PostgreSQL 型解決
- nullability 推論
- host ごとの SQL semantics 本体
- unsupported の silent skip（黙って通すことはしない）

## 解析の流れ

1. frontend がクエリ候補を抽出する
2. Rust 側で helper-aware な lowering を行う
3. PostgreSQL 17 baseline で parse / normalize する
4. DB metadata から PostgreSQL の論理型を解決し、runtime profile に応じて TypeScript 型へ変換する
5. semantic refinement で nullability や JSON shape を補正する
6. missing / incorrect / invalid annotation を診断し suggestion を返す

## 設計上のポイント

- JavaScript 側に SQL semantics を持ち込まない
- bridge payload は narrow で versioned に保つ
- `host`（SQL クライアントの種類）と runtime 型変換は別軸で扱う
- unsupported は explicit diagnostic に落とす（silent skip しない）
- source mapping を lowering から diagnostic まで安定させる

拡張性の詳細と制約は [supported-scope.ja.md](./supported-scope.ja.md) にあります。内部アーキテクチャの詳細は `report/` を参照してください。
