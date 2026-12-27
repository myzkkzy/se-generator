// 配布用のビルドでは、黒い画面（コンソール）を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod measure;
mod platform;
mod theme;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1120.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "SE作成ツール（音の試作）",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))),
    )
}

/// ブラウザでは、`web/index.html`にある描画用の場所に画面を出す。
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    wasm_bindgen_futures::spawn_local(async {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let canvas = document
            .get_element_by_id("app")
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
        let started = match canvas {
            Some(canvas) => eframe::WebRunner::new()
                .start(
                    canvas,
                    eframe::WebOptions::default(),
                    Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))),
                )
                .await
                .is_ok(),
            None => false,
        };
        if let Some(message) = document.get_element_by_id("message") {
            if started {
                message.remove();
            } else {
                message.set_text_content(Some(
                    "このブラウザでは表示できません。最新のChrome、Edge、Safariでお試しください。",
                ));
            }
        }
    });
}
