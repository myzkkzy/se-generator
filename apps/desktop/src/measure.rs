//! 反応の速さの集計。

use crate::audio::Timing;
use std::time::Duration;

/// 目標の時間（要件定義書の「反応の速さ」）。
pub const TARGET: Duration = Duration::from_millis(100);

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn median(times: impl Iterator<Item = Duration>) -> Duration {
    let mut v: Vec<_> = times.collect();
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or_default()
}

/// 集計した結果の文章。1件もなければ`None`。
pub fn summary(times: &[Timing]) -> Option<String> {
    let longest = times.iter().map(Timing::total).max()?;
    let over = times.iter().filter(|t| t.total() > TARGET).count();
    Some(format!(
        "値を変えてから音が鳴るまで（{}回）\n\
         中央値 {:.1}ミリ秒 / 最大 {:.1}ミリ秒 / 100ミリ秒を超えた回数 {over}\n\
         内訳の中央値: 計算 {:.1} / 受け渡し {:.1} / 出力の見込み {:.1}",
        times.len(),
        ms(median(times.iter().map(Timing::total))),
        ms(longest),
        ms(median(times.iter().map(|t| t.render))),
        ms(median(times.iter().map(|t| t.handover))),
        ms(median(times.iter().map(|t| t.output))),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 中央値と最大値を集計する() {
        let times: Vec<_> = [10, 20, 150]
            .map(|render| Timing {
                render: Duration::from_millis(render),
                handover: Duration::from_millis(1),
                output: Duration::from_millis(2),
            })
            .into();
        let text = summary(&times).unwrap();
        assert!(text.contains("（3回）"));
        assert!(text.contains("中央値 23.0ミリ秒 / 最大 153.0ミリ秒"));
        assert!(text.contains("超えた回数 1"));
        assert_eq!(summary(&[]), None);
    }
}
