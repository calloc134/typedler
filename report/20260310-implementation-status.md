# Implementation Status: Waddler SQL Linter

更新日: 2026-03-10

## 結論

現状は、**「Waddler の一部サブセットを対象に、oxlint 上で SQL 静的解析と row type annotation 提案を行うリンター」**としては、縦方向の実装が成立しています。

ただし、**「Waddler 全般を sound に扱う完成品」ではありません。**

より正確には次の評価です。

- できていること
  - `oxlint` plugin が `waddler` の tag / wrapper / member-tag を抽出できる
  - JS/TS 側は extraction と report に留まり、意味解析は Rust core が担当している
  - lowering -> parse/normalize -> DB-assisted analysis -> semantic refinement -> diagnostics の pipeline が end-to-end で接続されている
  - host syntax と runtime type projection が `runtimeProfile` で分離されている
  - `missing_type_annotation` / `incorrect_type_annotation` / `invalid_type_annotation` の診断と置換提案が動く
  - sample package で、実 query・型生成・型検査・DB 実行まで通る

- まだ完成と言い切れない理由
  - host は実質 `waddler` 専用で、`postgres_js` は contract にあるだけで lowering 未実装
  - helper は `sql.values(...)`, `sql.default`, 静的 `sql.identifier(...)` に限定される
  - `sql.raw`, `sql.append`, `sql.unsafe`, 任意 nested fragment, 任意の動的 query building は out of scope
  - annotation validation は inline object literal を中心にした comparable subset に限定される
  - `offline_catalog` はまだ実 metadata source を持たず、明示的に `db_metadata_unavailable` へ落とす
  - SQL 全般に対する semantic refinement は限定的で、ケースごとの保証範囲がある

## 現時点で成立している最小完成面

次の user story は、現実装で成立しています。

1. TypeScript で Waddler の `sql\`...\`` を書く
2. oxlint rule が query candidate を抽出する
3. Rust core が PostgreSQL 17 baseline で parse と DB describe を行う
4. result column から row type を推論する
5. annotation が欠けていれば `sql<{...}>` を提案する
6. annotation が違えば置換を提案する
7. generated annotation 付き query を TypeScript 側で使える

補足:

- current sample (`waddler` + `postgres.js`) では `bigserial` / `int8` / `numeric` を `string`、`date` / `timestamp` / `timestamptz` を `Date` として扱う

この縦 slice は以下で裏付けられています。

- `packages/typedler/test/*.test.ts`
  - frontend extraction / bridge / report の単体テスト
- `crates/typedler-core/tests/phase*.rs`
  - core の phase 別契約テスト
- `pnpm --dir examples/oxlint-waddler-sample check:e2e`
  - raw failure / invalid failure / incorrect failure / fix / generated pass / typecheck / smoke

## 現在の sample coverage

sample は `examples/oxlint-waddler-sample/src/scenarios/` に整理されました。

| ディレクトリ | 目的 | 代表 query |
| --- | --- | --- |
| `basic-returning/` | 基本系 DML | `select`, `insert ... returning`, `insert ... ${sql.default} ... returning`, `update ... returning`, `delete ... returning` |
| `advanced-selects/` | SELECT 系の refinement | `LEFT JOIN`, `IS NOT NULL` 再ナローイング, `coalesce`, `count(*)`, `json_build_object`, `jsonb_build_object`, `json_agg`, `jsonb_agg`, enum array |
| `values-returning/` | `sql.values(...)` の bulk 系 | bulk `insert ... returning`, `update ... from (values ...) ... returning` |
| `static-identifier/` | 静的 identifier 埋め込み | `from ${sql.identifier({ schema, table })}` |
| `runtime-sensitive/` | `postgres.js` の runtime-sensitive projection 検証 | `bigint`, `numeric`, `date`, `timestamptz`, `jsonb`, `bytea` |

これに加えて fixture として以下があります。

- `fixtures/invalid-query.ts`
  - DB describe failure path
- `fixtures/incorrect-annotation.ts`
  - incorrect annotation path
- `fixtures/fixed-incorrect-annotation.ts`
  - suggestion 適用後の正常系

## どこまでを「完成」と呼ぶべきか

### 「はい」と言える範囲

以下の限定された定義なら「完成している」と言えます。

- Waddler-first
- TypeScript source 上の oxlint rule
- thin frontend + Rust core
- PG17 baseline
- DB-connected metadata analysis
- supported helper subset のみ
- annotation insertion / replacement まで含む

### 「まだ」と言うべき範囲

以下の定義では、まだ未完成です。

- Waddler helper 全般を扱う汎用 lint
- DB 非依存でも高精度に推論できる lint
- postgres.js や他 client への横展開まで含めた製品
- SQL の広い構文面を網羅した semantic analyzer
- 任意の TypeScript 型注釈形状を sound に検証できる annotation validator

## 実務上の判断

現状は、**PoC を超えているが、製品としての hardening はまだ必要**という段階です。

- editor で動く形
  - ある
- 実 query を lint して fix できる形
  - ある
- アーキテクチャ境界が保たれているか
  - はい
- host / syntax / annotation の対応範囲が明文化されているか
  - ある程度されている
- unsupported を silent skip しないか
  - しない
- 今後の adapter 拡張に耐えるか
  - かなり意識されているが、まだ未検証
