# typedler 現行仕様レポート

更新日: 2026-03-10

詳細は `report/README.md` のインデックスから辿ってください。

## 1. この文書の目的

この文書は、現時点の実装を基準にしたプロジェクト全体仕様です。

- 目的は、新しく参入する開発者が「何がどこにあり、何が実装済みで、どこを触るときに何を壊しやすいか」を短時間で掴めるようにすることです。
- `old-report/` は過去の意思決定ログとして参照価値がありますが、現行挙動の source of truth はコードとテストです。
- したがって本書は、主に `packages/typedler`、`crates/typedler-core`、`crates/typedler-napi`、および phase tests を基準に整理しています。

## 2. プロジェクトの一言要約

このリポジトリは、**oxlint の JS plugin をフロントとして、Rust core で PostgreSQL 向け SQL 解析を行う**構成です。

- フロントは SQL 候補の抽出、設定解釈、span 収集、Rust 呼び出し、診断表示だけを担当します。
- コアは helper-aware lowering、PG17 ベース parse/normalize、DB-assisted analysis、semantic refinement、型注釈提案を担当します。
- 現在の主対象ホストは **waddler** です。
- `postgres_js` は contract 上の host kind として存在しますが、lowering は未実装で explicit diagnostic に落とします。

## 3. コアとフロントは分離しているか

分離しています。かなり明確です。

### 3.1 フロント

配置:

- `packages/typedler`

責務:

- oxlint rule として `TaggedTemplateExpression` を拾う
- 設定 (`dbMode`, `targets`, `bridge`) を解釈する
- target ごとの `runtimeProfile` を解釈する
- top-level const の浅い folding を行い、frontend request payload を組み立てる
- Rust bridge を呼ぶ
- Rust response の diagnostics / suggestions を oxlint の `report` / `fix` に変換する

フロントが**やらないこと**:

- SQL 意味解析
- PostgreSQL 型解決
- nullability 推論
- annotation 正否判定のロジック本体
- unsupported を黙って握りつぶすこと

### 3.2 ブリッジ

配置:

- `packages/typedler/src/bridge.ts`
- `packages/typedler-native`
- `crates/typedler-napi`

責務:

- JS request JSON を Rust に渡す
- Rust response JSON を JS に返す

現行仕様:

- **N-API 専用**
- plugin source は TypeScript (`src/*.ts`)
- 通常経路では `typedler-native` package を import して native addon を解決する
- `addonPath` はローカルデバッグ用 override
- 旧 process bridge fallback は削除済み

### 3.3 コア

配置:

- `crates/typedler-core`

責務:

- request validation
- lowering
- parse / normalize
- DB-assisted analysis
- semantic refinement
- type emission / diagnostics

## 4. 現在の全体フロー

1. oxlint rule が対象 tag / wrapper を検出する
2. frontend が template, interpolation, source span, 既存型注釈情報を request に詰める
3. N-API bridge が request JSON を Rust core に渡す
4. Rust core が candidate ごとに以下を実行する
   - validation
   - host lowering
   - parse / normalize
   - DB-assisted analysis
   - semantic refinement
   - diagnostics / suggestion 生成
5. frontend が Rust diagnostics を oxlint diagnostics として表示する

## 5. コアは何層に分離しているか

実行上は、**6 層 + 契約層** と捉えるのが一番分かりやすいです。

### 5.0 契約層

主なファイル:

- `crates/typedler-core/src/api.rs`
- `crates/typedler-core/src/extraction.rs`
- `crates/typedler-core/src/source.rs`
- `crates/typedler-core/src/ir.rs`
- `crates/typedler-core/src/diagnostics.rs`

役割:

- request / response schema
- source span と text range
- frontend expression model
- lowering IR
- diagnostic category / severity

ポイント:

- JS と Rust の契約は JSON serializable で narrow
- `protocol_version = 2`
- `host` と `runtimeProfile` は別軸で扱う
- source mapping と annotation payload の整合はここで検証される

### 5.1 Lowering 層

主なファイル:

- `crates/typedler-core/src/lowering.rs`

役割:

- host-aware / helper-aware に template を SQL IR に落とす
- positional params, identifier fragments, values matrix, default token, source map を生成する

現行対応:

- `waddler`

現行で explicit supported:

- `sql\`...\``
- wrapper target
- member tag
- `sql.values(...)`
- `sql.default`
- 静的に列挙可能な `sql.identifier(...)`

現行で explicit unsupported:

- `postgres_js`
- `sql.raw`
- `sql.append`
- `sql.unsafe`
- 動的 identifier
- 動的 object/values shape
- nested fragment
- 一般の条件分岐ベース SQL 組み立て

