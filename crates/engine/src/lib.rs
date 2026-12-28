//! 効果音を作る部分。
//!
//! 画面、音の再生、OSの機能には依存しない。同じ設定からは、どのOSでも同じ音ができる。

mod error;
mod params;
mod resample;
mod sound;
mod synth;

pub use error::Error;
pub use params::{ParamSpec, Params, SPECS, Waveform};
pub use resample::resample;
pub use sound::{Category, FORMAT_VERSION, Genre, Preset, SYNTH_VERSION, Sound, presets};
pub use synth::{Rendered, SAMPLE_RATE, render};
