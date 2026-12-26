//! Multi-format rendering backends (SVG, pure-Rust HD PNG, Unicode/ASCII) for `rulen`.

pub mod png;
pub mod png_codec;
pub mod sketch;
pub mod svg;
pub mod terminal;
pub mod ttf;

use rulen_ast::LayoutScene;
use rulen_theme::Theme;

pub fn render_svg(scene: &LayoutScene, theme: &Theme) -> String {
    svg::render_svg(scene, theme)
}

pub fn render_png(scene: &LayoutScene, theme: &Theme, scale: f64) -> Vec<u8> {
    png::render_png(scene, theme, scale)
}

pub fn render_unicode(scene: &LayoutScene) -> String {
    terminal::render_terminal(scene, false)
}

pub fn render_ascii(scene: &LayoutScene) -> String {
    terminal::render_terminal(scene, true)
}
