# Maintainer Notes And Extensibility

更新日: 2026-03-10

## 1. 今後 oxlint 側に手を入れるときの注意

### 1. JS/TS 側を太らせない

`packages/typedler` の責務は次に留めるべきです。

- AST extraction
- target matching
- top-level const folding
- source span / annotation site capture
- bridge 呼び出し
- report / fix conversion

やってはいけないこと:

- SQL parse
- helper semantics の本体
- PostgreSQL 型解決
- nullability 推論
- host ごとの意味論を JS に移すこと

### 2. source mapping を壊さない

fix suggestion の安全性は span に依存しています。

守るべき整合:

- frontend の `tag_span` / `type_argument_span`
- lowering source map
- Rust diagnostic `primary_span`

### 3. unsupported を silent skip しない

この repo は「解析できないものを黙って通す」のではなく、
**解析できないことを診断で返す**設計です。

新しい helper や syntax を追加するときも、この原則を崩さないことが重要です。

### 4. TypeScript checker 依存を入れない

現在の TS support は AST ベースです。

- `as const` など type-only wrapper を透過する
- annotation 比較は comparable subset に絞る

ここに project service や TS type checker を持ち込むと、frontend の責務が変わります。

### 5. build artifact 前提を忘れない

現行の sample は `jsPlugins: ["typedler"]` を読みます。

- source を変えたら plugin build が必要
- `typedler-native` の `.node` も別 build が必要

今回の stack 整理では、repo-local script を TypeScript に寄せつつ、実行方式は `node --import tsx` に統一しました。

## 2. DB analysis まわりで守るべき前提

- DB access は read-only
- `search_path` は固定前提
- `RowDescription` だけで nullability を断定しない
- parse failure と DB metadata failure を混同しない
- timeout / unavailable / precision degraded を分ける

これらは将来の cache / offline mode 実装でも崩してはいけません。

## 3. postgres.js への拡張性は考えられているか

**考えられていますが、まだ実装済みではありません。**

根拠:

- shared contract に `HostKind::PostgresJs` がある
- frontend config に `host: "postgres_js"` を表現できる
- bridge と request/response schema は host 固有ではない

未実装の部分:

- postgres.js lowering
- postgres.js 固有 helper / query shape の adapter
- postgres.js path の regression suite

つまり、拡張余地は設計されていますが、product としては未提供です。

## 4. postgres.js 拡張時に壊しやすい点

### 1. shared IR を runtime-specific にしすぎる

Waddler の都合だけで fragment model を作りすぎると、postgres.js 追加時に破綻します。

### 2. 動的 query builder 的な面を early phase に持ち込みすぎる

postgres.js は Waddler より動的な記法を引き込みやすいです。

- そのまま support 範囲を広げる
- unsupported を silent skip する

という崩れ方が最も危険です。

### 3. source mapping stability を失う

adapter ごとに source span の取り方がぶれると、diagnostic と fix safety が下がります。

## 5. 今後の自然な拡張順

順番としては次が自然です。

1. Waddler path の hardening
   - offline catalog
   - support matrix の regression 拡充
   - more semantic cases
2. schema fingerprint / cache 改善
3. postgres.js adapter を lowering layer に追加
4. host ごとの差分を regression で固定

## 6. 現時点の extensibility 評価

次の意味では extensible です。

- contract が narrow で versioned
- frontend / bridge / core の分離が強い
- host kind を shared schema に置いてある

次の意味ではまだ未成熟です。

- second host がまだ一つも通っていない
- offline / cache path が未完成
- supported SQL surface の保証がケース依存
