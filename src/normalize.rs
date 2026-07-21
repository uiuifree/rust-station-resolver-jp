//! アクセステキストの正規化。
//!
//! 全角英数字・記号ゆれ・装飾を半角の正準形へ揃える文字単位の変換。
//! salary-parser-jp と同じ「手書きの文字正規化」方式で、panic 経路を持たない。

/// 範囲区切りの正準文字。`〜` `-` などはすべてこの文字へ揃える。
pub(crate) const RANGE_CHAR: char = '~';

/// 全角英数字(U+FF10〜 / U+FF21〜 / U+FF41〜)と半角 ASCII の符号位置差。
const FULLWIDTH_TO_ASCII_OFFSET: u32 = 0xFEE0;

/// 全角英数字(0-9 / A-Z / a-z)を半角へ写す。対象外の文字は `None`。
pub(crate) fn to_ascii_alnum(c: char) -> Option<char> {
    match c {
        '\u{FF10}'..='\u{FF19}' | '\u{FF21}'..='\u{FF3A}' | '\u{FF41}'..='\u{FF5A}' => {
            char::from_u32(u32::from(c) - FULLWIDTH_TO_ASCII_OFFSET)
        }
        _ => None,
    }
}

/// 装飾記号(除去対象)か。意味を持たない飾り・括弧・区切り記号。
pub(crate) fn is_decoration(c: char) -> bool {
    // \u{FF08}\u{FF09} は全角括弧、\u{FF1A}\u{FF1B} は全角コロン・セミコロン
    matches!(
        c,
        '☆' | '★'
            | '【'
            | '】'
            | '['
            | ']'
            | '('
            | ')'
            | '\u{FF08}'
            | '\u{FF09}'
            | '≪'
            | '≫'
            | '《'
            | '》'
            | '〈'
            | '〉'
            | '「'
            | '」'
            | '『'
            | '』'
            | ':'
            | ';'
            | '\u{FF1A}'
            | '\u{FF1B}'
            | '・'
            | '\\'
            | '※'
    )
}

/// アクセステキストを解析用の正準形へ正規化する。
///
/// 全角英数字の半角化、範囲区切り(`〜` `-` など)の `~` への統一、
/// 空白と装飾記号(`【】` `()` など)の除去を行う。
/// [`AccessParser::parse`](crate::AccessParser::parse) がどの表現を読んだかを、
/// この関数の出力と突き合わせて監査できる。
///
/// # Examples
///
/// ```
/// use station_resolver_jp::normalize;
///
/// assert_eq!(normalize("徒歩５〜１０分"), "徒歩5~10分");
/// assert_eq!(normalize("【アクセス】 ＪＲ新宿駅から 徒歩3分"), "アクセスJR新宿駅から徒歩3分");
/// ```
#[must_use]
pub fn normalize(text: &str) -> String {
    text.chars().filter_map(map_char).collect()
}

/// 文字単位の正規化。`None` は削除を意味する。
fn map_char(c: char) -> Option<char> {
    if c.is_whitespace() || is_decoration(c) {
        return None;
    }
    if let Some(half) = to_ascii_alnum(c) {
        return Some(half);
    }
    match c {
        // 範囲区切り類(チルダ・ハイフン一族)→ 正準形。\u{FF0D} は全角ハイフン
        '~' | '～' | '〜' | '-' | '‐' | '‑' | '–' | '—' | '−' | '\u{FF0D}' => {
            Some(RANGE_CHAR)
        }
        _ => Some(c),
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn 全角数字を半角へ揃える() {
        assert_eq!(normalize("０１２３４５６７８９分"), "0123456789分");
    }

    #[test]
    fn 全角英字を半角へ揃える() {
        assert_eq!(normalize("ＪＲ新宿駅Ａ１出口ａ"), "JR新宿駅A1出口a");
    }

    #[test]
    fn 範囲区切りのゆれを正準形へ揃える() {
        assert_eq!(normalize("徒歩5〜10分"), "徒歩5~10分");
        assert_eq!(normalize("徒歩5-10分"), "徒歩5~10分");
        assert_eq!(normalize("徒歩5－10分"), "徒歩5~10分");
    }

    #[test]
    fn 装飾記号と空白を取り除く() {
        assert_eq!(normalize("【アクセス】☆徒歩:5分☆"), "アクセス徒歩5分");
        assert_eq!(normalize("駅 徒歩 5 分"), "駅徒歩5分");
    }
}
