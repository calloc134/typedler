# oxlint Configuration

> Japanese version: [oxlint-configuration.ja.md](./oxlint-configuration.ja.md)

## Install

For normal users, this is the intended setup once the npm package is published.

> Note: `typedler` is not published to the public npm registry yet. The command below documents the intended install flow after publication. If you want to try it now, use `examples/oxlint-waddler-sample/` in this repository.

```bash
pnpm add -D oxlint typedler
```

## Minimal Configuration

You can use the same shape as `examples/oxlint-waddler-sample/.oxlintrc.json`.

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

`typedler-native` and the current platform package are resolved automatically from `typedler`.

## Rule Names

- Plugin name: `typedler`
- Rule name: `check-sql`
- Config key: `typedler/check-sql`

## Options

### `dbMode`

Selects how typedler obtains the database connection used for analysis.

| Value | Description |
|---|---|
| `live_db` | Analyze directly against the production database |
| `shadow_db` | Analyze against a shadow or development database |
| `offline_catalog` | Offline analysis. Not implemented yet and currently reports `db_metadata_unavailable` |

At the moment `offline_catalog` has no real metadata source, so typedler reports `db_metadata_unavailable` without connecting to a database.

Connection settings do not live in `.oxlintrc.json`. typedler auto-loads the nearest `.env` before invoking the bridge, and existing process environment variables still win. Keep credentials outside the rule config. See [npm-install.md](./npm-install.md) or [getting-started.md](./getting-started.md) for the `.env` shape.

The current rule contract still expects `PG*` and optional `SQL_ANALYZER_DB_*` variables. Single-string connection options such as `DATABASE_URL` are not part of the rule config or bridge contract yet.

### `targets`

Lists the tags or wrappers that should be analyzed.

**Tag form (`sql\`...\``):**

```json
{
  "tag": "sql",
  "host": "waddler",
  "runtimeProfile": "postgres_js_default"
}
```

**Wrapper form (`db.query(sql\`...\`)`):**

```json
{
  "wrapper": "db.query",
  "host": "waddler",
  "runtimeProfile": "postgres_js_default",
  "maxDepth": 1
}
```

Field meanings:

| Field | Description |
|---|---|
| `tag` | Tag name of the template literal to detect |
| `wrapper` | Wrapper function name to detect. Cannot be used together with `tag` |
| `host` | SQL client kind: `waddler` or `postgres_js` |
| `runtimeProfile` | How result types are converted into TypeScript types |
| `maxDepth` | Wrapper search depth. Wrapper targets only |

**`runtimeProfile` choices:**

| Value | Description |
|---|---|
| `postgres_js_default` | postgres.js defaults. `int8`/`numeric` -> `string`, `date`/`timestamp`/`timestamptz` -> `Date` |
| `waddler_node_postgres_default` | For `waddler` + node-postgres. Can only be used on `waddler` targets |

- The default for `waddler` is `postgres_js_default`
- The default for `postgres_js` is `postgres_js_default`
- `waddler_node_postgres_default` cannot be used on `postgres_js` targets

**Note:** `postgres_js` targets can be expressed in the config contract, but lowering is not implemented yet, so typedler reports `unsupported_helper_pattern`.

### `bridge`

The only supported bridge option right now is `addonPath`.

```json
{
  "bridge": {
    "addonPath": "/absolute/path/to/packages/typedler-native/typedler-native.linux-x64-gnu.node"
  }
}
```

If `addonPath` is omitted, typedler loads the `typedler-native` package through normal Node module resolution. Once published packages are available, omitting `addonPath` is the recommended path.

`addonPath` is mainly for local debugging when you are developing inside this repository.

## Developing Inside the Repo

If you are editing the monorepo sources directly, build first.

```bash
pnpm run build:typedler
pnpm run build:typedler-native
```

`jsPlugins` can stay as `"typedler"`. The sample uses the same shape through the workspace package.

## Legacy Options That Are Rejected

These old bridge options are not accepted. They produce a configuration error instead of being silently ignored.

- `driver`
- `command`
- `binaryPath`
- `cwd`
- `fallbackToProcess`
