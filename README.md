# station-resolver-jp

[![crates.io](https://img.shields.io/crates/v/station-resolver-jp.svg)](https://crates.io/crates/station-resolver-jp)
[![docs.rs](https://img.shields.io/docsrs/station-resolver-jp)](https://docs.rs/station-resolver-jp)
[![CI](https://github.com/uiuifree/rust-station-resolver-jp/actions/workflows/ci.yaml/badge.svg)](https://github.com/uiuifree/rust-station-resolver-jp/actions/workflows/ci.yaml)
[![license](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Japanese station-access text parser — extracts walk/bus/car/train minutes from
job-posting access fields (e.g. `新宿駅より徒歩5分`) and resolves station
names against a caller-supplied station master.

日本語求人のアクセス欄(最寄駅からの所要時間)から**移動手段と分数**を
抽出し、駅名の表記ゆれを吸収して**駅 ID まで解決**するライブラリ。
求人検索サイトの「駅チカ」判定などに使う徒歩分数を、panic 経路のない
手書きパーサで取り出します(正規表現不使用)。

## インストール

```bash
cargo add station-resolver-jp
```

## 使い方

```rust
use station_resolver_jp::{AccessMode, AccessParser};

let parser = AccessParser::new();
let times = parser.parse("JR新宿駅より徒歩5分、バス15分");
assert_eq!((times[0].mode, times[0].minutes_min), (AccessMode::Walk, 5));
assert_eq!((times[1].mode, times[1].minutes_min), (AccessMode::Bus, 15));

// 最寄駅の徒歩分数(駅チカ判定用)
assert_eq!(parser.nearest_walk_minutes("A駅徒歩5分、B駅徒歩12分"), Some(5));
```

## 対応する表記(抜粋)

| 入力 | 抽出結果 |
|---|---|
| `新宿駅より徒歩5分` | 徒歩 5 分 |
| `徒歩５〜１０分` | 徒歩 5〜10 分(全角・範囲対応) |
| `バス15分` / `車で10分` / `電車で20分` | 手段を区別して抽出 |
| `自転車5分` | 自転車 5 分(「車」と誤読しない) |
| `駅徒歩すぐ` / `徒歩999分` | 抽出しない(fail-closed) |

## 駅名の解決(駅マスタは呼び出し側供給)

駅マスタは同梱しません。呼び出し側が `Station { id, name }` を供給すると、
表記ゆれ(「駅」サフィックス・全角英数字・「ヶ/ケ/が」など)を吸収して
駅 ID まで解決します。

```rust
use station_resolver_jp::{Station, StationMaster};

let master = StationMaster::new([
    Station { id: "1130208".into(), name: "新宿".into() },
    Station { id: "2600501".into(), name: "西武新宿".into() },
]);
// テキスト照合は最長一致(「西武新宿駅」を「新宿」と誤読しない)
assert_eq!(master.find_names("西武新宿駅より徒歩5分"), vec!["西武新宿"]);
// 表記ゆれを吸収して駅 ID へ
assert_eq!(master.resolve("新宿駅")[0].id, "1130208");
```

## 設計方針

- **精度優先(fail-closed)**: 手段語に隣接する分数のみを読み、確信の
  持てない表現は抽出しません
- **保守的な駅チカ判定**: `nearest_walk_minutes` は範囲(5〜10分)を
  上限側で評価し、複数駅では最寄(最小)を返します
- **業界非依存**: どのバーティカルの求人取り込みからも使い回せます
- **マスタ非同梱**: 駅マスタは呼び出し側供給。マスタの更新サイクルと
  再配布ライセンスをクレートから分離します
- **大量取り込み向け**: 解析・照合コストはテキスト長に線形で、マスタの
  件数に依存しません(索引照合)。解析器・マスタとも `&self` のみで
  並列安全なので、行単位の並列化は呼び出し側で自由です

住所から都道府県・市区町村の解決は
[jp-address-search](https://crates.io/crates/jp-address-search)、
給与テキストの解析は
[salary-parser-jp](https://crates.io/crates/salary-parser-jp) を参照。

## 開発

ビルド・テスト・品質ゲート(カバレッジ 100% 等)は [AGENTS.md](AGENTS.md) を参照。

## License

Apache-2.0
