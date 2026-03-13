# typedler npm publish status

更新日: 2026-03-12

## 結論

現状は **repo 側の公開準備はかなり整ったが、npm 側 trusted publisher 登録と最終実行までは未完了** という評価です。

> 注: `typedler` は公開 npm registry にまだ publish していません。本書にある `npm install typedler` は Verdaccio を使ったローカル registry 検証です。今すぐ試したい場合は `examples/oxlint-waddler-sample/` を使ってください。

- 配布方式そのものは妥当
- `typedler-native` root package は universal wrapper に寄せた
- `packages/typedler` / `packages/typedler-native` に package root の README / LICENSE を置いた
- `typedler` / `typedler-native` に公開 metadata と `engines.node` を追加した
- `npm/*/package.json` は generator 管理のまま `os` / `cpu` / `libc` を維持しつつ metadata を補強した
- trusted publishing 用 GitHub Actions workflow を追加した
- Linux x64 gnu は local build・pack・install・load まで確認済み
- Linux x64 musl は local build・pack まで確認済み
- publish 順は script で固定できるようにした
- ただし npm 側 trusted publisher 登録、GitHub Actions artifact 実物確認、musl 実 runtime load は未確認

## 公開単位

- `typedler`
  - `oxlint` plugin package
- `typedler-native`
  - thin wrapper package
  - current host の local `.node` があればそれを読む
  - なければ optional dependency の platform package を読む
- `typedler-native-*`
  - `npm/` 配下に置く platform package
  - publish 対象の `.node` はここだけに入れる

## 今回の修正

- `typedler` / `typedler-native` package metadata を補強
  - `description`、`keywords`、`repository`、`bugs`、`license`、`engines.node` を追加
  - `typedler` には互換性余地として `main` も追加
  - unscoped package で冗長だった `publishConfig.access` は削除
- package root README / LICENSE を追加
  - `packages/typedler/README.md`
  - `packages/typedler/LICENSE`
  - `packages/typedler-native/README.md`
  - `packages/typedler-native/LICENSE`
- platform package manifest generator を更新
  - `packages/typedler-native/package.json` の `optionalDependencies` はそのまま維持
  - `npm/*/package.json` は `os` / `cpu` / `libc` を維持したまま `description`、`repository`、`bugs`、`engines.node` を追加
- `typedler-native` tarball から host 固有 `.node` を除外
  - `packages/typedler-native/package.json` の `files` から `*.node` を外した
  - local 開発用に `packages/typedler-native/*.node` を置く挙動は維持
  - ただし publish tarball には含めない
- native build script の artifact 検出を強化
  - `cargo build` の JSON message から生成物を拾う
  - 期待位置に無い場合も target 出力配下を探索する
  - これにより `linux-x64-musl` / `linux-arm64-musl` での fixed path 前提を弱めた
- publish 順の script を追加
  - `pnpm run publish:npm-release --target <platform>... [--registry ...] [--userconfig ...] [--dry-run] [--provenance]`
  - default では `typedler-native` の optionalDependencies に並ぶ全 target を要求する
  - partial な検証 publish は `--allow-partial-targets` を付けて明示する
  - `typedler` は publish 前に script 内で build する
  - publish 順は `typedler-native-<platform>` -> `typedler-native` -> `typedler`
- trusted publishing workflow を追加
  - `.github/workflows/publish-npm-release.yml`
  - GitHub-hosted runner + `id-token: write` 前提
  - platform package build artifact を publish job に集約してから本番 publish する

## 現在の workspace 構成

- `packages/typedler`
  - publish 対象の JS plugin
- `packages/typedler-native`
  - local build と native loader の責務
- `npm/*`
  - platform package manifest と binary の配置先
- `scripts/publish-npm-release.ts`
  - pack + publish 順固定用 script

## build / pack コマンド

- current host addon を local 用に作る
  - `pnpm run build:typedler-native`
