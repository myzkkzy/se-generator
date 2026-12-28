//! 音質と反応の速さを確かめるための画面。
//!
//! 第1版の画面ではない。画面案に沿った画面は、別に作る。

use crate::audio::{Audio, Preview, Timing};
use crate::{measure, platform, theme};
use eframe::egui::{
    self, Button, CentralPanel, Color32, Frame, Grid, Key, Margin, Panel, Pos2, RichText,
    ScrollArea, Sense, Slider, Stroke, Ui, Vec2, vec2,
};
use engine::{Category, Genre, Preset, SPECS, Sound, Waveform};
use std::time::Duration;
use web_time::Instant;

/// スライダーを動かしている間に、音を鳴らし直す間隔。
const REPLAY_INTERVAL: Duration = Duration::from_millis(60);
/// 自動計測の回数と間隔。
const TRIALS: usize = 50;
const TRIAL_INTERVAL: Duration = Duration::from_millis(200);
/// これより幅が狭いときは、スマホ向けに縦に並べる。
const NARROW: f32 = 760.0;

/// 幅の狭い画面で、下半分に出すもの。
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Choose,
    Adjust,
}

pub struct App {
    audio: Result<Audio, String>,
    font: Option<String>,
    presets: Vec<Preset>,
    /// 一覧に出しているジャンル。
    genre: Genre,
    page: Page,
    /// 選んだプリセットの位置。値を調整しても、元にした音が分かるように残す。
    selected: Option<usize>,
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
        let sound = presets[0].sound.clone();
        Self {
            audio: Audio::open(),
            font,
            presets,
            genre: Genre::Basic,
            page: Page::Choose,
            selected: None,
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
                    "{s}\n出力先: {}\n環境: {} / フォント: {}",
                    self.audio.as_ref().map_or("", |a| &a.output),
                    platform::environment(),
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

    /// ジャンルを選ぶボタン。選ぶと、下の一覧がそのジャンルの音に替わる。
    fn genre_tabs(&mut self, ui: &mut Ui, narrow: bool) {
        let mut tab = |ui: &mut Ui, genre: Genre, size: Vec2| {
            let button = choice(genre.label(), genre == self.genre).min_size(size);
            if ui.add(button).clicked() {
                self.genre = genre;
            }
        };
        if narrow {
            // 名前の長さがまちまちなので、列をそろえずに詰めて並べる
            let size = vec2(56.0, ui.spacing().interact_size.y);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for genre in Genre::ALL {
                    tab(ui, genre, size);
                }
            });
        } else {
            grid(ui, 2, Genre::ALL.len(), |ui, i, size| {
                tab(ui, Genre::ALL[i], size);
            });
        }
    }

    /// 選んでいるジャンルの音の一覧。
    fn preset_list(&mut self, ui: &mut Ui, columns: usize) {
        let mut chosen = None;
        for category in Category::ALL {
            let list: Vec<(usize, &str)> = self
                .presets
                .iter()
                .enumerate()
                .filter(|(_, p)| p.genre == self.genre && p.sound.category == category)
                .map(|(i, p)| (i, p.sound.name.as_str()))
                .collect();
            ui.label(
                RichText::new(category.label())
                    .color(theme::MUTED)
                    .size(13.0),
            );
            grid(ui, columns, list.len(), |ui, n, size| {
                let (i, name) = list[n];
                let (thickness, color) = if self.selected == Some(i) {
                    (2.0, theme::ACCENT)
                } else {
                    (1.0, theme::LINE)
                };
                let button = Button::new(RichText::new(name).size(13.5))
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(thickness, color))
                    .min_size(size);
                if ui.add(button).clicked() {
                    chosen = Some(i);
                }
            });
        }
        if let Some(i) = chosen {
            self.selected = Some(i);
            self.sound = self.presets[i].sound.clone();
            self.changed();
        }
    }

    fn screen(&self, ui: &mut Ui, height: f32) {
        let size = vec2(ui.available_width(), height);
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
        ui.horizontal_wrapped(|ui| {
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
        });
        let text = match &self.preview {
            Some(p) => {
                let sec = |n: usize| n as f64 / f64::from(engine::SAMPLE_RATE);
                format!(
                    "{}　{:.2} 秒（響きを含めて {:.2} 秒）",
                    self.sound.name,
                    sec(p.body_len),
                    sec(p.samples.len())
                )
            }
            None => "プリセットを選ぶと音が鳴ります".to_owned(),
        };
        ui.label(text);
    }

    fn params(&mut self, ui: &mut Ui, narrow: bool) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("波形");
            for w in Waveform::ALL {
                let on = w == self.sound.params.waveform;
                let button = choice(w.label(), on);
                if ui.add(button).clicked() && !on {
                    self.sound.params.waveform = w;
                    changed = true;
                }
            }
        });
        Grid::new("params")
            .num_columns(if narrow { 2 } else { 4 })
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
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
                    if narrow || i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        if changed {
            self.changed();
        }
    }

    fn speed(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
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

/// いくつかから1つを選ぶボタン。
fn choice(label: &str, on: bool) -> Button<'static> {
    let (text, fill) = if on {
        (Color32::WHITE, theme::INK)
    } else {
        (theme::INK, Color32::WHITE)
    };
    Button::new(RichText::new(label.to_owned()).color(text).size(14.0)).fill(fill)
}

