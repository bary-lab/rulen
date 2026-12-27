//! Modern Studio Design System & 5 Curated Themes for `rulen`.

pub mod icons;

use rulen_ast::Tone;

/// RGBA color with 8-bit channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn hex(val: u32) -> Self {
        Self {
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn parse_hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if !s.is_ascii() {
            return None;
        }
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()?;
                Some(Self::rgba(r, g, b, a))
            }
            3 => {
                let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
                Some(Self::rgb(r, g, b))
            }
            _ => None,
        }
    }

    /// Parse `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r,g,b)`, `rgba(r,g,b,a)`, or standard CSS named colors.
    pub fn parse_css(s: &str) -> Option<Self> {
        let t = s.trim();
        if t.starts_with('#') {
            return Self::parse_hex(t);
        }
        let low = t.to_ascii_lowercase();
        if let Some(inner) = low.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let mut nums = inner.split(',').map(|p| p.trim().parse::<u8>().ok());
            if let (Some(Some(r)), Some(Some(g)), Some(Some(b)), None) =
                (nums.next(), nums.next(), nums.next(), nums.next())
            {
                return Some(Self::rgb(r, g, b));
            }
            return None;
        }
        if let Some(inner) = low.strip_prefix("rgba(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                let a_f = parts[3].parse::<f64>().ok()?;
                if !a_f.is_finite() {
                    return None;
                }
                let a = (a_f.clamp(0.0, 1.0) * 255.0).round() as u8;
                return Some(Self::rgba(r, g, b, a));
            }
            return None;
        }
        match low.as_str() {
            "white" => Some(Self::hex(0xFFFFFF)),
            "black" => Some(Self::hex(0x000000)),
            "red" => Some(Self::hex(0xEF4444)),
            "crimson" => Some(Self::hex(0xDC2626)),
            "rose" => Some(Self::hex(0xF43F5E)),
            "pink" => Some(Self::hex(0xEC4899)),
            "orange" => Some(Self::hex(0xF97316)),
            "coral" => Some(Self::hex(0xFB7185)),
            "amber" => Some(Self::hex(0xF59E0B)),
            "yellow" | "gold" => Some(Self::hex(0xEAB308)),
            "lime" => Some(Self::hex(0x84CC16)),
            "green" => Some(Self::hex(0x22C55E)),
            "emerald" => Some(Self::hex(0x10B981)),
            "teal" => Some(Self::hex(0x14B8A6)),
            "cyan" | "aqua" => Some(Self::hex(0x06B6D4)),
            "sky" => Some(Self::hex(0x0EA5E9)),
            "blue" => Some(Self::hex(0x3B82F6)),
            "navy" => Some(Self::hex(0x1E3A8A)),
            "indigo" => Some(Self::hex(0x6366F1)),
            "violet" => Some(Self::hex(0x8B5CF6)),
            "purple" => Some(Self::hex(0xA855F7)),
            "magenta" => Some(Self::hex(0xD946EF)),
            "slate" => Some(Self::hex(0x475569)),
            "gray" | "grey" => Some(Self::hex(0x64748B)),
            "lightgray" | "lightgrey" => Some(Self::hex(0xCBD5E1)),
            "darkgray" | "darkgrey" => Some(Self::hex(0x334155)),
            "brown" => Some(Self::hex(0x92400E)),
            "transparent" | "none" => Some(Self::rgba(0, 0, 0, 0)),
            _ => None,
        }
    }

    /// Perceived brightness in `0..=255` (ITU-R BT.601) for automatic readable text contrast.
    pub fn luminance(self) -> f64 {
        0.299 * (self.r as f64) + 0.587 * (self.g as f64) + 0.114 * (self.b as f64)
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_css(self) -> String {
        if self.a == 255 {
            self.to_hex()
        } else {
            format!(
                "rgba({},{},{},{:.3})",
                self.r,
                self.g,
                self.b,
                self.a as f64 / 255.0
            )
        }
    }

    pub fn alpha_f64(self) -> f64 {
        self.a as f64 / 255.0
    }

    /// Linear blend between `self` (t=0) and `other` (t=1).
    pub fn lerp(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f64 * inv + other.r as f64 * t).round() as u8,
            g: (self.g as f64 * inv + other.g as f64 * t).round() as u8,
            b: (self.b as f64 * inv + other.b as f64 * t).round() as u8,
            a: (self.a as f64 * inv + other.a as f64 * t).round() as u8,
        }
    }
}