- platform package を作る
  - `pnpm --dir packages/typedler-native build:platform-package --target <target>`
- root wrapper tarball を作る
  - `pnpm --dir packages/typedler-native pack`
- plugin tarball を作る
  - `pnpm --dir packages/typedler pack`

## publish コマンド

tarball publish を前提にし、publish 順は script に寄せます。

default では full release 用の entrypoint として扱い、`typedler-native` の optionalDependencies と target 集合が一致しないと fail します。

例:

- `pnpm run publish:npm-release --target linux-x64-gnu --dry-run --allow-partial-targets`
- `pnpm run publish:npm-release --target linux-x64-gnu --registry http://127.0.0.1:4873/ --userconfig /tmp/typedler-verdaccio.npmrc`

複数 platform をまとめる場合:

- `pnpm run publish:npm-release --target linux-x64-gnu --target linux-x64-musl --target darwin-arm64 --registry <registry>`

前提:

- 各 `npm/<target>/` に対応する `.node` がすでに置かれていること
- `npm/<target>/package.json` の version が `typedler-native` と一致していること
- `typedler-native` の optionalDependencies と `npm/*` manifest が整合していること
- `typedler` は script 内で build してから pack すること
- root package は `pnpm pack` 時に workspace version 展開済み tarball を publish すること

`--dry-run` について:

- `npm publish --dry-run` は offline mode で実行する
- したがって確認できるのは tarball 構造と local publish shape まで
- registry 到達性、認証、publish 権限の確認は含まない

## 2026-03-11 手元確認

確認済み:

- GNU:
  - `pnpm --dir packages/typedler-native build:platform-package --target linux-x64-gnu`
  - `pnpm --dir npm/linux-x64-gnu pack`
  - Verdaccio (`http://127.0.0.1:4873/`) に `typedler-native-linux-x64-gnu` -> `typedler-native` -> `typedler` を publish
  - clean dir で `npm install typedler --registry http://127.0.0.1:4873/ --userconfig /tmp/typedler-verdaccio.npmrc`
  - `node -e 'require("typedler-native"); console.log("typedler-native loaded")'`
  - `node --input-type=module -e 'await import("typedler"); console.log("typedler loaded")'`
- musl:
  - `pnpm --dir packages/typedler-native build:platform-package --target linux-x64-musl`
  - `pnpm --dir npm/linux-x64-musl pack`
- Verdaccio (`http://127.0.0.1:4873/`) で `typedler-native-linux-x64-gnu` -> `typedler-native-linux-x64-musl` -> `typedler-native` -> `typedler` の順で publish
- `pnpm --dir packages/typedler-native pack`
- `pnpm --dir packages/typedler pack`

install 後の依存解決では `typedler -> typedler-native -> typedler-native-linux-x64-gnu` を確認済みです。

## まだ未確認のもの

後回しにするもの:

- npm 側 trusted publisher 登録
- GitHub Actions matrix 実走後の artifact 実物確認
- Alpine など musl 実環境での `npm install typedler` と `require("typedler-native")`

未確認のまま残るもの:

- macOS / Windows / arm64 の実 build 成功
- `linux-arm64-musl` を含む runner 上での build 再確認

## 現時点の表現

現時点で正確に言えるのは次です。

- multi-platform release の導線は repo に入った
- wrapper tarball の platform 依存混入は解消した
- package root README / LICENSE と npm metadata の不足は解消した
- repo 側の trusted publishing workflow は入った
- local Linux x64 gnu は install / load まで進んだ
- local Linux x64 musl は build / pack まで進んだ
- ただし npm registry 上の trusted publisher 設定と最終公開はまだ

## 次にやること

- GitHub Actions matrix を 1 回実走して各 artifact を確認する
- Alpine など musl 実 runtime で install/load を確認する
- macOS / Windows / arm64 の実 build 結果を埋める

総評としては、**配布設計は通っており、wrapper package の形も整理できた。ただし最終公開前チェックがまだ数件残っている** です。
