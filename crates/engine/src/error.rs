use std::fmt;

/// 設定を読めない、または使えないときの理由。
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// JSONとして読めない、または項目が足りない、多い、型が違う。
    Json(String),
    /// 音ファイルではない。
    Kind(String),
    /// このアプリが知らない新しい版で作られている。
    NewerVersion { item: &'static str, found: u64 },
    /// 値が範囲の外にある。
    OutOfRange {
        key: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    /// 名前の長さが1〜100文字ではない。
    Name,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "設定を読めません: {e}"),
            Self::Kind(k) => write!(f, "音ファイルではありません（kind: {k}）"),
            Self::NewerVersion { item, found } => write!(
                f,
                "新しい版のアプリで作られています（{item}: {found}）。アプリを更新してください"
            ),
            Self::OutOfRange {
                key,
                value,
                min,
                max,
            } => write!(
                f,
                "{key}の値が範囲の外にあります: {value}（使える範囲: {min}〜{max}）"
            ),
            Self::Name => write!(f, "名前は1〜100文字にしてください"),
        }
    }
}

impl std::error::Error for Error {}
