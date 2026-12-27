//! 音の計算と再生。
//!
//! 画面、計算、再生はそれぞれ別のスレッドで動く。計算中も画面は止まらない。

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use engine::Sound;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 音を切り替えるときに、前の音を消すまでの時間（ミリ秒）。
const FADE_MS: u32 = 3;

struct Request {
    sound: Sound,
    changed_at: Instant,
}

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

enum Command {
    Play(Voice),
    Stop,
}

struct Voice {
    samples: Vec<f32>,
    pos: usize,
    render: Duration,
    ready_at: Instant,
    started: bool,
}

/// 波形の表示に使う、できた音。
pub struct Preview {
    pub samples: Vec<f32>,
    pub body_len: usize,
}

pub struct Audio {
    requests: Sender<Request>,
    commands: SyncSender<Command>,
    previews: Receiver<Preview>,
    timings: Receiver<Timing>,
    problem: Arc<Mutex<Option<String>>>,
    /// 出力先の説明。
    pub output: String,
    _stream: cpal::Stream,
}

impl Audio {
    pub fn open() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("音の出力先が見つかりません")?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("音の出力先を使えません: {e}"))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let name = device
            .description()
            .map_or_else(|_| "不明な機器".into(), |d| d.to_string());
        let output = format!(
            "{name} / {} Hz / {}ch / {format}",
            config.sample_rate, config.channels
        );

        let (command_tx, command_rx) = sync_channel(32);
        let (timing_tx, timing_rx) = sync_channel(256);
        let (used_tx, used_rx) = sync_channel(64);
        let mixer = Mixer {
            commands: command_rx,
            timings: timing_tx,
            used: used_tx,
            current: None,
            fading: None,
            fade_len: (config.sample_rate * FADE_MS / 1000).max(1),
        };
        let problem = Arc::new(Mutex::new(None));
        let rate = config.sample_rate;
        let stream = open_stream(&device, config, format, mixer, problem.clone())?;
        stream
            .play()
            .map_err(|e| format!("再生を始められません: {e}"))?;

        let (request_tx, request_rx) = channel();
        let (preview_tx, preview_rx) = channel();
        let worker_commands = command_tx.clone();
        std::thread::Builder::new()
            .name("render".into())
            .spawn(move || work(&request_rx, &worker_commands, &preview_tx, &used_rx, rate))
            .map_err(|e| format!("計算を始められません: {e}"))?;

        Ok(Self {
            requests: request_tx,
            commands: command_tx,
            previews: preview_rx,
            timings: timing_rx,
            problem,
            output,
            _stream: stream,
        })
    }

    /// 音を作り直して鳴らす。
    pub fn play(&self, sound: &Sound, changed_at: Instant) {
        // 計算のスレッドは、このアプリが終わるまで動き続ける
        let _ = self.requests.send(Request {
            sound: sound.clone(),
            changed_at,
        });
    }

    pub fn stop(&self) {
        let _ = self.commands.try_send(Command::Stop);
    }

    /// 最も新しい波形。前回から変わっていなければ`None`。
    pub fn latest_preview(&self) -> Option<Preview> {
        self.previews.try_iter().last()
    }

    pub fn new_timings(&self) -> impl Iterator<Item = Timing> + '_ {
        self.timings.try_iter()
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.lock().ok()?.clone()
    }
}

/// 頼まれた音を順に作る。頼みがたまっていたら、最も新しいものだけを作る。
fn work(
    requests: &Receiver<Request>,
    commands: &SyncSender<Command>,
    previews: &Sender<Preview>,
    used: &Receiver<Voice>,
    rate: u32,
) {
    while let Ok(first) = requests.recv() {
        let request = requests.try_iter().last().unwrap_or(first);
        // 使い終わった音は、再生を邪魔しないようにここで捨てる
        used.try_iter().for_each(drop);
        let Ok(r) = engine::render(&request.sound) else {
            continue;
        };
        let samples = engine::resample(&r.samples, engine::SAMPLE_RATE, rate);
        let ready_at = Instant::now();
        let voice = Voice {
            samples,
            pos: 0,
            render: ready_at - request.changed_at,
            ready_at,
            started: false,
        };
        if commands.send(Command::Play(voice)).is_err() {
            return;
        }
        let _ = previews.send(Preview {
            samples: r.samples,
            body_len: r.body_len,
        });
    }
}

fn open_stream(
    device: &Device,
    config: StreamConfig,
    format: SampleFormat,
    mixer: Mixer,
    problem: Arc<Mutex<Option<String>>>,
) -> Result<cpal::Stream, String> {
    match format {
        SampleFormat::F32 => build::<f32>(device, config, mixer, problem),
        SampleFormat::I16 => build::<i16>(device, config, mixer, problem),
        SampleFormat::I24 => build::<cpal::I24>(device, config, mixer, problem),
        SampleFormat::I32 => build::<i32>(device, config, mixer, problem),
        other => Err(format!("この出力形式には対応していません: {other}")),
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut mixer: Mixer,
    problem: Arc<Mutex<Option<String>>>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(config.channels);
    device
        .build_output_stream(
            config,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                let t = info.timestamp();
                mixer.fill(out, channels, t.playback.duration_since(t.callback));
            },
            move |e| {
                // 出力先の切り替えや一時的な途切れは、そのまま続けられる
                let harmless = matches!(
                    e.kind(),
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                );
                if !harmless && let Ok(mut p) = problem.lock() {
                    *p = Some(format!(
                        "音の出力が止まりました。アプリを起動し直してください（{e}）"
                    ));
                }
            },
            None,
        )
        .map_err(|e| format!("音の出力先を開けません: {e}"))
}

