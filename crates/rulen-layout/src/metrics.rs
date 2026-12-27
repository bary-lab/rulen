//! Calibrated text width measurement (Latin + CJK + monospace), line wrapping, and node sizing.

use rulen_ast::{Node, NodeShape};

/// Returns true if a Unicode scalar is a wide East Asian / CJK / fullwidth / emoji character.
pub fn is_wide_char(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x1100..=0x115F
            | 0x2600..=0x27BF
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x2FA1F
    )
}

/// Calibrated single-character advance width in pixels for sans-serif at `font_size`.
pub fn char_width(c: char, font_size: f64, mono: bool) -> f64 {
    if is_wide_char(c) {
        return font_size * 1.03;
    }
    if mono {
        return font_size * 0.62;
    }
    let ratio = match c {
        'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | '`' => 0.28,
        'I' | 'j' | 'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '/' | '\\' => 0.36,
        ' ' => 0.28,
        '-' | '_' | '"' => 0.38,
        'a' | 'c' | 'e' | 'g' | 'n' | 'o' | 'p' | 'q' | 's' | 'u' | 'v' | 'x' | 'y' | 'z' => 0.56,
        'b' | 'd' | 'h' | 'k' => 0.58,
        '0'..='9' => 0.58,
        'm' | 'w' => 0.84,
        'W' | 'M' => 0.90,
        'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | 'H' | 'K' | 'N' | 'O' | 'P' | 'Q' | 'R'
        | 'S' | 'T' | 'U' | 'V' | 'X' | 'Y' | 'Z' => 0.68,
        'J' | 'L' => 0.54,
        '·' | '•' => 0.35,
        '→' | '←' | '↔' | '≥' | '≤' | '×' => 0.72,
        _ => 0.60,
    };
    font_size * ratio
}

/// Measure a single line of text in pixels (with bold factor if needed).
pub fn measure_line(text: &str, font_size: f64, bold: bool, mono: bool) -> f64 {
    let factor = if bold { 1.05 } else { 1.0 };
    text.chars()
        .map(|c| char_width(c, font_size, mono) * factor)
        .sum()
}

/// Wrap text into lines fitting within `max_width` pixels (handles explicit `\n`, spaces, and CJK).
pub fn wrap_text(text: &str, font_size: f64, bold: bool, mono: bool, max_width: f64) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let para = para.trim();
        if para.is_empty() {
            continue;
        }
        if measure_line(para, font_size, bold, mono) <= max_width {
            lines.push(para.to_string());
            continue;
        }

        // Tokenize preserving CJK break points and space-delimited words
        let tokens = tokenize_for_wrap(para);
        let mut cur = String::new();
        let mut cur_w = 0.0;

        for tok in tokens {
            let tok_w = measure_line(&tok, font_size, bold, mono);
            if cur.is_empty() {
                // Hard-break an overly long single Latin token if necessary
                if tok_w > max_width {
                    let mut chunk = String::new();
                    let mut chunk_w = 0.0;
                    for ch in tok.chars() {
                        let cw = char_width(ch, font_size, mono) * if bold { 1.05 } else { 1.0 };
                        if !chunk.is_empty() && chunk_w + cw > max_width {
                            lines.push(chunk);
                            chunk = String::new();
                            chunk_w = 0.0;
                        }
                        chunk.push(ch);
                        chunk_w += cw;
                    }
                    cur = chunk;
                    cur_w = chunk_w;
                } else {
                    cur = tok;
                    cur_w = tok_w;
                }
            } else {
                let needs_space = !cur.ends_with(|c: char| is_wide_char(c) || c == '/')
                    && !tok.starts_with(is_wide_char);
                let sp_w = if needs_space {
                    char_width(' ', font_size, mono)
                } else {
                    0.0
                };
                if cur_w + sp_w + tok_w <= max_width {
                    if needs_space {
                        cur.push(' ');
                    }
                    cur.push_str(&tok);
                    cur_w += sp_w + tok_w;
                } else {
                    lines.push(cur);
                    cur = tok;
                    cur_w = tok_w;
                }
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() {
        lines.push(text.to_string());
    }
    lines
}

fn tokenize_for_wrap(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
        } else if is_wide_char(ch) {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
            out.push(ch.to_string());
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

pub fn max_lines_width(lines: &[String], font_size: f64, bold: bool, mono: bool) -> f64 {
    lines
        .iter()
        .map(|l| measure_line(l, font_size, bold, mono))
        .fold(0.0_f64, f64::max)
}

/// Measured dimensions and wrapped lines for a node.
#[derive(Debug, Clone)]
pub struct NodeMeasure {
    pub w: f64,
    pub h: f64,
    pub label_lines: Vec<String>,
    pub subtitle_lines: Vec<String>,
}

/// Compute crisp, well-proportioned visual bounds for any node shape.
pub fn measure_node(node: &Node) -> NodeMeasure {
    match node.shape {
        NodeShape::Initial => {
            return NodeMeasure {
                w: 22.0,
                h: 22.0,
                label_lines: Vec::new(),
                subtitle_lines: Vec::new(),
            };
        }
        NodeShape::Final => {
            return NodeMeasure {
                w: 28.0,
                h: 28.0,
                label_lines: Vec::new(),
                subtitle_lines: Vec::new(),
            };
        }
        NodeShape::Table => {
            return measure_table_node(node);
        }
        _ => {}
    }

    let has_icon = node.icon.is_some();
    let has_badge = node.badge.is_some();
    let max_text_w = match node.shape {
        NodeShape::Diamond => 145.0,
        NodeShape::Circle | NodeShape::DoubleCircle => 115.0,
        _ => 210.0,
    };

    let label_lines = wrap_text(&node.label, 13.5, true, false, max_text_w);
    let subtitle_lines = node
        .subtitle
        .as_deref()
        .map(|s| wrap_text(s, 11.0, false, false, max_text_w + 15.0))
        .unwrap_or_default();

    let title_w = max_lines_width(&label_lines, 13.5, true, false);
    let sub_w = max_lines_width(&subtitle_lines, 11.0, false, false);
    let badge_w = node
        .badge
        .as_deref()
        .map(|b| measure_line(b, 9.5, true, true) + 18.0)
        .unwrap_or(0.0);

    let first_row_w = if has_badge {
        title_w + 10.0 + badge_w
    } else {
        title_w
    };
    let text_block_w = first_row_w.max(sub_w);
    let icon_reserve = if has_icon { 38.0 } else { 0.0 };
    let pad_x = 18.0;
    let pad_y = if subtitle_lines.len() >= 2 { 17.0 } else { 14.0 };

    let title_h = (label_lines.len().max(1) as f64) * 18.0;
    let sub_h = if subtitle_lines.is_empty() {
        0.0
    } else {
        5.0 + (subtitle_lines.len() as f64) * 15.5
    };
    let content_h = (title_h + sub_h).max(if has_icon { 28.0 } else { 20.0 });

    let (w, h) = match node.shape {
        NodeShape::Diamond => {
            let bw = (text_block_w + icon_reserve + 36.0).max(112.0);
            let bh = (content_h + 26.0).max(66.0);
            ((bw * 1.38).ceil(), (bh * 1.48).ceil())
        }
        NodeShape::Cylinder => {
            let w = (text_block_w + icon_reserve + pad_x * 2.0).max(138.0);
            let h = (content_h + pad_y * 2.0 + 18.0).max(68.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Hexagon => {
            let w = (text_block_w + icon_reserve + pad_x * 2.0 + 28.0).max(144.0);
            let h = (content_h + pad_y * 2.0).max(56.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Queue => {
            let w = (text_block_w + icon_reserve + pad_x * 2.0 + 24.0).max(146.0);
            let h = (content_h + pad_y * 2.0).max(56.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Cloud => {
            let w = (text_block_w + icon_reserve + 48.0).max(150.0);
            let h = (content_h + 36.0).max(68.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Bang => {
            let w = (text_block_w + icon_reserve + 54.0).max(152.0);
            let h = (content_h + 38.0).max(70.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Circle | NodeShape::DoubleCircle => {
            let side = (text_block_w + 34.0)
                .max(content_h + 34.0)
                .max(76.0);
            (side.ceil(), side.ceil())
        }
        NodeShape::Pill => {
            let w = (text_block_w + icon_reserve + pad_x * 2.0 + 16.0).max(128.0);
            let h = (content_h + pad_y * 2.0 - 2.0).max(48.0);
            (w.ceil(), h.ceil())
        }
        _ => {
            let w = (text_block_w + icon_reserve + pad_x * 2.0).max(148.0);
            let h = (content_h + pad_y * 2.0).max(56.0);
            (w.ceil(), h.ceil())
        }
    };

    NodeMeasure {
        w,
        h,
        label_lines,
        subtitle_lines,
    }
}

fn measure_table_node(node: &Node) -> NodeMeasure {
    let header_h = if node.subtitle.is_some() { 50.0 } else { 38.0 };
    let row_h = 25.0;
    let footer_pad = 8.0;

    let title_w = measure_line(&node.label, 13.5, true, false)
        + if node.icon.is_some() { 26.0 } else { 0.0 }
        + 28.0;
    let sub_w = node
        .subtitle
        .as_deref()
        .map(|s| measure_line(s, 10.5, false, false) + 28.0)
        .unwrap_or(0.0);

    let mut max_row_w = title_w.max(sub_w).max(204.0);
    for f in &node.fields {
        let mut badges_w = 0.0;
        if f.pk {
            badges_w += 28.0;
        }
        if f.fk {
            badges_w += 28.0;
        }
        if f.uk {
            badges_w += 28.0;
        }
        let name_w = measure_line(&f.name, 11.5, false, false);
        let ty_w = measure_line(&f.ty, 10.5, false, true);
        let row_w = 14.0 + badges_w + (if badges_w > 0.0 { 6.0 } else { 0.0 }) + name_w + 22.0 + ty_w + 14.0;
        if row_w > max_row_w {
            max_row_w = row_w;
        }
    }

    let rows_h = (node.fields.len().max(1) as f64) * row_h;
    NodeMeasure {
        w: max_row_w.ceil(),
        h: (header_h + rows_h + footer_pad).ceil(),
        label_lines: vec![node.label.clone()],
        subtitle_lines: node.subtitle.clone().into_iter().collect(),
    }
}

/// Measure an edge label pill box (with smart wrapping for very long labels).
pub fn measure_edge_label(label: &str) -> (f64, f64, Vec<String>) {
    let lines = wrap_text(label, 11.0, false, false, 178.0);
    let max_w = max_lines_width(&lines, 11.0, false, false);
    let w = (max_w + 18.0).max(34.0).ceil();
    let extra_pad = if lines.len() > 1 { 12.0 } else { 9.0 };
    let h = ((lines.len().max(1) as f64) * 15.0 + extra_pad).ceil();
    (w, h, lines)
}
