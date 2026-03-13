# Build and Verification

> Japanese version: [build-and-verify.ja.md](./build-and-verify.ja.md)

This document is for repository contributors. `typedler` is not published to the public npm registry yet, so if you want to try it now, use `examples/oxlint-waddler-sample/` or the local build flow in this page.

## Build Targets

This repository builds the plugin package and the native loader package separately.

| Artifact | Description |
|---|---|
| `packages/typedler/dist/*.mjs` | JS plugin loaded by oxlint |
| `packages/typedler-native/*.node` | Native addon for local development |
| `npm/*/package.json` | Platform package manifests for npm publish |
| `npm/<platform>/*.node` | Platform binaries for npm publish |

## Build the Plugin

```bash
pnpm run build:typedler
```

Internally, `packages/typedler/scripts/build-plugin.ts` runs `tsc` and writes `dist/*.mjs`.

## Build the Native Package

```bash
pnpm run build:typedler-native
```

Internally, this runs `cargo build -p typedler-napi` and places the `.node` file for the current platform and architecture under `packages/typedler-native/`.

If you want a release build:

```bash
pnpm --dir packages/typedler-native build:release
```

## Prepare Platform Packages for npm Publish

```bash
pnpm run prepare:typedler-platform-package
```

This command syncs `npm/*/package.json` and copies the current platform's `.node` into `npm/<target>/`.

If you want a release build for a specific target:

```bash
pnpm --dir packages/typedler-native build:platform-package --target <target>
pnpm --dir npm/<target> pack
```

Example for Linux x64 gnu:

```bash
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-gnu
pnpm --dir npm/linux-x64-gnu pack
```

`build:platform-package` performs all of the following:

- Syncs `npm/*/package.json`
- Builds `typedler-napi` in release mode for the requested target
- Places the resulting `.node` into `npm/<target>/`
- Also places it into `packages/typedler-native/` only when the current host matches the requested target

### Build a Linux musl Target

musl targets need some setup first.

```bash
rustup target add x86_64-unknown-linux-musl
# Ubuntu / GitHub Actions
sudo apt-get update && sudo apt-get install -y musl-tools
# Arch Linux
sudo pacman -S --needed musl
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-musl
```

After the build, confirm that the binary did not fall back to glibc.

```bash
objdump -p target/x86_64-unknown-linux-musl/release/libtypedler_napi.so | rg NEEDED
```

Expected:

- `NEEDED libc.so`
- `NEEDED libgcc_s.so.1`

Things to avoid:

- `NEEDED libc.so.6`
- `NEEDED ld-linux-*`

### Platform Package Builds in GitHub Actions

`.github/workflows/build-native-platform-packages.yml` runs builds across runners.

| Runner | Target |
|---|---|
| `macos-15` | `darwin-arm64` |
| `macos-15-intel` | `darwin-x64` |
| `ubuntu-24.04-arm` | `linux-arm64-gnu`, `linux-arm64-musl` |
| `ubuntu-24.04` | `linux-x64-gnu`, `linux-x64-musl` |
| `windows-11-arm` | `win32-arm64-msvc` |
| `windows-latest` | `win32-x64-msvc` |

## Pre-publish Checklist for npm

Before a production publish, check the following:

- `packages/typedler/README.md` and `packages/typedler/LICENSE` exist
- `packages/typedler/package.json` contains `description`, `keywords`, `repository`, `bugs`, `license`, and `engines.node`
- `packages/typedler-native/package.json` and `npm/*/package.json` agree on `optionalDependencies`
- Linux `npm/<target>/package.json` includes `libc`
- Trusted publishing is configured on the npm side for `.github/workflows/publish-npm-release.yml`
- `pnpm pack` tarballs have been inspected with `tar -tzf`, including README / LICENSE / dist / loader / addon contents

External prerequisites for trusted publishing:

- Register `typedler`, `typedler-native`, and every `typedler-native-*` package on npm with the same GitHub repository / workflow as a trusted publisher
- Use GitHub-hosted runners
- Grant the publish job `id-token: write`
- Run on a runtime that satisfies npm trusted publishing requirements, such as Node 24

## Prepare Only the Sample Flow

```bash
pnpm --dir examples/oxlint-waddler-sample build:bridge
```

This runs the plugin build and native build back to back.

## Common Verification Commands

| Command | Purpose |
|---|---|
| `pnpm lint` | Lint workflow for the sample package |
| `pnpm typecheck` | Typecheck for the plugin and sample |
| `pnpm test` | Plugin build, native build, Vitest, and sample E2E |
| `bash .agents/skills/code-change-verification/scripts/verify.sh` | Repo-standard Rust / JS / test verification order |

## Running Tests

### Run the Full Impact Check

```bash
pnpm test
```

This runs plugin build -> native build -> Vitest -> sample E2E. Use it for normal regression checks.

### Run the Repo-standard Verification Order

```bash
bash .agents/skills/code-change-verification/scripts/verify.sh
```

It runs the following steps:

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. `cargo test --workspace --all-features`
4. `pnpm lint`
5. `pnpm typecheck`
6. `pnpm test`

Use this before review or before committing.

### Run Only the Plugin Unit Tests

```bash
pnpm run build:typedler
pnpm run build:typedler-native
pnpm exec vitest run packages/typedler/test/*.test.ts
```

Use this when you want a faster check for frontend extraction, config, or bridge changes.

### Run Only the Rust Core Tests

```bash
cargo test --workspace --all-features
```

This runs the Phase 0-6 contract tests and unit tests. Use it for regressions in lowering, DB-assisted analysis, semantic refinement, and annotation diagnostics on the Rust side.

