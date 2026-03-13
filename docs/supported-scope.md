# Supported Scope

> Japanese version: [supported-scope.ja.md](./supported-scope.ja.md)

This page summarizes the patterns that typedler supports and the ones it does not support.

## Supported

### Hosts and Helpers

| Pattern | Status |
|---|---|
| `waddler` host | Supported |
| Plain `sql\`...\`` | Supported |
| Wrapper targets such as `db.query(sql\`...\`)` | Supported |
| Member tags such as `db.sql\`...\`` | Supported |
| `sql.values(...)` | Supported for static shapes only |
| `sql.default` | Supported |
| Static `sql.identifier(...)` | Supported |

### SQL and Diagnostics

| Pattern | Status |
|---|---|
| Parsing against the PostgreSQL 17 baseline | Supported |
| `SELECT` | Supported |
| `INSERT / UPDATE / DELETE ... RETURNING` | Supported |
| Missing type annotation | Emits an insertion suggestion with the correct type |
| Incorrect type annotation | Emits a replacement suggestion with the correct type |
| Invalid annotation syntax | Emits a replacement suggestion together with the reason |
| `LEFT JOIN` nullability refinement | Supported |
| `COALESCE`, `count`, JSON object/aggregate helpers | Supported |

---

## Unsupported, with Explicit Diagnostics

typedler never silently skips the following patterns. They are reported as diagnostics instead.

| Pattern | Diagnostic |
|---|---|
| `postgres_js` lowering | `unsupported_helper_pattern` |
| `sql.raw` | `unsupported_helper_pattern` |
| `sql.append` | `unsupported_helper_pattern` |
| `sql.unsafe` | `unsupported_helper_pattern` |
| Arbitrary nested fragments | `unsupported_helper_pattern` |
| Arbitrary runtime identifiers | `unsupported_helper_pattern` |
| Dynamic `sql.values(...)` shape | `dynamic_shape_not_enumerable` |
| Dynamic `sql.identifier(...)` shape | `dynamic_shape_not_enumerable` |
| Arbitrary conditional query construction | `unsupported_helper_pattern` |

---

## Diagnostic Categories

These are the diagnostic categories typedler can emit.

| Category | Meaning |
|---|---|
| `missing_type_annotation` | No `sql<{...}>` type annotation is present |
| `incorrect_type_annotation` | The annotation does not match the inferred type |
| `invalid_type_annotation` | The annotation syntax cannot be compared soundly |
| `unsupported_helper_pattern` | Unsupported helper pattern |
| `dynamic_shape_not_enumerable` | Dynamic shape cannot be analyzed statically |
| `unsupported_sql_syntax` | SQL syntax cannot be parsed |
| `parser_version_mismatch` | Syntax is newer than PostgreSQL 17 |
| `db_metadata_unavailable` | The analyzer cannot connect to the DB or fetch metadata |
| `analysis_timeout` | Analysis timed out |
| `analysis_precision_degraded` | Analysis completed with reduced precision |

---

## PostgreSQL Version

- The parser baseline is PostgreSQL 17.
- PostgreSQL 18-specific syntax is reported as `parser_version_mismatch`.

## About `offline_catalog`

`dbMode: "offline_catalog"` can be configured, but there is no real metadata source behind it yet. It currently reports `db_metadata_unavailable`.

## Scope of Annotation Comparison

typedler can only validate a limited subset of TypeScript annotations.

- It compares top-level inline object literals.
- `Date`, `Record<...>`, and `Uint8Array` can be compared as builtin references.
- Named references such as type aliases or interfaces, and constructs such as intersection types, become `invalid_type_annotation` because typedler cannot compare them soundly.

Under the `postgres_js_default` profile, `int8` / `bigserial` / `numeric` are inferred as `string`, and `date` / `timestamp` / `timestamptz` are inferred as `Date`.

See [supported-sql-and-samples.md](./supported-sql-and-samples.md) for the SQL covered by the sample and the corresponding source references.
