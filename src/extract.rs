//! 正規化済みテキストからの移動時間抽出。
//!
//! 「手段語(徒歩・バスなど)+ 分数」の隣接ペアのみを採用する。手段語に
//! 隣接しない数値は読まないことで、無関係な数値の誤読を防ぐ(精度優先)。

use std::ops::RangeInclusive;

use crate::normalize::RANGE_CHAR;
use crate::{AccessMode, AccessTime};

/// 手段語の一覧。包含関係のある語(「自転車」と「車」、「電車」と「車」)を
/// 正しく区別するため、重なり判定で長い語を優先する。
const MODE_KEYWORDS: &[(&str, AccessMode)] = &[
    ("自転車", AccessMode::Bicycle),
    ("電車", AccessMode::Train),
    ("バス", AccessMode::Bus),
    ("徒歩", AccessMode::Walk),
    ("車", AccessMode::Car),
];

/// 手段語と分数の間に挟まっていてよい文字(「車で10分」「徒歩約5分」「徒歩にて5分」)。
const KEYWORD_GAP_CHARS: [char; 4] = ['で', '約', 'に', 'て'];

/// 正規化済みテキストから移動時間をすべて抽出する。
///
/// 妥当範囲(`valid_minutes`)を外れる分数・逆転した範囲・数値の桁あふれは
/// 破損データとみなして黙って捨てる(fail-closed)。出現順に返す。
pub(crate) fn extract(normalized: &str, valid_minutes: &RangeInclusive<u32>) -> Vec<AccessTime> {
    let chars: Vec<char> = normalized.chars().collect();
    let mut times = Vec::new();
    for (pos, keyword_len, mode) in mode_hits(&chars) {
        if let Some((minutes_min, minutes_max)) =
            parse_minutes_at(&chars, pos + keyword_len, valid_minutes)
        {
            times.push(AccessTime {
                mode,
                minutes_min,
                minutes_max,
            });
        }
    }
    times
}

/// 手段語の出現を位置順に集め、重なりは長い語を優先して解決する
/// (「自転車5分」の「車」、「電車で10分」の「車」を車移動と誤読しない)。
fn mode_hits(chars: &[char]) -> Vec<(usize, usize, AccessMode)> {
    let mut hits: Vec<(usize, usize, AccessMode)> = Vec::new();
    for (keyword, mode) in MODE_KEYWORDS {
        let keyword_chars: Vec<char> = keyword.chars().collect();
        for pos in keyword_positions(chars, &keyword_chars) {
            hits.push((pos, keyword_chars.len(), *mode));
        }
    }
    // 位置順、同位置なら長い語を優先
    hits.sort_by_key(|&(pos, len, _)| (pos, std::cmp::Reverse(len)));
    let mut accepted = Vec::new();
    let mut covered_until = 0;
    for (pos, len, mode) in hits {
        if pos >= covered_until {
            accepted.push((pos, len, mode));
            covered_until = pos + len;
        }
    }
    accepted
}

/// テキスト中の語の開始位置をすべて返す。
fn keyword_positions(chars: &[char], keyword: &[char]) -> Vec<usize> {
    if chars.len() < keyword.len() {
        return Vec::new();
    }
    (0..=chars.len() - keyword.len())
        .filter(|&i| chars[i..i + keyword.len()] == *keyword)
        .collect()
}

/// `start` 位置から分数表現を読む。
///
/// 正準形 `N分` / `N~M分` のみを受理する(N, M は半角数字列)。構造の不一致・
/// 妥当範囲外・範囲の逆転・桁あふれは `None`(その位置に分数はない)。
fn parse_minutes_at(
    chars: &[char],
    start: usize,
    valid_minutes: &RangeInclusive<u32>,
) -> Option<(u32, Option<u32>)> {
    let mut i = start;
    while matches!(chars.get(i), Some(c) if KEYWORD_GAP_CHARS.contains(c)) {
        i += 1;
    }
    let (min_digits, after_min) = read_digits(chars, i);
    if min_digits.is_empty() {
        return None;
    }
    i = after_min;
    let minutes_min = min_digits.parse::<u32>().ok()?;
    if !valid_minutes.contains(&minutes_min) {
        return None;
    }
    if chars.get(i) == Some(&'分') {
        return Some((minutes_min, None));
    }
    if chars.get(i) != Some(&RANGE_CHAR) {
        return None;
    }
    i += 1;
    let (max_digits, after_max) = read_digits(chars, i);
    if max_digits.is_empty() || chars.get(after_max) != Some(&'分') {
        return None;
    }
    let minutes_max = max_digits.parse::<u32>().ok()?;
    if !valid_minutes.contains(&minutes_max) || minutes_max < minutes_min {
        return None;
    }
    Some((minutes_min, Some(minutes_max)))
}

/// `start` から連続する数字を読み、(数字列, 次の位置) を返す。
fn read_digits(chars: &[char], start: usize) -> (String, usize) {
    let mut digits = String::new();
    let mut i = start;
    while let Some(c) = chars.get(i) {
        if !c.is_ascii_digit() {
            break;
        }
        digits.push(*c);
        i += 1;
    }
    (digits, i)
}
