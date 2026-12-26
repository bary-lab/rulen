//! Multi-format rendering backends (SVG, pure-Rust HD PNG, Unicode/ASCII) for `rulen`.

use rulen_ast::LayoutScene;
use rulen_theme::Theme;

pub fn render_svg(_scene: &LayoutScene, _theme: &Theme) -> String {
    String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>")
}