### 5.2 Parse / Normalize 層

主なファイル:

- `crates/typedler-core/src/parse.rs`

役割:

- lowered SQL の parse
- normalize
- fingerprint 生成
- parser failure の分類

基準:

- **PostgreSQL 17**

重要な degrade:

- PG18 固有構文は `parser_version_mismatch`
- 一般 parse failure は `unsupported_sql_syntax`

### 5.3 DB-assisted Analysis 層

主なファイル:

- `crates/typedler-core/src/db_analysis.rs`

役割:

- prepared statement metadata を使って parameter types / result column types / provenance を集める
- PostgreSQL の論理型を runtime profile に応じた TS 型へ投影する
- schema fingerprint を計算する
- describe 結果を query 単位で cache する

現行特性:

- `live_db` / `shadow_db` を想定
- `offline_catalog` は明示的に `db_metadata_unavailable`
- DB access は read-only 前提
- `search_path` は固定的に扱う

重要な制約:

- `RowDescription` だけでは nullability を確定しない
- provenance lookup が欠けると `precision_degraded`
- DB 接続や prepare が失敗すると explicit diagnostic を返す

### 5.4 Semantic Refinement 層

主なファイル:

- `crates/typedler-core/src/semantic.rs`

役割:

- parse tree を見て nullability と TS type を追加補正する
- cardinality を補正する

現行で扱う代表例:

- `LEFT JOIN` による nullable 化
- `WHERE rhs.col IS NOT NULL` による再ナローイング
- `COALESCE(...)`
- `count(...)`
- `json_build_object`, `jsonb_build_object`
- `json_agg`, `jsonb_agg`
- array literal / enum array
- `INSERT/UPDATE/DELETE ... RETURNING`

### 5.5 Type Emission / Annotation Validation 層

主なファイル:

- `crates/typedler-core/src/type_emit.rs`

役割:

- `ResultColumnMetadata[]` から row type を整形する
- 既存 annotation と inferred annotation を比較する
- `sql<{...}>\`...\`` 用の insertion / replacement を作る

現行の validation subset:

- top-level は inline object type literal 前提
- comparable な object / union / array / literal / keyword / 一部 builtin reference (`Date`, `Record`, `Uint8Array`) のみ
- named reference や intersection などは sound に比較できないので invalid 扱い

### 5.6 Diagnostic Completion 層

主なファイル:

- `crates/typedler-core/src/lowering.rs`
- `crates/typedler-core/src/diagnostics.rs`

役割:

- lowering / parse / DB / semantic の結果をまとめて diagnostics を完成させる
- Waddler 向け annotation diagnostic を追加する

現行で出る代表 category:

- `unsupported_helper_pattern`
- `dynamic_shape_not_enumerable`
- `unsupported_sql_syntax`
- `parser_version_mismatch`
- `db_metadata_unavailable`
- `analysis_timeout`
- `analysis_precision_degraded`
- `missing_type_annotation`
- `incorrect_type_annotation`
- `invalid_type_annotation`

## 6. フロントの現行仕様

### 6.1 実装言語

- source: TypeScript (`packages/typedler/src/*.ts`)
- runtime artifact: `packages/typedler/dist/*.mjs`

つまり、**開発は TS、oxlint 取込は mjs** です。

### 6.2 現行 build

- `pnpm run build:typedler`
- `tsc` で `dist/*.js` を出し、その後 `dist/*.mjs` に正規化
- `pnpm run build:typedler-native` で `packages/typedler-native/*.node` を生成
- sample / npm 想定 config は `jsPlugins: ["typedler"]` を使う

### 6.3 bridge 設定

現行の rule config で bridge に許されるのは `addonPath` だけです。

- `addonPath` 省略時は `typedler-native` package をロード
- `addonPath` 指定時だけ絶対パスの `.node` を直接ロード

また `targets[*]` には `runtimeProfile` を指定できます。

- `waddler` の既定値は `postgres_js_default`
- `postgres_js` の既定値は `postgres_js_default`

- `driver`
- `command`
- `binaryPath`
- `cwd`
- `fallbackToProcess`

は legacy option とみなし、受け付けません。

## 7. 現在サポートしているケース

