//! パソコンのアプリとブラウザの違いを吸収する。

/// 計測の結果に添える、動かしている環境の説明。
#[cfg(not(target_arch = "wasm32"))]
pub fn environment() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(target_arch = "wasm32")]
pub fn environment() -> String {
    web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .unwrap_or_else(|| "ブラウザ".into())
}

/// 日本語フォントの名前と中身。
#[cfg(not(target_arch = "wasm32"))]
pub fn japanese_font() -> Option<(String, Vec<u8>)> {
    use std::path::PathBuf;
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
    // 先にあるものを優先する
    list.into_iter()
        .find_map(|p| Some((p.file_name()?.to_str()?.to_owned(), std::fs::read(&p).ok()?)))
}

/// ブラウザからはパソコンのフォントを読めないので、必要な文字に絞ったものを含める。
#[cfg(target_arch = "wasm32")]
pub fn japanese_font() -> Option<(String, Vec<u8>)> {
    let data = include_bytes!("../assets/NotoSansCJKjp-Regular-subset.otf");
    Some(("Noto Sans CJK JP".into(), data.to_vec()))
}
