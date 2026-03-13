# AGENTS.md

## Project overview
- This repository builds a PostgreSQL SQL typecheck system for oxlint.
- The architecture is split into a thin JS/TS extraction frontend and a Rust analysis core.
- Primary host path in early phases is `waddler`; `postgres.js` comes later as a separate adapter.
- PostgreSQL 17 compatibility is the parser and DB-analysis baseline. Newer syntax must degrade explicitly.

## Mandatory workflow rules
- Use `$implementation-strategy` before editing architecture boundaries, shared IR, request/response schema, host lowering, or JS↔Rust bridge code.
- Use `$db-analysis-lab` before editing parse/normalize, DB-assisted analysis, query fixtures, Postgres integration tests, nullability refinement, or local DB scripts.
- Use `$code-change-verification` after any substantive code change affecting Rust, JS/TS, test behavior, build behavior, or generated diagnostics.
- Do not mark work complete if required verification did not run or failed.

## Architecture rules
- Keep the oxlint side thin. Do not move semantic SQL analysis into the JS plugin.
- Preserve the phase boundary: extraction -> lowering -> parse/normalize -> DB-assisted analysis -> semantic refinement -> diagnostics.
- Preserve unsupported behavior as explicit diagnostics, never silent skip.
- Favor helper-aware lowering over generic dynamic query interpretation.
- Treat `sql.raw`, `sql.append`, `sql.unsafe`, arbitrary nested fragments, arbitrary runtime identifiers, and general conditional query building as out of scope unless requirements change.

## Bridge rules
- Prefer N-API as the primary JS↔Rust bridge for local development and debugging.
- Do not introduce a WASM-first path unless there is a concrete portability requirement.
- Keep request/response payloads serializable, versioned, and narrow.
- Keep source mapping stable across lowering, parse, and diagnostics.

## Database analysis rules
- Prefer DB-assisted type resolution for parameter types, result column types, aliases, and provenance where available.
- Do not claim nullability from `RowDescription` alone.
- Keep DB access read-only in normal analysis flows.
- Fix `search_path` and avoid utility statements outside explicitly isolated local/dev flows.

## Supported stack defaults
- Rust stable for the core
- Node.js LTS + pnpm for the JS/TS frontend and bridge packaging
- PostgreSQL 17 for local integration and describe-based analysis
- Docker Compose for local DB bring-up

## Build and test guidance
- Rust: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`
- JS/TS: prefer `pnpm lint`, `pnpm test`, and repo-specific build/typecheck if present
- Use the repository verification skill instead of inventing a shorter custom check sequence.

## Agent behavior guidance
- Keep plans and changes scoped to the current phase.
- Prefer small diffs that preserve future `postgres.js` adapter compatibility.
- Before adding new tools, MCP servers, plugins, or subagents, justify why existing guidance is insufficient.
- Prefer repo-local skills over long ad-hoc prompting.
