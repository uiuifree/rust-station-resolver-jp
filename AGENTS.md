# AGENTS.md — station-resolver-jp 開発ガイド(人間・AI エージェント共通)

日本語求人のアクセステキスト(「新宿駅より徒歩5分」など)から**移動手段と
分数**を抽出し、駅名を駅マスタへ解決する業界非依存ライブラリ。「駅チカ」
などのルール型タグ判定に使う徒歩分数の供給を想定。

## 段階計画

- **P1(実装済み)**: 移動時間の抽出(徒歩・バス・車・自転車・電車)、
  範囲(5〜10分)、`nearest_walk_minutes`(最寄駅の保守的な徒歩分数)
- **P2(実装済み)**: 駅名の表記ゆれ解決・駅マスタ照合(`StationMaster`)。
  マスタは**呼び出し側供給**で同梱しない — マスタは更新サイクルが
  独立しており、再配布条件もデータ提供元に従う必要があるため

## 責務境界

- **本リポジトリ**: アクセステキスト → `AccessTime`(手段 + 分数)、
  駅名 → 駅 ID(表記ゆれ吸収。マスタデータ自体は持たない)
- **呼び出し側**: どの欄を解析するか、行並列化(本クレートの解析器は
  純粋で並列安全)、駅マスタデータの調達・更新と `Station` への詰め替え、
  `nearest_walk_minutes` の値を使った「駅チカ」などのタグ判定
- **責務外**: 地理座標・路線検索・住所解決(jp-address-search の責務)

## 設計原則

- **精度優先(fail-closed)**: 手段語に隣接する分数のみを読む。
  「自転車5分」「電車で10分」の「車」を車移動と誤読しない(重なり判定で
  長い語を優先)。妥当範囲外・範囲逆転・桁あふれは黙って捨てる
- **panic 経路ゼロ**: `unwrap()` / `expect()` は本番パス禁止(テストのみ)。
  正規表現も使わない(手書きの文字走査)
- **監査可能**: `normalize()` を公開し、解析元の正準形を突き合わせられる

## SEO / AI 調整ポイント(メッセージングの一元管理)

クレートの「見え方」を調整するときは、下表の該当ファイルだけを触る。
概要文(1 行説明)を変えるときは 3 箇所(`Cargo.toml` の `description` /
README 冒頭 / `src/lib.rs` クレート doc 冒頭)を必ず同期する。

| 対象面 | ファイル | 調整内容 |
|---|---|---|
| crates.io 検索(SEO) | `Cargo.toml` | `description`(英語)・`keywords`(最大 5 個)・`categories` |
| GitHub / crates.io ランディング(SEO) | `README.md` | 冒頭の英語 1 文 + 日本語概要、対応表記テーブル、バッジ |
| docs.rs(人間・AI の API 参照) | `src/lib.rs` クレート doc | 使い方・設計方針。各公開項目に `# Examples` 見出し付き doctest |
| AI コーディングエージェント | `AGENTS.md`(本ファイル) | 責務境界・規約・段階計画。README と内容を重複させない |

## コマンド

```bash
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo machete
cargo llvm-cov --fail-under-lines 100 --fail-under-functions 100
```

## 絶対規約

- カバレッジ: 行・関数 100%(CI で強制)。新パターン追加時はテスト必須
- `unsafe` 禁止。デッドコード禁止。公開 API に日本語 doc コメント必須
- マジックナンバー禁止(妥当範囲・手段語はすべて名前付き定数)
- 手段語・ギャップ文字を追加するときは誤読パターンの回帰テストを添える

## 構成

| パス | 役割 |
|---|---|
| `src/normalize.rs` | 文字正規化(全角英数字・範囲区切り・装飾除去) |
| `src/extract.rs` | 手段語 + 隣接分数の抽出、重なり解決、妥当範囲検証 |
| `src/station.rs` | 駅名の表記ゆれ正規化・駅マスタ照合(マスタは呼び出し側供給) |
| `src/lib.rs` | 公開 API(`AccessParser` / `AccessTime` / `AccessMode` / `StationMaster` / `Station` / 正規化関数) |
| `tests/parse.rs` | 移動時間抽出のテーブルテスト |
| `tests/station.rs` | 駅名照合のテーブルテスト |
