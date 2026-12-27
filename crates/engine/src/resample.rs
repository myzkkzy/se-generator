use libm::{cos, sin};
use std::f64::consts::PI;

/// 1つの点を作るときに参照する、片側の点の数。
const HALF: usize = 16;

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// 音の高さと長さを変えずに、1秒あたりの点の数を変える。
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let g = gcd(from, to);
    let (up, down) = (u64::from(to / g), u64::from(from / g));
    let cutoff = (f64::from(to) / f64::from(from)).min(1.0);
    let half = (HALF as f64 / cutoff).ceil() as usize;

    // 点と点の間の位置は`up`通りしかないので、重みを先に作っておく
    let table: Vec<Vec<f32>> = (0..up)
        .map(|phase| {
            let frac = phase as f64 / up as f64;
            let weights: Vec<f64> = (0..2 * half)
                .map(|i| {
                    let x = i as f64 - (half as f64 - 1.0) - frac;
                    let window = 0.5 + 0.5 * cos(PI * x / half as f64);
                    let y = PI * x * cutoff;
                    window * if x == 0.0 { 1.0 } else { sin(y) / y }
                })
                .collect();
            let sum: f64 = weights.iter().sum();
            weights.iter().map(|w| (w / sum) as f32).collect()
        })
        .collect();

    let len = (input.len() as u64 * up).div_ceil(down);
    (0..len)
        .map(|n| {
            let pos = n * down;
            let start = (pos / up) as isize - (half as isize - 1);
            table[(pos % up) as usize]
                .iter()
                .enumerate()
                .filter_map(|(i, w)| {
                    let at = usize::try_from(start + i as isize).ok()?;
                    input.get(at).map(|v| v * w)
                })
                .sum()
        })
        .collect()
}
