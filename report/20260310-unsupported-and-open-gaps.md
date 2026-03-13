# Unsupported SQL And Open Gaps

更新日: 2026-03-10

## 1. helper / host の未対応

明示的に out of scope になっているもの:

- `postgres_js` lowering
- `sql.raw`
- `sql.append`
- `sql.unsafe`
- arbitrary nested fragment
- arbitrary runtime identifier
- arbitrary conditional query building
- dynamic `sql.values(...)` shape
- dynamic `sql.identifier(...)` shape

この repo の良い点は、これらを silent skip せず **explicit diagnostic** にしていることです。

## 2. SQL 構文面の未保証領域

### `CASE`

- parser 自体は PostgreSQL 側で通る可能性が高い
- しかし `semantic.rs` に `CaseExpr` 専用推論はありません
- したがって、TS type / nullability をどこまで意図通り refine できるかは未保証です

### `WITH` / CTE

- parser は扱えるはずです
- しかし phase test に CTE 専用の保証がありません
- CTE 越しの provenance / nullability / cardinality の扱いは、明示 contract としてまだ弱いです

### `INNER JOIN`

- 通常の SQL として parse / describe は可能と考えられます
- ただし dedicated regression は `LEFT JOIN` 系ほど厚くありません
- つまり「使える可能性は高い」が、「精度を保証している中心ケース」とまでは言いにくいです

### `LEFT JOIN`

- これは未対応ではありません
- むしろ explicit support が最も明確な join 系です
- nullable 化と `IS NOT NULL` 再ナローイングまで phase5 test があります

### `USING` / `NATURAL JOIN` / 複雑 join chain

- report / tests 上で明示 support は見当たりません
- parse / DB describe に依存して通る場合はあり得るが、semantic refinement の contract は未固定です

### set operation (`UNION`, `INTERSECT`, `EXCEPT`)

- parser node 自体は存在します
- しかし semantic refinement 側で set-operation 専用処理は見当たりません
- cardinality / duplicate name / nullability の扱いは未保証です

### 任意 subquery / range function / range subselect

- parser node は扱えます
- `semantic.rs` では source label 収集の文脈で `RangeSubselect` / `RangeFunction` に触れています
- ただし、それ以上の精密保証はまだ薄いです

## 3. parser baseline 起因の gap

現在の基準は PostgreSQL 17 です。

明示的に扱っている gap:

- PG18 `RETURNING WITH (OLD AS ..., NEW AS ...)`
  - `parser_version_mismatch`

この方針は正しいですが、今後 PG18+ の構文を増やす場合は次のいずれかに振り分ける必要があります。

- PG17 でも valid なら support を増やす
- parser library 未追随なら `parser_version_mismatch`
- 一般の壊れた SQL なら `unsupported_sql_syntax`

## 4. DB mode / metadata 面の gap

### `offline_catalog`

- 現在は「metadata unavailable を明示的に返す placeholder」に近い状態です
- 真の offline snapshot / cache 読み出しはまだありません

### DB 接続失敗時

- success を偽装せず `db_metadata_unavailable` / `analysis_timeout` に落とす
- これは設計として正しい
- ただし product としては retry / cache / fallback が今後の課題です

### duplicate output names

- annotation suggestion は出しません
- `analysis_precision_degraded` 側へ落とします
- fix safety を優先した設計ですが、UX としては改善余地があります

## 5. TypeScript annotation validation の gap

比較可能なのは narrow subset です。

主な制限:

- top-level inline object literal 前提
- comparable object / union / array / literal / keyword / 一部 builtin reference のみ
- named reference, intersection, tuple, conditional type, mapped type などは invalid 側

この制限により、annotation enforcement は soundness を守っていますが、SafeQL 的な「すでにある型を柔軟に直す」体験にはまだ寄っていません。

## 6. 実務上の優先度

優先順位をつけるなら次の順です。

1. `offline_catalog` の実体化
2. join / subquery / CTE / set operation の regression 整備
3. annotation comparable subset の拡張
4. postgres.js adapter
5. cache / schema fingerprint を使った CI 向け高速化
