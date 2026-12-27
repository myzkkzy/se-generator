//! 音の計算。
//!
//! 波形とノイズを混ぜ、歪み、フィルター、音量の変化、響きの順に通す。
//! 角のある波形や歪みで出る余計な音を減らすため、前半は2倍の細かさで計算する。

use crate::{Error, Params, Sound, Waveform};
use libm::{cos, exp, pow, sin, tan, tanh};
use std::f64::consts::{PI, TAU};

/// できる音の、1秒あたりの点の数。
pub const SAMPLE_RATE: u32 = 48_000;

const OVERSAMPLE: usize = 2;
/// 2音目に切り替わる位置（長さに占める割合）。
const SECOND_NOTE_AT: f64 = 0.35;
/// 最も大きいところの音量。
const PEAK: f64 = 0.9;

/// できた音。1チャンネルで、値は-1から1の範囲に収まる。
pub struct Rendered {
    pub samples: Vec<f32>,
    /// 響きを除いた部分の点の数。
    pub body_len: usize,
}

/// 設定から音を作る。
pub fn render(sound: &Sound) -> Result<Rendered, Error> {
    sound.validate()?;
    let p = &sound.params;
    let body_len = (p.duration_sec * f64::from(SAMPLE_RATE)).round() as usize;
    let mut samples = halve(&body(p, sound.seed, body_len * OVERSAMPLE), body_len);
    if p.reverb > 0.0 {
        add_reverb(&mut samples, p);
    }
    let peak = samples.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let gain = if peak > 0.0 { PEAK / peak } else { 0.0 };
    Ok(Rendered {
        samples: samples.iter().map(|v| (v * gain) as f32).collect(),
        body_len,
    })
}

/// ノイズ用の乱数。同じ種からは、いつも同じ並びになる。
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
    }
}

