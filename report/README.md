# typedler 内部レポート

このディレクトリはメンテナーおよび開発者向けの詳細レポートをまとめています。利用者向けのドキュメントは `docs/` を参照してください。

更新日: 2026-03-13

## ドキュメント一覧

### 現行仕様・実装状況

| ファイル | 内容 |
|---|---|
| [current-project-spec-20260310.md](./current-project-spec-20260310.md) | プロジェクト全体仕様の要約版。新規開発者が全体を短時間で把握するための基準文書 |
| [20260310-implementation-status.md](./20260310-implementation-status.md) | Waddler SQL 静的解析リンターとしての現在の完成度と残課題の評価 |

### アーキテクチャ・設計

| ファイル | 内容 |
|---|---|
| [20260310-architecture-and-layering.md](./20260310-architecture-and-layering.md) | frontend / bridge / core の責務分離と core 内部の層構造。各層の実装ファイルと役割の詳細 |
| [20260310-maintainer-notes-and-extensibility.md](./20260310-maintainer-notes-and-extensibility.md) | 開発時に壊しやすい境界の注意点と、postgres.js などへの将来拡張余地の評価 |
| [20260313-env-loading-strategy.md](./20260313-env-loading-strategy.md) | `.env` 自動読込をどの層に置くべきか、rule config や Rust 側へ広げなかった理由、今後の `DATABASE_URL` / `pg_service.conf` 検討余地 |

### サポート範囲・未対応事項

| ファイル | 内容 |
|---|---|
| [20260310-supported-sql-and-samples.md](./20260310-supported-sql-and-samples.md) | 現在対応している SQL / helper / sample coverage。phase test で保証している case の一覧 |
| [20260310-unsupported-and-open-gaps.md](./20260310-unsupported-and-open-gaps.md) | 未対応クエリ、degrade path、今後埋めるべき空白の整理 |

### 型投影・ランタイム分析

| ファイル | 内容 |
|---|---|
| [20260311-suggest.md](./20260311-suggest.md) | PostgreSQL 型と TypeScript 型のランタイム乖離分析。`int8`/`numeric`/`date`/`timestamp` の修正優先度と「推論コア」「runtime 投影」分離の設計考察 |

### npm 配布・publish 状況

| ファイル | 内容 |
|---|---|
| [20260311-npm-publish-status.md](./20260311-npm-publish-status.md) | `typedler` / `typedler-native` / `typedler-native-*` の publish 準備状態と未確認事項 |

### 関連 OSS との比較

| ファイル | 内容 |
|---|---|
| [20260310-related-oss-comparison.md](./20260310-related-oss-comparison.md) | SafeQL / sqlc / SQLx / Waddler などとの比較と、このプロジェクトが採った設計判断の根拠 |

## 参照の優先順位

新規開発者には次の順で読むことを推奨します。

1. `current-project-spec-20260310.md` — 全体像の把握
2. `20260310-architecture-and-layering.md` — 層構造の詳細
3. `20260310-implementation-status.md` — 何が完成していて何が残っているか
4. `20260310-maintainer-notes-and-extensibility.md` — 変更時の注意点

## 補足

- `old-report/` は過去の意思決定ログです。現行実装の source of truth はコードとテストです。
- 利用者向けドキュメントは `docs/` にあります。
