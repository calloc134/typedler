# typedler

`typedler` is an `oxlint` plugin that analyzes PostgreSQL-oriented SQL template
literals with a Rust core and reports diagnostics plus fix suggestions back to
the linter.

The JavaScript side stays thin on purpose:

- extraction and source mapping happen in the plugin
- SQL parsing, DB-assisted analysis, semantic refinement, and diagnostics happen
  in Rust
- unsupported helper or dynamic patterns degrade into explicit diagnostics

## Install

```bash
pnpm add -D oxlint typedler
```

`typedler` installs `typedler-native`, which then resolves the current platform
binary package automatically.

## Minimal oxlint configuration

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

## Requirements

- Node.js `^20.19.0 || >=22.12.0`
- `oxlint`
- PostgreSQL 17-compatible metadata for DB-assisted analysis

## Current scope

- Primary host: `waddler`
- Parser / DB baseline: PostgreSQL 17
- `sql.values(...)`, `sql.default`, and static `sql.identifier(...)` are in
  scope
- `sql.raw`, `sql.append`, `sql.unsafe`, arbitrary nested fragments, arbitrary
  runtime identifiers, and general dynamic query building are out of scope

## Docs

- Install and package layout:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/npm-install.md`
- Configuration:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/oxlint-configuration.md`
- Build, pack, and publish verification:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/build-and-verify.md`
- Supported scope:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/supported-scope.md`
- Supported SQL and sample coverage:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/supported-sql-and-samples.md`

`typedler` is still a technical preview package.
