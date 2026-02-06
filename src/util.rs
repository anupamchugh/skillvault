use chrono::{DateTime, Local};
use std::path::Path;
use std::time::SystemTime;

pub fn format_time(t: SystemTime) -> String {
    let dt: DateTime<Local> = t.into();
    dt.format("%Y-%m-%d %H:%M").to_string()
}

pub fn shellexpand(path: &str, home: &Path) -> String {
    if path.starts_with("~/") {
        home.join(&path[2..]).to_string_lossy().to_string()
    } else {
        path.to_string()
    }
}

// Box-drawing helpers
pub const BOX_TL: &str = "\u{250c}";
pub const BOX_BL: &str = "\u{2514}";
pub const BOX_V: &str = "\u{2502}";
pub const BOX_H: &str = "\u{2500}";

pub fn box_top(title: &str) -> String {
    let pad = 46_usize.saturating_sub(title.len() + 3);
    format!(
        "{}{} {} {}{}{}",
        BOX_TL,
        BOX_H,
        title,
        BOX_H.repeat(pad),
        "\u{2510}",
        ""
    )
}

pub fn box_bottom() -> String {
    format!("{}{}", BOX_BL, BOX_H.repeat(47))
}
