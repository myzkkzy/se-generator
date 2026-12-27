use crate::Error;
use serde::{Deserialize, Serialize};

/// 元になる波の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Waveform {
    Sine,
    Triangle,
    Square,
    Sawtooth,
}

impl Waveform {
    pub const ALL: [Self; 4] = [Self::Sine, Self::Triangle, Self::Square, Self::Sawtooth];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sine => "サイン波",
            Self::Triangle => "三角波",
            Self::Square => "矩形波",
            Self::Sawtooth => "のこぎり波",
        }
    }
}

/// 音の設定。意味と範囲は`docs/spec/sound-format.md`を参照。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Params {
    pub pitch_hz: f64,
    pub duration_sec: f64,
    pub brightness: f64,
    pub roughness: f64,
    pub reverb: f64,
    pub waveform: Waveform,
    pub pitch_slide_semitones: f64,
    pub second_note_semitones: f64,
    pub attack: f64,
    pub decay: f64,
    pub noise: f64,
    pub filter_slide_octaves: f64,
    pub distortion: f64,
    pub reverb_length: f64,
}

/// 数値の項目1つ分の、名前、範囲、読み書きの方法。
pub struct ParamSpec {
    /// JSONでの項目名。
    pub key: &'static str,
    /// 画面での名前。
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    /// スライダーの目盛りを対数にするか。
    pub logarithmic: bool,
    pub get: fn(&Params) -> f64,
    pub set: fn(&mut Params, f64),
}

macro_rules! spec {
    ($field:ident, $label:literal, $min:literal, $max:literal, $log:literal) => {
        ParamSpec {
            key: stringify!($field),
            label: $label,
            min: $min,
            max: $max,
            logarithmic: $log,
            get: |p| p.$field,
            set: |p, v| p.$field = v,
        }
    };
}

/// 数値の項目。先頭の5つが基本調整、残りが詳細調整。
pub const SPECS: [ParamSpec; 13] = [
    spec!(pitch_hz, "高さ", 60.0, 2700.0, true),
    spec!(duration_sec, "長さ", 0.05, 2.5, true),
    spec!(brightness, "明るさ", 0.0, 1.0, false),
    spec!(roughness, "荒さ", 0.0, 1.0, false),
    spec!(reverb, "響き", 0.0, 1.0, false),
    spec!(pitch_slide_semitones, "音程のすべり", -30.0, 30.0, false),
    spec!(second_note_semitones, "2音目の高さ", -12.0, 24.0, false),
    spec!(attack, "音の立ち上がり", 0.0, 0.7, false),
    spec!(decay, "音の消える速さ", 0.0, 1.0, false),
    spec!(noise, "ノイズの量", 0.0, 1.0, false),
    spec!(filter_slide_octaves, "フィルターの動き", -3.0, 3.0, false),
    spec!(distortion, "歪み", 0.0, 1.0, false),
    spec!(reverb_length, "残響の長さ", 0.0, 1.0, false),
];

impl Params {
    pub fn validate(&self) -> Result<(), Error> {
        for s in &SPECS {
            let value = (s.get)(self);
            if !(s.min..=s.max).contains(&value) {
                return Err(Error::OutOfRange {
                    key: s.key,
                    value,
                    min: s.min,
                    max: s.max,
                });
            }
        }
        Ok(())
    }
}
