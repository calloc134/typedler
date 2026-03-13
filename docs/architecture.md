# Architecture

> Japanese version: [architecture.ja.md](./architecture.ja.md)

## Overview

typedler keeps the oxlint side thin and centralizes the actual SQL analysis in the Rust core.

## Responsibility Split

| Layer | Location | Responsibility |
|---|---|---|
| Frontend | `packages/typedler` | Extract SQL candidates, interpret settings, collect spans, build requests, and convert diagnostics into oxlint reports |
| Native Loader | `packages/typedler-native`, `packages/typedler/src/bridge.ts`, `crates/typedler-napi` | Resolve the N-API addon and pass JSON payloads to the Rust core |
| Core | `crates/typedler-core` | Lowering, parse/normalize, DB-assisted analysis, runtime type conversion, semantic refinement, and diagnostics |

## Frontend Scope

Owns:

- Collecting `TaggedTemplateExpression` (`sql\`...\``)
- Interpreting `dbMode` / `targets` / `bridge`
- Interpreting `runtimeProfile` per target
- Shallow folding of top-level `const`
- Collecting type-argument spans and existing annotation metadata
- Converting Rust suggestions into oxlint fixes

Does not own:

- SQL parsing
- PostgreSQL type resolution
- Nullability inference
- Host-specific SQL semantics
- Silently skipping unsupported patterns

## Analysis Flow

1. The frontend extracts query candidates.
2. Rust performs helper-aware lowering.
3. The query is parsed and normalized against the PostgreSQL 17 baseline.
4. PostgreSQL logical types are resolved from DB metadata and converted to TypeScript types according to the runtime profile.
5. Semantic refinement adjusts nullability and JSON shape.
6. The analyzer emits missing, incorrect, or invalid annotation diagnostics together with suggestions.

## Design Points

- Do not move SQL semantics into JavaScript.
- Keep bridge payloads narrow and versioned.
- Treat `host` (SQL client kind) and runtime type conversion as separate axes.
- Turn unsupported patterns into explicit diagnostics instead of silently skipping them.
- Keep source mapping stable from lowering through diagnostics.

More detail on extensibility and constraints is in [supported-scope.md](./supported-scope.md). See `report/` for deeper internal architecture notes.
