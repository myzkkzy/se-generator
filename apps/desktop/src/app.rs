//! 音質と反応の速さを確かめるための画面。
//!
//! 第1版の画面ではない。画面案に沿った画面は、別に作る。

use crate::audio::{Audio, Preview, Timing};
use crate::{measure, theme};
use eframe::egui::{
    self, Button, CentralPanel, Color32, Frame, Grid, Key, Margin, Panel, Pos2, RichText,
    ScrollArea, Sense, Slider, Stroke, Ui, vec2,
};
use engine::{Category, SPECS, Sound, Waveform};
use std::time::{Duration, Instant};

/// スライダーを動かしている間に、音を鳴らし直す間隔。
const REPLAY_INTERVAL: Duration = Duration::from_millis(60);
/// 自動計測の回数と間隔。
const TRIALS: usize = 50;
const TRIAL_INTERVAL: Duration = Duration::from_millis(200);

pub struct App {
    audio: Result<Audio, String>,
    font: Option<String>,
    presets: Vec<Sound>,
    sound: Sound,
    preview: Option<Preview>,
    /// まだ鳴らしていない変更があった時刻。
    changed_at: Option<Instant>,
    played_at: Option<Instant>,
    timings: Vec<Timing>,
    trials_left: usize,
    result: Option<String>,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        let font = theme::apply(ctx);
        let presets = engine::presets();
        let sound = presets[0].clone();
        Self {
            audio: Audio::open(),
            font,
            presets,
            sound,
            preview: None,
            changed_at: None,
            played_at: None,
            timings: Vec::new(),
            trials_left: 0,
            result: None,
        }
    }

    fn changed(&mut self) {
        self.changed_at = Some(Instant::now());
    }

    /// 変更があれば鳴らす。続けて変わっている間は、間隔を空ける。
    fn play_if_changed(&mut self, ctx: &egui::Context) {
        let (Some(changed_at), Ok(audio)) = (self.changed_at, &self.audio) else {
            return;
        };
        let wait = self.played_at.map_or(Duration::ZERO, |t| {
            REPLAY_INTERVAL.saturating_sub(t.elapsed())
        });
        if wait.is_zero() {
            audio.play(&self.sound, changed_at);
            self.changed_at = None;
            self.played_at = Some(Instant::now());
        } else {
            ctx.request_repaint_after(wait);
        }
    }

    fn collect(&mut self, ctx: &egui::Context) {
        let Ok(audio) = &self.audio else { return };
        if let Some(p) = audio.latest_preview() {
            self.preview = Some(p);
        }
        self.timings.extend(audio.new_timings());
        // 計算と再生の結果は別のスレッドから届くので、鳴らした直後は見に行く
        if self
            .played_at
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    /// 自動計測を進める。明るさをわずかに変えて、鳴るまでの時間を測る。
    fn run_trials(&mut self, ctx: &egui::Context) {
        if self.trials_left == 0 {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(10));
        let due = self.played_at.is_none_or(|t| t.elapsed() >= TRIAL_INTERVAL);
        if !due {
            return;
        }
        // 最後の1回は、結果が届くのを待つために使う
        self.trials_left -= 1;
        if self.trials_left == 0 {
            self.result = measure::summary(&self.timings).map(|s| {
                format!(
                    "{s}\n出力先: {}\n環境: {} {} / フォント: {}",
                    self.audio.as_ref().map_or("", |a| &a.output),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    self.font.as_deref().unwrap_or("なし"),
                )
            });
        } else {
            let b = &mut self.sound.params.brightness;
            *b += if self.trials_left.is_multiple_of(2) {
                0.01
            } else {
                -0.01
            };
            *b = b.clamp(0.0, 1.0);
            self.changed();
        }
    }

    fn preset_list(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("プリセット").strong());
        ScrollArea::vertical().show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            let mut chosen = None;
            for category in Category::ALL {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(category.label())
                        .color(theme::MUTED)
                        .size(13.0),
                );
                for p in self.presets.iter().filter(|p| p.category == category) {
                    let on = p.name == self.sound.name;
                    let button = Button::new(&p.name)
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(
                            if on { 2.0 } else { 1.0 },
                            if on { theme::INK } else { theme::LINE },
                        ))
                        .min_size(vec2(ui.available_width(), 30.0));
                    if ui.add(button).clicked() {
                        chosen = Some(p.clone());
                    }
                }
            }
            if let Some(p) = chosen {
                self.sound = p;
                self.changed();
            }
        });
    }

    fn screen(&self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), 150.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, theme::SCREEN);
        let Some(p) = &self.preview else { return };
        let columns = (size.x / 2.0) as usize;
        let per = p.samples.len().div_ceil(columns.max(1)).max(1);
        for (i, part) in p.samples.chunks(per).enumerate() {
            let (low, high) = part
                .iter()
                .fold((0.0_f32, 0.0_f32), |(l, h), v| (l.min(*v), h.max(*v)));
            let x = rect.left() + i as f32 * 2.0 + 1.0;
            let y = |v: f32| rect.center().y - v * size.y * 0.45;
            painter.line_segment(
                [Pos2::new(x, y(high) - 0.5), Pos2::new(x, y(low) + 0.5)],
                Stroke::new(1.5, theme::WAVE),
            );
        }
    }

    fn transport(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let play = Button::new(RichText::new("再生").color(Color32::WHITE))
                .fill(theme::ACCENT)
                .min_size(vec2(110.0, 36.0));
            // 文字の入力中は、スペースキーを再生に使わない
            let space =
                !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(Key::Space));
            if ui.add(play).clicked() || space {
                self.changed();
            }
            if ui
                .add(Button::new("止める").min_size(vec2(80.0, 36.0)))
                .clicked()
                && let Ok(a) = &self.audio
            {
                a.stop();
            }
            if ui
                .add(Button::new("設定をコピー").min_size(vec2(110.0, 36.0)))
                .on_hover_text("今の音の設定を、JSONとしてコピーします")
                .clicked()
                && let Ok(json) = self.sound.to_json()
            {
                ui.ctx().copy_text(json);
            }
            if let Some(p) = &self.preview {
                let sec = |n: usize| n as f64 / f64::from(engine::SAMPLE_RATE);
                ui.label(format!(
                    "{}　{:.2} 秒（響きを含めて {:.2} 秒）",
                    self.sound.name,
                    sec(p.body_len),
                    sec(p.samples.len())
                ));
            }
        });
    }

    fn params(&mut self, ui: &mut Ui) {
        let mut changed = false;
        Grid::new("params")
            .num_columns(4)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label("波形");
                ui.horizontal(|ui| {
                    for w in Waveform::ALL {
                        let on = w == self.sound.params.waveform;
                        let (text, fill) = if on {
                            (Color32::WHITE, theme::INK)
                        } else {
                            (theme::INK, Color32::WHITE)
                        };
                        let button = Button::new(RichText::new(w.label()).color(text)).fill(fill);
                        if ui.add(button).clicked() && !on {
                            self.sound.params.waveform = w;
                            changed = true;
                        }
                    }
                });
                ui.end_row();
                for (i, spec) in SPECS.iter().enumerate() {
                    ui.label(spec.label);
                    let mut value = (spec.get)(&self.sound.params);
                    let slider = Slider::new(&mut value, spec.min..=spec.max)
                        .logarithmic(spec.logarithmic)
                        .max_decimals(3);
                    if ui.add(slider).changed() {
                        (spec.set)(&mut self.sound.params, value);
                        changed = true;
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        if changed {
            self.changed();
        }
    }

    fn speed(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("反応の速さ").strong());
            let running = self.trials_left > 0;
            let text = if running {
                "計測中"
            } else {
                "50回計測する"
            };
            if ui.add_enabled(!running, Button::new(text)).clicked() {
                self.timings.clear();
                self.result = None;
                self.trials_left = TRIALS + 1;
            }
            if let Some(r) = &self.result
                && ui.button("結果をコピー").clicked()
            {
                ui.ctx().copy_text(r.clone());
            }
        });
        match (&self.result, self.timings.last()) {
            (Some(r), _) => ui.label(r),
            (None, Some(t)) => ui.label(format!(
                "直前の1回: 値を変えてから {:.1}ミリ秒で音が鳴る見込み",
                t.total().as_secs_f64() * 1000.0
            )),
            (None, None) => ui.label("音を鳴らすと、かかった時間を表示します"),
        };
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.collect(&ctx);
        self.run_trials(&ctx);

        let panel = Frame::new()
            .fill(theme::PANEL)
            .inner_margin(Margin::same(14));
        Panel::left("presets")
            .exact_size(210.0)
            .resizable(false)
            .frame(panel)
            .show(ui, |ui| self.preset_list(ui));
        CentralPanel::default()
            .frame(panel.fill(theme::BACKGROUND))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                let problem = match &self.audio {
                    Ok(a) => a.problem(),
                    Err(e) => Some(e.clone()),
                };
                if let Some(e) = problem {
                    ui.label(RichText::new(e).color(theme::ACCENT).strong());
                }
                self.screen(ui);
                self.transport(ui);
                ui.separator();
                self.params(ui);
                ui.separator();
                self.speed(ui);
            });
        self.play_if_changed(&ctx);
    }
}
