# Environment Loading Strategy

## 結論

今回の落とし所は「JS 側で最寄りの `.env` を自動読込する」です。

- 採用: `packages/typedler` の rule 実行前に `.env` を自動読込する
- 補完: repo ローカル sample の Node script も同じ `.env` 読込 helper を使う
- 不採用: `.oxlintrc.json` に接続情報を入れる
- 今回は見送り: Rust core に `DATABASE_URL` や `pg_service.conf` / `.pgpass` 対応を追加する

## 背景

直前の状態では、repo ローカルの `docker-compose.pg17.yml` と Rust core / sample harness の既定値が一致していたため、`PG*` を明示設定しなくても動いて見える場面がありました。

その状態に対して docs だけで `export` を増やすと、次の問題が残ります。

- editor 連携では毎回の `export` を期待できない
- oxlint rule の利用者にとって、接続設定の置き場所が分かりにくい
- local DX の説明が長くなり、README / docs の差分が膨らみやすい

## 選択肢の比較

### 1. JS フロントエンド側で `.env` を自動読込する

採用しました。

理由:

- oxlint plugin は Node 上で動き、Rust core と同一プロセスなので、JS 側で env を整えれば Rust 側はそのまま読める
- rule config や bridge contract を広げずに済む
- editor / CLI / sample script の UX を改善できる
- 接続情報の所有を process environment に留められる

### 2. `.oxlintrc.json` に接続情報を入れる

今回は不採用です。

理由:

- rule config に接続情報、とくにパスワードを持ち込みたくない
- oxlint rule の責務として重すぎる
- bridge contract や request schema の拡張まで波及する
- repo の「JS 側を薄く保つ」という方針とも相性が悪い

### 3. Rust core に `DATABASE_URL` や `pg_service.conf` / `.pgpass` 対応を入れる

今回は見送りです。

理由:

- `DATABASE_URL` だけでは editor / CLI で `.env` をどう読み込むかの問題は残る
- `pg_service.conf` / `.pgpass` は運用面では良いが、今の最小差分としては Rust 側の接続解釈を広げすぎる
- oxlint rule の主導線として先に解くべきなのは「設定をどこに置くか」より「いつ process env に反映するか」

ただし将来案としては有力です。特に `PGPASSWORD` を長期保存したくない運用では、`PGPASSFILE` / `.pgpass` や service 名ベースの導線は検討価値があります。

## 実装方針

- `packages/typedler/src/env.ts` に `.env` 探索 helper を追加
- lint 対象ファイルから親ディレクトリ方向へたどり、最初に見つかった `.env` を 1 回だけ `process.loadEnvFile()` で読む
- 既存の process environment は Node 側の仕様どおり上書きしない
- `examples/oxlint-waddler-sample` の Node script も同じ helper を使う

これにより、rule config は DB 接続情報を持たず、JS 側は「process env を整える」だけに留まります。接続解釈と DB access 自体は引き続き Rust core が担当します。

## 現時点で残すもの

- Rust core の repo ローカル向け既定値
- sample harness の `SQL_ANALYZER_DB_SEARCH_PATH` 既定値
- `PG*` + `SQL_ANALYZER_DB_*` を使う現在の接続契約

これらは後方互換のために残しますが、README / docs の主導線は `.env` に切り替えます。

## 運用上の注意

- ローカル開発では `.env.example` から始める
- CI や一時的な切り替えでは既存の process environment をそのまま使う
- 長期運用や共有環境では、可能なら `PGPASSFILE` / `.pgpass` を優先し、`PGPASSWORD` を `.env` に固定しない
