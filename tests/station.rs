//! 駅マスタ照合の通しテスト。表記ゆれと照合パターンのテーブルテスト。

use station_resolver_jp::{Station, StationMaster, normalize_station_name};

/// テスト用の駅を組み立てる。
fn station(id: &str, name: &str) -> Station {
    Station {
        id: id.into(),
        name: name.into(),
    }
}

/// テスト用のマスタ(実在駅の抜粋。ID は例示用)。
fn master() -> StationMaster {
    StationMaster::new([
        station("1130208", "新宿"),
        station("2600501", "西武新宿"),
        station("1130205", "市ケ谷"),
        station("2400319", "自由が丘"),
        station("1160603", "駅家"),
        station("1130501", "大久保"),
        station("1150405", "大久保"),
    ])
}

#[test]
fn 駅名の表記ゆれを正準形へ揃える() {
    let cases = [
        ("新宿駅", "新宿"),
        ("市ヶ谷駅", "市が谷"),
        ("市ケ谷", "市が谷"),
        ("市が谷", "市が谷"),
        ("江ノ島", "江の島"),
        ("四ツ谷", "四つ谷"),
        ("ＹＲＰ野比", "YRP野比"),
        ("【新宿駅】", "新宿"),
        ("駅家駅", "駅家"),
        ("駅", ""),
        ("", ""),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize_station_name(input), expected, "input: {input}");
    }
}

#[test]
fn 表記ゆれを吸収して駅を解決できる() {
    let master = master();
    let cases = [
        ("新宿", "1130208"),
        ("新宿駅", "1130208"),
        ("市ヶ谷駅", "1130205"),
        ("市が谷", "1130205"),
        ("自由ヶ丘", "2400319"),
        ("駅家駅", "1160603"),
    ];
    for (name, id) in cases {
        let stations = master.resolve(name);
        assert_eq!(stations.len(), 1, "name: {name}");
        assert_eq!(stations[0].id, id, "name: {name}");
    }
}

#[test]
fn 同名駅は供給順にすべて返す() {
    let master = master();
    let ids: Vec<&str> = master
        .resolve("大久保駅")
        .iter()
        .map(|station| station.id.as_str())
        .collect();
    assert_eq!(ids, ["1130501", "1150405"]);
}

#[test]
fn マスタに無い駅名は解決しない() {
    let master = master();
    assert!(master.resolve("原宿").is_empty());
    assert!(master.resolve("").is_empty());
    assert!(master.resolve("駅").is_empty());
}

#[test]
fn 正規化後に空になる駅名は登録しない() {
    let master = StationMaster::new([station("1", ""), station("2", "駅"), station("3", "新宿")]);
    assert_eq!(master.len(), 1);
    assert!(!master.is_empty());
    let empty = StationMaster::new(vec![]);
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
}

#[test]
fn テキスト中の駅名をマスタと照合できる() {
    let master = master();
    let cases: &[(&str, &[&str])] = &[
        ("JR新宿駅より徒歩5分", &["新宿"]),
        // 全角英字の前置きも吸収する
        ("ＪＲ新宿駅より徒歩5分", &["新宿"]),
        // 最長一致: 「西武新宿駅」を「新宿」と誤読しない
        ("西武新宿駅より徒歩3分", &["西武新宿"]),
        ("新宿駅と西武新宿駅が利用可", &["新宿", "西武新宿"]),
        // 返る駅名は正準形
        ("市ヶ谷駅から徒歩2分", &["市が谷"]),
        ("【自由が丘駅】バス10分", &["自由が丘"]),
        ("駅家駅まで徒歩5分", &["駅家"]),
        // 「駅」を伴わない駅名は照合しない(fail-closed)
        ("新宿より徒歩5分", &[]),
        // マスタに無い名前は照合しない
        ("最寄駅まで徒歩5分", &[]),
        // 「駅」の前に駅名がない
        ("駅まで5分", &[]),
        ("", &[]),
    ];
    for (text, expected) in cases {
        assert_eq!(master.find_names(text), *expected, "text: {text}");
    }
}

#[test]
fn 重複した駅名の出現は重複したまま返す() {
    let master = master();
    assert_eq!(
        master.find_names("新宿駅徒歩5分、新宿駅バス3分"),
        ["新宿", "新宿"]
    );
}

#[test]
fn 上限を超える長さの駅名はテキスト照合しない() {
    let long_name = "あ".repeat(21);
    let master = StationMaster::new([station("1", &long_name)]);
    // resolve に長さ上限はない
    assert_eq!(master.resolve(&long_name).len(), 1);
    // テキスト照合は 20 文字上限で打ち切る(fail-closed)
    assert!(
        master
            .find_names(&format!("{long_name}駅まで徒歩5分"))
            .is_empty()
    );
}

#[test]
fn 駅レコードはserdeで往復できる() {
    let record = station("1130208", "新宿");
    let json = serde_json::to_string(&record).unwrap_or_else(|e| panic!("serialize: {e}"));
    assert_eq!(json, r#"{"id":"1130208","name":"新宿"}"#);
    let back: Station = serde_json::from_str(&json).unwrap_or_else(|e| panic!("deserialize: {e}"));
    assert_eq!(back, record);
}

#[test]
fn 型はデバッグ表示と複製に対応する() {
    let master = master();
    assert!(format!("{master:?}").contains("新宿"));
    assert_eq!(master.clone(), master);
    let record = station("1130208", "新宿");
    assert!(format!("{record:?}").contains("新宿"));
    assert_eq!(record.clone(), record);
}
