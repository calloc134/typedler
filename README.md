# typedler

`typedler` is an oxlint plugin that checks PostgreSQL SQL type annotations in TypeScript code. It connects to a live or shadow PostgreSQL database, infers the result row type for each query, and reports missing or incorrect `sql<{ ... }>` annotations with fix suggestions.

> Status: `typedler` is not published to the public npm registry yet. Today, the supported way to try it is from this repository.

## What it does

- Detects `sql\`...\`` template literals written for [waddler](https://github.com/drizzle-team/waddler)
- Infers result row types from actual PostgreSQL metadata
- Suggests the correct annotation when one is missing
- Suggests a replacement when the annotation does not match the inferred type
- Reports unsupported patterns explicitly—never silently skips them

**Example:** when the inferred type is `{ id: string; email: string }` but no annotation exists, typedler suggests:

```ts
// Before (reported as missing_type_annotation)
export function listUsers() {
  return sql`
    select id, email
    from users
  `;
}

// After applying the suggestion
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

## Install

```bash
pnpm add -D oxlint typedler
```

> Note: the command above documents the intended install flow after publication. Until `typedler` is published, use this repository and `examples/oxlint-waddler-sample/` to try it locally.

`typedler-native` and the matching platform package are resolved automatically. You do not need to install them separately.

## Configure

Add typedler to your `.oxlintrc.json`:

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
- oxlint
- PostgreSQL 17 compatible database (for metadata queries)

## Supported SQL

| Pattern | Status |
|---|---|
| `SELECT` | Supported |
| `INSERT / UPDATE / DELETE ... RETURNING` | Supported |
| `LEFT JOIN` with nullability refinement | Supported |
| `COALESCE`, `count(*)` | Supported |
| `json_build_object`, `jsonb_agg`, and related | Supported |
| `sql.values(...)` — static shape only | Supported |
| `sql.default`, `sql.identifier(...)` — static only | Supported |
| `sql.raw`, `sql.append`, `sql.unsafe` | Not supported — explicit diagnostic |
| Dynamic query building | Not supported — explicit diagnostic |
| `postgres_js` host | Contract defined; lowering not yet implemented |

### Type projection (postgres_js_default profile)

| PostgreSQL type | TypeScript type |
|---|---|
| `bigserial` / `int8` / `numeric` | `string` |
| `date` / `timestamp` / `timestamptz` | `Date` |
| `json` / `jsonb` | `unknown` |
| `bytea` | `Uint8Array` |
| `uuid`, `text`, `varchar`, enum | `string` |
| `bool` | `boolean` |

## Documentation

- [docs/npm-install.md](./docs/npm-install.md) — Planned npm install flow. The package is not published yet.
- [docs/getting-started.md](./docs/getting-started.md) — Setup and first run
- [docs/oxlint-configuration.md](./docs/oxlint-configuration.md) — Rule options reference
- [docs/supported-scope.md](./docs/supported-scope.md) — Supported SQL and helper patterns
- [docs/supported-sql-and-samples.md](./docs/supported-sql-and-samples.md) — Sample coverage with source links
- [docs/build-and-verify.md](./docs/build-and-verify.md) — Building from source (repo contributors)

> Oxlint JS plugins are in technical preview. Treat the plugin API as unstable until further notice.

## Quick start (local development)

```bash
pnpm install
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
pnpm run build:typedler
pnpm run build:typedler-native
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

Repo-local `.env.example` values:

| Variable | Value |
|---|---|
| `PGHOST` | `127.0.0.1` |
| `PGPORT` | `55432` |
| `PGUSER` | `sql_lint` |
| `PGPASSWORD` | `sql_lint` |
| `PGDATABASE` | `sql_lint` |

typedler now auto-loads the nearest `.env` by walking upward from the linted file before it invokes the bridge. Existing process environment variables still win, so CI settings or one-off `export` overrides continue to work.

The values above match `infra/docker-compose.pg17.yml` and still match the current Rust fallback in [`crates/typedler-core/src/db_analysis.rs`](./crates/typedler-core/src/db_analysis.rs) for backward compatibility. For `examples/oxlint-waddler-sample`, the local scripts additionally default `SQL_ANALYZER_DB_SEARCH_PATH` to `oxlint_waddler_sample,public` when it is unset.

For long-lived or shared environments, prefer `PGPASSFILE` / `.pgpass` over storing `PGPASSWORD` in `.env`.