### Run Only the Sample E2E

```bash
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

This verifies the following:

- Raw queries report `missing_type_annotation` together with `expected` / `actual` notes
- Invalid queries become explicit diagnostics
- Incorrect annotations receive replacement suggestions
- Generated annotated files pass lint
- TypeScript typecheck succeeds
- The generated types match runtime values under postgres.js

### Run Only Part of the Sample

| Command | Verification |
|---|---|
| `pnpm --dir examples/oxlint-waddler-sample lint:raw` | Raw scenarios become missing-annotation errors with expected/actual notes |
| `pnpm --dir examples/oxlint-waddler-sample lint` | Generated scenarios pass cleanly |
| `pnpm --dir examples/oxlint-waddler-sample typecheck` | Generated annotations match TypeScript inference |
| `pnpm --dir examples/oxlint-waddler-sample smoke` | Executes against PostgreSQL and verifies postgres.js runtime types |

`typecheck` and `smoke` both call `generate:types` internally, so they regenerate artifacts even if local generated files are stale.

## Commands That Need a DB

The following commands require a local PostgreSQL 17 instance:

- `pnpm typecheck`
- `pnpm test`
- `pnpm --dir examples/oxlint-waddler-sample check:e2e`
- `bash .agents/skills/code-change-verification/scripts/verify.sh`

To start the DB with Compose:

```bash
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
```

The plugin and the sample scripts now auto-load the nearest `.env`, so repo-local contributor flows no longer need manual `export` as the primary path. Existing process environment variables still win, and the current Rust fallback remains aligned with the Compose credentials for backward compatibility.

For `examples/oxlint-waddler-sample`, the local scripts additionally default `SQL_ANALYZER_DB_SEARCH_PATH` to `oxlint_waddler_sample,public` when it is unset. For long-lived or shared environments, prefer `PGPASSFILE` / `.pgpass` over storing `PGPASSWORD` in `.env`.

## Paths oxlint Reads After a Build

The sample uses `jsPlugins: ["typedler"]`. If you change the source and forget to rebuild `typedler` and `typedler-native`, oxlint keeps reading stale artifacts.

## Inspect Tarballs

Check package-root README / LICENSE files and native-loader contents through the tarballs before publishing.

```bash
pnpm --dir packages/typedler pack
tar -tzf packages/typedler/typedler-0.1.0.tgz | rg '^package/(README.md|LICENSE|dist/)'

pnpm --dir packages/typedler-native pack
tar -tzf packages/typedler-native/typedler-native-0.1.0.tgz | rg '^package/(README.md|LICENSE|index.js|index.d.ts)$'

pnpm --dir npm/linux-x64-gnu pack
tar -tzf npm/linux-x64-gnu/typedler-native-linux-x64-gnu-0.1.0.tgz | rg '^package/(package.json|typedler-native.linux-x64-gnu.node)$'
```

Checkpoints:

- The `typedler` tarball contains `README.md`, `LICENSE`, and `dist/*`
- The `typedler-native` tarball contains `README.md`, `LICENSE`, `index.js`, and `index.d.ts`, and does not accidentally include a host-specific `.node`
- Each platform tarball contains only the matching `.node`

## Production Publish in GitHub Actions

Use `.github/workflows/publish-npm-release.yml` for production publish to npmjs.org. The workflow builds every platform package on GitHub-hosted runners, gathers the artifacts into a single publish job, and then runs `pnpm run publish:npm-release --provenance`.

`workflow_dispatch` inputs:

| Input | Description |
|---|---|
| `dry_run` | Runs only `npm publish --dry-run` |
| `npm_tag` | Explicit dist-tag to publish under |

Local `pnpm run publish:npm-release` is for Verdaccio or local dry runs. npm trusted publishing itself only works from GitHub Actions.

## Try Publish -> Install Through Verdaccio

If you want to exercise registry publish with workspace-based contents, publishing packed tarballs to Verdaccio is the safest path.

> Note: `npm install typedler` in this section is only for local registry verification through Verdaccio. `typedler` is not published to the public npm registry yet.

```bash
docker run -it --rm --name typedler-verdaccio -p 4873:4873 verdaccio/verdaccio
```

In another terminal:

```bash
export TYPEDLER_VERDACCIO_REGISTRY=http://127.0.0.1:4873/
export TYPEDLER_NPMRC=/tmp/typedler-verdaccio.npmrc

npm adduser --registry "$TYPEDLER_VERDACCIO_REGISTRY" --auth-type=legacy --userconfig "$TYPEDLER_NPMRC"
pnpm run build:typedler
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-gnu
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-musl
pnpm --dir npm/linux-x64-gnu pack
pnpm --dir npm/linux-x64-musl pack
pnpm --dir packages/typedler-native pack
pnpm --dir packages/typedler pack
npm publish npm/linux-x64-gnu/typedler-native-linux-x64-gnu-0.1.0.tgz --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
npm publish npm/linux-x64-musl/typedler-native-linux-x64-musl-0.1.0.tgz --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
npm publish packages/typedler-native/typedler-native-0.1.0.tgz --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
npm publish packages/typedler/typedler-0.1.0.tgz --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
```

Verify installation in an isolated temp directory:

```bash
mkdir -p /tmp/typedler-verdaccio-install
cd /tmp/typedler-verdaccio-install
npm install typedler --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
node -e 'require("typedler-native"); console.log("typedler-native loaded")'
node --input-type=module -e 'await import("typedler"); console.log("typedler loaded")'
```
