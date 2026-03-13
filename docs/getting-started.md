# Getting Started

> Japanese version: [getting-started.ja.md](./getting-started.ja.md)

## What typedler Is

`typedler` is an oxlint plugin that reports missing or incorrect type annotations on `waddler` SQL template literals.

When you use typedler, oxlint diagnostics can report the following:

- If `sql<{ ... }>` is missing, typedler suggests an insertion with the correct type.
- If the existing annotation does not match the actual result type, typedler suggests a replacement.
- Unsupported patterns such as `sql.raw` are reported explicitly instead of being silently ignored.

Analysis requires a PostgreSQL connection. typedler describes each query against the target database and infers TypeScript types from the result column types.

### Default Type Mapping (`postgres_js_default`)

| PostgreSQL type | TypeScript type |
|---|---|
| `bigserial` / `int8` / `numeric` | `string` |
| `date` / `timestamp` / `timestamptz` | `Date` |
| `json` / `jsonb` | `unknown` |
| `bytea` | `Uint8Array` |
| `uuid`, `text`, `varchar`, enum | `string` |
| `bool` | `boolean` |

---

## Using It Through npm

Use this flow once published packages are available.

> Note: `typedler` is not published to the public npm registry yet. The command below documents the intended install flow after publication. If you want to try it now, use `examples/oxlint-waddler-sample/` in this repository.

```bash
pnpm add -D oxlint typedler
```

Next, add typedler to `.oxlintrc.json`.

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

`typedler-native` and the current platform package are resolved from `typedler`. You do not need to install them separately.

See [oxlint-configuration.md](./oxlint-configuration.md) for the full option reference.

---

## Developing Inside This Repository

Use these steps when you want to build the plugin and native package directly from this monorepo.

### Prerequisites

- Node.js `^20.19.0 || >=22.12.0`
- `pnpm`
- Rust stable
- PostgreSQL 17. Docker Compose is the easiest option if you only want to try the local flow.

### Setup

```bash
pnpm install
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
pnpm run build:typedler
pnpm run build:typedler-native
```

Repo-local `.env.example` values:

| Item | Value |
|---|---|
| Host | `127.0.0.1` |
| Port | `55432` |
| User | `sql_lint` |
| Password | `sql_lint` |
| Database | `sql_lint` |

typedler auto-loads the nearest `.env` by walking upward from the linted file before it invokes the bridge. Existing process environment variables still win, so CI settings or one-off overrides stay outside `.oxlintrc.json`.

The values above match `infra/docker-compose.pg17.yml` and the repo-local fallback that still exists in the Rust core for backward compatibility. The sample scripts additionally default `SQL_ANALYZER_DB_SEARCH_PATH` to `oxlint_waddler_sample,public` when it is unset.

If you switch to another database, edit `.env` or set process environment variables explicitly. For long-lived or shared environments, prefer `PGPASSFILE` / `.pgpass` over storing `PGPASSWORD` in `.env`.

### Smoke Check

You can run the smallest end-to-end check through the sample package.

```bash
pnpm --dir examples/oxlint-waddler-sample lint:raw
pnpm --dir examples/oxlint-waddler-sample lint
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

What each command verifies:

| Command | Verification |
|---|---|
| `lint:raw` | Unannotated queries report `missing_type_annotation` together with `expected` / `actual` notes |
| `lint` | `generated.ts` passes lint after applying suggestions |
| `check:e2e` | Lint, fixes, TypeScript typecheck, and DB execution all succeed end to end |

See [supported-sql-and-samples.md](./supported-sql-and-samples.md) for the SQL coverage and source references behind the sample scenarios.

### Code Layout

| Location | Contents |
|---|---|
| `packages/typedler/` | oxlint plugin source |
| `packages/typedler-native/` | native loader package |
| `crates/typedler-core/` | Rust analysis core |
| `crates/typedler-napi/` | N-API bridge |
| `examples/oxlint-waddler-sample/` | runnable sample |

See [build-and-verify.md](./build-and-verify.md) for the full build flow.
