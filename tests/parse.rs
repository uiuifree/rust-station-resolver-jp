//! 抽出の通しテスト。実データの表記パターンを網羅するテーブルテスト。

use station_resolver_jp::{AccessMode, AccessParser, AccessTime};

/// 期待値を組み立てる。
fn expected(mode: AccessMode, minutes_min: u32, minutes_max: Option<u32>) -> AccessTime {
    AccessTime {
        mode,
        minutes_min,
        minutes_max,
    }
}

#[test]
fn 徒歩の代表パターンを抽出できる() {
    let parser = AccessParser::new();
    let cases = [
        ("新宿駅より徒歩5分", 5, None),
        ("徒歩約10分", 10, None),
        ("徒歩で3分", 3, None),
        ("徒歩にて5分", 5, None),
        ("徒歩５分", 5, None),
        ("【アクセス】駅 徒歩 8 分", 8, None),
        ("徒歩5〜10分", 5, Some(10)),
        ("徒歩5-10分", 5, Some(10)),
        ("徒歩15分圏内", 15, None),
    ];
    for (text, minutes_min, minutes_max) in cases {
        assert_eq!(
            parser.parse(text),
            vec![expected(AccessMode::Walk, minutes_min, minutes_max)],
            "text: {text}"
        );
    }
}

#[test]
fn 徒歩以外の手段を区別して抽出できる() {
    let parser = AccessParser::new();
    let cases = [
        ("バス15分", AccessMode::Bus, 15),
        ("車で10分", AccessMode::Car, 10),
        ("お車10分", AccessMode::Car, 10),
        ("電車で20分", AccessMode::Train, 20),
    ];
    for (text, mode, minutes_min) in cases {
        assert_eq!(
            parser.parse(text),
            vec![expected(mode, minutes_min, None)],
            "text: {text}"
        );
    }
}

#[test]
fn 自転車と電車の車を車移動と誤読しない() {
    let parser = AccessParser::new();
    assert_eq!(
        parser.parse("自転車5分"),
        vec![expected(AccessMode::Bicycle, 5, None)]
    );
    assert_eq!(
        parser.parse("電車10分"),
        vec![expected(AccessMode::Train, 10, None)]
    );
    // 別々に書かれていればそれぞれ抽出する
    assert_eq!(
        parser.parse("自転車5分(車で3分)"),
        vec![
            expected(AccessMode::Bicycle, 5, None),
            expected(AccessMode::Car, 3, None),
        ]
    );
}

#[test]
fn 複数駅の記載は出現順にすべて抽出する() {
    let parser = AccessParser::new();
    assert_eq!(
        parser.parse("A駅徒歩5分、B駅徒歩12分"),
        vec![
            expected(AccessMode::Walk, 5, None),
            expected(AccessMode::Walk, 12, None),
        ]
    );
    assert_eq!(
        parser.parse("バス10分+徒歩3分"),
        vec![
            expected(AccessMode::Bus, 10, None),
            expected(AccessMode::Walk, 3, None),
        ]
    );
}

#[test]
fn 分数を伴わない表現は抽出しない() {
    let parser = AccessParser::new();
    let cases = [
        "駅徒歩すぐ",
        "駅チカで通勤便利",
        "車通勤可",
        "無料駐車場あり",
        "",
        "徒歩5秒",
        "徒歩5時間",
    ];
    for text in cases {
        assert_eq!(parser.parse(text), vec![], "text: {text}");
    }
}

#[test]
fn 妥当範囲外や壊れた分数は捨てる() {
    let parser = AccessParser::new();
    let cases = [
        "徒歩0分",
        "徒歩999分",
        "徒歩99999999999分",
        // 範囲の逆転
        "徒歩10〜5分",
        // 範囲の上限が壊れている
        "徒歩5〜999分",
        "徒歩5〜分",
    ];
    for text in cases {
        assert_eq!(parser.parse(text), vec![], "text: {text}");
    }
}

#[test]
fn 妥当範囲は差し替えられる() {
    let wide = AccessParser::with_valid_minutes(1..=600);
    assert_eq!(
        wide.parse("バス240分"),
        vec![expected(AccessMode::Bus, 240, None)]
    );
    assert_eq!(*wide.valid_minutes(), (1..=600));
    // 空の範囲は何も抽出しない
    #[allow(clippy::reversed_empty_ranges)]
    let empty = AccessParser::with_valid_minutes(10..=1);
    assert_eq!(empty.parse("徒歩5分"), vec![]);
}

#[test]
fn 最寄駅の徒歩分数を保守的に選ぶ() {
    let parser = AccessParser::new();
    // 複数駅は最小(最寄)
    assert_eq!(
        parser.nearest_walk_minutes("A駅徒歩8分、B駅徒歩15分"),
        Some(8)
    );
    // 範囲は上限側(保守的)
    assert_eq!(parser.nearest_walk_minutes("駅から徒歩5〜10分"), Some(10));
    // 徒歩の記載がなければ None
    assert_eq!(parser.nearest_walk_minutes("車で10分"), None);
    assert_eq!(parser.nearest_walk_minutes("駅徒歩すぐ"), None);
    // バスと徒歩の混在では徒歩だけを見る
    assert_eq!(parser.nearest_walk_minutes("バス3分、徒歩20分"), Some(20));
}

#[test]
fn 抽出結果はserdeで往復できる() {
    let time = expected(AccessMode::Walk, 5, Some(10));
    let json = serde_json::to_string(&time).unwrap_or_else(|e| panic!("serialize: {e}"));
    assert_eq!(json, r#"{"mode":"walk","minutes_min":5,"minutes_max":10}"#);
    let back: AccessTime =
        serde_json::from_str(&json).unwrap_or_else(|e| panic!("deserialize: {e}"));
    assert_eq!(back, time);
}

#[test]
fn 移動手段は日本語で表示される() {
    assert_eq!(AccessMode::Walk.to_string(), "徒歩");
    assert_eq!(AccessMode::Bus.to_string(), "バス");
    assert_eq!(AccessMode::Car.to_string(), "車");
    assert_eq!(AccessMode::Bicycle.to_string(), "自転車");
    assert_eq!(AccessMode::Train.to_string(), "電車");
}

#[test]
fn 型はデバッグ表示と複製と既定値に対応する() {
    let time = expected(AccessMode::Walk, 5, None);
    assert!(format!("{time:?}").contains("Walk"));
    assert_eq!(time.clone(), time);
    assert_eq!(time.conservative_minutes(), 5);
    let parser = AccessParser::default();
    assert!(format!("{parser:?}").contains("valid_minutes"));
    assert_eq!(parser.clone(), parser);
}
