# 対応している SQL と sample 参照

> English version: [supported-sql-and-samples.md](./supported-sql-and-samples.md)

このページは `examples/oxlint-waddler-sample/` にある scenario / fixture に対応する SQL を一覧化したものです。

より広いサポート範囲や未対応項目は [supported-scope.ja.md](./supported-scope.ja.md) を参照してください。

scenario の manifest は [`../examples/oxlint-waddler-sample/src/scenario-files.ts`](../examples/oxlint-waddler-sample/src/scenario-files.ts) にあります。

## ファイルの種類

| ファイル | 説明 |
|---|---|
| `raw.ts` | 手書きの Waddler query。`lint:raw` では `missing_type_annotation` と `note: expected` / `note: actual` が出る |
| `generated.ts` | `oxlint --fix-suggestions` で生成した注釈付き query。lint / typecheck / smoke はこちらを使う |
| `fixtures/*` | invalid SQL や incorrect annotation のような回帰テスト用 |

## scenario ごとの対応 SQL

| scenario | 対応している SQL / helper | raw | generated |
|---|---|---|---|
| `basic-returning` | plain `SELECT`、`INSERT ... RETURNING`、`INSERT ... ${sql.default} ... RETURNING`、`UPDATE ... RETURNING`、`DELETE ... RETURNING` | [raw.ts](../examples/oxlint-waddler-sample/src/scenarios/basic-returning/raw.ts) | [generated.ts](../examples/oxlint-waddler-sample/src/scenarios/basic-returning/generated.ts) |
| `advanced-selects` | `LEFT JOIN`、`IS NOT NULL` 再ナローイング、`coalesce(max(...), ...)`、`count(*)`、`json_build_object`、`jsonb_build_object`、`json_agg`、`jsonb_agg`、enum array | [raw.ts](../examples/oxlint-waddler-sample/src/scenarios/advanced-selects/raw.ts) | [generated.ts](../examples/oxlint-waddler-sample/src/scenarios/advanced-selects/generated.ts) |
| `values-returning` | bulk `INSERT ... VALUES ${sql.values(...)} RETURNING`、`UPDATE ... FROM (VALUES ...) ... RETURNING` | [raw.ts](../examples/oxlint-waddler-sample/src/scenarios/values-returning/raw.ts) | [generated.ts](../examples/oxlint-waddler-sample/src/scenarios/values-returning/generated.ts) |
| `static-identifier` | `FROM ${sql.identifier({ schema, table })}` の静的テーブル埋め込み | [raw.ts](../examples/oxlint-waddler-sample/src/scenarios/static-identifier/raw.ts) | [generated.ts](../examples/oxlint-waddler-sample/src/scenarios/static-identifier/generated.ts) |
| `runtime-sensitive` | `bigint`、`numeric`、`date`、`timestamptz`、`jsonb`、`bytea` の runtime 型変換確認 | [raw.ts](../examples/oxlint-waddler-sample/src/scenarios/runtime-sensitive/raw.ts) | [generated.ts](../examples/oxlint-waddler-sample/src/scenarios/runtime-sensitive/generated.ts) |

## fixture の参照

| 用途 | 参照先 |
|---|---|
| raw query の missing annotation 回帰 | [scripts/run-oxlint.ts](../examples/oxlint-waddler-sample/scripts/run-oxlint.ts) |
| incorrect annotation の回帰 | [fixtures/incorrect-annotation.ts](../examples/oxlint-waddler-sample/fixtures/incorrect-annotation.ts) |
| suggestion 適用後の正常系確認 | [fixtures/fixed-incorrect-annotation.ts](../examples/oxlint-waddler-sample/fixtures/fixed-incorrect-annotation.ts) |
| broken SQL / DB failure path | [fixtures/invalid-query.ts](../examples/oxlint-waddler-sample/fixtures/invalid-query.ts) |

## 補足

- `invalid_type_annotation` の回帰テストは `examples/` ではなく、core の [`crates/typedler-core/tests/phase6_waddler_completion.rs`](../crates/typedler-core/tests/phase6_waddler_completion.rs) で確認しています。
- このページにある scenario / fixture が「typedler が明示的に動作を保証している SQL」です。それ以外の SQL でも動く場合はありますが、動作が保証されているとは言えません。