| ケース | 現行挙動 |
| --- | --- |
| `sql\`select ...\`` | Waddler tag として解析対象 |
| wrapper target (`db.query(sql\`...\`)`) | 設定一致なら解析対象 |
| member tag (`db.sql\`...\``) | helper receiver を保持して解析対象 |
| `sql.values(rows)` | shape が静的なら lowering 可能 |
| `sql.default` | supported |
| `sql.identifier("users")` など静的 identifier | supported |
| 動的 identifier | explicit diagnostic で degrade |
| `sql.raw` | explicit diagnostic で degrade |
| parse 失敗 | `unsupported_sql_syntax` |
| PG18 RETURNING alias 構文 | `parser_version_mismatch` |
| DB metadata describe failure | `db_metadata_unavailable` |
| offline catalog mode | 明示的 metadata unavailable |
| correct inline annotation | 追加 diagnostic なし |
| missing inline annotation | insertion suggestion |
| incorrect inline annotation | replacement suggestion |
| sound に比較不能な annotation | `invalid_type_annotation` + replacement suggestion |
| duplicate output column names | suggestion を出さず degrade diagnostic |
| `postgres_js` candidate | explicit unsupported |
| `runtimeProfile` | target ごとに指定可能。結果型の runtime 投影を制御 |

## 8. 現在の sample / tests が保証していること

### 8.1 フロント側

- tag / wrapper 抽出
- helper receiver 維持
- top-level const folding
- existing annotation payload の構造化
- Rust suggestion を oxlint suggestion / fix に変換
- legacy bridge option の拒否
- N-API bridge failure が fallback されず、そのまま surfacing されること

### 8.2 コア側

Phase tests で次を固定しています。

- Phase 0: contract / schema / diagnostic category
- Phase 1: Waddler lowering
- Phase 2: parse / normalize / PG17 mismatch classification
- Phase 3: DB-assisted metadata
- Phase 4: CLI JSON bridge contract
- Phase 5: semantic refinement
- Phase 6: Waddler annotation enforcement

sample / E2E では次を固定しています。

- `waddler` + `postgres.js` の annotation generation
- generated query の TypeScript typecheck
- `bigint`, `numeric`, `date`, `timestamptz`, `jsonb`, `bytea` の runtime-sensitive projection

## 9. 今後の開発者が意識すべきこと

### 9.1 JS/TS 側を太らせない

フロントは thin のまま維持してください。

- AST 抽出
- request 組み立て
- report 変換

までです。
SQL の意味論を TS 側に持ち込まないでください。

### 9.2 unsupported は explicit diagnostic にする

読めないものを silent skip しないでください。

- 動的 shape
- 未対応 helper
- parser baseline 超過

は必ず explicit に落とします。

### 9.3 source span を壊さない

このプロジェクトは、annotation replacement / fix suggestion の正確さが重要です。

- frontend span
- lowering source map
- Rust diagnostic primary span

の整合を壊す変更は慎重に扱ってください。

### 9.4 PG17 baseline を守る

新しい PostgreSQL 構文を見つけても、いきなり supported 扱いにしないでください。

- PG17 で parse 可能か
- parser library が追随済みか
- 未追随なら mismatch diagnostic に落とすべきか

を先に整理してください。

### 9.5 DB metadata を過信しない

- nullability は DB describe だけでは完結しません
- semantic refinement と組み合わせて扱います
- DB 接続失敗時は精度劣化ではなく availability failure か timeout かを分けます

### 9.6 Waddler と postgres.js を混ぜない

現在の完成経路は Waddler です。

- shared contract に `postgres_js` はある
- しかし lowering 実装はまだない
- ただし result type の runtime 投影は `runtimeProfile` として分離されている

ので、Waddler 実装の都合を shared IR に焼き込みすぎず、同時に postgres.js 想定の動的性を早期に持ち込みすぎないことが重要です。

### 9.7 既存 annotation の validation subset は限定的

現行では、TypeScript の任意の型構文を sound に比較する設計ではありません。

- inline object literal を中心とした comparable subset のみ
- `Date`, `Record`, `Uint8Array` 以外の named reference や高度な型構文は invalid 扱い

です。ここを広げる場合は、validation model の拡張として扱ってください。

### 9.8 plugin を実行する前に build artifact が必要

現行 oxlint config は `dist/index.mjs` をロードします。

- plugin source を変えたら `pnpm run build:typedler` が必要
- native loader も別途 `pnpm run build:typedler-native` が必要

です。

## 10. 現在の短い結論

現行プロジェクトは、**thin oxlint frontend + N-API bridge + layered Rust core** という形で整理されています。

- frontend は TypeScript 化され、runtime artifact は `dist/*.mjs`
- bridge は N-API 一本化
- core は phase ごとの責務が比較的明確
- Waddler annotation enforcement まで実装済み
- postgres.js はまだ将来フェーズ

新規開発者は、まず `packages/typedler` の thin frontend と `crates/typedler-core/tests/phase*.rs` を読むのが最短です。
