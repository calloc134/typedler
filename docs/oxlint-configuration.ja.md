# oxlint 設定

> English version: [oxlint-configuration.md](./oxlint-configuration.md)

## インストール

通常の利用者はこれだけです。

> 注: `typedler` は公開 npm registry にまだ publish していません。下のコマンドは公開後の想定手順です。今すぐ試したい場合は、このリポジトリの `examples/oxlint-waddler-sample/` を使ってください。

```bash
pnpm add -D oxlint typedler
```

## 最小設定

`examples/oxlint-waddler-sample/.oxlintrc.json` と同じ形で設定できます。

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

`typedler-native` と現在の platform package は `typedler` から自動解決されます。

## rule 名

- plugin 名: `typedler`
- rule 名: `check-sql`
- 設定キー: `typedler/check-sql`

## options

### `dbMode`

解析に使う DB 接続方式を指定します。

| 値 | 説明 |
|---|---|
| `live_db` | 本番 DB に直接接続して解析する |
| `shadow_db` | shadow DB（開発用 DB）に接続して解析する |
| `offline_catalog` | オフライン解析（現時点では未実装。`db_metadata_unavailable` になる） |

現時点では `offline_catalog` は実 metadata source を持たず、接続せずに `db_metadata_unavailable` の診断が出ます。

接続設定は `.oxlintrc.json` には置きません。typedler は bridge 実行前に最寄りの `.env` を自動読込し、既存の process environment をそのまま優先します。認証情報は rule config に入れず、`.env` か CI 側の環境変数で管理してください。`.env` の形は [npm-install.ja.md](./npm-install.ja.md) または [getting-started.ja.md](./getting-started.ja.md) を参照してください。

現在の rule contract が受けるのは `PG*` と任意の `SQL_ANALYZER_DB_*` です。`DATABASE_URL` のような単一接続文字列は、まだ rule config や bridge contract には入れていません。

### `targets`

解析対象にする tag または wrapper を列挙します。

**tag 指定（`sql\`...\`` 形式）:**

```json
{
  "tag": "sql",
  "host": "waddler",
  "runtimeProfile": "postgres_js_default"
}
```

**wrapper 指定（`db.query(sql\`...\`)` 形式）:**

```json
{
  "wrapper": "db.query",
  "host": "waddler",
  "runtimeProfile": "postgres_js_default",
  "maxDepth": 1
}
```

各フィールドの説明:

| フィールド | 説明 |
|---|---|
| `tag` | 検出する template literal の tag 名 |
| `wrapper` | 検出する wrapper 関数名（`tag` と同時指定不可） |
| `host` | SQL クライアントの種類。`waddler` または `postgres_js` |
| `runtimeProfile` | 結果型の TypeScript への変換方式 |
| `maxDepth` | wrapper 探索の深さ（wrapper のみ） |

**`runtimeProfile` の選択肢:**

| 値 | 説明 |
|---|---|
| `postgres_js_default` | postgres.js デフォルト。`int8`/`numeric` → `string`、`date`/`timestamp`/`timestamptz` → `Date` |
| `waddler_node_postgres_default` | `waddler` + node-postgres 向け。`waddler` target にのみ指定可 |

- `waddler` の既定値は `postgres_js_default`
- `postgres_js` の既定値は `postgres_js_default`
- `postgres_js` target に `waddler_node_postgres_default` は指定できません

**注意:** `postgres_js` target は contract 上表現できますが、lowering は未実装です（`unsupported_helper_pattern` が出ます）。

### `bridge`

現在サポートしている option は `addonPath` のみです。

```json
{
  "bridge": {
    "addonPath": "/absolute/path/to/packages/typedler-native/typedler-native.linux-x64-gnu.node"
  }
}
```

`addonPath` を省略した場合は `typedler-native` パッケージを通常の Node module resolution でロードします。公開済みパッケージが使える段階では省略を推奨します。

`addonPath` はリポジトリ上で開発するときのローカルデバッグ用途です。

## リポジトリ内で開発する場合

monorepo 上のソースを直接触っている場合のみ、先に build が必要です。

```bash
pnpm run build:typedler
pnpm run build:typedler-native
```

`jsPlugins` 側は `"typedler"` のままで構いません。sample は workspace package 経由でこの形を使っています。

## 受け付けない legacy option

次の旧 bridge option は受け付けません。silent ignore ではなく設定エラーになります。

- `driver`
- `command`
- `binaryPath`
- `cwd`
- `fallbackToProcess`
