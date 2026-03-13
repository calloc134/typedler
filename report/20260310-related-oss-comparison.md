# Related OSS Comparison

更新日: 2026-03-10

## 1. この repo が採っている立ち位置

このプロジェクトは、近縁 OSS のちょうど中間にあります。

- SafeQL のように
  - TS/JS 開発者向け lint UX を重視する
- sqlc / SQLx のように
  - DB-connected metadata を信頼する
- ただし
  - codegen-first でも macro-first でもなく、**linter-first / bridge-first** で組んでいる

## 2. SafeQL と比べた違い

| 観点 | SafeQL | この repo |
| --- | --- | --- |
| frontend | ESLint 中心 | oxlint JS plugin |
| core | TS/JS 寄りの rule 体験 | Rust core に解析を集約 |
| DB metadata | PostgreSQL metadata を活用 | PostgreSQL metadata を活用 |
| fix UX | annotation / type generation の UX が強い | annotation insertion / replacement を実装 |
| 既存 annotation の扱い | documented behavior と完全一致ではない | 既存 annotation を積極的に検証し replacement も出す |

採用した考え方:

- lint UX
- missing / incorrect annotation を fix する発想
- SQL を source 上で直接扱う開発体験

意図的に変えた点:

- ESLint ではなく oxlint を採用
- JS 側に意味解析を寄せず Rust core に集約
- existing annotation validation をより厳格に扱う

## 3. sqlc と比べた違い

| 観点 | sqlc | この repo |
| --- | --- | --- |
| 主目的 | code generation | lint / diagnostics / annotation fix |
| 実行タイミング | schema と query を元に codegen | editor / lint 時 |
| DB 接続 | managed DB / analyzer を活用 | shadow/live DB describe を活用 |
| 生成物 | typed client / structs | source 上の type annotation suggestion |
| host awareness | SQL file 中心 | host adapter (`waddler`, future `postgres_js`) 中心 |

採用した考え方:

- DB-connected analyzer を separate layer に置く
- DB metadata を result/parameter type の source of truth として使う
- schema fingerprint や metadata cache の発想を取り込みやすい構造にする

採らなかった点:

- SQL file / codegen を中心に据えること
- repo の主役を generated client にすること

## 4. SQLx と比べた違い

| 観点 | SQLx | この repo |
| --- | --- | --- |
| 主戦場 | Rust macro / compile-time verification | TS lint / editor diagnostics |
| metadata 利用 | live DB + offline metadata (`.sqlx`) | live/shadow DB、offline は将来枠 |
| 型付け | Rust type system に接続 | TypeScript row annotation に接続 |
| query surface | Rust string / macro | Waddler template tag |

採用した考え方:

- metadata を DB から取る
- compile/CI 前に query を検査する
- nullability を単なる RowDescription だけに頼らない

採らなかった点:

- macro expansion 依存
- Rust 専用の compile-time integration

## 5. Waddler / postgres.js など runtime client と比べた違い

runtime client 自体は query 実行器であり、この repo はその上の **静的解析 adapter** です。

- Waddler
  - 現在の primary host
  - helper semantics が比較的明確で、静的 lowering に向く
- postgres.js
  - future host
  - より動的な表現が増えやすく、early phase には持ち込みにくい

この repo が採っている判断:

- 先に Waddler で adapter を固める
- shared IR と source mapping を Waddler 専用にしすぎない
- postgres.js は contract 上だけ先に置き、lowering は後回しにする

## 6. 「その他近縁 OSS」との関係

### `pg_query.rs`

- parser / normalize / fingerprint の土台として利用
- これは独自 parser を書かないという重要な判断です

### Oxlint / Oxc

- frontend は Oxc AST と oxlint rule surface に乗る
- ただし plugin 側に SQL semantics を広げない

## 7. このプロジェクト固有の採用方針

最終的に、この repo のアプローチは次の組み合わせです。

- UX は SafeQL から学ぶ
- metadata strategy は sqlc / SQLx から学ぶ
- parser baseline は PostgreSQL / `pg_query.rs` に委ねる
- host integration は Waddler-first で始める
- 実装責務は thin TS frontend + Rust core に固定する

この組み合わせが、この repo の最大の特徴です。
