//! 設定の形式が、仕様書（docs/spec）どおりかを確かめる。

use engine::{Category, Error, Genre, SPECS, Sound, presets};
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../docs/spec/schemas/sound.schema.json");
const JUMP: &str = include_str!("../../../docs/spec/examples/jump.json");
const EXPLOSION: &str = include_str!("../../../docs/spec/examples/explosion.json");

fn edited(edit: impl Fn(&mut Value)) -> Result<Sound, Error> {
    let mut v: Value = serde_json::from_str(JUMP).unwrap();
    edit(&mut v);
    Sound::from_json(&v.to_string())
}

#[test]
fn 名前と範囲が仕様書の定義と一致する() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let props = schema["$defs"]["params"]["properties"].as_object().unwrap();
    // 波形を除いた数値の項目が、過不足なくそろっている
    assert_eq!(props.len(), SPECS.len() + 1);
    for s in &SPECS {
        let d = &props[s.key];
        assert_eq!(d["title"], s.label, "{}", s.key);
        assert_eq!(d["minimum"].as_f64(), Some(s.min), "{}", s.key);
        assert_eq!(d["maximum"].as_f64(), Some(s.max), "{}", s.key);
    }
}

#[test]
fn 例を読んで書き出すと元の値に戻る() {
    for text in [JUMP, EXPLOSION] {
        let sound = Sound::from_json(text).unwrap();
        assert_eq!(Sound::from_json(&sound.to_json().unwrap()).unwrap(), sound);
        let (a, b): (Value, Value) = (
            serde_json::from_str(text).unwrap(),
            serde_json::from_str(&sound.to_json().unwrap()).unwrap(),
        );
        assert_eq!(a["sound"]["name"], b["sound"]["name"]);
        assert_eq!(a["kind"], b["kind"]);
    }
}

#[test]
fn 端数のある値も正確に保存できる() {
    let mut sound = Sound::from_json(JUMP).unwrap();
    sound.params.brightness = 0.1 + 0.2;
    sound.params.pitch_hz = 1000.0 / 3.0;
    assert_eq!(Sound::from_json(&sound.to_json().unwrap()).unwrap(), sound);
}

#[test]
fn プリセットがそろっていて使える() {
    let all = presets();
    for genre in Genre::ALL {
        let shelf: Vec<_> = all.iter().filter(|p| p.genre == genre).collect();
        for category in Category::ALL {
            let n = shelf
                .iter()
                .filter(|p| p.sound.category == category)
                .count();
            assert!(n >= 2, "{genre:?} {category:?}: {n}");
        }
        for (i, p) in shelf.iter().enumerate() {
            let s = &p.sound;
            s.validate()
                .unwrap_or_else(|e| panic!("{genre:?} {}: {e}", s.name));
            assert!(
                shelf[..i].iter().all(|q| q.sound.name != s.name),
                "{genre:?}に「{}」が2つある",
                s.name
            );
        }
    }
}

#[test]
fn 範囲外の値は項目名を示して断る() {
    let e = edited(|v| v["sound"]["params"]["pitch_hz"] = 9000.into()).unwrap_err();
    assert!(matches!(
        e,
        Error::OutOfRange {
            key: "pitch_hz",
            ..
        }
    ));
    assert!(e.to_string().contains("60〜2700"));
}

#[test]
fn 書き間違いと不足は項目名を示して断る() {
    let typo = edited(|v| v["sound"]["params"]["pich_hz"] = 300.into()).unwrap_err();
    assert!(typo.to_string().contains("pich_hz"));
    let missing = edited(|v| {
        v["sound"]["params"]
            .as_object_mut()
            .unwrap()
            .remove("decay");
    })
    .unwrap_err();
    assert!(missing.to_string().contains("decay"));
}

#[test]
fn 新しい版は知らない項目があっても更新を案内する() {
    for item in ["format_version", "synth_version"] {
        let e = edited(|v| {
            let target = if item == "format_version" {
                &mut *v
            } else {
                &mut v["sound"]
            };
            target[item] = 2.into();
            target["layers"] = Value::Array(vec![]);
        })
        .unwrap_err();
        assert!(matches!(e, Error::NewerVersion { found: 2, .. }), "{e}");
    }
}

#[test]
fn 種類の違うファイルと壊れたファイルを断る() {
    assert!(matches!(
        edited(|v| v["kind"] = "project".into()),
        Err(Error::Kind(_))
    ));
    assert!(matches!(Sound::from_json("{"), Err(Error::Json(_))));
    assert_eq!(edited(|v| v["sound"]["name"] = "".into()), Err(Error::Name));
    assert!(edited(|v| v["sound"]["synth_version"] = 0.into()).is_err());
}
