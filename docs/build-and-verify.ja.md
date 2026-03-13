# ビルドと検証

> English version: [build-and-verify.md](./build-and-verify.md)

このドキュメントはリポジトリ開発者向けです。`typedler` は公開 npm registry にまだ publish していないため、今すぐ試したい場合は `examples/oxlint-waddler-sample/` か、このページのローカル build 手順を使ってください。

## ビルド対象

このリポジトリでは plugin package と native loader package を別々にビルドします。

| 成果物 | 説明 |
|---|---|
| `packages/typedler/dist/*.mjs` | oxlint が読む JS plugin |
| `packages/typedler-native/*.node` | ローカル開発用 native addon |
| `npm/*/package.json` | npm publish 用 platform package manifest |
| `npm/<platform>/*.node` | npm publish 用 binary |

## plugin をビルドする

```bash
pnpm run build:typedler
```

内部では `packages/typedler/scripts/build-plugin.ts` が `tsc` を実行し、`dist/*.mjs` を生成します。

## native package をビルドする

```bash
pnpm run build:typedler-native
```

内部では `cargo build -p typedler-napi` を行い、現在の platform/arch に対応する `.node` を `packages/typedler-native/` に配置します。

release build にしたい場合:

```bash
pnpm --dir packages/typedler-native build:release
```

## npm publish 用の platform package を準備する

```bash
pnpm run prepare:typedler-platform-package
```

このコマンドは `npm/*/package.json` を同期し、現在の platform 向け `.node` を `npm/<target>/` にコピーします。

特定 target の platform package を release build したい場合:

```bash
pnpm --dir packages/typedler-native build:platform-package --target <target>
pnpm --dir npm/<target> pack
```

例（Linux x64 gnu）:

```bash
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-gnu
pnpm --dir npm/linux-x64-gnu pack
```

`build:platform-package` は次をまとめて実行します。

- `npm/*/package.json` の同期
- 指定 target 向け `typedler-napi` release build
- `npm/<target>/` への `.node` 配置
- current platform と target が一致する場合のみ `packages/typedler-native/` にも配置

### Linux musl target のビルド

musl target を作る場合は事前準備が必要です。

```bash
rustup target add x86_64-unknown-linux-musl
# Ubuntu / GitHub Actions
sudo apt-get update && sudo apt-get install -y musl-tools
# Arch Linux
sudo pacman -S --needed musl
pnpm --dir packages/typedler-native build:platform-package --target linux-x64-musl
```

ビルド後は glibc に落ちていないことを確認します。

```bash
objdump -p target/x86_64-unknown-linux-musl/release/libtypedler_napi.so | rg NEEDED
```

期待する結果:

- `NEEDED libc.so`
- `NEEDED libgcc_s.so.1`

避けるべきもの:

- `NEEDED libc.so.6`
- `NEEDED ld-linux-*`

### GitHub Actions での platform package ビルド

`.github/workflows/build-native-platform-packages.yml` が各 runner でビルドを実行します。

| Runner | Target |
|---|---|
| `macos-15` | `darwin-arm64` |
| `macos-15-intel` | `darwin-x64` |
| `ubuntu-24.04-arm` | `linux-arm64-gnu`、`linux-arm64-musl` |
| `ubuntu-24.04` | `linux-x64-gnu`、`linux-x64-musl` |
| `windows-11-arm` | `win32-arm64-msvc` |
| `windows-latest` | `win32-x64-msvc` |

## npm publish 前の確認チェックリスト

本番 publish の前に次を確認します。

- `packages/typedler/README.md` と `packages/typedler/LICENSE` が存在すること
- `packages/typedler/package.json` に `description`、`keywords`、`repository`、`bugs`、`license`、`engines.node` があること
- `packages/typedler-native/package.json` の `optionalDependencies` と `npm/*/package.json` が一致していること
- Linux target の `npm/<target>/package.json` に `libc` が入っていること
- `.github/workflows/publish-npm-release.yml` の trusted publishing が npm 側で設定済みであること
- `pnpm pack` した tarball を `tar -tzf` で確認し、README / LICENSE / dist / loader / addon の混入有無を見てから publish すること

trusted publishing の外部前提:

- npm 側で `typedler`、`typedler-native`、各 `typedler-native-*` package に同じ GitHub repository / workflow を trusted publisher として登録する
- GitHub-hosted runner を使う
- publish job に `id-token: write` 権限を付ける
- Node 24 系など npm trusted publishing 要件を満たすランタイムで実行する

## sample だけをまとめて準備する

```bash
pnpm --dir examples/oxlint-waddler-sample build:bridge
```

このコマンドは plugin build と native build を続けて実行します。

## よく使う検証コマンド

| コマンド | 内容 |
|---|---|
| `pnpm lint` | sample package の lint workflow |
| `pnpm typecheck` | plugin と sample の typecheck |
| `pnpm test` | plugin build、native build、Vitest、sample e2e |
| `bash .agents/skills/code-change-verification/scripts/verify.sh` | Rust / JS / test 系を repo 標準順でまとめて実行 |

## テストの実行

### 変更影響を一通り確認したい

```bash
pnpm test
```

plugin build → native build → Vitest → sample e2e の順で実行します。通常の回帰確認はこれを使います。

### repo 標準の検証順で確認したい

```bash
bash .agents/skills/code-change-verification/scripts/verify.sh
```

次の順で実行します。

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. `cargo test --workspace --all-features`
4. `pnpm lint`
5. `pnpm typecheck`
6. `pnpm test`

レビュー前やコミット前に使います。

