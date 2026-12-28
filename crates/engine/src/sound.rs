use crate::{Error, Params};
use serde::{Deserialize, Serialize};

/// ファイルの形の版。
pub const FORMAT_VERSION: u32 = 1;
/// 音の計算方法の版。
pub const SYNTH_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Ui,
    Action,
    Cinematic,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::Ui, Self::Action, Self::Cinematic];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ui => "UI音",
            Self::Action => "アクション音",
            Self::Cinematic => "演出音",
        }
    }
}

/// 音1つ分の設定。これだけで同じ音を再現できる。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    pub name: String,
    pub category: Category,
    pub synth_version: u32,
    pub seed: u32,
    pub params: Params,
}

#[derive(Serialize)]
struct FileRef<'a> {
    kind: &'static str,
    format_version: u32,
    sound: &'a Sound,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "kind")]
    _kind: String,
    #[serde(rename = "format_version")]
    _format_version: u32,
    sound: Sound,
}

/// 中身を読む前に、種類と版だけを確かめるための形。
#[derive(Deserialize)]
struct Header {
    kind: String,
    format_version: u64,
    sound: Option<SoundHeader>,
}

#[derive(Deserialize)]
struct SoundHeader {
    synth_version: Option<u64>,
}

impl Sound {
    pub fn validate(&self) -> Result<(), Error> {
        if self.synth_version > SYNTH_VERSION {
            return Err(Error::NewerVersion {
                item: "synth_version",
                found: self.synth_version.into(),
            });
        }
        if self.synth_version == 0 {
            return Err(Error::OutOfRange {
                key: "synth_version",
                value: 0.0,
                min: 1.0,
                max: SYNTH_VERSION.into(),
            });
        }
        if !(1..=100).contains(&self.name.chars().count()) {
            return Err(Error::Name);
        }
        self.params.validate()
    }

    /// 音ファイルの中身を読む。
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let json = |e: serde_json::Error| Error::Json(e.to_string());
        let header: Header = serde_json::from_str(text).map_err(json)?;
        if header.kind != "sound" {
            return Err(Error::Kind(header.kind));
        }
        // 新しい版では知らない項目があるはずなので、項目の検査より先に版を見る
        let synth = header.sound.and_then(|s| s.synth_version);
        for (item, found, known) in [
            (
                "format_version",
                Some(header.format_version),
                FORMAT_VERSION,
            ),
            ("synth_version", synth, SYNTH_VERSION),
        ] {
            if let Some(found) = found.filter(|v| *v > u64::from(known)) {
                return Err(Error::NewerVersion { item, found });
            }
        }
        let file: File = serde_json::from_str(text).map_err(json)?;
        file.sound.validate()?;
        Ok(file.sound)
    }

    /// 音ファイルの中身を作る。
    pub fn to_json(&self) -> Result<String, Error> {
        self.validate()?;
        let file = FileRef {
            kind: "sound",
            format_version: FORMAT_VERSION,
            sound: self,
        };
        let mut text =
            serde_json::to_string_pretty(&file).map_err(|e| Error::Json(e.to_string()))?;
        text.push('\n');
        Ok(text)
    }
}

/// プリセットの棚。音そのものの性質ではないので、音ファイルには保存しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Basic,
    Retro,
    SciFi,
    Fantasy,
    Horror,
    Casual,
    Japanese,
}

impl Genre {
    pub const ALL: [Self; 7] = [
        Self::Basic,
        Self::Retro,
        Self::SciFi,
        Self::Fantasy,
        Self::Horror,
        Self::Casual,
        Self::Japanese,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "基本",
            Self::Retro => "レトロゲーム",
            Self::SciFi => "SF",
            Self::Fantasy => "ファンタジー",
            Self::Horror => "ホラー",
            Self::Casual => "ポップ",
            Self::Japanese => "和風",
        }
    }
}

/// 最初から入っている音。
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub genre: Genre,
    pub sound: Sound,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shelf {
    genre: Genre,
    sounds: Vec<Sound>,
}

/// 最初から入っているすべての音。
pub fn presets() -> Vec<Preset> {
    let shelves: Vec<Shelf> = serde_json::from_str(include_str!("../presets.json"))
        .expect("presets.jsonはテストで検査済み");
    shelves
        .into_iter()
        .flat_map(|s| {
            let genre = s.genre;
            s.sounds
                .into_iter()
                .map(move |sound| Preset { genre, sound })
        })
        .collect()
}
