# サポート範囲

> English version: [supported-scope.md](./supported-scope.md)

typedler が対応しているパターンと、対応していないパターンをまとめています。

## 対応しているもの

### host / helper

| パターン | 状態 |
|---|---|
| `waddler` host | 対応 |
| plain `sql\`...\`` | 対応 |
| wrapper target（`db.query(sql\`...\`)` など） | 対応 |
| member tag（`db.sql\`...\`` など） | 対応 |
| `sql.values(...)` | 静的 shape のみ対応 |
| `sql.default` | 対応 |
| 静的 `sql.identifier(...)` | 対応 |

### SQL / 診断

| パターン | 状態 |
|---|---|
| PostgreSQL 17 baseline での parse | 対応 |
| `SELECT` | 対応 |
| `INSERT / UPDATE / DELETE ... RETURNING` | 対応 |
| 型注釈なし | 正しい型への insertion suggestion を出す |
| 型注釈が間違っている | 正しい型への replacement suggestion を出す |
| 型注釈の構文が無効 | replacement suggestion と理由を出す |
| `LEFT JOIN` による nullable 化 | 対応（semantic refinement あり） |
| `COALESCE`、`count`、JSON object/agg 系 | 対応（semantic refinement あり） |

---

## 対応していないもの（明示診断）

次のパターンは silent skip しません。代わりに診断として報告されます。

| パターン | 出る診断 |
|---|---|
| `postgres_js` lowering | `unsupported_helper_pattern` |
| `sql.raw` | `unsupported_helper_pattern` |
| `sql.append` | `unsupported_helper_pattern` |
| `sql.unsafe` | `unsupported_helper_pattern` |
| 任意の nested fragment | `unsupported_helper_pattern` |
| 任意の runtime identifier | `unsupported_helper_pattern` |
| 動的な `sql.values(...)` shape | `dynamic_shape_not_enumerable` |
| 動的な `sql.identifier(...)` shape | `dynamic_shape_not_enumerable` |
| 任意の条件分岐ベースのクエリ組み立て | `unsupported_helper_pattern` |

---

## 診断の種類

typedler が出す診断カテゴリの一覧です。

| カテゴリ | 意味 |
|---|---|
| `missing_type_annotation` | `sql<{...}>` の型注釈がない |
| `incorrect_type_annotation` | 型注釈が推論型と一致しない |
| `invalid_type_annotation` | 型注釈の構文が比較できない形式 |
| `unsupported_helper_pattern` | サポート外の helper パターン |
| `dynamic_shape_not_enumerable` | 動的 shape で静的解析できない |
| `unsupported_sql_syntax` | parse できない SQL 構文 |
| `parser_version_mismatch` | PostgreSQL 17 より新しい構文 |
| `db_metadata_unavailable` | DB に接続できない / metadata が取れない |
| `analysis_timeout` | 解析がタイムアウト |
| `analysis_precision_degraded` | 精度が下がった状態での解析 |

---

## PostgreSQL バージョンについて

- parser の基準は PostgreSQL 17 です
- PostgreSQL 18 固有の構文は `parser_version_mismatch` として報告されます

## `offline_catalog` について

`dbMode: "offline_catalog"` は option として指定できますが、現時点では実 metadata source が未実装です。指定すると `db_metadata_unavailable` が出ます。

## 型注釈の比較範囲について

typedler が検証できる型注釈には制限があります。

- top-level の inline object literal を対象にしています
- `Date`、`Record<...>`、`Uint8Array` は builtin reference として比較できます
- named reference（既存の型エイリアスや interface）や intersection type などは sound に比較できないため `invalid_type_annotation` になります

`int8` / `bigserial` / `numeric` は `postgres_js_default` profile では `string`、`date` / `timestamp` / `timestamptz` は `Date` として推論されます。

sample で確認できる SQL とそのソース参照は [supported-sql-and-samples.ja.md](./supported-sql-and-samples.ja.md) にあります。
