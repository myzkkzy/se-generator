//! 色と文字。`docs/design/v1-screens.md`の画面案に合わせる。

use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Theme,
};
use std::path::PathBuf;

pub const BACKGROUND: Color32 = Color32::from_rgb(0xDD, 0xE3, 0xE1);
pub const PANEL: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xF5);
pub const LINE: Color32 = Color32::from_rgb(0xAE, 0xB9, 0xB6);
pub const INK: Color32 = Color32::from_rgb(0x17, 0x21, 0x1F);
pub const MUTED: Color32 = Color32::from_rgb(0x4A, 0x57, 0x54);
pub const SCREEN: Color32 = Color32::from_rgb(0x0F, 0x17, 0x15);
pub const WAVE: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x4C);
pub const ACCENT: Color32 = Color32::from_rgb(0xB8, 0x3A, 0x06);

/// パソコンに入っている日本語フォント。先にあるものを優先する。
fn font_candidates() -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(windows) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(windows).join("Fonts");
        for name in ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"] {
            list.push(fonts.join(name));
        }
    }
    for path in [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
    ] {
        list.push(path.into());
    }
    list
}

/// 見た目を設定し、使う日本語フォントの名前を返す。
pub fn apply(ctx: &Context) -> Option<String> {
    let found = font_candidates()
        .into_iter()
        .find_map(|p| Some((p.file_name()?.to_str()?.to_owned(), std::fs::read(&p).ok()?)));
    let name = found.map(|(name, data)| {
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("japanese".into(), FontData::from_owned(data).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, "japanese".into());
        }
        ctx.set_fonts(fonts);
        name
    });

    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|s| {
        for font in s.text_styles.values_mut() {
            font.size = 15.0;
        }
        let v = &mut s.visuals;
        v.override_text_color = Some(INK);
        v.slider_trailing_fill = true;
        v.selection.bg_fill = ACCENT;
        let w = &mut v.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.corner_radius = CornerRadius::same(4);
        }
        w.inactive.bg_fill = Color32::from_rgb(0xC6, 0xCF, 0xCC);
        w.inactive.fg_stroke = Stroke::new(1.0, INK);
        w.inactive.weak_bg_fill = Color32::WHITE;
        w.inactive.bg_stroke = Stroke::new(1.0, LINE);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_width = 220.0;
    });
    name
}