/// 波形の段差をなめらかにする補正（PolyBLEP）。
fn smooth_step(phase: f64, step: f64) -> f64 {
    if phase < step {
        let t = phase / step;
        t + t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn wave(kind: Waveform, phase: f64, step: f64) -> f64 {
    match kind {
        Waveform::Sine => sin(TAU * phase),
        Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        Waveform::Square => {
            let raw = if phase < 0.5 { 1.0 } else { -1.0 };
            0.7 * (raw + smooth_step(phase, step) - smooth_step((phase + 0.5) % 1.0, step))
        }
        Waveform::Sawtooth => 0.8 * (2.0 * phase - 1.0 - smooth_step(phase, step)),
    }
}

/// 高い音を削るフィルター（2次の状態変数型）。
#[derive(Default)]
struct LowPass {
    a: [f64; 3],
    s1: f64,
    s2: f64,
}

impl LowPass {
    fn set(&mut self, cutoff: f64, rate: f64) {
        let g = tan(PI * cutoff / rate);
        let a1 = 1.0 / (1.0 + g * (g + std::f64::consts::SQRT_2));
        self.a = [a1, g * a1, g * g * a1];
    }

    fn run(&mut self, input: f64) -> f64 {
        let v3 = input - self.s2;
        let v1 = self.a[0] * self.s1 + self.a[1] * v3;
        let v2 = self.s2 + self.a[1] * self.s1 + self.a[2] * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        v2
    }
}

/// 響きを加える前の音を作る。
fn body(p: &Params, seed: u32, len: usize) -> Vec<f64> {
    let rate = f64::from(SAMPLE_RATE) * OVERSAMPLE as f64;
    let noise_mix = (p.noise + p.roughness * 0.35).min(1.0);
    let drive = 1.0 + (p.distortion + p.roughness * 0.6) * 8.0;
    let drive_scale = 1.0 / tanh(drive);
    let cutoff = 300.0 * pow(2.0, p.brightness * 5.6);
    // 鳴り始めの「プツッ」という音を防ぐため、少なくとも1ミリ秒かけて立ち上げる
    let attack = p.attack.max(0.001 / p.duration_sec);
    let decay = 1.0 + p.decay * 7.0;

    let mut noise = Noise(u64::from(seed));
    let mut filter = LowPass::default();
    let mut phase = 0.0;
    let mut step = 0.0;
    (0..len)
        .map(|i| {
            let t = i as f64 / len as f64;
            // 音程とフィルターはゆっくり動くので、16点ごとに計算すれば足りる
            if i % 16 == 0 {
                let second = if t >= SECOND_NOTE_AT {
                    p.second_note_semitones
                } else {
                    0.0
                };
                let semitones = p.pitch_slide_semitones * t + second;
                let hz = p.pitch_hz * pow(2.0, semitones / 12.0);
                step = hz.min(rate / 4.0) / rate;
                let cut = cutoff * pow(2.0, p.filter_slide_octaves * t);
                filter.set(cut.clamp(20.0, 20_000.0), rate);
            }
            phase = (phase + step) % 1.0;
            let mixed =
                wave(p.waveform, phase, step) * (1.0 - noise_mix) + noise.next() * noise_mix;
            let filtered = filter.run(tanh(mixed * drive) * drive_scale);
            let envelope = if t < attack {
                t / attack
            } else {
                exp(-decay * (t - attack) / (1.0 - attack))
            };
            filtered * envelope * ((1.0 - t) / 0.06).min(1.0)
        })
        .collect()
}

/// 2倍の細かさで作った音を、元の細かさに戻す。
fn halve(input: &[f64], len: usize) -> Vec<f64> {
    const HALF: isize = 24;
    let mut weights: Vec<f64> = (-HALF..=HALF)
        .map(|i| {
            let x = i as f64 / OVERSAMPLE as f64;
            let window = 0.5 + 0.5 * cos(PI * i as f64 / (HALF + 1) as f64);
            window * if i == 0 { 1.0 } else { sin(PI * x) / (PI * x) }
        })
        .collect();
    let sum: f64 = weights.iter().sum();
    weights.iter_mut().for_each(|w| *w /= sum);
    (0..len as isize)
        .map(|n| {
            weights
                .iter()
                .enumerate()
                .filter_map(|(k, w)| {
                    let at = n * OVERSAMPLE as isize + k as isize - HALF;
                    input.get(usize::try_from(at).ok()?).map(|v| v * w)
                })
                .sum()
        })
        .collect()
}

/// 響きを加え、その分だけ音を長くする。
fn add_reverb(samples: &mut Vec<f64>, p: &Params) {
    let rate = f64::from(SAMPLE_RATE);
    let body_len = samples.len();
    let tail = ((0.08 + p.reverb_length * 0.9 * (p.reverb + 0.2)) * rate) as usize;
    let len = body_len + tail;
    samples.resize(len, 0.0);

    // 長さの違うこだまを重ね、さらに細かく散らす（Schroeder型）
    let feedback = 0.45 + p.reverb_length * 0.4;
    let mut wet = vec![0.0; len];
    for delay in [1_426, 1_781, 1_973, 2_098] {
        let mut echo = vec![0.0; len];
        for i in delay..len {
            echo[i] = samples[i - delay] + echo[i - delay] * feedback;
            wet[i] += echo[i] * 0.35;
        }
    }
    for delay in [240, 82] {
        let mut out = vec![0.0; len];
        for i in 0..len {
            let (past_in, past_out) = if i >= delay {
                (wet[i - delay], out[i - delay])
            } else {
                (0.0, 0.0)
            };
            out[i] = -0.5 * wet[i] + past_in + 0.5 * past_out;
        }
        wet = out;
    }
    for (i, (dry, wet)) in samples.iter_mut().zip(&wet).enumerate() {
        *dry += wet * p.reverb;
        if i >= body_len {
            *dry *= 1.0 - (i - body_len) as f64 / tail as f64;
        }
    }
}
