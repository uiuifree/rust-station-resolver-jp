//! 駅名の表記ゆれ解決と駅マスタ照合(P2)。
//!
//! マスタデータは同梱せず、呼び出し側が供給する。駅マスタは更新サイクルが
//! 本クレートと独立しており、再配布条件もデータ提供元に従う必要があるため、
//! データの選定・更新は呼び出し側の責務とする。
//! 本モジュールは表記ゆれの吸収と照合のみを担う。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::normalize::{is_decoration, to_ascii_alnum};

/// テキスト照合時に「駅」から遡る駅名の最大文字数(正規化後)。
/// 日本の駅名は正規化後この長さを超えない
/// (最長級: 「南阿蘇水の生まれる里白水高原」= 14 文字)。
const MAX_STATION_NAME_CHARS: usize = 20;

/// 駅名サフィックス。正規化で末尾の 1 文字だけを取り除く(「駅家駅」→「駅家」)。
const STATION_SUFFIX: char = '駅';

/// 駅名を照合用の正準形へ正規化する。
///
/// 全角英数字の半角化、空白・装飾記号の除去、よくある表記ゆれ
/// (「ヶ/ヵ/ケ/ガ」→「が」、「ノ」→「の」、「ツ」→「つ」)の統一、
/// 末尾の「駅」1 文字の除去を行う。出力は照合専用であり表示用ではない
/// (「市ヶ谷」→「市が谷」のように公式表記とは一致しない)。
/// [`StationMaster`] の索引と照合はすべてこの正準形で行うため、
/// どの表記が同一視されるかをこの関数で監査できる。
///
/// # Examples
///
/// ```
/// use station_resolver_jp::normalize_station_name;
///
/// assert_eq!(normalize_station_name("市ケ谷駅"), "市が谷");
/// assert_eq!(normalize_station_name("江ノ島"), "江の島");
/// assert_eq!(normalize_station_name("ＹＲＰ野比"), "YRP野比");
/// // 末尾の「駅」だけを取り除く
/// assert_eq!(normalize_station_name("駅家駅"), "駅家");
/// ```
#[must_use]
pub fn normalize_station_name(name: &str) -> String {
    let mut normalized: String = name.chars().filter_map(map_char).collect();
    if normalized.ends_with(STATION_SUFFIX) {
        normalized.pop();
    }
    normalized
}

/// 駅名文字の正規化。`None` は削除を意味する。
fn map_char(c: char) -> Option<char> {
    if c.is_whitespace() || is_decoration(c) {
        return None;
    }
    if let Some(half) = to_ascii_alnum(c) {
        return Some(half);
    }
    match c {
        // ヶ一族(市ヶ谷/市ケ谷/市が谷)→「が」
        'ヶ' | 'ヵ' | 'ケ' | 'ガ' => Some('が'),
        // ノ(江ノ島/江の島)→「の」
        'ノ' => Some('の'),
        // ツ(四ツ谷/四つ谷)→「つ」
        'ツ' => Some('つ'),
        _ => Some(c),
    }
}

/// 駅マスタの 1 レコード。
///
/// 呼び出し側が手元の駅マスタから詰めて [`StationMaster::new`] へ渡す。
/// JSONL 連携のため serde に対応する。
///
/// # Examples
///
/// ```
/// use station_resolver_jp::Station;
///
/// // 呼び出し側の ID 体系をそのまま使う
/// let station = Station {
///     id: "1130208".into(),
///     name: "新宿".into(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Station {
    /// 呼び出し側の ID 体系における駅 ID。
    pub id: String,
    /// 駅名。「駅」サフィックスの有無は問わない(正規化で吸収)。
    pub name: String,
}

/// 駅マスタ。正規化した駅名 → 駅一覧の索引。
///
/// マスタデータは呼び出し側が供給する(本クレートはデータを同梱しない)。
/// 表記ゆれの同一視ルールは [`normalize_station_name`] を参照。
///
/// # Examples
///
/// ```
/// use station_resolver_jp::{Station, StationMaster};
///
/// let master = StationMaster::new([
///     Station { id: "1130208".into(), name: "新宿".into() },
///     Station { id: "2600501".into(), name: "西武新宿".into() },
/// ]);
/// // 表記ゆれ(「駅」サフィックスなど)を吸収して解決する
/// assert_eq!(master.resolve("新宿駅")[0].id, "1130208");
/// // テキスト照合は最長一致: 「西武新宿駅」を「新宿」と誤読しない
/// assert_eq!(master.find_names("西武新宿駅より徒歩5分"), vec!["西武新宿"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationMaster {
    index: HashMap<String, Vec<Station>>,
}

