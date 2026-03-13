# Install from npm

> Japanese version: [npm-install.ja.md](./npm-install.ja.md)

> Note: `typedler` is not published to the public npm registry yet. This page documents the intended install flow after publication. If you want to try it now, use `examples/oxlint-waddler-sample/` in this repository.

## Install

```bash
pnpm add -D oxlint typedler
```

That is all you need. `typedler-native` (the Node-side native loader) and the platform package for the current OS and architecture are resolved automatically from `typedler`.

## What Gets Installed

| Package | Role |
|---|---|
| `typedler` | The JS plugin loaded by oxlint |
| `typedler-native` | Native loader, installed automatically |
| `typedler-native-<platform>` | Platform-specific binary, installed automatically |

## Minimal Configuration

Set `.oxlintrc.json` like this:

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

See [oxlint-configuration.md](./oxlint-configuration.md) for the full option reference.

## Runtime Requirements

- Node.js `^20.19.0 || >=22.12.0`
- oxlint
- A PostgreSQL 17-compatible database connection for metadata lookup

Connection settings do not live in `.oxlintrc.json`. typedler auto-loads the nearest `.env` by walking upward from the linted file before it invokes the bridge, and existing process environment variables still win.

Minimal local `.env` example:

```dotenv
PGHOST=your-db-host
PGPORT=5432
PGUSER=your-db-user
PGPASSWORD=your-db-password
PGDATABASE=your-db-name

# Optional analyzer settings
SQL_ANALYZER_DB_SEARCH_PATH=public
SQL_ANALYZER_DB_TIMEOUT_MS=1500
```

Explicit `export` or CI-provided environment variables remain the override path. For long-lived or shared environments, prefer `PGPASSFILE` / `.pgpass` over storing `PGPASSWORD` in `.env`.

## Troubleshooting

**native load error**
Refresh the lockfile and install again. Check whether the current platform's `typedler-native-*` package was resolved.

**DB metadata cannot be fetched**
Check the target database, `.env`, credentials, and `search_path`. When typedler cannot connect, it reports `db_metadata_unavailable`.

**You are developing the plugin in this repository**
Use the repo build flow instead of the published-package flow. See [build-and-verify.md](./build-and-verify.md).
