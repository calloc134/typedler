# Oxlint Waddler Sample

This sample is the minimum runnable path for the current repository:

- real `oxlint` loads the workspace package `typedler`
- `typedler` resolves its native bridge through `typedler-native`
- the Rust bridge analyzes `waddler` queries
- TypeScript code connects to PostgreSQL through `waddler/postgres-js`
- plain `sql\`\``, `sql.values(...)`, `sql.default`, and static `sql.identifier(...)` are exercised
- raw `sql\`...\`` sites are reported by the oxlint rule
- raw `missing_type_annotation` output includes `expected` / `actual` row-type notes
- `oxlint --fix-suggestions` generates `sql<{...}>\`...\`` annotations
- generated `sql<{...}>\`...\`` annotations are type-checked and executed against `postgres_js_default`

The query samples are split by scenario under `src/scenarios/`:

- `basic-returning/`: ordinary `select`, `insert/update/delete ... returning`, and `sql.default`
- `advanced-selects/`: `LEFT JOIN`, nullability re-narrowing, `coalesce`, `count(*)`, `json_build_object`, `jsonb_build_object`, `json_agg`, `jsonb_agg`, and enum arrays
- `values-returning/`: bulk `insert/update` with `sql.values(...)` and `returning`
- `static-identifier/`: static table embedding via `sql.identifier(...)`
- `runtime-sensitive/`: runtime-sensitive `postgres.js` projections for `bigint`, `numeric`, `date`, `timestamptz`, `jsonb`, and `bytea`

The repo-level overview of supported SQL and file references lives in [`../../docs/supported-sql-and-samples.md`](../../docs/supported-sql-and-samples.md).

## Run

```bash
pnpm install
pnpm run check:e2e
```

`check:e2e` runs seven checks:

- failing `oxlint` run against all raw scenario files to prove the missing-annotation diagnostic and expected/actual notes
- failing `oxlint` run against `fixtures/invalid-query.ts`
- failing `oxlint` run against `fixtures/incorrect-annotation.ts`
- `oxlint --fix-suggestions` replacement + clean lint pass for `fixtures/fixed-incorrect-annotation.ts`
- `oxlint --fix-suggestions` generation + clean lint pass for all scenario `generated.ts` files
- TypeScript inference check against all generated scenario files
- PostgreSQL smoke test that executes all generated scenarios

## Files

- `src/scenario-files.ts`: manifest consumed by the local generator and oxlint harness
- `src/scenarios/*/raw.ts`: hand-written Waddler queries without row type generics
- `src/scenarios/*/generated.ts`: files produced from the matching `raw.ts` via the oxlint suggestion flow
- `fixtures/incorrect-annotation.ts`: intentionally wrong inline Waddler row-type annotation
- `fixtures/fixed-incorrect-annotation.ts`: file produced from `fixtures/incorrect-annotation.ts` via the same rewrite path
- `scripts/generate-types.ts`: repo-local generator that copies every raw scenario and runs `oxlint --fix-suggestions`
- `scripts/run-oxlint.ts`: repo-local harness for the raw/generated/fixture oxlint checks

The sample assumes the local PostgreSQL 17 Docker instance is already running on the Phase 3/5 defaults:

- `PGHOST=127.0.0.1`
- `PGPORT=55432`
- `PGUSER=sql_lint`
- `PGPASSWORD=sql_lint`
- `PGDATABASE=sql_lint`