impl StationMaster {
    /// 駅の一覧から索引を構築する。
    ///
    /// 駅名が正規化後に空になるレコード(空文字列や「駅」のみ)は照合不能な
    /// 破損データとみなして黙って捨てる(fail-closed)。
    #[must_use]
    pub fn new(stations: impl IntoIterator<Item = Station>) -> Self {
        let mut index: HashMap<String, Vec<Station>> = HashMap::new();
        for station in stations {
            let key = normalize_station_name(&station.name);
            if key.is_empty() {
                continue;
            }
            index.entry(key).or_default().push(station);
        }
        Self { index }
    }

    /// 索引に登録された駅数(正規化後に空名で捨てられたレコードは含まない)。
    #[must_use]
    pub fn len(&self) -> usize {
        self.index.values().map(Vec::len).sum()
    }

    /// 駅が 1 件も登録されていなければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// 表記ゆれを吸収して駅名から駅を解決する。
    ///
    /// 同名駅(「大久保」など)は供給された順にすべて返す。どの駅かの特定
    /// (路線・地理による絞り込み)は呼び出し側の責務。マスタに無い名前には
    /// 空スライスを返す。
    ///
    /// 計算量はクエリの正規化 + 索引 1 引き(平均 O(1))で、マスタの件数に
    /// 依存しない。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::{Station, StationMaster};
    ///
    /// let master = StationMaster::new([
    ///     Station { id: "1130205".into(), name: "市ケ谷".into() },
    /// ]);
    /// assert_eq!(master.resolve("市ヶ谷駅")[0].id, "1130205");
    /// assert!(master.resolve("原宿").is_empty());
    /// ```
    #[must_use]
    pub fn resolve(&self, name: &str) -> &[Station] {
        self.index
            .get(&normalize_station_name(name))
            .map_or(&[], Vec::as_slice)
    }

    /// アクセステキスト中の「◯◯駅」表現をマスタと照合し、一致した駅名
    /// (正準形)を出現順に返す。重複は除去しない。
    ///
    /// 「駅」の直前で終わる最長のマスタ在籍名だけを読む。「駅」を伴わない
    /// 駅名やマスタに無い名前は照合しない(fail-closed)。返る駅名は
    /// [`normalize_station_name`] の正準形で、そのまま
    /// [`resolve`](Self::resolve) に渡せる。
    ///
    /// 最長一致の精度はマスタの網羅性に依存する。「西武新宿」を欠くマスタは
    /// 「西武新宿駅」を「新宿」と読むため、対象路線を網羅したマスタを供給する
    /// こと。
    ///
    /// 計算量はテキスト長にほぼ線形で、マスタの件数には依存しない
    /// (「駅」の出現ごとに最大 20 文字分の索引照合で打ち切る)。大量処理の
    /// 並列化は呼び出し側で行える(`&self` のみで共有安全)。
    ///
    /// # Examples
    ///
    /// ```
    /// use station_resolver_jp::{Station, StationMaster};
    ///
    /// let master = StationMaster::new([
    ///     Station { id: "1130208".into(), name: "新宿".into() },
    /// ]);
    /// // 会社名などの前置きは最長一致で自然に無視される
    /// assert_eq!(master.find_names("JR新宿駅より徒歩5分"), vec!["新宿"]);
    /// // 「駅」を伴わなければ照合しない(fail-closed)
    /// assert_eq!(master.find_names("新宿より徒歩5分"), Vec::<String>::new());
    /// ```
    #[must_use]
    pub fn find_names(&self, text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().filter_map(map_char).collect();
        let mut names = Vec::new();
        for (pos, &c) in chars.iter().enumerate() {
            if c != STATION_SUFFIX {
                continue;
            }
            if let Some(name) = self.longest_name_ending_at(&chars, pos) {
                names.push(name);
            }
        }
        names
    }

    /// `suffix_pos`(「駅」の位置)の直前で終わる最長のマスタ在籍名を探す。
    fn longest_name_ending_at(&self, chars: &[char], suffix_pos: usize) -> Option<String> {
        let max_len = suffix_pos.min(MAX_STATION_NAME_CHARS);
        (1..=max_len)
            .rev()
            .map(|len| {
                chars[suffix_pos - len..suffix_pos]
                    .iter()
                    .collect::<String>()
            })
            .find(|candidate| self.index.contains_key(candidate))
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_station_name;

    #[test]
    fn 表記ゆれの各族を正準形へ揃える() {
        let cases = [
            ("市ヶ谷", "市が谷"),
            ("霞ヵ関", "霞が関"),
            ("市ケ谷", "市が谷"),
            ("自由ガ丘", "自由が丘"),
            ("江ノ島", "江の島"),
            ("四ツ谷", "四つ谷"),
            ("ＹＲＰ野比", "YRP野比"),
            ("西４丁目", "西4丁目"),
            ("【新宿駅】", "新宿"),
            (" 新 宿 ", "新宿"),
            ("駅", ""),
        ];
        for (input, expected) in cases {
            assert_eq!(normalize_station_name(input), expected, "input: {input}");
        }
    }
}
