//! 音の計算と再生。
//!
//! パソコンのアプリとブラウザでは仕組みが違うので、同じ使い方の部品を2つ用意する。

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::Audio;
#[cfg(target_arch = "wasm32")]
pub use web::Audio;

use std::time::Duration;

/// 音を切り替えるときに、前の音を消すまでの時間（ミリ秒）。
const FADE_MS: u32 = 3;

/// 値を変えてから音が鳴るまでの時間。
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// 音の計算にかかった時間。
    pub render: Duration,
    /// 計算が終わってから、再生に渡るまでの時間。
    pub handover: Duration,
    /// 再生に渡してから、スピーカーに届くまでの見込み。
    pub output: Duration,
}

impl Timing {
    pub fn total(&self) -> Duration {
        self.render + self.handover + self.output
    }
}

/// 波形の表示に使う、できた音。
pub struct Preview {
    pub samples: Vec<f32>,
    pub body_len: usize,
}