/// 同じ大きさのボタンを、決まった列数で並べる。
fn grid(ui: &mut Ui, columns: usize, count: usize, mut add: impl FnMut(&mut Ui, usize, Vec2)) {
    let gap = 6.0;
    let width = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
    let size = vec2(width.floor(), ui.spacing().interact_size.y);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        ui.spacing_mut().button_padding.x = 3.0;
        for start in (0..count).step_by(columns) {
            ui.horizontal(|ui| {
                for i in start..(start + columns).min(count) {
                    add(ui, i, size);
                }
            });
        }
    });
}

impl App {
    /// 波形と再生の操作。
    fn player(&mut self, ui: &mut Ui, height: f32) {
        ui.label(
            RichText::new("試作版：音と操作感を確かめるための画面です")
                .color(theme::MUTED)
                .size(13.0),
        );
        let problem = match &self.audio {
            Ok(a) => a.problem(),
            Err(e) => Some(e.clone()),
        };
        if let Some(e) = problem {
            ui.label(RichText::new(e).color(theme::ACCENT).strong());
        }
        self.screen(ui, height);
        self.transport(ui);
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
        let main = panel.fill(theme::BACKGROUND);
        if ui.available_width() < NARROW {
            // 値を変えながら波形を見られるように、上に固定する
            Panel::top("player").frame(panel).show(ui, |ui| {
                self.player(ui, 64.0);
                ui.spacing_mut().interact_size.y = 40.0;
                let pages = [(Page::Choose, "音を選ぶ"), (Page::Adjust, "調整する")];
                grid(ui, 2, pages.len(), |ui, i, size| {
                    let (page, label) = pages[i];
                    if ui
                        .add(choice(label, page == self.page).min_size(size))
                        .clicked()
                    {
                        self.page = page;
                    }
                });
            });
            CentralPanel::default().frame(main).show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 40.0;
                match self.page {
                    Page::Choose => {
                        self.genre_tabs(ui, true);
                        ui.separator();
                        ScrollArea::vertical().id_salt("choose").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            self.preset_list(ui, 3);
                        });
                    }
                    Page::Adjust => {
                        ScrollArea::vertical().id_salt("adjust").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.spacing_mut().slider_width =
                                (ui.available_width() - 210.0).max(90.0);
                            self.params(ui, true);
                            ui.separator();
                            self.speed(ui);
                            ui.add_space(24.0);
                        });
                    }
                }
            });
        } else {
            Panel::left("presets")
                .exact_size(290.0)
                .resizable(false)
                .frame(panel)
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 32.0;
                    ui.label(RichText::new("ジャンル").strong());
                    self.genre_tabs(ui, false);
                    ui.separator();
                    ScrollArea::vertical().show(ui, |ui| {
                        self.preset_list(ui, 2);
                    });
                });
            CentralPanel::default().frame(main).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                self.player(ui, 150.0);
                ui.separator();
                // 2列に並べるので、名前と数値の幅を除いた残りを分け合う
                ui.spacing_mut().slider_width =
                    ((ui.available_width() - 430.0) / 2.0).clamp(90.0, 220.0);
                self.params(ui, false);
                ui.separator();
                self.speed(ui);
            });
        }
        self.play_if_changed(&ctx);
    }
}
