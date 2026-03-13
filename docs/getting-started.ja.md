# Getting Started

> English version: [getting-started.md](./getting-started.md)

## typedler とは

`typedler` は `waddler` の SQL template literal に対して型注釈の過不足を検出する oxlint plugin です。

typedler を使うと、次のことが oxlint の診断として報告されます。

- `sql<{ ... }>` の型注釈が欠けていれば、正しい型への insertion suggestion を出す
- 型注釈が実際の結果型と合っていなければ、正しい型への replacement suggestion を出す
- サポート外のパターン (`sql.raw` など) は黙って通さず、診断として明示する

解析には PostgreSQL への接続が必要です。typedler は接続先に対してクエリを describe し、result column の型から TypeScript 型を推論します。

### デフォルトの型変換 (postgres_js_default)

| PostgreSQL 型 | TypeScript 型 |
|---|---|
| `bigserial` / `int8` / `numeric` | `string` |
| `date` / `timestamp` / `timestamptz` | `Date` |
| `json` / `jsonb` | `unknown` |
| `bytea` | `Uint8Array` |
| `uuid`、`text`、`varchar`、enum | `string` |
| `bool` | `boolean` |

---

## npm から使う

公開後に npm から使う場合は、こちらの手順です。

> 注: `typedler` は公開 npm registry にまだ publish していません。下のコマンドは公開後の想定手順です。今すぐ試したい場合は、このリポジトリの `examples/oxlint-waddler-sample/` を使ってください。

```bash
pnpm add -D oxlint typedler
```

次に `.oxlintrc.json` に typedler を追加します。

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

`typedler-native` と現在の platform package は `typedler` から解決されます。個別インストールは不要です。

設定オプションの詳細は [oxlint-configuration.ja.md](./oxlint-configuration.ja.md) を参照してください。

---

## リポジトリ上で開発する場合

この monorepo から plugin と native package を直接ビルドする場合の手順です。

### 前提

- Node.js `^20.19.0 || >=22.12.0`
- `pnpm`
- Rust stable
- PostgreSQL 17（ローカルで試すだけなら Docker Compose が簡単です）

### セットアップ

```bash
pnpm install
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
pnpm run build:typedler
pnpm run build:typedler-native
```

repo ローカルの `.env.example` 値:

| 項目 | 値 |
|---|---|
| Host | `127.0.0.1` |
| Port | `55432` |
| User | `sql_lint` |
| Password | `sql_lint` |
| Database | `sql_lint` |

typedler は lint 対象ファイルから親方向へたどって最寄りの `.env` を bridge 実行前に自動読込します。既存の process environment はそのまま優先されるため、CI 設定や一時的な上書きは `.oxlintrc.json` に持ち込まずに済みます。

上の値は `infra/docker-compose.pg17.yml` と一致しており、後方互換のため Rust core に残っている repo ローカル向けフォールバックとも一致しています。sample script では `SQL_ANALYZER_DB_SEARCH_PATH` 未設定時に `oxlint_waddler_sample,public` も既定値になります。

別の DB に切り替える場合は `.env` を編集するか、process environment を明示的に上書きしてください。長く使う環境や共有環境では、`PGPASSWORD` を `.env` に置くより `PGPASSFILE` / `.pgpass` を優先してください。

### 動作確認

sample package で最小の動作確認ができます。

```bash
pnpm --dir examples/oxlint-waddler-sample lint:raw
pnpm --dir examples/oxlint-waddler-sample lint
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

各コマンドの確認内容:

| コマンド | 確認内容 |
|---|---|
| `lint:raw` | 未注釈クエリに `missing_type_annotation` と `expected` / `actual` note が出ること |
| `lint` | suggestion 適用後の `generated.ts` が lint を通ること |
| `check:e2e` | lint・fix・TypeScript typecheck・DB 実行まで通しで確認 |

sample ごとの対応 SQL とソース参照は [supported-sql-and-samples.ja.md](./supported-sql-and-samples.ja.md) にあります。

### コードの配置

| 場所 | 内容 |
|---|---|
| `packages/typedler/` | oxlint plugin のソース |
| `packages/typedler-native/` | native loader package |
| `crates/typedler-core/` | Rust 解析コア |
| `crates/typedler-napi/` | N-API bridge |
| `examples/oxlint-waddler-sample/` | 動作確認用 sample |

ビルド手順の詳細は [build-and-verify.ja.md](./build-and-verify.ja.md) を参照してください。
