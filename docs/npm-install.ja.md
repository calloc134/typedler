# npm から導入する

> English version: [npm-install.md](./npm-install.md)

> 注: `typedler` は公開 npm registry にまだ publish していません。このページは公開後の想定インストール手順です。今すぐ試したい場合は、このリポジトリの `examples/oxlint-waddler-sample/` を使ってください。

## インストール

```bash
pnpm add -D oxlint typedler
```

これだけです。`typedler-native`（Node 側の native loader）と現在の OS / アーキテクチャに対応する platform package は `typedler` から自動で解決されます。

## インストールされるもの

| パッケージ | 役割 |
|---|---|
| `typedler` | oxlint が読む JS plugin |
| `typedler-native` | native loader（自動インストール） |
| `typedler-native-<platform>` | OS / arch に対応するバイナリ（自動インストール） |

## 最小設定

`.oxlintrc.json` を次のように設定します。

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

設定オプションの詳細は [oxlint-configuration.ja.md](./oxlint-configuration.ja.md) を参照してください。

## 動作要件

- Node.js `^20.19.0 || >=22.12.0`
- oxlint
- PostgreSQL 17 相当の接続先（metadata 取得に必要）

接続設定は `.oxlintrc.json` ではなく、typedler が lint 対象ファイルから親方向へたどって見つけた最寄りの `.env` から読み込みます。bridge 実行前に自動読込され、既存の process environment はそのまま優先されます。

最小の `.env` 例:

```dotenv
PGHOST=your-db-host
PGPORT=5432
PGUSER=your-db-user
PGPASSWORD=your-db-password
PGDATABASE=your-db-name

# analyzer 用の任意設定
SQL_ANALYZER_DB_SEARCH_PATH=public
SQL_ANALYZER_DB_TIMEOUT_MS=1500
```

明示的な `export` や CI 側の環境変数は引き続き override として使えます。長く使う環境や共有環境では、`PGPASSWORD` を `.env` に置くより `PGPASSFILE` / `.pgpass` を優先してください。

## うまく動かないとき

**native load error が出る**
lockfile を更新して install をやり直してください。現在の platform 用 `typedler-native-*` が解決されているか確認してください。

**DB metadata が取れない**
接続先 DB、`.env`、認証情報、`search_path` 周りを確認してください。接続できない場合は `db_metadata_unavailable` の診断が出ます。

**このリポジトリ上で plugin を開発中**
公開パッケージ前提の手順ではなく、リポジトリの build 手順を使ってください。詳細は [build-and-verify.ja.md](./build-and-verify.ja.md) を参照してください。
