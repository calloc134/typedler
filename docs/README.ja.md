# ドキュメント

> English version: [README.md](./README.md)

このディレクトリは利用者向けのドキュメントをまとめています。

## まず読むもの

| ドキュメント | 内容 |
|---|---|
| [npm-install.ja.md](./npm-install.ja.md) | npm からの想定インストール手順。まだ公開していません |
| [getting-started.ja.md](./getting-started.ja.md) | セットアップと最初の動作確認 |
| [oxlint-configuration.ja.md](./oxlint-configuration.ja.md) | oxlint への組み込み方と全 option の説明 |

## 詳細を確認したいとき

| ドキュメント | 内容 |
|---|---|
| [supported-scope.ja.md](./supported-scope.ja.md) | 対応している SQL / helper / degrade path の一覧 |
| [supported-sql-and-samples.ja.md](./supported-sql-and-samples.ja.md) | sample が実際にカバーしている SQL とソース参照 |
| [architecture.ja.md](./architecture.ja.md) | frontend / native loader / Rust core の役割分担と解析の流れ |

## リポジトリ開発者向け

| ドキュメント | 内容 |
|---|---|
| [build-and-verify.ja.md](./build-and-verify.ja.md) | plugin / native package のビルド、npm publish 準備、検証コマンド |

## 補足

- `typedler` は公開 npm registry にまだ publish していません。今すぐ試したい場合は `examples/oxlint-waddler-sample/` を使ってください。
- `examples/oxlint-waddler-sample/` に最小の動作例があります。
- typedler は最寄りの `.env` を自動読込するようになりました。repo ローカルでは root の `.env.example` を出発点にしてください。
- 既存の process environment はそのまま優先されるため、CI や一時的な上書きのために rule config を増やす必要はありません。
- 内部アーキテクチャや実装状況の詳細は `report/` を参照してください。
