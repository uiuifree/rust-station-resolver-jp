//! # station-resolver-jp — 日本語求人のアクセステキスト解析
//!
//! 求人票のアクセス欄(「新宿駅より徒歩5分」「最寄駅からバス15分」など)から
//! **移動手段と分数**を抽出し、駅名を呼び出し側供給の駅マスタへ解決する
//! ライブラリ。求人検索サイトの「駅チカ」判定などに使う徒歩分数の算出を
//! 想定している。
//!
//! ## 設計方針
//!
//! - **精度優先(fail-closed)**: 手段語(徒歩・バスなど)に隣接する分数のみを
//!   読む。「自転車5分」「電車で10分」の「車」を車移動と誤読しない。
//!   妥当範囲外の分数・逆転した範囲は黙って捨てる
//! - **監査可能**: [`normalize`] を公開しており、どの正準形から分数が読まれたかを
//!   突き合わせられる
//! - **業界非依存**: どのバーティカルの求人取り込みからも使い回せる
//!
//! ## 使い方
//!
//! ### 移動時間の抽出(P1)
//!
//! ```
//! use station_resolver_jp::{AccessMode, AccessParser};
//!
//! let parser = AccessParser::new();
//! let times = parser.parse("JR新宿駅より徒歩5分、バス15分");
//! assert_eq!(times.len(), 2);
//! assert_eq!((times[0].mode, times[0].minutes_min), (AccessMode::Walk, 5));
//! assert_eq!((times[1].mode, times[1].minutes_min), (AccessMode::Bus, 15));
//!
//! // 駅チカ判定用: 最寄駅の保守的な徒歩分数
//! assert_eq!(parser.nearest_walk_minutes("A駅徒歩5分、B駅徒歩12分"), Some(5));
//! ```
//!
//! ### 駅名の解決(P2)
//!
//! ```
//! use station_resolver_jp::{Station, StationMaster};
//!
//! // 駅マスタは呼び出し側が供給する(本クレートはデータを同梱しない)
//! let master = StationMaster::new([
//!     Station { id: "1130208".into(), name: "新宿".into() },
//! ]);
//! // テキスト中の「◯◯駅」をマスタと照合し、駅 ID まで解決できる
//! assert_eq!(master.find_names("JR新宿駅より徒歩5分"), vec!["新宿"]);
//! assert_eq!(master.resolve("新宿")[0].id, "1130208");
//! ```
//!
//! ## 段階計画
//!
//! - **P1(実装済み)**: 移動時間の抽出(徒歩・バス・車・自転車・電車)
//! - **P2(実装済み)**: 駅名の表記ゆれ解決・駅マスタ照合([`StationMaster`])。
//!   マスタデータは更新サイクルが本クレートと独立しているため同梱せず、
//!   呼び出し側が供給する

mod extract;
mod normalize;
mod station;

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

pub use normalize::normalize;
pub use station::{Station, StationMaster, normalize_station_name};

/// 既定の妥当範囲: 分数の下限。0 分は情報を持たないため除外する。
pub const DEFAULT_MIN_MINUTES: u32 = 1;
/// 既定の妥当範囲: 分数の上限。これを超える所要時間は誤記とみなす。
pub const DEFAULT_MAX_MINUTES: u32 = 180;
/// 既定の妥当範囲(1〜180 分)。
pub const DEFAULT_VALID_MINUTES: RangeInclusive<u32> = DEFAULT_MIN_MINUTES..=DEFAULT_MAX_MINUTES;

/// 移動手段。
///
/// [`Display`](std::fmt::Display) は日本語表記(「徒歩」など)を返す。
/// serde では `snake_case`(`"walk"` / `"bus"` / `"car"` / `"bicycle"` / `"train"`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    /// 徒歩。
    Walk,
    /// バス。
    Bus,
    /// 車。
    Car,
    /// 自転車。
    Bicycle,
    /// 電車。
    Train,
}

impl std::fmt::Display for AccessMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            Self::Walk => "徒歩",
            Self::Bus => "バス",
            Self::Car => "車",
            Self::Bicycle => "自転車",
            Self::Train => "電車",
        };
        write!(f, "{label}")
    }
}

/// 抽出された移動時間。
///
/// 「徒歩5〜10分」のような範囲は下限・上限の両方を持つ。JSONL 連携のため
/// serde に対応する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessTime {
    /// 移動手段。
    pub mode: AccessMode,
    /// 分数の下限。単一の分数の場合もここに入る。
    pub minutes_min: u32,
    /// 分数の上限。「〜」等で範囲が明示された場合のみ。
    pub minutes_max: Option<u32>,
}

