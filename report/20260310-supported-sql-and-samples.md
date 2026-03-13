# Supported SQL And Sample Coverage

更新日: 2026-03-10

## 1. helper / host / frontend extraction の対応

| 項目 | 現状 |
| --- | --- |
| `sql\`...\`` | 対応 |
| wrapper target | 対応 |
| member tag (`db.sql\`...\``) | 対応 |
| helper receiver 維持 | 対応 |
| top-level const folding | 対応 |
| TS wrapper (`as const`, `satisfies`, `TSTypeAssertion`, `TSNonNullExpression`) の透過処理 | 対応 |
| `sql.values(...)` | 静的 shape のみ対応 |
| `sql.default` | 対応 |
| `sql.identifier(...)` | 静的 string / object / flat array のみ対応 |
| `postgres_js` host | contract のみ。lowering 未実装 |

補足:

- `sql.identifier(["schema", "table"])` は「スキーマ付きテーブル名」ではなく、**カンマ区切り identifier list** として扱われます。
- スキーマ付き table を埋める sample では `{ schema, table }` object form を使うのが正しいです。

## 2. 現在の sample がカバーしている query

### `basic-returning/`

- `select id, email, role ...`
- `insert ... returning id, email, role`
- `insert ... values (..., ${sql.default}) returning id, email, created_at`
- `update ... returning id, email, name, role`
- `delete ... returning id, email`

### `advanced-selects/`

- `select u.id, p.title ... left join ...`
- `select p.title ... left join ... where p.title is not null`
- `select coalesce(max(...), ...) as latest_title ...`
- `select count(*) as total, max(...) as latest ...`
- `select json_build_object(...) as payload ...`
- `select jsonb_build_object(...) as payload`
- `select coalesce(json_agg(json_build_object(...)), '[]'::json) as payload ...`
- `select coalesce(jsonb_agg(jsonb_build_object(...)), '[]'::jsonb) as payload ...`
- `select array[u.role] as roles ...`

### `values-returning/`

- `insert ... values ${sql.values(seedUsers)} returning ...`
- `update ... from (values ${sql.values(userPatches)}) ... returning ...`

### `static-identifier/`

- `from ${sql.identifier({ schema, table })}`

### `runtime-sensitive/`

- `select 1::bigint as total, 1.25::numeric as price, ...`

## 3. core test が明示的に保証している SQL case

### Phase 1 lowering

明示的に supported と固定されているもの:

- plain template query
- wrapper target
- member tag
- `sql.values(...)`
- `sql.default`
- 静的 `sql.identifier(...)`

明示的に unsupported / degrade:

- dynamic identifier
- `sql.raw`
- helper misuse / wrong arity

### Phase 2 parse / normalize

明示的に保証されているもの:

- normalized SQL 生成
- fingerprint 生成
- plain parse failure -> `unsupported_sql_syntax`
- PG18 `RETURNING WITH (OLD AS ..., NEW AS ...)` -> `parser_version_mismatch`

### Phase 3 DB-assisted analysis

明示的に保証されているもの:

- parameter types
- result column types
- provenance
- `LEFT JOIN` query の metadata
- `INSERT ... RETURNING`
- JSON result type
- enum array result type
- timeout / metadata unavailable path

### Phase 5 semantic refinement

明示的に保証されているもの:

- `LEFT JOIN` による nullable 化
- `WHERE p.title IS NOT NULL` による再ナローイング
- `COALESCE(max(...), ...)`
- `count(*)`
- `jsonb_build_object(...)`
- `coalesce(jsonb_agg(...), '[]'::jsonb)`
- `array[u.role]`
- `INSERT ... RETURNING` の type/cardinality

### Phase 6 completion

明示的に保証されているもの:

- missing annotation -> insertion
- incorrect annotation -> replacement
- invalid annotation -> replacement
- duplicate output names -> no-fix degrade

## 4. SQL case ごとの現状整理

| ケース | 現状 | 根拠 |
| --- | --- | --- |
| 普通の `SELECT` | 対応 | sample / phase2 / phase3 |
| `INSERT ... RETURNING` | 対応 | sample / phase3 / phase5 |
| `UPDATE ... RETURNING` | 対応 | sample |
| `DELETE ... RETURNING` | 対応 | sample |
| bulk `INSERT` with `sql.values(...)` | 対応 | sample / phase1 |
| bulk `UPDATE` with `sql.values(...)` | 対応。ただし DB 側で type を決められる query shape が必要 | sample |
| 静的 table embed with `sql.identifier(...)` | 対応 | sample / phase1 |
| `sql.default` | 対応 | sample / phase1 |
| `LEFT JOIN` | semantic nullability まで明示対応 | phase3 / phase5 |
| `RIGHT JOIN` / `FULL JOIN` | semantic code 上は nullable source label 処理あり | `semantic.rs` |
| `INNER JOIN` | 基本 query としては parse/describe 可能と考えられるが、専用 regression は薄い | code / no dedicated test |
| `count(*)` | cardinality / non-null 補正あり | phase5 |
| `COALESCE` | 補正あり | phase5 |
| `json_build_object` / `jsonb_build_object` | 補正あり | phase3 / phase5 |
| `json_agg` / `jsonb_agg` | 補正あり | phase5 |
| enum array | 補正あり | phase3 / phase5 |
| runtime-sensitive scalar projection (`bigint` / `numeric` / `date` / `timestamptz`) | 対応 | sample / phase3 |

## 5. support の読み方

このプロジェクトの「supported」は 3 段階で読む必要があります。

1. lowering できる
   - host/helper semantics に照らして SQL text を作れる
2. parse / DB analysis まで通る
   - PostgreSQL 17 baseline と DB describe で metadata が取れる
3. semantic refinement まで意図した精度がある
   - nullability や JSON shape まで補正できる

ある query が supported でも、必ずしも 3 段階すべてで強い保証があるとは限りません。

特に、sample や phase test がある query は強く保証され、専用 test がない query は「一般的には通る可能性が高いが、挙動の contract までは固定していない」と読むべきです。
