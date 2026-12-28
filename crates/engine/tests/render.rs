//! できた音を確かめる。

use engine::{Genre, Preset, SAMPLE_RATE, SPECS, Sound, Waveform, presets, render, resample};
use std::f64::consts::TAU;

fn plain(hz: f64, waveform: Waveform) -> Sound {
    let mut s = presets().remove(0).sound;
    let p = &mut s.params;
    for spec in &SPECS {
        (spec.set)(p, 0.0_f64.max(spec.min));
    }
    p.pitch_hz = hz;
    p.duration_sec = 0.5;
    p.brightness = 1.0;
    p.waveform = waveform;
    p.pitch_slide_semitones = 0.0;
    p.second_note_semitones = 0.0;
    p.filter_slide_octaves = 0.0;
    s
}

/// 指定した高さの成分の強さ。
fn level(x: &[f32], hz: f64, rate: u32) -> f64 {
    let (mut re, mut im, mut sum) = (0.0, 0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / x.len() as f64).cos();
        let a = TAU * hz * i as f64 / f64::from(rate);
        re += f64::from(*v) * w * a.cos();
        im += f64::from(*v) * w * a.sin();
        sum += w;
    }
    2.0 * re.hypot(im) / sum
}

fn fingerprint(samples: &[f32]) -> u64 {
    // 16 bitにそろえた値から求める（FNV-1a）
    samples.iter().fold(0xcbf2_9ce4_8422_2325, |h, v| {
        let q = (v * 32767.0).round() as i16;
        q.to_le_bytes()
            .iter()
            .fold(h, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
    })
}

#[test]
fn すべてのプリセットが音割れせずに鳴る() {
    for Preset { sound: s, .. } in presets() {
        let r = render(&s).unwrap();
        let peak = r.samples.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!((0.89..=0.901).contains(&peak), "{}: {peak}", s.name);
        assert!(r.samples.iter().all(|v| v.is_finite()), "{}", s.name);
    }
}

#[test]
fn 範囲の端の値でも壊れない() {
    for spec in &SPECS {
        for v in [spec.min, spec.max] {
            for mut s in [presets().remove(12).sound, plain(440.0, Waveform::Square)] {
                (spec.set)(&mut s.params, v);
                let r = render(&s).unwrap();
                assert!(
                    r.samples.iter().all(|x| x.abs() <= 0.901),
                    "{} {v}",
                    spec.key
                );
            }
        }
    }
}

#[test]
fn 入力した長さと音の長さが一致する() {
    for sec in [0.05, 0.5, 1.25, 2.5] {
        let mut s = plain(440.0, Waveform::Sine);
        s.params.duration_sec = sec;
        let expected = (sec * f64::from(SAMPLE_RATE)) as usize;
        let dry = render(&s).unwrap();
        assert_eq!((dry.samples.len(), dry.body_len), (expected, expected));
        s.params.reverb = 0.5;
        let wet = render(&s).unwrap();
        assert_eq!(wet.body_len, expected);
        assert!(wet.samples.len() > expected);
    }
}

#[test]
fn 鳴り始めと鳴り終わりに段差がない() {
    for Preset { sound: s, .. } in presets() {
        let x = render(&s).unwrap().samples;
        assert!(x[0].abs() < 0.05, "{} 始め {}", s.name, x[0]);
        assert!(x[x.len() - 1].abs() < 0.01, "{} 終わり", s.name);
    }
}

#[test]
fn 指定した高さの音が出る() {
    let x = render(&plain(440.0, Waveform::Sine)).unwrap().samples;
    let target = level(&x, 440.0, SAMPLE_RATE);
    for other in [220.0, 330.0, 554.0, 880.0] {
        assert!(target > 30.0 * level(&x, other, SAMPLE_RATE), "{other}");
    }
}

#[test]
fn 高い矩形波に濁りが少ない() {
    // 2637 Hzの矩形波で、本来の倍音ではない成分を探す
    let hz = 2637.0;
    let x = render(&plain(hz, Waveform::Square)).unwrap().samples;
    let base = level(&x, hz, SAMPLE_RATE);
    let worst = (1..240)
        .map(|i| f64::from(i) * 100.0)
        .filter(|f| (f / hz - (f / hz).round()).abs() * hz > 90.0)
        .map(|f| level(&x, f, SAMPLE_RATE))
        .fold(0.0, f64::max);
    let db = 20.0 * (worst / base).log10();
    assert!(db < -50.0, "濁りが{db:.1} dB");
}

#[test]
fn 種はノイズだけを変える() {
    let mut s = plain(440.0, Waveform::Sine);
    let a = render(&s).unwrap().samples;
    s.seed += 1;
    assert_eq!(a, render(&s).unwrap().samples);
    s.params.noise = 0.5;
    let b = render(&s).unwrap().samples;
    s.seed += 1;
    assert_ne!(b, render(&s).unwrap().samples);
}

#[test]
fn 点の数を変えても高さと長さが保たれる() {
    let x = render(&plain(1000.0, Waveform::Sine)).unwrap().samples;
    for rate in [44_100, 96_000] {
        let y = resample(&x, SAMPLE_RATE, rate);
        assert!((y.len() as f64 / f64::from(rate) - 0.5).abs() < 1e-4);
        let (a, b) = (level(&x, 1000.0, SAMPLE_RATE), level(&y, 1000.0, rate));
        assert!((a / b - 1.0).abs() < 0.01, "{rate}: {a} {b}");
    }
}

/// 計算方法を変えると、保存済みの音が変わってしまう。それに気づくための検査。
/// WindowsとLinuxで同じ値になることも、ここで確かめている。
///
/// 第1版の公開前に意図して音を変えたときは、表示された値に書き換える。
/// 公開後は書き換えず、`SYNTH_VERSION`を上げて古い計算方法を残す。
#[test]
fn 計算結果が変わっていない() {
    let combined = |basic: bool| {
        let hash = presets()
            .iter()
            .filter(|p| (p.genre == Genre::Basic) == basic)
            .map(|p| fingerprint(&render(&p.sound).unwrap().samples))
            .fold(0_u64, |h, v| h.rotate_left(7) ^ v);
        format!("{hash:016x}")
    };
    assert_eq!(
        (combined(true).as_str(), combined(false).as_str()),
        ("fd8792c1a4d46276", "e63cf11cdad36737")
    );
}