impl AccessTime {
    /// 保守的な(大きい側の)分数を返す。
    ///
    /// 「徒歩5〜10分」を駅チカ判定(徒歩 10 分以内など)に使うとき、
    /// 精度優先の方針では上限の 10 分で判定すべきなので、その値を返す。
    /// 範囲でない場合は分数そのもの。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::AccessParser;
    ///
    /// let times = AccessParser::new().parse("徒歩5〜10分");
    /// assert_eq!(times[0].conservative_minutes(), 10);
    /// ```
    #[must_use]
    pub fn conservative_minutes(&self) -> u32 {
        self.minutes_max.unwrap_or(self.minutes_min)
    }
}

/// アクセステキストの解析器。
///
/// # Examples
///
/// ```
/// use station_resolver_jp::{AccessMode, AccessParser};
///
/// let times = AccessParser::new().parse("駅から徒歩5〜10分");
/// assert_eq!(times[0].mode, AccessMode::Walk);
/// assert_eq!((times[0].minutes_min, times[0].minutes_max), (5, Some(10)));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessParser {
    valid_minutes: RangeInclusive<u32>,
}

impl AccessParser {
    /// 既定の妥当範囲([`DEFAULT_VALID_MINUTES`] = 1〜180 分)で解析器を作る。
    #[must_use]
    pub fn new() -> Self {
        Self::with_valid_minutes(DEFAULT_VALID_MINUTES)
    }

    /// 妥当範囲を差し替えて解析器を作る。
    ///
    /// この範囲を外れる分数は誤記とみなして抽出しない。空の範囲
    /// (下限 > 上限)を渡すと何も抽出しない解析器になる。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::AccessParser;
    ///
    /// // 既定では 180 分超は誤記として捨てるが、範囲を広げれば拾える
    /// assert_eq!(AccessParser::new().parse("バス240分"), vec![]);
    /// let wide = AccessParser::with_valid_minutes(1..=600);
    /// assert_eq!(wide.parse("バス240分")[0].minutes_min, 240);
    /// ```
    #[must_use]
    pub fn with_valid_minutes(valid_minutes: RangeInclusive<u32>) -> Self {
        Self { valid_minutes }
    }

    /// 妥当範囲(分)を返す。
    #[must_use]
    pub fn valid_minutes(&self) -> &RangeInclusive<u32> {
        &self.valid_minutes
    }

    /// テキストから移動時間をすべて抽出する(出現順)。
    ///
    /// 手段語(徒歩・バス・車・自転車・電車)に隣接する分数のみを読む。
    /// 分数を伴わない手段語、妥当範囲外・範囲逆転・桁あふれの分数は
    /// 黙って捨てる(fail-closed)。抽出対象が無ければ空を返す。
    ///
    /// 計算量はテキスト長に線形。解析器は純粋なので、大量処理の並列化は
    /// 呼び出し側で行える。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::{AccessMode, AccessParser};
    ///
    /// let times = AccessParser::new().parse("自転車5分(車で3分)");
    /// // 「自転車」の中の「車」は車移動として誤読しない
    /// assert_eq!(times[0].mode, AccessMode::Bicycle);
    /// assert_eq!(times[1].mode, AccessMode::Car);
    /// ```
    #[must_use]
    pub fn parse(&self, text: &str) -> Vec<AccessTime> {
        extract::extract(&normalize(text), &self.valid_minutes)
    }

    /// 最寄駅の徒歩分数を返す(「駅チカ」判定などの入力用)。
    ///
    /// 徒歩の移動時間それぞれを保守的な分数
    /// ([`AccessTime::conservative_minutes`])に落とし、複数駅が並ぶ場合は
    /// 最小値(= 最寄駅)を返す。徒歩の記載が無ければ `None`。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::AccessParser;
    ///
    /// let parser = AccessParser::new();
    /// assert_eq!(parser.nearest_walk_minutes("A駅徒歩8分、B駅徒歩15分"), Some(8));
    /// // 範囲は上限側で判定(精度優先)
    /// assert_eq!(parser.nearest_walk_minutes("駅から徒歩5〜10分"), Some(10));
    /// // 車しか書かれていなければ徒歩分数は無い
    /// assert_eq!(parser.nearest_walk_minutes("車で10分"), None);
    /// ```
    #[must_use]
    pub fn nearest_walk_minutes(&self, text: &str) -> Option<u32> {
        self.parse(text)
            .iter()
            .filter(|time| time.mode == AccessMode::Walk)
            .map(AccessTime::conservative_minutes)
            .min()
    }
}

impl Default for AccessParser {
    fn default() -> Self {
        Self::new()
    }
}
