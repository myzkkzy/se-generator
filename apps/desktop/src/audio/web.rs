//! ブラウザでの再生。
//!
//! ブラウザの音声機能（Web Audio API）に、できた音をまとめて渡して鳴らす。

use super::{FADE_MS, Preview, Timing};
use engine::Sound;
use std::cell::{Cell, RefCell};
use std::time::Duration;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AudioBufferSourceNode, AudioContext, AudioContextState, AudioScheduledSourceNode, GainNode,
};
use web_time::Instant;

struct Playing {
    source: AudioBufferSourceNode,
    gain: GainNode,
}

pub struct Audio {
    context: AudioContext,
    playing: RefCell<Option<Playing>>,
    preview: Cell<Option<Preview>>,
    timings: RefCell<Vec<Timing>>,
    problem: RefCell<Option<String>>,
    /// 出力先の説明。
    pub output: String,
}

impl Audio {
    pub fn open() -> Result<Self, String> {
        let context =
            AudioContext::new().map_err(|_| "このブラウザでは音を鳴らせません".to_owned())?;
        unlock_on_touch(&context);
        let output = format!("ブラウザ / {} Hz", context.sample_rate());
        Ok(Self {
            context,
            playing: RefCell::default(),
            preview: Cell::default(),
            timings: RefCell::default(),
            problem: RefCell::default(),
            output,
        })
    }

    /// 音を作り直して鳴らす。
    pub fn play(&self, sound: &Sound, changed_at: Instant) {
        let Ok(r) = engine::render(sound) else { return };
        let render = changed_at.elapsed();
        self.stop();
        *self.problem.borrow_mut() = match self.start(&r.samples) {
            Ok(playing) => {
                *self.playing.borrow_mut() = Some(playing);
                None
            }
            Err(e) => Some(format!("音を鳴らせません（{e:?}）")),
        };
        // 音が許可されるまでは、実際には鳴っていないので記録しない
        if self.context.state() == AudioContextState::Running {
            self.timings.borrow_mut().push(Timing {
                render,
                handover: changed_at.elapsed().saturating_sub(render),
                output: self.output_delay(),
            });
        }
        self.preview.set(Some(Preview {
            samples: r.samples,
            body_len: r.body_len,
        }));
    }

    fn start(&self, samples: &[f32]) -> Result<Playing, JsValue> {
        let buffer = self.context.create_buffer(
            1,
            u32::try_from(samples.len()).unwrap_or(u32::MAX),
            engine::SAMPLE_RATE as f32,
        )?;
        buffer.copy_to_channel(samples, 0)?;
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        let gain = self.context.create_gain()?;
        source.connect_with_audio_node(&gain)?;
        gain.connect_with_audio_node(&self.context.destination())?;
        source.start()?;
        Ok(Playing { source, gain })
    }

    pub fn stop(&self) {
        let Some(p) = self.playing.borrow_mut().take() else {
            return;
        };
        let now = self.context.current_time();
        let end = now + f64::from(FADE_MS) / 1000.0;
        // すでに鳴り終わっている音では失敗するが、止まっているので問題ない
        let level = p.gain.gain();
        let _ = level.set_value_at_time(1.0, now);
        let _ = level.linear_ramp_to_value_at_time(0.0, end);
        let _ = AudioScheduledSourceNode::stop_with_when(&p.source, end);
    }

    /// ブラウザが知らせる、スピーカーに届くまでの時間の見込み。
    fn output_delay(&self) -> Duration {
        let sum = ["baseLatency", "outputLatency"]
            .iter()
            .filter_map(|key| js_sys::Reflect::get(&self.context, &JsValue::from_str(key)).ok())
            .filter_map(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .sum();
        Duration::try_from_secs_f64(sum).unwrap_or_default()
    }

    /// 最も新しい波形。前回から変わっていなければ`None`。
    pub fn latest_preview(&self) -> Option<Preview> {
        self.preview.take()
    }

    pub fn new_timings(&self) -> impl Iterator<Item = Timing> + '_ {
        self.timings.take().into_iter()
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.borrow().clone()
    }
}

/// ブラウザは、利用者が画面に触れるまで音を鳴らさない。触れたときに許可を得る。
fn unlock_on_touch(context: &AudioContext) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let context = context.clone();
    let resume = Closure::<dyn Fn()>::new(move || {
        if context.state() != AudioContextState::Running {
            let _ = context.resume();
        }
    });
    for event in ["pointerup", "touchend", "keydown"] {
        let _ = document.add_event_listener_with_callback_and_bool(
            event,
            resume.as_ref().unchecked_ref(),
            true,
        );
    }
    // ページを開いている間ずっと使うので、片付けない
    resume.forget();
}
