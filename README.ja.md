# typedler

`typedler` は TypeScript コードの PostgreSQL SQL 型注釈を検査する oxlint plugin です。live または shadow PostgreSQL に接続し、各クエリの result row type を推論して `sql<{ ... }>` の過不足を報告します。

> ステータス: `typedler` はまだ public npm registry に公開していません。現時点で試す方法は、このリポジトリを使ったローカル実行です。

## できること

- [waddler](https://github.com/drizzle-team/waddler) の `sql\`...\`` を検出する
- PostgreSQL metadata から result row type を推論する
- 型注釈が欠けていれば insertion suggestion を出す
- 型注釈が実際の結果型と合っていなければ replacement suggestion を出す
- サポート外のパターンは黙って通さず、診断として明示する

**使用例:** 推論型が `{ id: string; email: string }` なのに注釈がない場合、次の suggestion が出ます。

```ts
// 修正前 (missing_type_annotation が報告される)
export function listUsers() {
  return sql`
    select id, email
    from users
  `;
}

// suggestion 適用後
export function listUsers() {
  return sql<{
    id: string;
    email: string;
  }>`
    select id, email
    from users
  `;
}
```

## インストール

```bash
pnpm add -D oxlint typedler
```

> 注: 上のコマンドは公開後の想定 install 手順です。`typedler` はまだ npm に未公開なので、現時点ではこのリポジトリと `examples/oxlint-waddler-sample/` を使って試してください。

`typedler-native` と現在の platform package は自動で解決されます。個別にインストールする必要はありません。

## 設定

`.oxlintrc.json` に typedler を追加します。

```json
{
  "jsPlugins": ["typedler"],
  "rules": {
    "typedler/check-sql": [
      "error",
      {
        "dbMode": "shadow_db",
        "targets": [
          {
            "tag": "sql",
            "host": "waddler",
            "runtimeProfile": "postgres_js_default"
          }
        ]
      }
    ]
  }
}
```

## 動作要件

- Node.js `^20.19.0 || >=22.12.0`
- oxlint
- PostgreSQL 17 相当の接続先 (metadata 取得に使用)

## 対応 SQL

| パターン | 状態 |
|---|---|
| `SELECT` | 対応 |
| `INSERT / UPDATE / DELETE ... RETURNING` | 対応 |
| `LEFT JOIN` (nullability refinement あり) | 対応 |
| `COALESCE`、`count(*)` | 対応 |
| `json_build_object`、`jsonb_agg` など | 対応 |
| `sql.values(...)` — 静的 shape のみ | 対応 |
| `sql.default`、`sql.identifier(...)` — 静的のみ | 対応 |
| `sql.raw`、`sql.append`、`sql.unsafe` | 非対応 — 明示診断 |
| 動的クエリ組み立て | 非対応 — 明示診断 |
| `postgres_js` host | contract 定義済み、lowering 未実装 |

### 型変換 (postgres_js_default profile)

| PostgreSQL 型 | TypeScript 型 |
|---|---|
| `bigserial` / `int8` / `numeric` | `string` |
| `date` / `timestamp` / `timestamptz` | `Date` |
| `json` / `jsonb` | `unknown` |
| `bytea` | `Uint8Array` |
| `uuid`、`text`、`varchar`、enum | `string` |
| `bool` | `boolean` |

## ドキュメント

- [docs/npm-install.md](./docs/npm-install.md) — npm 公開後を想定したインストール手順。パッケージはまだ未公開
- [docs/getting-started.md](./docs/getting-started.md) — セットアップと最初の実行
- [docs/oxlint-configuration.md](./docs/oxlint-configuration.md) — rule options リファレンス
- [docs/supported-scope.md](./docs/supported-scope.md) — 対応 SQL とヘルパーの範囲
- [docs/supported-sql-and-samples.md](./docs/supported-sql-and-samples.md) — sample coverage とソース参照
- [docs/build-and-verify.md](./docs/build-and-verify.md) — ソースからのビルド (リポジトリ開発者向け)

> Oxlint JS plugin は現在 technical preview です。plugin API は安定していません。

## クイックスタート (ローカル開発)

```bash
pnpm install
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
pnpm run build:typedler
pnpm run build:typedler-native
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

repo ローカルの `.env.example` 値:

| 変数 | 値 |
|---|---|
| `PGHOST` | `127.0.0.1` |
| `PGPORT` | `55432` |
| `PGUSER` | `sql_lint` |
| `PGPASSWORD` | `sql_lint` |
| `PGDATABASE` | `sql_lint` |

typedler は lint 対象ファイルから親ディレクトリ方向にたどって、最初に見つかった `.env` を bridge 実行前に自動読込するようになりました。既存の process environment はそのまま優先されるため、CI 設定や一時的な `export` での上書きも引き続き使えます。

上の値は `infra/docker-compose.pg17.yml` と一致しており、後方互換のため [`crates/typedler-core/src/db_analysis.rs`](./crates/typedler-core/src/db_analysis.rs) の現在の Rust 側フォールバック値とも一致したままです。`examples/oxlint-waddler-sample` では、ローカル script 側で `SQL_ANALYZER_DB_SEARCH_PATH=oxlint_waddler_sample,public` も未設定時の既定値になります。

長く使う環境や共有環境では、`PGPASSWORD` を `.env` に置くより `PGPASSFILE` / `.pgpass` を優先してください。