### plugin の unit test だけを回したい

```bash
pnpm run build:typedler
pnpm run build:typedler-native
pnpm exec vitest run packages/typedler/test/*.test.ts
```

frontend extraction・config・bridge 周りの変更を素早く確認したいときに使います。

### Rust core のテストだけを回したい

```bash
cargo test --workspace --all-features
```

Phase 0〜6 の契約テストと unit test を実行します。Rust 側の lowering・DB-assisted analysis・semantic refinement・annotation diagnostics の回帰確認に使います。

### sample E2E だけを回したい

```bash
pnpm --dir examples/oxlint-waddler-sample check:e2e
```

次を確認します。

- raw query で `missing_type_annotation` と `expected` / `actual` note が出ること
- invalid query で明示診断に落ちること
- incorrect annotation に replacement suggestion が出ること
- generated annotation 付きファイルが lint を通ること
- TypeScript typecheck が通ること
- postgres.js ランタイムで generated 型と runtime 型が一致していること

### sample の一部だけを回したい

| コマンド | 確認内容 |
|---|---|
| `pnpm --dir examples/oxlint-waddler-sample lint:raw` | raw scenario が未注釈エラーと expected/actual note になること |
| `pnpm --dir examples/oxlint-waddler-sample lint` | generated scenario が clean に通ること |
| `pnpm --dir examples/oxlint-waddler-sample typecheck` | generated 型注釈と TypeScript 推論の整合 |
| `pnpm --dir examples/oxlint-waddler-sample smoke` | PostgreSQL に対して実行し、postgres.js の実ランタイム型まで確認 |

`typecheck` と `smoke` は内部で `generate:types` を呼ぶため、手元の生成物が古くても再生成されます。

## DB が必要なコマンド

次のコマンドは local PostgreSQL 17 が必要です。

- `pnpm typecheck`
- `pnpm test`
- `pnpm --dir examples/oxlint-waddler-sample check:e2e`
- `bash .agents/skills/code-change-verification/scripts/verify.sh`

DB を Compose で立ち上げる場合:

```bash
cp .env.example .env
docker compose -f infra/docker-compose.pg17.yml up -d
```

plugin と sample script は最寄りの `.env` を自動読込するようになったため、repo ローカルの開発フローでは手動 `export` を主導線にしなくてよくなりました。既存の process environment はそのまま優先され、後方互換のため Rust 側の現在のフォールバック値も Compose の認証情報に合わせたままです。

`examples/oxlint-waddler-sample` では、ローカル script 側で `SQL_ANALYZER_DB_SEARCH_PATH=oxlint_waddler_sample,public` も未設定時の既定値になります。長く使う環境や共有環境では、`PGPASSWORD` を `.env` に置くより `PGPASSFILE` / `.pgpass` を優先してください。

## ビルド後に oxlint が読むパス

sample は `jsPlugins: ["typedler"]` を使います。source を変えた後に `typedler` と `typedler-native` のビルドを忘れると、古い artifact が読まれます。

## tarball の確認

package root の README / LICENSE や native loader の中身は、publish 前に tarball で確認します。

```bash
pnpm --dir packages/typedler pack
tar -tzf packages/typedler/typedler-0.1.0.tgz | rg '^package/(README.md|LICENSE|dist/)'

pnpm --dir packages/typedler-native pack
tar -tzf packages/typedler-native/typedler-native-0.1.0.tgz | rg '^package/(README.md|LICENSE|index.js|index.d.ts)$'

pnpm --dir npm/linux-x64-gnu pack
tar -tzf npm/linux-x64-gnu/typedler-native-linux-x64-gnu-0.1.0.tgz | rg '^package/(package.json|typedler-native.linux-x64-gnu.node)$'
```

確認ポイント:

- `typedler` tarball に `README.md`、`LICENSE`、`dist/*` が入っている
- `typedler-native` tarball に `README.md`、`LICENSE`、`index.js`、`index.d.ts` が入り、host 固有の `.node` が混入していない
- platform tarball に対応する `.node` だけが入っている

## GitHub Actions で本番 publish する

npmjs.org への本番 publish は `.github/workflows/publish-npm-release.yml` を使います。workflow は全 platform package を GitHub-hosted runner でビルドし、artifact を publish job に集約してから `pnpm run publish:npm-release --provenance` を実行します。

`workflow_dispatch` inputs:

| input | 説明 |
|---|---|
| `dry_run` | `npm publish --dry-run` だけを行う |
| `npm_tag` | dist-tag を明示したいときに使う |

local の `pnpm run publish:npm-release` は Verdaccio や手元 dry-run 向けです。npm trusted publishing 自体は GitHub Actions 上でのみ成立します。

## Verdaccio で publish → install を試す

workspace 依存の内容で registry publish を試したい場合は、`pnpm pack` した tarball を Verdaccio に publish するのが安全です。

> 注: ここでの `npm install typedler` は Verdaccio を使ったローカル registry 検証です。公開 npm にはまだ `typedler` を publish していません。

```bash
docker run -it --rm --name typedler-verdaccio -p 4873:4873 verdaccio/verdaccio
```

別 terminal で:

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

install 側は temp dir で分離して確認します。

```bash
mkdir -p /tmp/typedler-verdaccio-install
cd /tmp/typedler-verdaccio-install
npm install typedler --registry "$TYPEDLER_VERDACCIO_REGISTRY" --userconfig "$TYPEDLER_NPMRC"
node -e 'require("typedler-native"); console.log("typedler-native loaded")'
node --input-type=module -e 'await import("typedler"); console.log("typedler loaded")'
```