/// 再生のスレッドで動く部分。待たされる処理や、メモリの確保と解放をしない。
struct Mixer {
    commands: Receiver<Command>,
    timings: SyncSender<Timing>,
    used: SyncSender<Voice>,
    current: Option<Voice>,
    /// 消している途中の音と、消えるまでの残り。
    fading: Option<(Voice, u32)>,
    fade_len: u32,
}

impl Mixer {
    fn fill<T: Sample + FromSample<f32>>(
        &mut self,
        out: &mut [T],
        channels: usize,
        output: Duration,
    ) {
        while let Ok(command) = self.commands.try_recv() {
            if let Some(old) = self.current.take()
                && let Some((older, _)) = self.fading.replace((old, self.fade_len))
            {
                self.discard(older);
            }
            if let Command::Play(voice) = command {
                self.current = Some(voice);
            }
        }
        if let Some(v) = self.current.as_mut().filter(|v| !v.started) {
            v.started = true;
            let _ = self.timings.try_send(Timing {
                render: v.render,
                handover: v.ready_at.elapsed(),
                output,
            });
        }
        for frame in out.chunks_mut(channels) {
            let value = T::from_sample(self.next());
            for (i, s) in frame.iter_mut().enumerate() {
                // 3チャンネル以上あるときは、前の左右だけを鳴らす
                *s = if i < 2 { value } else { T::EQUILIBRIUM };
            }
        }
    }

    fn next(&mut self) -> f32 {
        let mut sum = 0.0;
        if let Some(v) = &mut self.current {
            if let Some(s) = v.samples.get(v.pos) {
                sum += s;
                v.pos += 1;
            } else if let Some(done) = self.current.take() {
                self.discard(done);
            }
        }
        if let Some((v, left)) = &mut self.fading {
            let s = v.samples.get(v.pos).copied().unwrap_or(0.0);
            sum += s * *left as f32 / self.fade_len as f32;
            v.pos += 1;
            *left -= 1;
            if *left == 0
                && let Some((done, _)) = self.fading.take()
            {
                self.discard(done);
            }
        }
        sum.clamp(-1.0, 1.0)
    }

    fn discard(&self, voice: Voice) {
        let _ = self.used.try_send(voice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(level: f32, len: usize) -> Command {
        Command::Play(Voice {
            samples: vec![level; len],
            pos: 0,
            render: Duration::from_millis(2),
            ready_at: Instant::now(),
            started: false,
        })
    }

    fn mixer() -> (
        Mixer,
        SyncSender<Command>,
        Receiver<Timing>,
        Receiver<Voice>,
    ) {
        let (command_tx, commands) = sync_channel(8);
        let (timings, timing_rx) = sync_channel(8);
        let (used, used_rx) = sync_channel(8);
        let mixer = Mixer {
            commands,
            timings,
            used,
            current: None,
            fading: None,
            fade_len: 10,
        };
        (mixer, command_tx, timing_rx, used_rx)
    }

    fn pull(m: &mut Mixer, frames: usize, channels: usize) -> Vec<f32> {
        let mut out = vec![9.0_f32; frames * channels];
        m.fill(&mut out, channels, Duration::from_millis(10));
        out
    }

    #[test]
    fn 鳴り終わったら無音になり音を手放す() {
        let (mut m, tx, timings, used) = mixer();
        assert!(pull(&mut m, 4, 2).iter().all(|v| *v == 0.0));
        tx.send(voice(0.5, 3)).unwrap();
        assert_eq!(
            pull(&mut m, 5, 2),
            [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(used.try_iter().count(), 1);
        let t: Vec<_> = timings.try_iter().collect();
        assert_eq!(t.len(), 1);
        assert!(t[0].total() >= Duration::from_millis(12));
    }

    #[test]
    fn 切り替えると前の音がなめらかに消える() {
        let (mut m, tx, _timings, used) = mixer();
        tx.send(voice(0.4, 100)).unwrap();
        pull(&mut m, 5, 1);
        tx.send(voice(0.2, 100)).unwrap();
        let out = pull(&mut m, 12, 1);
        assert!((out[0] - 0.6).abs() < 1e-6);
        assert!(out.windows(2).all(|w| w[0] >= w[1] && w[0] - w[1] < 0.05));
        assert!((out[11] - 0.2).abs() < 1e-6);
        assert_eq!(used.try_iter().count(), 1);
    }

    #[test]
    fn 止めると無音になる() {
        let (mut m, tx, _timings, _used) = mixer();
        tx.send(voice(0.4, 100)).unwrap();
        pull(&mut m, 5, 1);
        tx.send(Command::Stop).unwrap();
        assert!(pull(&mut m, 20, 1)[10..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn 多チャンネルでは前の左右だけを鳴らす() {
        let (mut m, tx, _timings, _used) = mixer();
        tx.send(voice(0.5, 10)).unwrap();
        assert_eq!(pull(&mut m, 1, 6), [0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
    }
}
