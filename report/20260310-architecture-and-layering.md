# Architecture And Layering

更新日: 2026-03-10

## 1. フロントとコアは分離しているか

結論として、**かなり明確に分離されています。**

### フロント (`packages/typedler`)

責務は次に限定されています。

- `TaggedTemplateExpression` の収集
- tag / wrapper のターゲット判定
- top-level const の浅い folding
- source span と type argument span の収集
- Rust に渡す request の構築
- Rust response の diagnostic / suggestion を oxlint 形式に変換

フロントがやっていないこと:

- SQL parse / normalize
- PostgreSQL 型解決
- result nullability 推論
- `RETURNING` や `JOIN` の意味解析
- annotation 正否判定の本体

### bridge (`packages/typedler/src/bridge.ts`, `crates/typedler-napi`)

責務は JSON 受け渡しだけです。

- JS 側
  - addon path を解決して N-API module を load する
- Rust 側
  - `analyzeRequestJson` を 1 関数 expose する

bridge 自体は SQL knowledge を持ちません。

### コア (`crates/typedler-core`)

SQL の意味論と診断完成は Rust core 側です。

## 2. コアは何層に分離しているか

実務上は **契約層 + 6 実行層** と見るのが最も分かりやすいです。

| 層 | 主なファイル | 役割 |
| --- | --- | --- |
| 契約層 | `api.rs`, `extraction.rs`, `source.rs`, `ir.rs`, `diagnostics.rs` | JSON contract, spans, frontend expression model, IR, diagnostics |
| 1. Lowering | `lowering.rs` | host-aware / helper-aware に query を lowered SQL と source map に変換 |
| 2. Parse / Normalize | `parse.rs` | PG17 baseline parse, normalized SQL, fingerprint |
| 3. DB-assisted analysis | `db_analysis.rs` | parameter types, result columns, provenance, schema fingerprint, runtime projection |
| 4. Semantic refinement | `semantic.rs` | parse tree を見て nullability / TS type / cardinality を補正 |
| 5. Type emission / annotation validation | `type_emit.rs` | inferred row type 整形、existing annotation 比較 |
| 6. Completion / diagnostics | `lowering.rs`, `diagnostics.rs`, `api.rs` | phase 結果を合成し最終 diagnostic と suggestion を返す |

## 3. 各層が何を、どうやって行うか

### 契約層

仕組み:

- serde / schemars で serializable schema を定義
- `AnalyzeRequest` / `AnalyzeResponse` に protocol version を持たせる
- `QueryCandidate`, `TemplateLiteral`, `TypeAnnotationSite` などを narrow に固定する
- `host` と `runtimeProfile` を分離して持つ

重要性:

- JS 側が太らないように境界を narrow に保つ
- future host を追加しても bridge を作り直さなくて済む

### Lowering 層

仕組み:

- frontend から来た template literal と interpolation を走査
- Waddler helper semantics に沿って IR fragment と SQL text を作る
- positional params と source map を同時に生成する

今の ownership:

- host semantics はここにある
- JS 側に helper semantics を逃がしていない

### Parse / Normalize 層

仕組み:

- lowered SQL を `pg_query` ベースで parse
- normalized SQL と fingerprint を生成
- parse 失敗を `unsupported_sql_syntax` と `parser_version_mismatch` に分ける

基準:

- PostgreSQL 17

### DB-assisted analysis 層

仕組み:

- PostgreSQL に prepare / describe 相当の metadata 取得を行う
- `ParameterDescription` / `RowDescription` 系の情報から parameter / result metadata を構築する
- logical PG type を runtime profile に応じて `ts_type` へ投影する
- provenance と schema fingerprint を返す

制約:

- read-only 前提
- `search_path` を固定的に扱う
- DB に失敗したら explicit diagnostic を返す

### Semantic refinement 層

仕組み:

- parse tree を直接見て result metadata を補正する
- DB describe だけでは得られない nullability / aggregate / JSON shape / cardinality を埋める

明示的にやっている代表例:

- `LEFT JOIN` / `RIGHT JOIN` / `FULL JOIN`
- `WHERE col IS NOT NULL`
- `COALESCE`
- `count`
- `json_build_object` / `jsonb_build_object`
- `json_agg` / `jsonb_agg`
- enum array
- `INSERT/UPDATE/DELETE ... RETURNING`

### Type emission / annotation validation 層

仕組み:

- `ResultColumnMetadata.ts_type` と nullability から row object type を作る
- existing annotation payload と inferred annotation を比較する
- insertion / replacement suggestion の span と replacement text を返す

制約:

- comparable subset のみ sound に扱う
- `Date`, `Record`, `Uint8Array` 以外の named reference や複雑な型構文は unsupported/invalid 側に送る

## 4. 全体フロー

1. oxlint rule が対象 query site を集める
2. frontend が request payload を作る
3. N-API bridge が Rust core に JSON を渡す
4. core が candidate ごとに lowering -> parse -> DB analysis -> semantic -> diagnostics を行う
5. frontend が Rust diagnostics を oxlint report / fix suggestion に変換する

## 5. なぜこの分離が重要か

この構造の利点は次の通りです。

- oxlint 側に SQL semantics が漏れない
- future host を adapter 追加で増やせる
- diagnostics と source mapping を Rust core 起点で一貫させられる
- DB-connected analysis を JS runtime 事情から切り離せる

逆に、この分離を崩すと次の問題が起きます。

- JS plugin が Waddler 専用ロジックで肥大化する
- postgres.js 追加時に shared IR が壊れる
- source span と fix span の整合が崩れる
- unsupported を silent skip しやすくなる