/// Semantic accent token bundle for a tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TonePalette {
    pub accent: Color,
    pub fill_top: Color,
    pub fill_bottom: Color,
    pub border: Color,
    pub badge_bg: Color,
    pub badge_text: Color,
    pub group_bg: Color,
    pub group_border: Color,
}

/// Background grid decoration pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridPattern {
    Dots,
    BlueprintLines,
    SubtlePaper,
}

/// Complete visual design system theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub display_name: &'static str,
    pub is_dark: bool,
    pub bg: Color,
    pub bg_accent: Color,
    pub grid_pattern: GridPattern,
    pub grid_color: Color,
    pub card_top: Color,
    pub card_bottom: Color,
    pub card_border: Color,
    pub card_shadow: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub edge_stroke: Color,
    pub edge_label_bg: Color,
    pub edge_label_border: Color,
    pub edge_label_text: Color,
    pub table_header_bg: Color,
    pub table_row_alt: Color,
    pub divider: Color,
    pub font_sans: &'static str,
    pub font_mono: &'static str,
    pub card_radius: f64,
    pub group_radius: f64,
    pub primary: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub info: Color,
    pub muted: Color,
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "linear" | "linear-dark" | "dark" => Self::linear_dark(),
            "stripe" | "stripe-light" | "light" => Self::stripe_light(),
            "blueprint" | "cad" | "tech" => Self::blueprint(),
            "notion" | "notion-editorial" | "editorial" | "warm" => Self::notion_editorial(),
            "nord" | "polar" => Self::nord(),
            "vercel" | "vercel-mono" | "mono" | "geist" => Self::vercel_mono(),
            _ => Self::linear_dark(),
        }
    }

    pub fn all_names() -> &'static [&'static str] {
        &[
            "linear-dark",
            "stripe-light",
            "blueprint",
            "notion",
            "nord",
            "vercel-mono",
        ]
    }

    pub const fn linear_dark() -> Self {
        Self {
            name: "linear-dark",
            display_name: "Linear Dark",
            is_dark: true,
            bg: Color::hex(0x0B0E14),
            bg_accent: Color::hex(0x111623),
            grid_pattern: GridPattern::Dots,
            grid_color: Color::rgba(148, 163, 184, 34),
            card_top: Color::hex(0x161B26),
            card_bottom: Color::hex(0x121620),
            card_border: Color::hex(0x2A3245),
            card_shadow: Color::rgba(0, 0, 0, 125),
            text_primary: Color::hex(0xF1F5F9),
            text_secondary: Color::hex(0x94A3B8),
            text_muted: Color::hex(0x64748B),
            edge_stroke: Color::hex(0x64748B),
            edge_label_bg: Color::hex(0x131824),
            edge_label_border: Color::hex(0x2B354B),
            edge_label_text: Color::hex(0xCBD5E1),
            table_header_bg: Color::hex(0x1C2333),
            table_row_alt: Color::hex(0x141925),
            divider: Color::hex(0x232B3D),
            font_sans: "Inter, -apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', 'Hiragino Sans GB', 'Helvetica Neue', sans-serif",
            font_mono: "'JetBrains Mono', 'SF Mono', Menlo, Consolas, monospace",
            card_radius: 12.0,
            group_radius: 16.0,
            primary: Color::hex(0x818CF8),
            accent: Color::hex(0x22D3EE),
            success: Color::hex(0x34D399),
            warning: Color::hex(0xFBBF24),
            danger: Color::hex(0xF87171),
            info: Color::hex(0x60A5FA),
            muted: Color::hex(0x94A3B8),
        }
    }

    pub const fn stripe_light() -> Self {
        Self {
            name: "stripe-light",
            display_name: "Stripe Light",
            is_dark: false,
            bg: Color::hex(0xF6F9FC),
            bg_accent: Color::hex(0xEEF3F9),
            grid_pattern: GridPattern::Dots,
            grid_color: Color::rgba(100, 116, 139, 44),
            card_top: Color::hex(0xFFFFFF),
            card_bottom: Color::hex(0xFAFCFF),
            card_border: Color::hex(0xD8E1EC),
            card_shadow: Color::rgba(15, 23, 42, 26),
            text_primary: Color::hex(0x0A2540),
            text_secondary: Color::hex(0x425466),
            text_muted: Color::hex(0x697386),
            edge_stroke: Color::hex(0x8792A2),
            edge_label_bg: Color::hex(0xFFFFFF),
            edge_label_border: Color::hex(0xD8E1EC),
            edge_label_text: Color::hex(0x3C4257),
            table_header_bg: Color::hex(0xF0F4F9),
            table_row_alt: Color::hex(0xF8FAFD),
            divider: Color::hex(0xE3E8EE),
            font_sans: "Inter, -apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', 'Hiragino Sans GB', 'Helvetica Neue', sans-serif",
            font_mono: "'JetBrains Mono', 'SF Mono', Menlo, Consolas, monospace",
            card_radius: 12.0,
            group_radius: 16.0,
            primary: Color::hex(0x635BFF),
            accent: Color::hex(0x00A6A6),
            success: Color::hex(0x0E9F6E),
            warning: Color::hex(0xD97706),
            danger: Color::hex(0xDF1B41),
            info: Color::hex(0x0284C7),
            muted: Color::hex(0x64748B),
        }
    }

    pub const fn blueprint() -> Self {
        Self {
            name: "blueprint",
            display_name: "Blueprint",
            is_dark: true,
            bg: Color::hex(0x0B1E38),
            bg_accent: Color::hex(0x0E2747),
            grid_pattern: GridPattern::BlueprintLines,
            grid_color: Color::rgba(100, 210, 255, 28),
            card_top: Color::hex(0x102A4C),
            card_bottom: Color::hex(0x0D223F),
            card_border: Color::hex(0x38BDF8),
            card_shadow: Color::rgba(2, 10, 24, 110),
            text_primary: Color::hex(0xE6F4FF),
            text_secondary: Color::hex(0x93C5FD),
            text_muted: Color::hex(0x60A5FA),
            edge_stroke: Color::hex(0x67E8F9),
            edge_label_bg: Color::hex(0x0D2442),
            edge_label_border: Color::hex(0x38BDF8),
            edge_label_text: Color::hex(0xCFFAFE),
            table_header_bg: Color::hex(0x13345E),
            table_row_alt: Color::hex(0x0F2849),
            divider: Color::hex(0x1E4B7A),
            font_sans: "'SF Pro Text', Inter, 'PingFang SC', 'Helvetica Neue', sans-serif",
            font_mono: "'JetBrains Mono', 'SF Mono', Menlo, monospace",
            card_radius: 6.0,
            group_radius: 8.0,
            primary: Color::hex(0x38BDF8),
            accent: Color::hex(0x64FFDA),
            success: Color::hex(0x4ADE80),
            warning: Color::hex(0xFACC15),
            danger: Color::hex(0xFB7185),
            info: Color::hex(0x7DD3FC),
            muted: Color::hex(0x93C5FD),
        }
    }

    pub const fn notion_editorial() -> Self {
        Self {
            name: "notion",
            display_name: "Notion Editorial",
            is_dark: false,
            bg: Color::hex(0xFAF9F5),
            bg_accent: Color::hex(0xF3F1EA),
            grid_pattern: GridPattern::SubtlePaper,
            grid_color: Color::rgba(120, 113, 108, 30),
            card_top: Color::hex(0xFFFFFF),
            card_bottom: Color::hex(0xFDFCF9),
            card_border: Color::hex(0xDDD8CE),
            card_shadow: Color::rgba(41, 37, 36, 20),
            text_primary: Color::hex(0x1C1917),
            text_secondary: Color::hex(0x57534E),
            text_muted: Color::hex(0x78716C),
            edge_stroke: Color::hex(0x78716C),
            edge_label_bg: Color::hex(0xFAF8F3),
            edge_label_border: Color::hex(0xD6D0C4),
            edge_label_text: Color::hex(0x44403C),
            table_header_bg: Color::hex(0xF4F1EA),
            table_row_alt: Color::hex(0xFAF8F4),
            divider: Color::hex(0xE7E2D8),
            font_sans: "Inter, -apple-system, 'PingFang SC', 'Hiragino Sans GB', Georgia, sans-serif",
            font_mono: "'SF Mono', Menlo, Consolas, monospace",
            card_radius: 10.0,
            group_radius: 14.0,
            primary: Color::hex(0x2F6F6D),
            accent: Color::hex(0xC25E3E),
            success: Color::hex(0x3F7D58),
            warning: Color::hex(0xB7791F),
            danger: Color::hex(0xB83B3B),
            info: Color::hex(0x3A6EA5),
            muted: Color::hex(0x78716C),
        }
    }

    pub const fn nord() -> Self {
        Self {
            name: "nord",
            display_name: "Nord",
            is_dark: true,
            bg: Color::hex(0x242933),
            bg_accent: Color::hex(0x2E3440),
            grid_pattern: GridPattern::Dots,
            grid_color: Color::rgba(216, 222, 233, 28),
            card_top: Color::hex(0x343B4A),
            card_bottom: Color::hex(0x2E3440),
            card_border: Color::hex(0x4C566A),
            card_shadow: Color::rgba(15, 18, 24, 110),
            text_primary: Color::hex(0xECEFF4),
            text_secondary: Color::hex(0xD8DEE9),
            text_muted: Color::hex(0x9BA6BC),
            edge_stroke: Color::hex(0x81A1C1),
            edge_label_bg: Color::hex(0x2B303C),
            edge_label_border: Color::hex(0x4C566A),
            edge_label_text: Color::hex(0xE5E9F0),
            table_header_bg: Color::hex(0x3B4252),
            table_row_alt: Color::hex(0x313744),
            divider: Color::hex(0x434C5E),
            font_sans: "Inter, -apple-system, 'SF Pro Text', 'PingFang SC', sans-serif",
            font_mono: "'JetBrains Mono', 'SF Mono', Menlo, monospace",
            card_radius: 10.0,
            group_radius: 14.0,
            primary: Color::hex(0x88C0D0),
            accent: Color::hex(0x8FBCBB),
            success: Color::hex(0xA3BE8C),
            warning: Color::hex(0xEBCB8B),
            danger: Color::hex(0xBF616A),
            info: Color::hex(0x81A1C1),
            muted: Color::hex(0x9BA6BC),
        }
    }

    pub const fn vercel_mono() -> Self {
        Self {
            name: "vercel-mono",
            display_name: "Vercel Mono",
            is_dark: true,
            bg: Color::hex(0x000000),
            bg_accent: Color::hex(0x0A0A0A),
            grid_pattern: GridPattern::Dots,
            grid_color: Color::rgba(255, 255, 255, 26),
            card_top: Color::hex(0x111111),
            card_bottom: Color::hex(0x0A0A0A),
            card_border: Color::hex(0x2E2E2E),
            card_shadow: Color::rgba(0, 0, 0, 160),
            text_primary: Color::hex(0xFAFAFA),
            text_secondary: Color::hex(0xA1A1AA),
            text_muted: Color::hex(0x71717A),
            edge_stroke: Color::hex(0x71717A),
            edge_label_bg: Color::hex(0x09090B),
            edge_label_border: Color::hex(0x3F3F46),
            edge_label_text: Color::hex(0xE4E4E7),
            table_header_bg: Color::hex(0x18181B),
            table_row_alt: Color::hex(0x0F0F12),
            divider: Color::hex(0x27272A),
            font_sans: "Geist, Inter, -apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', sans-serif",
            font_mono: "'Geist Mono', 'JetBrains Mono', 'SF Mono', Menlo, monospace",
            card_radius: 10.0,
            group_radius: 14.0,
            primary: Color::hex(0xFFFFFF),
            accent: Color::hex(0x38BDF8),
            success: Color::hex(0x4ADE80),
            warning: Color::hex(0xFBBF24),
            danger: Color::hex(0xF87171),
            info: Color::hex(0x93C5FD),
            muted: Color::hex(0xA1A1AA),
        }
    }

    pub fn tone_color(&self, tone: Tone) -> Color {
        match tone {
            Tone::Neutral => self.card_border,
            Tone::Primary => self.primary,
            Tone::Accent => self.accent,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
            Tone::Info => self.info,
            Tone::Muted => self.muted,
        }
    }

    /// Resolve a full surface + border + badge palette for any semantic tone.
    pub fn resolve_tone(&self, tone: Tone) -> TonePalette {
        let accent = self.tone_color(tone);
        if tone == Tone::Neutral {
            return TonePalette {
                accent: self.primary,
                fill_top: self.card_top,
                fill_bottom: self.card_bottom,
                border: self.card_border,
                badge_bg: if self.is_dark {
                    self.card_top.lerp(self.primary, 0.20)
                } else {
                    self.card_top.lerp(self.primary, 0.11)
                },
                badge_text: if self.is_dark {
                    self.primary.lerp(Color::hex(0xFFFFFF), 0.25)
                } else {
                    self.primary
                },
                group_bg: if self.is_dark {
                    self.bg.lerp(self.card_top, 0.45)
                } else {
                    self.bg.lerp(self.card_border, 0.22)
                },
                group_border: self.card_border,
            };
        }

        let tint_top = if self.is_dark { 0.14 } else { 0.06 };
        let tint_bot = if self.is_dark { 0.08 } else { 0.03 };
        let border_mix = if self.is_dark { 0.62 } else { 0.55 };
        let badge_mix = if self.is_dark { 0.24 } else { 0.13 };
        let grp_mix = if self.is_dark { 0.08 } else { 0.055 };

        TonePalette {
            accent,
            fill_top: self.card_top.lerp(accent, tint_top),
            fill_bottom: self.card_bottom.lerp(accent, tint_bot),
            border: self.card_border.lerp(accent, border_mix),
            badge_bg: self.card_top.lerp(accent, badge_mix),
            badge_text: if self.is_dark {
                accent.lerp(Color::hex(0xFFFFFF), 0.30)
            } else {
                accent.lerp(Color::hex(0x000000), 0.18)
            },
            group_bg: self.bg.lerp(accent, grp_mix),
            group_border: self.card_border.lerp(accent, 0.45),
        }
    }

    pub fn edge_color(&self, tone: Tone) -> Color {
        match tone {
            Tone::Neutral => self.edge_stroke,
            _ => self.tone_color(tone),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_hex_rgb_named_colors_and_luminance_safely() {
        assert_eq!(Color::parse_css("#f0a"), Some(Color::rgb(255, 0, 170)));
        assert_eq!(Color::parse_css("#1e293b"), Some(Color::rgb(30, 41, 59)));
        assert_eq!(
            Color::parse_css("#10b98180"),
            Some(Color::rgba(16, 185, 129, 128))
        );
        assert_eq!(
            Color::parse_css("rgb(249, 115, 22)"),
            Some(Color::rgb(249, 115, 22))
        );
        assert_eq!(
            Color::parse_css("rgba(99, 102, 241, 0.5)"),
            Some(Color::rgba(99, 102, 241, 128))
        );
        assert_eq!(Color::parse_css("Crimson"), Some(Color::hex(0xDC2626)));
        assert_eq!(Color::parse_css("transparent"), Some(Color::rgba(0, 0, 0, 0)));
        assert_eq!(Color::parse_css("none"), Some(Color::rgba(0, 0, 0, 0)));
        assert_eq!(Color::parse_css("not-a-color"), None);
        // Non-ASCII strings must never panic on byte-slicing
        assert_eq!(Color::parse_hex("#中文配色"), None);
        assert_eq!(Color::parse_css("#🚀✨"), None);
        assert!(Color::hex(0xFFFFFF).luminance() > 250.0);
        assert!(Color::hex(0x09090B).luminance() < 15.0);
    }
}
