//! Studio-grade ultra-clean Vector SVG renderer for `rulen`.

use std::fmt::Write;

use rulen_ast::{
    ArrowKind, EdgeStyle, GanttStatus, LayoutActivation, LayoutEdge, LayoutGanttChart, LayoutGroup,
    LayoutLifeline, LayoutNode, LayoutNote, LayoutPieChart, LayoutPieSlice, LayoutQuadrantChart,
    LayoutScene, LayoutSeqBlock, NodeShape, Point, Rect, Tone,
};
use rulen_theme::icons::{resolve_icon, IconOp};
use rulen_theme::{Color, GridPattern, Theme};

pub fn render_svg(scene: &LayoutScene, theme: &Theme) -> String {
    let w = scene.width.max(240.0);
    let h = scene.height.max(160.0);
    let mut s = String::with_capacity(16 * 1024);

    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.0}" height="{h:.0}" viewBox="0 0 {w:.1} {h:.1}" fill="none">"#
    );

    write_defs(&mut s, theme);
    write_background(&mut s, w, h, theme);
    write_title_header(&mut s, scene, w, theme);

    // Layer 1: Nested container frames (background)
    if !scene.groups.is_empty() {
        let _ = writeln!(s, r#"  <g id="containers">"#);
        for g in &scene.groups {
            write_group_frame(&mut s, g, theme, scene.sketch);
        }
        let _ = writeln!(s, "  </g>");
    }

    // Layer 2: Sequence fragment frames & lifelines
    if !scene.seq_blocks.is_empty() {
        let _ = writeln!(s, r#"  <g id="sequence-blocks">"#);
        for b in &scene.seq_blocks {
            write_seq_block_frame(&mut s, b, theme);
        }
        let _ = writeln!(s, "  </g>");
    }
    if !scene.lifelines.is_empty() {
        let _ = writeln!(s, r#"  <g id="lifelines">"#);
        for l in &scene.lifelines {
            write_lifeline_stem(&mut s, l, theme);
        }
        for a in &scene.activations {
            write_activation(&mut s, a, theme);
        }
        let _ = writeln!(s, "  </g>");
    }

    // Layer 3: Edges (wires + circuit-schematic crossing halos + arrowheads)
    if !scene.edges.is_empty() {
        let _ = writeln!(s, r#"  <g id="edges">"#);
        let crossings = find_edge_crossing_halos(&scene.edges);
        for (i, e) in scene.edges.iter().enumerate() {
            if let Some(halos) = crossings.get(&i) {
                for &(pt, ux, uy) in halos {
                    let halo_bg = halo_bg_at(pt, scene, theme);
                    let len = 6.5;
                    let _ = writeln!(
                        s,
                        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="5.5" stroke-linecap="round"/>"#,
                        pt.x - ux * len,
                        pt.y - uy * len,
                        pt.x + ux * len,
                        pt.y + uy * len,
                        halo_bg.to_hex()
                    );
                }
            }
            write_edge_path(&mut s, e, theme, scene.sketch);
        }
        let _ = writeln!(s, "  </g>");
    }

    // Layer 4: Nodes, foreground frosted container headers & Sequence participant headers
    if !scene.groups.is_empty() {
        let _ = writeln!(s, r#"  <g id="container-headers">"#);
        for g in &scene.groups {
            write_group_header(&mut s, g, theme);
        }
        let _ = writeln!(s, "  </g>");
    }
    if !scene.nodes.is_empty() {
        let _ = writeln!(s, r#"  <g id="nodes">"#);
        for n in &scene.nodes {
            write_node(&mut s, n, theme, scene.sketch);
        }
        let _ = writeln!(s, "  </g>");
    }
    if !scene.lifelines.is_empty() {
        let _ = writeln!(s, r#"  <g id="participants">"#);
        for l in &scene.lifelines {
            write_participant_box(&mut s, l, l.top_rect, false, theme);
            write_participant_box(&mut s, l, l.bottom_rect, true, theme);
        }
        let _ = writeln!(s, "  </g>");
    }

    // Layer 5: Sequence fragment tabs/labels, notes & Edge label pills (topmost for 100% legibility)
    if !scene.seq_blocks.is_empty() {
        let _ = writeln!(s, r#"  <g id="sequence-block-labels">"#);
        for b in &scene.seq_blocks {
            write_seq_block_labels(&mut s, b, theme);
        }
        let _ = writeln!(s, "  </g>");
    }
    if !scene.dividers.is_empty() {
        let _ = writeln!(s, r#"  <g id="sequence-dividers">"#);
        for d in &scene.dividers {
            write_seq_divider(&mut s, d, theme);
        }
        let _ = writeln!(s, "  </g>");
    }
    if !scene.notes.is_empty() {
        let _ = writeln!(s, r#"  <g id="notes">"#);
        for note in &scene.notes {
            write_seq_note(&mut s, note, theme);
        }
        let _ = writeln!(s, "  </g>");
    }
    if scene.edges.iter().any(|e| e.label_rect.is_some()) {
        let _ = writeln!(s, r#"  <g id="edge-labels">"#);
        for e in &scene.edges {
            if let Some(lr) = e.label_rect {
                write_edge_label(&mut s, e, lr, theme);
            }
        }
        let _ = writeln!(s, "  </g>");
    }

    if !scene.timeline_cols.is_empty() {
        write_timeline(&mut s, scene, theme);
    }
    if let Some(ref gantt) = scene.gantt {
        write_gantt(&mut s, gantt, theme, scene.sketch);
    }
    if let Some(ref pie) = scene.pie {
        write_pie(&mut s, pie, theme);
    }
    if let Some(ref quad) = scene.quadrant {
        write_quadrant(&mut s, quad, theme);
    }

    if !scene.legend_items.is_empty() {
        write_legend_bar(&mut s, scene, w, h, theme);
    }

    let _ = writeln!(s, "</svg>");
    s
}

fn write_defs(s: &mut String, theme: &Theme) {
    let _ = writeln!(s, "  <defs>");
    // Ambient card drop shadow
    let shadow_opacity = if theme.is_dark { 0.42 } else { 0.11 };
    let shadow_blur = if theme.is_dark { 7.0 } else { 6.0 };
    let _ = writeln!(
        s,
        r##"    <filter id="card-shadow" x="-15%" y="-15%" width="130%" height="145%">
      <feDropShadow dx="0" dy="4" stdDeviation="{shadow_blur}" flood-color="#000000" flood-opacity="{shadow_opacity:.2}"/>
    </filter>"##
    );

    // Subtle canvas pattern
    let gc = theme.grid_color.to_css();
    match theme.grid_pattern {
        GridPattern::Dots => {
            let _ = writeln!(
                s,
                r#"    <pattern id="bg-grid" width="22" height="22" patternUnits="userSpaceOnUse">
      <circle cx="1.5" cy="1.5" r="1.05" fill="{gc}"/>
    </pattern>"#
            );
        }
        GridPattern::BlueprintLines => {
            let gc_major = theme.grid_color.with_alpha(52).to_css();
            let _ = writeln!(
                s,
                r#"    <pattern id="bg-grid" width="80" height="80" patternUnits="userSpaceOnUse">
      <path d="M 20 0 V 80 M 40 0 V 80 M 60 0 V 80 M 0 20 H 80 M 0 40 H 80 M 0 60 H 80" stroke="{gc}" stroke-width="0.6"/>
      <path d="M 80 0 L 0 0 0 80" stroke="{gc_major}" stroke-width="1"/>
    </pattern>"#
            );
        }
        GridPattern::SubtlePaper => {
            let _ = writeln!(
                s,
                r#"    <pattern id="bg-grid" width="28" height="28" patternUnits="userSpaceOnUse">
      <circle cx="1.5" cy="1.5" r="0.85" fill="{gc}"/>
    </pattern>"#
            );
        }
    }

    // Card surface linear gradients for every semantic tone
    let tones = [
        ("neutral", Tone::Neutral),
        ("primary", Tone::Primary),
        ("accent", Tone::Accent),
        ("success", Tone::Success),
        ("warning", Tone::Warning),
        ("danger", Tone::Danger),
        ("info", Tone::Info),
        ("muted", Tone::Muted),
    ];
    for (name, tone) in tones {
        let p = theme.resolve_tone(tone);
        let _ = writeln!(
            s,
            r#"    <linearGradient id="grad-{name}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{}"/>
      <stop offset="100%" stop-color="{}"/>
    </linearGradient>"#,
            p.fill_top.to_hex(),
            p.fill_bottom.to_hex()
        );
    }

    let _ = writeln!(s, "  </defs>");
}

fn write_background(s: &mut String, w: f64, h: f64, theme: &Theme) {
    let _ = writeln!(
        s,
        r#"  <rect width="{w:.1}" height="{h:.1}" fill="{}"/>"#,
        theme.bg.to_hex()
    );
    let _ = writeln!(
        s,
        r#"  <rect width="{w:.1}" height="{h:.1}" fill="url(#bg-grid)"/>"#
    );
    if theme.grid_pattern == GridPattern::BlueprintLines {
        let b = theme.card_border.with_alpha(90).to_css();
        let _ = writeln!(
            s,
            r#"  <rect x="10" y="10" width="{:.1}" height="{:.1}" rx="3" stroke="{b}" stroke-width="1" stroke-dasharray="6 4"/>"#,
            w - 20.0,
            h - 20.0
        );
        // Technical drafting corner registration ticks
        let tick = theme.accent.with_alpha(150).to_css();
        for &(cx, cy, dx, dy) in &[
            (18.0, 18.0, 12.0, 12.0),
            (w - 18.0, 18.0, -12.0, 12.0),
            (18.0, h - 18.0, 12.0, -12.0),
            (w - 18.0, h - 18.0, -12.0, -12.0),
        ] {
            let _ = writeln!(
                s,
                r#"  <path d="M {:.1} {:.1} H {cx:.1} V {:.1}" stroke="{tick}" stroke-width="1.3"/>"#,
                cx + dx,
                cy,
                cy + dy
            );
        }
    }
}

fn write_legend_bar(s: &mut String, scene: &LayoutScene, w: f64, h: f64, theme: &Theme) {
    let items = &scene.legend_items;
    if items.is_empty() {
        return;
    }
    let item_widths: Vec<f64> = items
        .iter()
        .map(|it| (it.label.chars().count() as f64 * 6.5) + 42.0)
        .collect();
    let total_w: f64 = item_widths.iter().sum::<f64>() + 24.0;
    let bar_w = total_w.min(w - 48.0);
    let bar_h = 30.0;
    let bx = (w - bar_w) * 0.5;
    let by = h - bar_h - 14.0;

    let _ = writeln!(s, r#"  <g id="legend">"#);
    let _ = writeln!(
        s,
        r#"    <rect x="{bx:.1}" y="{by:.1}" width="{bar_w:.1}" height="{bar_h:.1}" rx="15" fill="{}" fill-opacity="0.92" stroke="{}" stroke-width="1"/>"#,
        theme.card_top.to_hex(),
        theme.card_border.to_hex()
    );

    let mut cx = bx + 16.0;
    let cy = by + bar_h * 0.5;
    for (it, &iw) in items.iter().zip(item_widths.iter()) {
        if cx + iw > bx + bar_w - 6.0 {
            break;
        }
        if let Some(st) = it.edge_style {
            let col = theme.edge_color(it.tone);
            let sw = if st == EdgeStyle::Thick { 2.6 } else { 1.7 };
            let dash = match st {
                EdgeStyle::Dashed => r#" stroke-dasharray="5 3""#,
                EdgeStyle::Dotted => r#" stroke-dasharray="2 3""#,
                _ => "",
            };
            let _ = writeln!(
                s,
                r#"    <line x1="{cx:.1}" y1="{cy:.1}" x2="{:.1}" y2="{cy:.1}" stroke="{}" stroke-width="{sw:.1}" stroke-linecap="round"{dash}/>"#,
                cx + 18.0,
                col.to_hex()
            );
        } else {
            let col = theme.tone_color(it.tone);
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{cy:.1}" r="4.5" fill="{}"/>"#,
                cx + 9.0,
                col.to_hex()
            );
        }
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="10.5" font-weight="500" fill="{}">{}</text>"#,
            cx + 24.0,
            cy + 3.6,
            theme.font_sans,
            theme.text_secondary.to_hex(),
            xml_esc(&it.label)
        );
        cx += iw;
    }
    let _ = writeln!(s, "  </g>");
}

fn write_title_header(s: &mut String, scene: &LayoutScene, w: f64, theme: &Theme) {
    let Some(ref title) = scene.title else {
        return;
    };
    let _ = writeln!(s, r#"  <g id="header">"#);
    // Crisp accent pill indicator on left of title
    let _ = writeln!(
        s,
        r#"    <rect x="34" y="24" width="4" height="{:.1}" rx="2" fill="{}"/>"#,
        if scene.subtitle.is_some() { 38.0 } else { 22.0 },
        theme.primary.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <text x="48" y="42" font-family="{}" font-size="19" font-weight="700" letter-spacing="-0.02em" fill="{}">{}</text>"#,
        theme.font_sans,
        theme.text_primary.to_hex(),
        xml_esc(title)
    );
    if let Some(ref sub) = scene.subtitle {
        let _ = writeln!(
            s,
            r#"    <text x="48" y="61" font-family="{}" font-size="12" font-weight="400" fill="{}">{}</text>"#,
            theme.font_sans,
            theme.text_secondary.to_hex(),
            xml_esc(sub)
        );
    }
    let div_y = if scene.subtitle.is_some() { 76.0 } else { 58.0 };
    let _ = writeln!(
        s,
        r#"    <line x1="34" y1="{div_y:.1}" x2="{:.1}" y2="{div_y:.1}" stroke="{}" stroke-width="1" opacity="0.6"/>"#,
        w - 34.0,
        theme.divider.to_hex()
    );
    let _ = writeln!(s, "  </g>");
}

fn write_group_frame(s: &mut String, g: &LayoutGroup, theme: &Theme, sketch: bool) {
    let pal = theme.resolve_tone(g.tone);
    let shift = ((g.depth as f64) * 0.055).min(0.22);
    let bg = if theme.is_dark {
        pal.group_bg.lerp(Color::hex(0xFFFFFF), shift * 0.45)
    } else {
        pal.group_bg.lerp(Color::hex(0x0F172A), shift * 0.25)
    };
    let r = (theme.group_radius - (g.depth as f64) * 2.0).max(8.0);
    let dash = if g.dashed || g.depth > 0 {
        r#" stroke-dasharray="6 4""#
    } else {
        ""
    };

    if sketch {
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{r:.1}" fill="{}" fill-opacity="{:.2}"/>"#,
            g.rect.x,
            g.rect.y,
            g.rect.w,
            g.rect.h,
            bg.to_hex(),
            if theme.is_dark { 0.68 } else { 0.62 }
        );
        let strokes = crate::sketch::sketch_rrect_strokes(g.rect, r, 1.15);
        for (idx, pts) in strokes.iter().enumerate() {
            let d = crate::sketch::polyline_to_svg_d(pts);
            let op = if idx == 0 { 0.92 } else { 0.42 };
            let _ = writeln!(
                s,
                r#"    <path d="{d}" stroke="{}" stroke-width="1.4" stroke-opacity="{op:.2}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
                pal.group_border.to_hex()
            );
        }
    } else {
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{r:.1}" fill="{}" fill-opacity="{:.2}" stroke="{}" stroke-width="1.3"{dash}/>"#,
            g.rect.x,
            g.rect.y,
            g.rect.w,
            g.rect.h,
            bg.to_hex(),
            if theme.is_dark { 0.72 } else { 0.68 },
            pal.group_border.to_hex()
        );
    }
}

fn write_group_header(s: &mut String, g: &LayoutGroup, theme: &Theme) {
    let pal = theme.resolve_tone(g.tone);
    let shift = ((g.depth as f64) * 0.055).min(0.22);
    let bg = if theme.is_dark {
        pal.group_bg.lerp(Color::hex(0xFFFFFF), shift * 0.45)
    } else {
        pal.group_bg.lerp(Color::hex(0x0F172A), shift * 0.25)
    };

    // Opaque frosted pill behind header title so crossing wires cleanly pass underneath!
    let pill_w = g.header_rect.w.min(g.rect.w - 28.0);
    let pill_h = if g.subtitle.is_some() { 34.0 } else { 24.0 };
    let px = g.rect.x + 10.0;
    let py = g.rect.y + 8.0;
    let _ = writeln!(
        s,
        r#"    <rect x="{px:.1}" y="{py:.1}" width="{pill_w:.1}" height="{pill_h:.1}" rx="7" fill="{}" fill-opacity="0.94"/>"#,
        bg.to_hex()
    );

    let hx = g.rect.x + 15.0;
    let hy = g.rect.y + 11.0;
    let mut tx = hx;
    if let Some(ref ic) = g.icon
        && let Some(ops) = resolve_icon(ic)
    {
        write_icon(s, ops, tx, hy + 1.0, 16.0, pal.accent, 1.8);
        tx += 22.0;
    }
    let _ = writeln!(
        s,
        r#"    <text x="{tx:.1}" y="{:.1}" font-family="{}" font-size="12.5" font-weight="650" fill="{}">{}</text>"#,
        hy + 13.5,
        theme.font_sans,
        theme.text_primary.to_hex(),
        xml_esc(&g.label)
    );
    if let Some(ref sub) = g.subtitle {
        let _ = writeln!(
            s,
            r#"    <text x="{tx:.1}" y="{:.1}" font-family="{}" font-size="10.5" fill="{}">{}</text>"#,
            hy + 28.0,
            theme.font_sans,
            theme.text_muted.to_hex(),
            xml_esc(sub)
        );
    }
    if let Some(ref badge) = g.badge {
        let bw = (badge.chars().count() as f64 * 6.5 + 16.0).max(40.0);
        let bx = g.rect.right() - bw - 14.0;
        let by = g.rect.y + 10.0;
        let _ = writeln!(
            s,
            r#"    <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="19" rx="9.5" fill="{}"/>"#,
            pal.badge_bg.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="9.5" font-weight="600" fill="{}">{}</text>"#,
            bx + bw * 0.5,
            by + 13.0,
            theme.font_mono,
            pal.badge_text.to_hex(),
            xml_esc(badge)
        );
    }
}

fn write_node(s: &mut String, n: &LayoutNode, theme: &Theme, sketch: bool) {
    let pal = theme.resolve_tone(n.tone);
    let stroke = n
        .custom_stroke
        .as_deref()
        .and_then(Color::parse_css)
        .unwrap_or(pal.border);
    let fill_col = n.custom_fill.as_deref().and_then(Color::parse_css);
    let fill_attr = if let Some(c) = fill_col {
        if c.a == 0 {
            "none".to_string()
        } else {
            c.to_hex()
        }
    } else {
        format!("url(#grad-{})", tone_key(n.tone))
    };
    let sw = n.custom_stroke_width.unwrap_or(1.45);
    let dash_attr = if n.custom_dashed {
        r#" stroke-dasharray="5 4""#
    } else {
        ""
    };

    let r = n.rect;
    match n.shape {
        NodeShape::Initial => {
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="2" filter="url(#card-shadow)"/>"#,
                r.cx(),
                r.cy(),
                r.w * 0.45,
                theme.primary.to_hex(),
                theme.text_primary.to_hex()
            );
            return;
        }
        NodeShape::Final => {
            let rad = r.w * 0.46;
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{rad:.1}" fill="{}" stroke="{}" stroke-width="2.2"/>"#,
                r.cx(),
                r.cy(),
                theme.card_top.to_hex(),
                theme.primary.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}"/>"#,
                r.cx(),
                r.cy(),
                rad * 0.52,
                theme.primary.to_hex()
            );
            return;
        }
        NodeShape::Table => {
            write_table_node(s, n, theme);
            return;
        }
        NodeShape::Diamond => {
            let pts = format!(
                "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                r.cx(),
                r.y,
                r.right(),
                r.cy(),
                r.cx(),
                r.bottom(),
                r.x,
                r.cy()
            );
            let _ = writeln!(
                s,
                r#"    <polygon points="{pts}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}" stroke-linejoin="round"{dash_attr} filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
        }
        NodeShape::Hexagon => {
            let dx = 16.0_f64.min(r.w * 0.16);
            let pts = format!(
                "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                r.x + dx,
                r.y,
                r.right() - dx,
                r.y,
                r.right(),
                r.cy(),
                r.right() - dx,
                r.bottom(),
                r.x + dx,
                r.bottom(),
                r.x,
                r.cy()
            );
            let _ = writeln!(
                s,
                r#"    <polygon points="{pts}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}" stroke-linejoin="round"{dash_attr} filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
        }
        NodeShape::Queue => {
            let sk = 14.0;
            let pts = format!(
                "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                r.x + sk,
                r.y,
                r.right(),
                r.y,
                r.right() - sk,
                r.bottom(),
                r.x,
                r.bottom()
            );
            let _ = writeln!(
                s,
                r#"    <polygon points="{pts}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}" stroke-linejoin="round"{dash_attr} filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
        }
        NodeShape::Cylinder => {
            let ry = 10.0_f64.min(r.h * 0.16);
            let rx = r.w * 0.5;
            let top_y = r.y + ry;
            let bot_y = r.bottom() - ry;
            let cap_fill = fill_col
                .filter(|c| c.a > 0)
                .map(|c| c.lerp(stroke, 0.18))
                .unwrap_or_else(|| pal.fill_top.lerp(pal.accent, 0.12));
            let d = format!(
                "M {:.1} {:.1} L {:.1} {:.1} A {rx:.1} {ry:.1} 0 0 0 {:.1} {:.1} L {:.1} {:.1} Z",
                r.x, top_y, r.x, bot_y, r.right(), bot_y, r.right(), top_y
            );
            let _ = writeln!(
                s,
                r#"    <path d="{d}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}"{dash_attr} filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <ellipse cx="{:.1}" cy="{top_y:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="{}" stroke="{}" stroke-width="{sw:.2}"{dash_attr}/>"#,
                r.cx(),
                cap_fill.to_hex(),
                stroke.to_hex()
            );
        }
        NodeShape::Circle => {
            let rad = r.w.min(r.h) * 0.5;
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{rad:.1}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}"{dash_attr} filter="url(#card-shadow)"/>"#,
                r.cx(),
                r.cy(),
                stroke.to_hex()
            );
        }
        NodeShape::DoubleCircle => {
            let rad = r.w.min(r.h) * 0.5;
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{rad:.1}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}"{dash_attr} filter="url(#card-shadow)"/>"#,
                r.cx(),
                r.cy(),
                stroke.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="none" stroke="{}" stroke-width="1.2" opacity="0.75"/>"#,
                r.cx(),
                r.cy(),
                rad - 5.0,
                stroke.to_hex()
            );
        }
        NodeShape::Cloud => {
            let rad = (r.h * 0.42).min(24.0);
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}" stroke-dasharray="5 3" filter="url(#card-shadow)"/>"#,
                r.x,
                r.y,
                r.w,
                r.h,
                stroke.to_hex()
            );
        }
        NodeShape::Bang => {
            let pts = bang_polygon(r);
            let mut d = String::new();
            for (i, p) in pts.iter().enumerate() {
                let _ = write!(d, "{}{:.1},{:.1} ", if i == 0 { "M " } else { "L " }, p.x, p.y);
            }
            d.push('Z');
            let _ = writeln!(
                s,
                r#"    <path d="{d}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}" stroke-linejoin="round"{dash_attr} filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
        }
        NodeShape::Pill => {
            let rad = r.h * 0.5;
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}"{dash_attr} filter="url(#card-shadow)"/>"#,
                r.x,
                r.y,
                r.w,
                r.h,
                stroke.to_hex()
            );
        }
        NodeShape::Note => {
            let fold = 12.0;
            let d = format!(
                "M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z",
                r.x,
                r.y,
                r.right() - fold,
                r.y,
                r.right(),
                r.y + fold,
                r.right(),
                r.bottom(),
                r.x,
                r.bottom()
            );
            let _ = writeln!(
                s,
                r#"    <path d="{d}" fill="{fill_attr}" stroke="{}" stroke-width="1.4" stroke-linejoin="round" filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} V {:.1} H {:.1}" stroke="{}" stroke-width="1.2"/>"#,
                r.right() - fold,
                r.y,
                r.y + fold,
                r.right(),
                stroke.to_hex()
            );
        }
        NodeShape::Document => {
            let wave = 8.0;
            let d = format!(
                "M {:.1} {:.1} H {:.1} V {:.1} Q {:.1} {:.1} {:.1} {:.1} T {:.1} {:.1} Z",
                r.x,
                r.y,
                r.right(),
                r.bottom() - wave,
                r.x + r.w * 0.75,
                r.bottom() + wave,
                r.cx(),
                r.bottom() - wave,
                r.x,
                r.bottom() - wave * 0.4
            );
            let _ = writeln!(
                s,
                r#"    <path d="{d}" fill="{fill_attr}" stroke="{}" stroke-width="1.5" filter="url(#card-shadow)"/>"#,
                stroke.to_hex()
            );
        }
        _ => {
            let rad = if n.shape == NodeShape::Rect {
                4.0
            } else {
                theme.card_radius
            };
            if sketch {
                let _ = writeln!(
                    s,
                    r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="{fill_attr}" filter="url(#card-shadow)"/>"#,
                    r.x, r.y, r.w, r.h
                );
                let strokes = crate::sketch::sketch_rrect_strokes(r, rad, 1.15);
                for (idx, pts) in strokes.iter().enumerate() {
                    let d = crate::sketch::polyline_to_svg_d(pts);
                    let op = if idx == 0 { 0.95 } else { 0.48 };
                    let _ = writeln!(
                        s,
                        r#"    <path d="{d}" stroke="{}" stroke-width="{:.2}" stroke-opacity="{op:.2}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                        stroke.to_hex(),
                        if idx == 0 { 1.6 } else { 1.2 }
                    );
                }
            } else {
                let _ = writeln!(
                    s,
                    r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="{fill_attr}" stroke="{}" stroke-width="{sw:.2}"{dash_attr} filter="url(#card-shadow)"/>"#,
                    r.x,
                    r.y,
                    r.w,
                    r.h,
                    stroke.to_hex()
                );
                // Subtle 1px specular top-edge sheen on dark studio cards
                if theme.is_dark && fill_col.is_none() {
                    let _ = writeln!(
                        s,
                        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="rgba(255,255,255,0.12)" stroke-width="1"/>"#,
                        r.x + rad,
                        r.y + 1.0,
                        r.right() - rad,
                        r.y + 1.0
                    );
                }
            }
            // Crisp left semantic accent pill strip for Card / Rounded with non-neutral tone (skip if custom fill set)
            if fill_col.is_none()
                && n.tone != Tone::Neutral
                && matches!(n.shape, NodeShape::Card | NodeShape::Rounded)
            {
                let _ = writeln!(
                    s,
                    r#"    <rect x="{:.1}" y="{:.1}" width="3.5" height="{:.1}" rx="1.75" fill="{}"/>"#,
                    r.x + 1.5,
                    r.y + 8.0,
                    (r.h - 16.0).max(12.0),
                    pal.accent.to_hex()
                );
            }
        }
    }

    // Node interior content (icon chip + title + badge + subtitle)
    write_node_content(s, n, theme);
}

fn resolve_node_text_colors(n: &LayoutNode, theme: &Theme) -> (Color, Color) {
    if let Some(c) = n.custom_text.as_deref().and_then(Color::parse_css) {
        let sub = c.lerp(
            if c.luminance() > 140.0 {
                Color::hex(0x94A3B8)
            } else {
                Color::hex(0x64748B)
            },
            0.35,
        );
        return (c, sub);
    }
    if let Some(fill) = n.custom_fill.as_deref().and_then(Color::parse_css)
        && fill.a > 0
    {
        if fill.luminance() > 155.0 {
            return (Color::hex(0x0F172A), Color::hex(0x475569));
        } else {
            return (Color::hex(0xF8FAFC), Color::hex(0xCBD5E1));
        }
    }
    (theme.text_primary, theme.text_secondary)
}

fn write_node_content(s: &mut String, n: &LayoutNode, theme: &Theme) {
    let pal = theme.resolve_tone(n.tone);
    let (fg_primary, fg_secondary) = resolve_node_text_colors(n, theme);
    let r = n.rect;
    let cy_offset = if n.shape == NodeShape::Cylinder { 6.0 } else { 0.0 };

    let title_h = (n.label_lines.len().max(1) as f64) * 17.5;
    let sub_h = if n.subtitle_lines.is_empty() {
        0.0
    } else {
        4.0 + (n.subtitle_lines.len() as f64) * 14.5
    };
    let total_text_h = title_h + sub_h;
    let text_top = r.cy() + cy_offset - total_text_h * 0.5;

    let centered_shape = matches!(
        n.shape,
        NodeShape::Diamond | NodeShape::Circle | NodeShape::DoubleCircle | NodeShape::Pill
    );

    if let Some(ref ic) = n.icon
        && let Some(ops) = resolve_icon(ic)
        && !centered_shape
    {
        let chip_size = 28.0;
        let chip_x = r.x + 14.0;
        let chip_y = r.cy() + cy_offset - chip_size * 0.5;
        let _ = writeln!(
            s,
            r#"    <rect x="{chip_x:.1}" y="{chip_y:.1}" width="{chip_size:.1}" height="{chip_size:.1}" rx="7.5" fill="{}"/>"#,
            pal.badge_bg.to_hex()
        );
        write_icon(s, ops, chip_x + 5.0, chip_y + 5.0, 18.0, pal.accent, 1.75);

        let tx = chip_x + chip_size + 11.0;
        for (i, line) in n.label_lines.iter().enumerate() {
            let ty = text_top + 13.0 + (i as f64) * 17.5;
            let _ = writeln!(
                s,
                r#"    <text x="{tx:.1}" y="{ty:.1}" font-family="{}" font-size="13" font-weight="600" fill="{}">{}</text>"#,
                theme.font_sans,
                fg_primary.to_hex(),
                xml_esc(line)
            );
        }
        for (i, line) in n.subtitle_lines.iter().enumerate() {
            let ty = text_top + title_h + 13.0 + (i as f64) * 14.5;
            let _ = writeln!(
                s,
                r#"    <text x="{tx:.1}" y="{ty:.1}" font-family="{}" font-size="10.8" fill="{}">{}</text>"#,
                theme.font_sans,
                fg_secondary.to_hex(),
                xml_esc(line)
            );
        }
    } else {
        let tx = r.cx();
        for (i, line) in n.label_lines.iter().enumerate() {
            let ty = text_top + 13.0 + (i as f64) * 17.5;
            let _ = writeln!(
                s,
                r#"    <text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{}" font-size="13" font-weight="600" fill="{}">{}</text>"#,
                theme.font_sans,
                fg_primary.to_hex(),
                xml_esc(line)
            );
        }
        for (i, line) in n.subtitle_lines.iter().enumerate() {
            let ty = text_top + title_h + 13.0 + (i as f64) * 14.5;
            let _ = writeln!(
                s,
                r#"    <text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{}" font-size="10.8" fill="{}">{}</text>"#,
                theme.font_sans,
                fg_secondary.to_hex(),
                xml_esc(line)
            );
        }
    }

    // Optional top-right monospace micro-badge
    if let Some(ref badge) = n.badge
        && !centered_shape
    {
        let bw = (badge.chars().count() as f64 * 6.0 + 14.0).max(32.0);
        let bx = r.right() - bw - 10.0;
        let extra_y = if n.shape == NodeShape::Cylinder { 14.0 } else { 0.0 };
        let by = r.y + 9.0 + cy_offset + extra_y;
        let _ = writeln!(
            s,
            r#"    <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="17" rx="8.5" fill="{}"/>"#,
            pal.badge_bg.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="9" font-weight="600" fill="{}">{}</text>"#,
            bx + bw * 0.5,
            by + 11.8,
            theme.font_mono,
            pal.badge_text.to_hex(),
            xml_esc(badge)
        );
    }
}

fn write_table_node(s: &mut String, n: &LayoutNode, theme: &Theme) {
    let pal = theme.resolve_tone(n.tone);
    let r = n.rect;
    let rad = theme.card_radius;
    let header_h = if n.subtitle.is_some() { 50.0 } else { 38.0 };
    let clip_id = format!("clip-tbl-{}", sanitize_id(&n.id));

    let _ = writeln!(
        s,
        r#"    <clipPath id="{clip_id}"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}"/></clipPath>"#,
        r.x, r.y, r.w, r.h
    );
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="{}" stroke="{}" stroke-width="1.5" filter="url(#card-shadow)"/>"#,
        r.x,
        r.y,
        r.w,
        r.h,
        theme.card_bottom.to_hex(),
        pal.border.to_hex()
    );
    let _ = writeln!(s, r#"    <g clip-path="url(#{clip_id})">"#);
    // Header band
    let header_bg = theme.table_header_bg.lerp(pal.accent, if theme.is_dark { 0.16 } else { 0.08 });
    let _ = writeln!(
        s,
        r#"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{header_h:.1}" fill="{}"/>"#,
        r.x,
        r.y,
        r.w,
        header_bg.to_hex()
    );
    let _ = writeln!(
        s,
        r#"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="3" fill="{}"/>"#,
        r.x,
        r.y,
        r.w,
        pal.accent.to_hex()
    );

    let mut tx = r.x + 12.0;
    if let Some(ref ic) = n.icon
        && let Some(ops) = resolve_icon(ic)
    {
        write_icon(s, ops, tx, r.y + 11.0, 16.0, pal.accent, 1.8);
        tx += 22.0;
    }
    let _ = writeln!(
        s,
        r#"      <text x="{tx:.1}" y="{:.1}" font-family="{}" font-size="13" font-weight="700" fill="{}">{}</text>"#,
        r.y + 24.0,
        theme.font_sans,
        theme.text_primary.to_hex(),
        xml_esc(&n.label)
    );
    if let Some(ref sub) = n.subtitle {
        let _ = writeln!(
            s,
            r#"      <text x="{tx:.1}" y="{:.1}" font-family="{}" font-size="10" fill="{}">{}</text>"#,
            r.y + 41.5,
            theme.font_mono,
            theme.text_muted.to_hex(),
            xml_esc(sub)
        );
    }

    let _ = writeln!(
        s,
        r#"      <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1"/>"#,
        r.x,
        r.y + header_h,
        r.right(),
        r.y + header_h,
        theme.divider.to_hex()
    );

    let row_h = 25.0;
    for (idx, f) in n.fields.iter().enumerate() {
        let ry = r.y + header_h + (idx as f64) * row_h;
        if idx % 2 == 1 {
            let _ = writeln!(
                s,
                r#"      <rect x="{:.1}" y="{ry:.1}" width="{:.1}" height="{row_h:.1}" fill="{}"/>"#,
                r.x,
                r.w,
                theme.table_row_alt.to_hex()
            );
        }
        let mut cx = r.x + 12.0;
        if f.pk {
            write_micro_badge(s, cx, ry + 5.0, "PK", theme.warning, theme);
            cx += 26.0;
        }
        if f.fk {
            write_micro_badge(s, cx, ry + 5.0, "FK", theme.info, theme);
            cx += 26.0;
        }
        if f.uk {
            write_micro_badge(s, cx, ry + 5.0, "UK", theme.success, theme);
            cx += 26.0;
        }
        if f.pk || f.fk || f.uk {
            cx += 4.0;
        }
        let _ = writeln!(
            s,
            r#"      <text x="{cx:.1}" y="{:.1}" font-family="{}" font-size="11.5" font-weight="{}" fill="{}">{}</text>"#,
            ry + 16.5,
            theme.font_sans,
            if f.pk { "600" } else { "400" },
            theme.text_primary.to_hex(),
            xml_esc(&f.name)
        );
        let ty_str = if f.nullable {
            format!("{}?", f.ty)
        } else {
            f.ty.clone()
        };
        let _ = writeln!(
            s,
            r#"      <text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{}" font-size="10.5" fill="{}">{}</text>"#,
            r.right() - 12.0,
            ry + 16.5,
            theme.font_mono,
            theme.text_muted.to_hex(),
            xml_esc(&ty_str)
        );
    }
    let _ = writeln!(s, "    </g>");
    // Crisp outer border over clip
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="none" stroke="{}" stroke-width="1.5"/>"#,
        r.x,
        r.y,
        r.w,
        r.h,
        pal.border.to_hex()
    );
}

fn write_micro_badge(s: &mut String, x: f64, y: f64, text: &str, color: Color, theme: &Theme) {
    let bg = theme.card_top.lerp(color, if theme.is_dark { 0.25 } else { 0.14 });
    let fg = if theme.is_dark {
        color.lerp(Color::hex(0xFFFFFF), 0.25)
    } else {
        color.lerp(Color::hex(0x000000), 0.18)
    };
    let _ = writeln!(
        s,
        r#"      <rect x="{x:.1}" y="{y:.1}" width="22" height="15" rx="4" fill="{}"/>"#,
        bg.to_hex()
    );
    let _ = writeln!(
        s,
        r#"      <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="8.5" font-weight="700" fill="{}">{text}</text>"#,
        x + 11.0,
        y + 10.6,
        theme.font_mono,
        fg.to_hex()
    );
}

fn write_edge_path(s: &mut String, e: &LayoutEdge, theme: &Theme, sketch: bool) {
    if e.points.len() < 2 {
        return;
    }
    let color = e
        .custom_stroke
        .as_deref()
        .and_then(Color::parse_css)
        .unwrap_or_else(|| theme.edge_color(e.tone));
    let sw = e.custom_stroke_width.unwrap_or(match e.style {
        EdgeStyle::Thick => 2.5,
        _ => 1.65,
    });
    let dash = match e.style {
        EdgeStyle::Dashed => r#" stroke-dasharray="6 4""#,
        EdgeStyle::Dotted => r#" stroke-dasharray="2 4""#,
        _ => "",
    };

    if e.is_bezier && e.points.len() == 4 {
        let (p0, c1, c2, p3) = (e.points[0], e.points[1], e.points[2], e.points[3]);
        if sketch {
            let sampled = sample_cubic_bezier(p0, c1, c2, p3, 20);
            let sk = crate::sketch::sketch_polyline(&sampled, 1.05, (e.id as u64) * 41 + 7);
            let d = crate::sketch::polyline_to_svg_d(&sk);
            let _ = writeln!(
                s,
                r#"    <path d="{d}" stroke="{}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
                color.to_hex(),
                sw + 0.15
            );
        } else {
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} C {:.1} {:.1}, {:.1} {:.1}, {:.1} {:.1}" stroke="{}" stroke-width="{sw:.2}" stroke-linecap="round"{dash}/>"#,
                p0.x,
                p0.y,
                c1.x,
                c1.y,
                c2.x,
                c2.y,
                p3.x,
                p3.y,
                color.to_hex()
            );
        }
        let _ = writeln!(
            s,
            r#"    <circle cx="{:.1}" cy="{:.1}" r="2.7" fill="{}"/>"#,
            p3.x,
            p3.y,
            color.to_hex()
        );
    } else if sketch {
        let sk = crate::sketch::sketch_polyline(&e.points, 1.15, (e.id as u64) * 41 + 7);
        let d = crate::sketch::polyline_to_svg_d(&sk);
        let _ = writeln!(
            s,
            r#"    <path d="{d}" stroke="{}" stroke-width="{:.2}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
            color.to_hex(),
            sw + 0.15
        );
    } else {
        let d = build_rounded_svg_path(&e.points, e.corner_radius);
        let _ = writeln!(
            s,
            r#"    <path d="{d}" stroke="{}" stroke-width="{sw:.2}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
            color.to_hex()
        );
    }

    // Draw end & start arrowheads/markers directly at exact endpoint tangent
    let n = e.points.len();
    if e.end_arrow != ArrowKind::None {
        write_arrow_marker(s, e.points[n - 2], e.points[n - 1], e.end_arrow, color, theme);
    }
    if e.start_arrow != ArrowKind::None {
        write_arrow_marker(s, e.points[1], e.points[0], e.start_arrow, color, theme);
    }
}

/// Build an SVG path string with smooth quadratic Bezier corner fillets.
pub fn build_rounded_svg_path(pts: &[Point], radius: f64) -> String {
    if pts.len() < 2 {
        return String::new();
    }
    let mut d = format!("M {:.1} {:.1}", pts[0].x, pts[0].y);
    if pts.len() == 2 || radius <= 0.1 {
        for p in &pts[1..] {
            let _ = write!(d, " L {:.1} {:.1}", p.x, p.y);
        }
        return d;
    }

    for i in 1..pts.len() - 1 {
        let prev = pts[i - 1];
        let curr = pts[i];
        let next = pts[i + 1];
        let len1 = prev.dist(curr);
        let len2 = curr.dist(next);
        if len1 < 1.0 || len2 < 1.0 {
            let _ = write!(d, " L {:.1} {:.1}", curr.x, curr.y);
            continue;
        }
        let r = radius.min(len1 * 0.45).min(len2 * 0.45);
        let p_in = Point::new(
            curr.x + (prev.x - curr.x) * (r / len1),
            curr.y + (prev.y - curr.y) * (r / len1),
        );
        let p_out = Point::new(
            curr.x + (next.x - curr.x) * (r / len2),
            curr.y + (next.y - curr.y) * (r / len2),
        );
        let _ = write!(
            d,
            " L {:.1} {:.1} Q {:.1} {:.1} {:.1} {:.1}",
            p_in.x, p_in.y, curr.x, curr.y, p_out.x, p_out.y
        );
    }
    let last = pts[pts.len() - 1];
    let _ = write!(d, " L {:.1} {:.1}", last.x, last.y);
    d
}

fn write_arrow_marker(
    s: &mut String,
    prev: Point,
    tip: Point,
    kind: ArrowKind,
    color: Color,
    theme: &Theme,
) {
    let dx = tip.x - prev.x;
    let dy = tip.y - prev.y;
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let hex = color.to_hex();

    match kind {
        ArrowKind::None => {}
        ArrowKind::Filled => {
            let l = 9.5;
            let w = 4.5;
            let bx = tip.x - ux * l;
            let by = tip.y - uy * l;
            let notch_x = tip.x - ux * (l * 0.78);
            let notch_y = tip.y - uy * (l * 0.78);
            let _ = writeln!(
                s,
                r#"    <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{hex}"/>"#,
                tip.x,
                tip.y,
                bx + px * w,
                by + py * w,
                notch_x,
                notch_y,
                bx - px * w,
                by - py * w
            );
        }
        ArrowKind::Open => {
            let l = 9.0;
            let w = 4.8;
            let bx = tip.x - ux * l;
            let by = tip.y - uy * l;
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1}" stroke="{hex}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
                bx + px * w,
                by + py * w,
                tip.x,
                tip.y,
                bx - px * w,
                by - py * w
            );
        }
        ArrowKind::Cross => {
            let c = Point::new(tip.x - ux * 6.0, tip.y - uy * 6.0);
            let r = 4.5;
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} L {:.1} {:.1} M {:.1} {:.1} L {:.1} {:.1}" stroke="{hex}" stroke-width="1.8" stroke-linecap="round"/>"#,
                c.x - r,
                c.y - r,
                c.x + r,
                c.y + r,
                c.x + r,
                c.y - r,
                c.x - r,
                c.y + r
            );
        }
        ArrowKind::Circle => {
            let c = Point::new(tip.x - ux * 5.0, tip.y - uy * 5.0);
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="4.2" fill="{}" stroke="{hex}" stroke-width="1.7"/>"#,
                c.x,
                c.y,
                theme.bg.to_hex()
            );
        }
        ArrowKind::CrowOne => {
            for &dist in &[5.0, 9.5] {
                let cx = tip.x - ux * dist;
                let cy = tip.y - uy * dist;
                let _ = writeln!(
                    s,
                    r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{hex}" stroke-width="1.7"/>"#,
                    cx + px * 5.5,
                    cy + py * 5.5,
                    cx - px * 5.5,
                    cy - py * 5.5
                );
            }
        }
        ArrowKind::CrowZeroOne => {
            let cx = tip.x - ux * 5.5;
            let cy = tip.y - uy * 5.5;
            let _ = writeln!(
                s,
                r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{hex}" stroke-width="1.7"/>"#,
                cx + px * 5.5,
                cy + py * 5.5,
                cx - px * 5.5,
                cy - py * 5.5
            );
            let ox = tip.x - ux * 12.5;
            let oy = tip.y - uy * 12.5;
            let _ = writeln!(
                s,
                r#"    <circle cx="{ox:.1}" cy="{oy:.1}" r="3.8" fill="{}" stroke="{hex}" stroke-width="1.6"/>"#,
                theme.bg.to_hex()
            );
        }
        ArrowKind::CrowMany => {
            let bx = tip.x - ux * 11.0;
            let by = tip.y - uy * 11.0;
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} L {bx:.1} {by:.1} L {:.1} {:.1}" stroke="{hex}" stroke-width="1.7" stroke-linecap="round"/>"#,
                tip.x + px * 6.0,
                tip.y + py * 6.0,
                tip.x - px * 6.0,
                tip.y - py * 6.0
            );
            let _ = writeln!(
                s,
                r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{hex}" stroke-width="1.7"/>"#,
                bx + px * 5.5,
                by + py * 5.5,
                bx - px * 5.5,
                by - py * 5.5
            );
        }
        ArrowKind::CrowZeroMany => {
            let bx = tip.x - ux * 11.0;
            let by = tip.y - uy * 11.0;
            let _ = writeln!(
                s,
                r#"    <path d="M {:.1} {:.1} L {bx:.1} {by:.1} L {:.1} {:.1}" stroke="{hex}" stroke-width="1.7" stroke-linecap="round"/>"#,
                tip.x + px * 6.0,
                tip.y + py * 6.0,
                tip.x - px * 6.0,
                tip.y - py * 6.0
            );
            let ox = tip.x - ux * 15.5;
            let oy = tip.y - uy * 15.5;
            let _ = writeln!(
                s,
                r#"    <circle cx="{ox:.1}" cy="{oy:.1}" r="3.8" fill="{}" stroke="{hex}" stroke-width="1.6"/>"#,
                theme.bg.to_hex()
            );
        }
    }
}

fn write_edge_label(s: &mut String, e: &LayoutEdge, r: Rect, theme: &Theme) {
    let border = if e.tone == Tone::Neutral {
        theme.edge_label_border
    } else {
        theme.tone_color(e.tone).with_alpha(175)
    };
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="{}" stroke="{}" stroke-width="1"/>"#,
        r.x,
        r.y,
        r.w,
        r.h,
        theme.edge_label_bg.to_hex(),
        border.to_css()
    );
    let mut text_cx = r.cx();
    if let Some(num) = e.seq_num {
        let bx = r.x + 12.0;
        let by = r.cy();
        let pal = theme.resolve_tone(if e.tone == Tone::Neutral {
            Tone::Primary
        } else {
            e.tone
        });
        let _ = writeln!(
            s,
            r#"    <circle cx="{bx:.1}" cy="{by:.1}" r="8" fill="{}"/>"#,
            pal.accent.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{bx:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="8.8" font-weight="700" fill="{}">{num}</text>"#,
            by + 3.0,
            theme.font_mono,
            if theme.is_dark { "#0B0E14" } else { "#FFFFFF" }
        );
        text_cx = r.x + 22.0 + (r.w - 22.0) * 0.5;
    }
    let line_h = 15.0;
    let total_h = (e.label_lines.len().max(1) as f64) * line_h;
    let top_y = r.cy() - total_h * 0.5 + 11.2;
    for (i, line) in e.label_lines.iter().enumerate() {
        let _ = writeln!(
            s,
            r#"    <text x="{text_cx:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="11" font-weight="500" fill="{}">{}</text>"#,
            top_y + (i as f64) * line_h,
            theme.font_sans,
            theme.edge_label_text.to_hex(),
            xml_esc(line)
        );
    }
}

fn write_lifeline_stem(s: &mut String, l: &LayoutLifeline, theme: &Theme) {
    let _ = writeln!(
        s,
        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.4" stroke-dasharray="5 5" opacity="0.7"/>"#,
        l.x,
        l.line_y_start,
        l.x,
        l.line_y_end,
        theme.edge_stroke.to_hex()
    );
}

fn write_participant_box(
    s: &mut String,
    l: &LayoutLifeline,
    r: Rect,
    compact: bool,
    theme: &Theme,
) {
    let pal = theme.resolve_tone(l.tone);
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{:.1}" fill="url(#grad-{})" stroke="{}" stroke-width="1.5" filter="url(#card-shadow)"/>"#,
        r.x,
        r.y,
        r.w,
        r.h,
        theme.card_radius,
        tone_key(l.tone),
        pal.border.to_hex()
    );
    // Accent cap on participant header (top) and footer (bottom)
    let cap_y = if compact { r.bottom() - 4.0 } else { r.y + 1.0 };
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{cap_y:.1}" width="{:.1}" height="3" rx="1.5" fill="{}"/>"#,
        r.x + 12.0,
        (r.w - 24.0).max(16.0),
        pal.accent.to_hex()
    );

    let has_sub = !compact && l.subtitle.is_some();
    if let Some(ref ic) = l.icon
        && let Some(ops) = resolve_icon(ic)
    {
        let chip = if compact { 20.0 } else { 24.0 };
        let cx = r.x + 12.0;
        let cy = r.cy() - chip * 0.5;
        let _ = writeln!(
            s,
            r#"    <rect x="{cx:.1}" y="{cy:.1}" width="{chip:.1}" height="{chip:.1}" rx="6" fill="{}"/>"#,
            pal.badge_bg.to_hex()
        );
        let icon_s = if compact { 13.0 } else { 16.0 };
        let icon_off = (chip - icon_s) * 0.5;
        write_icon(s, ops, cx + icon_off, cy + icon_off, icon_s, pal.accent, 1.8);
        let tx = cx + chip + 9.0;
        let ty = if has_sub { r.cy() - 2.0 } else { r.cy() + 4.5 };
        let _ = writeln!(
            s,
            r#"    <text x="{tx:.1}" y="{ty:.1}" font-family="{}" font-size="12.5" font-weight="650" fill="{}">{}</text>"#,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&l.label)
        );
        if has_sub && let Some(ref sub) = l.subtitle {
            let _ = writeln!(
                s,
                r#"    <text x="{tx:.1}" y="{:.1}" font-family="{}" font-size="10" fill="{}">{}</text>"#,
                r.cy() + 13.0,
                theme.font_sans,
                theme.text_secondary.to_hex(),
                xml_esc(sub)
            );
        }
    } else {
        let ty = if has_sub { r.cy() - 2.0 } else { r.cy() + 4.5 };
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{ty:.1}" text-anchor="middle" font-family="{}" font-size="12.5" font-weight="650" fill="{}">{}</text>"#,
            r.cx(),
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&l.label)
        );
        if has_sub && let Some(ref sub) = l.subtitle {
            let _ = writeln!(
                s,
                r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="10" fill="{}">{}</text>"#,
                r.cx(),
                r.cy() + 13.0,
                theme.font_sans,
                theme.text_secondary.to_hex(),
                xml_esc(sub)
            );
        }
    }
}

fn write_activation(s: &mut String, a: &LayoutActivation, theme: &Theme) {
    let pal = theme.resolve_tone(if a.tone == Tone::Neutral {
        Tone::Primary
    } else {
        a.tone
    });
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="3.5" fill="{}" stroke="{}" stroke-width="1.3"/>"#,
        a.rect.x,
        a.rect.y,
        a.rect.w,
        a.rect.h,
        pal.badge_bg.to_hex(),
        pal.accent.to_hex()
    );
}

fn write_seq_block_frame(s: &mut String, b: &LayoutSeqBlock, theme: &Theme) {
    let pal = theme.resolve_tone(seq_block_tone(b.kind));
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="10" fill="{}" fill-opacity="0.45" stroke="{}" stroke-width="1.3" stroke-dasharray="5 3"/>"#,
        b.rect.x,
        b.rect.y,
        b.rect.w,
        b.rect.h,
        pal.group_bg.to_hex(),
        pal.group_border.to_hex()
    );
    for (dy, _) in &b.dividers {
        let _ = writeln!(
            s,
            r#"    <line x1="{:.1}" y1="{dy:.1}" x2="{:.1}" y2="{dy:.1}" stroke="{}" stroke-width="1.2" stroke-dasharray="4 4"/>"#,
            b.rect.x,
            b.rect.right(),
            pal.group_border.to_hex()
        );
    }
}

fn write_seq_block_labels(s: &mut String, b: &LayoutSeqBlock, theme: &Theme) {
    let pal = theme.resolve_tone(seq_block_tone(b.kind));
    let t = b.tab_rect;
    let _ = writeln!(
        s,
        r#"    <path d="M {:.1} {:.1} H {:.1} L {:.1} {:.1} L {:.1} {:.1} H {:.1} Z" fill="{}"/>"#,
        t.x,
        t.y,
        t.right(),
        t.right(),
        t.bottom() - 6.0,
        t.right() - 6.0,
        t.bottom(),
        t.x,
        pal.accent.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="9.5" font-weight="700" fill="{}">{}</text>"#,
        t.cx() - 1.5,
        t.y + 14.5,
        theme.font_mono,
        if theme.is_dark { "#0B0E14" } else { "#FFFFFF" },
        b.kind.tag()
    );
    if !b.label.is_empty() {
        let lbl = format!("[{}]", b.label);
        let lw = (lbl.chars().count() as f64 * 6.8 + 16.0).max(48.0);
        let lx = b.label_x;
        let ly = t.y + 2.0;
        let _ = writeln!(
            s,
            r#"    <rect x="{lx:.1}" y="{ly:.1}" width="{lw:.1}" height="19" rx="5" fill="{}" stroke="{}" stroke-width="0.8"/>"#,
            theme.edge_label_bg.to_hex(),
            pal.group_border.with_alpha(150).to_css()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="11" font-weight="600" fill="{}">{}</text>"#,
            lx + 8.0,
            ly + 13.0,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&lbl)
        );
    }
    let div_kw = match b.kind {
        rulen_ast::SeqBlockKind::Par => "and",
        _ => "else",
    };
    for (dy, dlbl) in &b.dividers {
        if !dlbl.is_empty() {
            let lbl = format!("{div_kw} [{dlbl}]");
            let lw = (lbl.chars().count() as f64 * 6.5 + 16.0).max(48.0);
            let lx = b.divider_label_x;
            let ly = dy + 4.0;
            let _ = writeln!(
                s,
                r#"    <rect x="{lx:.1}" y="{ly:.1}" width="{lw:.1}" height="18" rx="5" fill="{}" stroke="{}" stroke-width="0.8"/>"#,
                theme.edge_label_bg.to_hex(),
                pal.group_border.with_alpha(150).to_css()
            );
            let _ = writeln!(
                s,
                r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="10.8" font-weight="600" fill="{}">{}</text>"#,
                lx + 8.0,
                ly + 12.5,
                theme.font_sans,
                pal.badge_text.to_hex(),
                xml_esc(&lbl)
            );
        }
    }
}

fn seq_block_tone(kind: rulen_ast::SeqBlockKind) -> Tone {
    match kind {
        rulen_ast::SeqBlockKind::Alt => Tone::Primary,
        rulen_ast::SeqBlockKind::Loop => Tone::Accent,
        rulen_ast::SeqBlockKind::Par => Tone::Success,
        rulen_ast::SeqBlockKind::Opt => Tone::Info,
        rulen_ast::SeqBlockKind::Critical => Tone::Danger,
        rulen_ast::SeqBlockKind::Break => Tone::Warning,
    }
}

fn write_seq_divider(s: &mut String, d: &rulen_ast::LayoutDivider, theme: &Theme) {
    let _ = writeln!(
        s,
        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1" opacity="0.75"/>"#,
        d.x0,
        d.y - 2.0,
        d.x1,
        d.y - 2.0,
        theme.divider.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1" opacity="0.75"/>"#,
        d.x0,
        d.y + 2.0,
        d.x1,
        d.y + 2.0,
        theme.divider.to_hex()
    );
    let bw = (d.label.chars().count() as f64 * 7.2 + 28.0).max(110.0);
    let cx = 0.5 * (d.x0 + d.x1);
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{bw:.1}" height="22" rx="11" fill="{}" stroke="{}" stroke-width="1.1"/>"#,
        cx - bw * 0.5,
        d.y - 11.0,
        theme.edge_label_bg.to_hex(),
        theme.primary.with_alpha(150).to_css()
    );
    let _ = writeln!(
        s,
        r#"    <text x="{cx:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="10.5" font-weight="650" fill="{}">{}</text>"#,
        d.y + 3.8,
        theme.font_sans,
        theme.primary.to_hex(),
        xml_esc(&d.label)
    );
}

fn write_seq_note(s: &mut String, note: &LayoutNote, theme: &Theme) {
    let pal = theme.resolve_tone(note.tone);
    let r = note.rect;
    let fold = 11.0;
    let d = format!(
        "M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z",
        r.x,
        r.y,
        r.right() - fold,
        r.y,
        r.right(),
        r.y + fold,
        r.right(),
        r.bottom(),
        r.x,
        r.bottom()
    );
    let _ = writeln!(
        s,
        r#"    <path d="{d}" fill="{}" stroke="{}" stroke-width="1.2" stroke-linejoin="round" filter="url(#card-shadow)"/>"#,
        pal.fill_top.to_hex(),
        pal.border.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <path d="M {:.1} {:.1} V {:.1} H {:.1} Z" fill="{}" stroke="{}" stroke-width="1" stroke-linejoin="round"/>"#,
        r.right() - fold,
        r.y,
        r.y + fold,
        r.right(),
        pal.badge_bg.to_hex(),
        pal.border.to_hex()
    );
    let line_h = 15.5;
    let total_h = (note.lines.len().max(1) as f64) * line_h;
    let top_y = r.cy() - total_h * 0.5 + 11.5;
    for (i, line) in note.lines.iter().enumerate() {
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="11" fill="{}">{}</text>"#,
            r.cx() - 2.0,
            top_y + (i as f64) * line_h,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(line)
        );
    }
}

fn write_icon(
    s: &mut String,
    ops: &[IconOp],
    x: f64,
    y: f64,
    size: f64,
    color: Color,
    stroke_w: f64,
) {
    let scale = size / 24.0;
    let hex = color.to_hex();
    let _ = writeln!(
        s,
        r#"    <g transform="translate({x:.1},{y:.1}) scale({scale:.4})" stroke="{hex}" stroke-width="{stroke_w:.2}" stroke-linecap="round" stroke-linejoin="round">"#
    );
    for op in ops {
        match *op {
            IconOp::Line(x1, y1, x2, y2) => {
                let _ = writeln!(s, r#"      <line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}"/>"#);
            }
            IconOp::Rect {
                x,
                y,
                w,
                h,
                r,
                fill,
            } => {
                let f = if fill { hex.as_str() } else { "none" };
                let _ = writeln!(
                    s,
                    r#"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{r:.1}" fill="{f}"/>"#
                );
            }
            IconOp::Circle { cx, cy, r, fill } => {
                let f = if fill { hex.as_str() } else { "none" };
                let sw_attr = if fill { r#" stroke="none""# } else { "" };
                let _ = writeln!(
                    s,
                    r#"      <circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="{f}"{sw_attr}/>"#
                );
            }
            IconOp::Ellipse { cx, cy, rx, ry } => {
                let _ = writeln!(
                    s,
                    r#"      <ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="none"/>"#
                );
            }
            IconOp::Polyline(pts, closed) => {
                let p_str: String = pts
                    .iter()
                    .map(|(px, py)| format!("{px:.1},{py:.1}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                if closed {
                    let _ = writeln!(s, r#"      <polygon points="{p_str}" fill="none"/>"#);
                } else {
                    let _ = writeln!(s, r#"      <polyline points="{p_str}" fill="none"/>"#);
                }
            }
        }
    }
    let _ = writeln!(s, "    </g>");
}

fn write_timeline(s: &mut String, scene: &LayoutScene, theme: &Theme) {
    let _ = writeln!(s, r#"  <g id="timeline">"#);

    // 1. Section header bands spanning contiguous period columns
    for sec in &scene.timeline_sections {
        let pal = theme.resolve_tone(sec.tone);
        let r = sec.rect;
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="10" fill="{}" stroke="{}" stroke-width="1.2"/>"#,
            r.x,
            r.y,
            r.w,
            r.h,
            pal.group_bg.to_hex(),
            pal.group_border.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="4" height="{:.1}" rx="2" fill="{}"/>"#,
            r.x + 1.5,
            r.y + 6.0,
            (r.h - 12.0).max(8.0),
            pal.accent.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="12" font-weight="700" fill="{}">{}</text>"#,
            r.x + 14.0,
            r.cy() + 4.2,
            theme.font_sans,
            pal.badge_text.to_hex(),
            xml_esc(&sec.label)
        );
    }

    // 2. Continuous horizontal timeline spine connecting all period pills
    if let (Some(first), Some(last)) = (scene.timeline_cols.first(), scene.timeline_cols.last()) {
        let sy = first.spine_y;
        let x0 = first.period_rect.x - 18.0;
        let x1 = last.period_rect.right() + 26.0;
        let _ = writeln!(
            s,
            r#"    <line x1="{x0:.1}" y1="{sy:.1}" x2="{x1:.1}" y2="{sy:.1}" stroke="{}" stroke-width="3" stroke-linecap="round"/>"#,
            theme.divider.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <polygon points="{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}" fill="{}"/>"#,
            x1 + 9.0,
            sy,
            x1 - 2.0,
            sy - 5.5,
            x1 - 2.0,
            sy + 5.5,
            theme.primary.to_hex()
        );
    }

    // 3. Period pills, vertical stems, and event cards
    for col in &scene.timeline_cols {
        let pal = theme.resolve_tone(col.tone);
        let pr = col.period_rect;
        if let Some((last_card, _)) = col.event_cards.last() {
            let _ = writeln!(
                s,
                r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.6" stroke-dasharray="4 3"/>"#,
                pr.cx(),
                pr.bottom(),
                pr.cx(),
                last_card.y,
                pal.border.to_hex()
            );
        }

        // Period badge pill sitting on spine
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="15" fill="{}" stroke="{}" stroke-width="1.6" filter="url(#card-shadow)"/>"#,
            pr.x,
            pr.y,
            pr.w,
            pr.h,
            pal.accent.to_hex(),
            pal.border.to_hex()
        );
        let pill_fg = if pal.accent.luminance() > 155.0 {
            Color::hex(0x0B0E14)
        } else {
            Color::hex(0xFFFFFF)
        };
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="12" font-weight="700" fill="{}">{}</text>"#,
            pr.cx(),
            pr.cy() + 4.2,
            theme.font_sans,
            pill_fg.to_hex(),
            xml_esc(&col.period_label)
        );

        // Stacked event cards
        for (cr, lines) in &col.event_cards {
            let rad = theme.card_radius.min(10.0);
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="{rad:.1}" fill="url(#grad-{})" stroke="{}" stroke-width="1.35" filter="url(#card-shadow)"/>"#,
                cr.x,
                cr.y,
                cr.w,
                cr.h,
                tone_key(col.tone),
                pal.border.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="3.5" height="{:.1}" rx="1.75" fill="{}"/>"#,
                cr.x + 1.5,
                cr.y + 7.0,
                (cr.h - 14.0).max(8.0),
                pal.accent.to_hex()
            );
            let total_h = (lines.len().max(1) as f64) * 16.5;
            let ty0 = cr.cy() - total_h * 0.5 + 12.2;
            for (li, line) in lines.iter().enumerate() {
                let _ = writeln!(
                    s,
                    r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="11.5" font-weight="500" fill="{}">{}</text>"#,
                    cr.x + 13.0,
                    ty0 + (li as f64) * 16.5,
                    theme.font_sans,
                    theme.text_primary.to_hex(),
                    xml_esc(line)
                );
            }
        }
    }

    let _ = writeln!(s, "  </g>");
}

fn write_gantt(s: &mut String, gantt: &LayoutGanttChart, theme: &Theme, _sketch: bool) {
    let _ = writeln!(s, r#"  <g id="gantt">"#);
    let cr = gantt.chart_rect;
    let grid_x = cr.x + gantt.label_col_w;

    // 1. Outer chart card container
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="{}" stroke="{}" stroke-width="1.4" filter="url(#card-shadow)"/>"#,
        cr.x,
        cr.y,
        cr.w,
        cr.h,
        theme.card_bottom.to_hex(),
        theme.card_border.to_hex()
    );

    // 2. Axis header band
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="{}"/>"#,
        cr.x,
        cr.y,
        cr.w,
        gantt.header_h,
        theme.table_header_bg.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="11" font-weight="700" fill="{}">TASK / MILESTONE</text>"#,
        cr.x + 16.0,
        cr.y + gantt.header_h * 0.5 + 4.0,
        theme.font_mono,
        theme.text_muted.to_hex()
    );

    // 3. Alternating task row stripes
    for (idx, b) in gantt.bars.iter().enumerate() {
        if idx % 2 == 1 {
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}"/>"#,
                b.row_rect.x + 1.0,
                b.row_rect.y,
                b.row_rect.w - 2.0,
                b.row_rect.h,
                theme.table_row_alt.to_hex()
            );
        }
    }

    // 4. Section header bands
    for sec in &gantt.sections {
        let pal = theme.resolve_tone(sec.tone);
        let sr = sec.rect;
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}"/>"#,
            sr.x + 1.0,
            sr.y,
            sr.w - 2.0,
            sr.h,
            pal.group_bg.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="3.5" height="{:.1}" fill="{}"/>"#,
            sr.x + 1.0,
            sr.y,
            sr.h,
            pal.accent.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="11.5" font-weight="700" fill="{}">{}</text>"#,
            sr.x + 14.0,
            sr.cy() + 4.0,
            theme.font_sans,
            pal.badge_text.to_hex(),
            xml_esc(&sec.label)
        );
    }

    // 5. Vertical gridlines + time axis tick labels + label column divider
    let _ = writeln!(
        s,
        r#"    <line x1="{grid_x:.1}" y1="{:.1}" x2="{grid_x:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        cr.y,
        cr.bottom(),
        theme.card_border.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.2"/>"#,
        cr.x,
        cr.y + gantt.header_h,
        cr.right(),
        cr.y + gantt.header_h,
        theme.card_border.to_hex()
    );
    for (tx, lbl) in &gantt.ticks {
        let _ = writeln!(
            s,
            r#"    <line x1="{tx:.1}" y1="{:.1}" x2="{tx:.1}" y2="{:.1}" stroke="{}" stroke-width="1" stroke-dasharray="3 4"/>"#,
            cr.y + gantt.header_h,
            cr.bottom(),
            theme.divider.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="10.5" font-weight="600" fill="{}">{}</text>"#,
            tx + 4.0,
            cr.y + gantt.header_h * 0.5 + 4.0,
            theme.font_mono,
            theme.text_secondary.to_hex(),
            xml_esc(lbl)
        );
    }

    // 6. Dependency connectors (`after <id>`) routed cleanly from bottom-right of predecessor
    for &(p0, p1, tone) in &gantt.deps {
        let col = theme.resolve_tone(tone).border;
        let pts = if p1.x >= p0.x - 1.0 {
            vec![p0, Point::new(p0.x, p1.y), p1]
        } else {
            let drop_y = p0.y + 7.0;
            vec![
                p0,
                Point::new(p0.x, drop_y),
                Point::new(p1.x - 8.0, drop_y),
                Point::new(p1.x - 8.0, p1.y),
                p1,
            ]
        };
        let d = build_rounded_svg_path(&pts, 5.0);
        let _ = writeln!(
            s,
            r#"    <path d="{d}" stroke="{}" stroke-width="1.25" stroke-dasharray="3 3" stroke-linecap="round"/>"#,
            col.to_hex()
        );
    }

    // 7. Task labels + bars / milestone diamonds + duration micro-tags
    for b in &gantt.bars {
        let pal = theme.resolve_tone(b.tone);
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="11.8" font-weight="500" fill="{}">{}</text>"#,
            b.row_rect.x + 16.0,
            b.row_rect.cy() + 4.0,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&b.label)
        );

        let br = b.bar_rect;
        if b.is_milestone {
            let pts = format!(
                "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                br.cx(),
                br.y,
                br.right(),
                br.cy(),
                br.cx(),
                br.bottom(),
                br.x,
                br.cy()
            );
            let _ = writeln!(
                s,
                r#"    <polygon points="{pts}" fill="{}" stroke="{}" stroke-width="1.6"/>"#,
                pal.accent.to_hex(),
                theme.text_primary.to_hex()
            );
            let _ = writeln!(
                s,
                r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="10" font-weight="600" fill="{}">{}</text>"#,
                br.right() + 7.0,
                br.cy() + 3.5,
                theme.font_mono,
                pal.badge_text.to_hex(),
                xml_esc(&b.meta_label)
            );
        } else {
            let (fill, stroke) = match b.status {
                GanttStatus::Done => (
                    pal.accent.lerp(theme.card_bottom, 0.42),
                    pal.accent,
                ),
                GanttStatus::Critical => (
                    theme.danger,
                    theme.danger.lerp(Color::hex(0xFFFFFF), 0.3),
                ),
                GanttStatus::Active => (
                    pal.accent,
                    pal.accent.lerp(Color::hex(0xFFFFFF), 0.35),
                ),
                _ => (pal.accent.lerp(pal.fill_top, 0.22), pal.border),
            };
            let _ = writeln!(
                s,
                r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="{}" stroke="{}" stroke-width="{:.1}"/>"#,
                br.x,
                br.y,
                br.w,
                br.h,
                fill.to_hex(),
                stroke.to_hex(),
                if b.is_crit { 2.0 } else { 1.3 }
            );
            if b.status == GanttStatus::Done && br.w >= 26.0 {
                // Subtle completion highlight bar on left
                let _ = writeln!(
                    s,
                    r#"    <rect x="{:.1}" y="{:.1}" width="4" height="{:.1}" rx="2" fill="{}"/>"#,
                    br.x + 1.5,
                    br.y + 3.0,
                    (br.h - 6.0).max(6.0),
                    theme.success.to_hex()
                );
            }
            if br.w >= 46.0 {
                let tag_fg = if fill.luminance() > 155.0 {
                    Color::hex(0x0B0E14)
                } else {
                    Color::hex(0xF8FAFC)
                };
                let _ = writeln!(
                    s,
                    r#"    <text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{}" font-size="10" font-weight="700" fill="{}">{}</text>"#,
                    br.right() - 8.0,
                    br.cy() + 3.5,
                    theme.font_mono,
                    tag_fg.to_hex(),
                    xml_esc(&b.meta_label)
                );
            } else {
                let _ = writeln!(
                    s,
                    r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="10" font-weight="600" fill="{}">{}</text>"#,
                    br.right() + 7.0,
                    br.cy() + 3.5,
                    theme.font_mono,
                    theme.text_muted.to_hex(),
                    xml_esc(&b.meta_label)
                );
            }
        }
    }

    let _ = writeln!(s, "  </g>");
}

fn tone_key(tone: Tone) -> &'static str {
    match tone {
        Tone::Neutral => "neutral",
        Tone::Primary => "primary",
        Tone::Accent => "accent",
        Tone::Success => "success",
        Tone::Warning => "warning",
        Tone::Danger => "danger",
        Tone::Info => "info",
        Tone::Muted => "muted",
    }
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn xml_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Find proper geometric crossings between edges so upper wires render clean circuit-grade break halos.
pub(crate) fn find_edge_crossing_halos(
    edges: &[LayoutEdge],
) -> std::collections::HashMap<usize, Vec<(Point, f64, f64)>> {
    let mut map: std::collections::HashMap<usize, Vec<(Point, f64, f64)>> =
        std::collections::HashMap::new();
    // Precompute edge bounding boxes for O(1) disjoint-edge rejection on large dense graphs
    let bboxes: Vec<(f64, f64, f64, f64)> = edges
        .iter()
        .map(|e| {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for p in &e.points {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
            }
            (min_x, min_y, max_x, max_y)
        })
        .collect();
    for i in 1..edges.len() {
        let ei = &edges[i];
        if ei.points.len() < 2 || ei.is_bezier {
            continue;
        }
        let (ix0, iy0, ix1, iy1) = bboxes[i];
        for (j, ej) in edges.iter().enumerate().take(i) {
            if ej.points.len() < 2 || ej.is_bezier {
                continue;
            }
            let (jx0, jy0, jx1, jy1) = bboxes[j];
            if ix1 < jx0 - 0.1 || jx1 < ix0 - 0.1 || iy1 < jy0 - 0.1 || jy1 < iy0 - 0.1 {
                continue;
            }
            for si in 0..ei.points.len() - 1 {
                let a = ei.points[si];
                let b = ei.points[si + 1];
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let len = (dx * dx + dy * dy).sqrt();
                if len < 4.0 {
                    continue;
                }
                for sj in 0..ej.points.len() - 1 {
                    let c = ej.points[sj];
                    let d = ej.points[sj + 1];
                    if let Some(pt) = proper_segment_intersection(a, b, c, d) {
                        map.entry(i).or_default().push((pt, dx / len, dy / len));
                    }
                }
            }
        }
    }
    map
}

fn proper_segment_intersection(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let eps = 3.0;
    if a.dist(c) < eps || a.dist(d) < eps || b.dist(c) < eps || b.dist(d) < eps {
        return None;
    }
    if a.x.max(b.x) < c.x.min(d.x) - 0.1
        || c.x.max(d.x) < a.x.min(b.x) - 0.1
        || a.y.max(b.y) < c.y.min(d.y) - 0.1
        || c.y.max(d.y) < a.y.min(b.y) - 0.1
    {
        return None;
    }
    let rx = b.x - a.x;
    let ry = b.y - a.y;
    let sx = d.x - c.x;
    let sy = d.y - c.y;
    let denom = rx * sy - ry * sx;
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = ((c.x - a.x) * sy - (c.y - a.y) * sx) / denom;
    let u = ((c.x - a.x) * ry - (c.y - a.y) * rx) / denom;
    if t > 0.03 && t < 0.97 && u > 0.03 && u < 0.97 {
        Some(Point::new(a.x + t * rx, a.y + t * ry))
    } else {
        None
    }
}

/// Match the exact surface color behind crossing point `pt` (container fill if inside a group, else canvas bg).
pub(crate) fn halo_bg_at(pt: Point, scene: &LayoutScene, theme: &Theme) -> Color {
    let mut color = theme.bg;
    let alpha = if theme.is_dark { 0.72 } else { 0.68 };
    for g in &scene.groups {
        if g.rect.contains_point(pt) {
            let pal = theme.resolve_tone(g.tone);
            let shift = ((g.depth as f64) * 0.055).min(0.22);
            let gbg = if theme.is_dark {
                pal.group_bg.lerp(Color::hex(0xFFFFFF), shift * 0.45)
            } else {
                pal.group_bg.lerp(Color::hex(0x0F172A), shift * 0.25)
            };
            color = color.lerp(gbg, alpha);
        }
    }
    color
}

/// 14-point studio starburst polygon for Mermaid mindmap `))Bang((` nodes.
pub(crate) fn bang_polygon(r: Rect) -> Vec<Point> {
    let spikes = 14usize;
    let total = spikes * 2;
    let cx = r.cx();
    let cy = r.cy();
    let rx_out = r.w * 0.5;
    let ry_out = r.h * 0.5;
    let rx_in = rx_out * 0.85;
    let ry_in = ry_out * 0.80;
    let mut pts = Vec::with_capacity(total);
    for i in 0..total {
        let angle = (i as f64) * std::f64::consts::TAU / (total as f64);
        let (rx, ry) = if i % 2 == 0 {
            (rx_out, ry_out)
        } else {
            (rx_in, ry_in)
        };
        pts.push(Point::new(cx + rx * angle.cos(), cy + ry * angle.sin()));
    }
    pts
}

/// Sample a cubic Bezier curve `p0 -> c1 -> c2 -> p3` into `steps + 1` points.
pub(crate) fn sample_cubic_bezier(
    p0: Point,
    c1: Point,
    c2: Point,
    p3: Point,
    steps: usize,
) -> Vec<Point> {
    let steps = steps.max(4);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        let x = u * u * u * p0.x
            + 3.0 * u * u * t * c1.x
            + 3.0 * u * t * t * c2.x
            + t * t * t * p3.x;
        let y = u * u * u * p0.y
            + 3.0 * u * u * t * c1.y
            + 3.0 * u * t * t * c2.y
            + t * t * t * p3.y;
        pts.push(Point::new(x, y));
    }
    pts
}

pub(crate) fn pie_slice_color(theme: &Theme, slice: &LayoutPieSlice) -> Color {
    let base = theme.tone_color(slice.tone);
    match slice.palette_idx / 6 {
        0 => base,
        1 => base.lerp(Color::hex(0xFFFFFF), if theme.is_dark { 0.28 } else { 0.20 }),
        _ => base.lerp(theme.accent, 0.35),
    }
}

pub(crate) fn format_chart_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

fn write_pie(s: &mut String, pie: &LayoutPieChart, theme: &Theme) {
    let _ = writeln!(s, r#"  <g id="pie-chart">"#);
    let c = pie.center;

    // Subtle outer ambient donut ring backdrop
    let _ = writeln!(
        s,
        r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1" filter="url(#card-shadow)"/>"#,
        c.x,
        c.y,
        pie.outer_r + 3.0,
        theme.card_top.to_hex(),
        theme.card_border.to_hex()
    );

    for slice in &pie.slices {
        let col = pie_slice_color(theme, slice);
        let sweep = slice.end_angle - slice.start_angle;
        if sweep >= std::f64::consts::TAU - 1e-3 {
            let mid_r = (pie.outer_r + pie.inner_r) * 0.5;
            let ring_w = pie.outer_r - pie.inner_r;
            let _ = writeln!(
                s,
                r#"    <circle cx="{:.1}" cy="{:.1}" r="{mid_r:.1}" fill="none" stroke="{}" stroke-width="{ring_w:.1}"/>"#,
                c.x,
                c.y,
                col.to_hex()
            );
        } else if sweep > 1e-4 {
            let ox0 = c.x + pie.outer_r * slice.start_angle.cos();
            let oy0 = c.y + pie.outer_r * slice.start_angle.sin();
            let ox1 = c.x + pie.outer_r * slice.end_angle.cos();
            let oy1 = c.y + pie.outer_r * slice.end_angle.sin();
            let ix1 = c.x + pie.inner_r * slice.end_angle.cos();
            let iy1 = c.y + pie.inner_r * slice.end_angle.sin();
            let ix0 = c.x + pie.inner_r * slice.start_angle.cos();
            let iy0 = c.y + pie.inner_r * slice.start_angle.sin();
            let large = if sweep > std::f64::consts::PI { 1 } else { 0 };
            let _ = writeln!(
                s,
                r#"    <path d="M {ox0:.1} {oy0:.1} A {:.1} {:.1} 0 {large} 1 {ox1:.1} {oy1:.1} L {ix1:.1} {iy1:.1} A {:.1} {:.1} 0 {large} 0 {ix0:.1} {iy0:.1} Z" fill="{}" stroke="{}" stroke-width="2" stroke-linejoin="round"/>"#,
                pie.outer_r,
                pie.outer_r,
                pie.inner_r,
                pie.inner_r,
                col.to_hex(),
                theme.bg.to_hex()
            );
        }

        if slice.percent >= 6.0 {
            let ink = if col.luminance() > 155.0 {
                "#0F172A"
            } else {
                "#F8FAFC"
            };
            let _ = writeln!(
                s,
                r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="11" font-weight="700" fill="{ink}">{:.0}%</text>"#,
                slice.label_pos.x,
                slice.label_pos.y + 4.0,
                theme.font_mono,
                slice.percent
            );
        }
    }

    // Center donut hole & total readout
    let _ = writeln!(
        s,
        r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1"/>"#,
        c.x,
        c.y,
        pie.inner_r - 1.0,
        theme.bg.to_hex(),
        theme.divider.to_hex()
    );
    let (top_tag, main_val) = if pie.show_data {
        ("TOTAL", format_chart_num(pie.total))
    } else {
        ("SLICES", format!("{}", pie.slices.len()))
    };
    let _ = writeln!(
        s,
        r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="10" font-weight="700" letter-spacing="1.2" fill="{}">{top_tag}</text>"#,
        c.x,
        c.y - 8.0,
        theme.font_mono,
        theme.text_muted.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="21" font-weight="700" fill="{}">{}</text>"#,
        c.x,
        c.y + 16.0,
        theme.font_sans,
        theme.text_primary.to_hex(),
        xml_esc(&main_val)
    );

    // Right-hand Studio Legend Card
    let lb = pie.legend_box;
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="{}" stroke="{}" stroke-width="1.3" filter="url(#card-shadow)"/>"#,
        lb.x,
        lb.y,
        lb.w,
        lb.h,
        theme.card_top.to_hex(),
        theme.card_border.to_hex()
    );
    for (idx, slice) in pie.slices.iter().enumerate() {
        let lr = slice.legend_rect;
        let col = pie_slice_color(theme, slice);
        if idx > 0 {
            let _ = writeln!(
                s,
                r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="0.8" opacity="0.6"/>"#,
                lr.x,
                lr.y,
                lr.right(),
                lr.y,
                theme.divider.to_hex()
            );
        }
        let _ = writeln!(
            s,
            r#"    <circle cx="{:.1}" cy="{:.1}" r="5.5" fill="{}"/>"#,
            lr.x + 8.0,
            lr.cy(),
            col.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" font-family="{}" font-size="12" font-weight="600" fill="{}">{}</text>"#,
            lr.x + 22.0,
            lr.cy() + 4.2,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&slice.label)
        );
        let pct_str = if pie.show_data {
            format!("{} ({:.1}%)", format_chart_num(slice.value), slice.percent)
        } else {
            format!("{:.1}%", slice.percent)
        };
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="end" font-family="{}" font-size="11" font-weight="600" fill="{}">{}</text>"#,
            lr.right() - 2.0,
            lr.cy() + 4.0,
            theme.font_mono,
            theme.text_secondary.to_hex(),
            xml_esc(&pct_str)
        );
    }

    let _ = writeln!(s, "  </g>");
}

fn write_quadrant(s: &mut String, q: &LayoutQuadrantChart, theme: &Theme) {
    let _ = writeln!(s, r#"  <g id="quadrant-chart">"#);
    let pr = q.plot_rect;
    let mx = pr.cx();
    let my = pr.cy();
    let hw = pr.w * 0.5;
    let hh = pr.h * 0.5;

    let _ = writeln!(
        s,
        r#"    <defs><clipPath id="quad-clip"><rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12"/></clipPath></defs>"#,
        pr.x, pr.y, pr.w, pr.h
    );
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="{}" filter="url(#card-shadow)"/>"#,
        pr.x,
        pr.y,
        pr.w,
        pr.h,
        theme.card_top.to_hex()
    );

    // 4 tinted quadrant backgrounds inside rounded clip
    let tint_t = if theme.is_dark { 0.12 } else { 0.07 };
    let quads = [
        (Rect::new(pr.x, pr.y, hw, hh), Tone::Info, &q.q2, false, true),
        (Rect::new(mx, pr.y, hw, hh), Tone::Success, &q.q1, true, true),
        (Rect::new(pr.x, my, hw, hh), Tone::Muted, &q.q3, false, false),
        (Rect::new(mx, my, hw, hh), Tone::Warning, &q.q4, true, false),
    ];

    let _ = writeln!(s, r#"    <g clip-path="url(#quad-clip)">"#);
    for &(qr, tone, _, _, _) in &quads {
        let bg = theme.card_top.lerp(theme.tone_color(tone), tint_t);
        let _ = writeln!(
            s,
            r#"      <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="{}"/>"#,
            qr.x,
            qr.y,
            qr.w,
            qr.h,
            bg.to_hex()
        );
    }

    // Subtle 25% & 75% dashed sub-gridlines
    for frac in [0.25, 0.75] {
        let gx = pr.x + pr.w * frac;
        let gy = pr.y + pr.h * frac;
        let _ = writeln!(
            s,
            r#"      <line x1="{gx:.1}" y1="{:.1}" x2="{gx:.1}" y2="{:.1}" stroke="{}" stroke-width="0.9" stroke-dasharray="4 4" opacity="0.55"/>"#,
            pr.y,
            pr.bottom(),
            theme.divider.to_hex()
        );
        let _ = writeln!(
            s,
            r#"      <line x1="{:.1}" y1="{gy:.1}" x2="{:.1}" y2="{gy:.1}" stroke="{}" stroke-width="0.9" stroke-dasharray="4 4" opacity="0.55"/>"#,
            pr.x,
            pr.right(),
            theme.divider.to_hex()
        );
    }
    // Crisp 50% center crosshair
    let _ = writeln!(
        s,
        r#"      <line x1="{mx:.1}" y1="{:.1}" x2="{mx:.1}" y2="{:.1}" stroke="{}" stroke-width="1.4"/>"#,
        pr.y,
        pr.bottom(),
        theme.card_border.to_hex()
    );
    let _ = writeln!(
        s,
        r#"      <line x1="{:.1}" y1="{my:.1}" x2="{:.1}" y2="{my:.1}" stroke="{}" stroke-width="1.4"/>"#,
        pr.x,
        pr.right(),
        theme.card_border.to_hex()
    );
    let _ = writeln!(s, "    </g>");

    // Outer frame border
    let _ = writeln!(
        s,
        r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="12" fill="none" stroke="{}" stroke-width="1.4"/>"#,
        pr.x,
        pr.y,
        pr.w,
        pr.h,
        theme.card_border.to_hex()
    );

    // Quadrant corner titles
    for &(_, tone, title, is_right, is_top) in &quads {
        if title.is_empty() {
            continue;
        }
        let tx = if is_right { pr.right() - 14.0 } else { pr.x + 14.0 };
        let ty = if is_top { pr.y + 24.0 } else { pr.bottom() - 14.0 };
        let anchor = if is_right { "end" } else { "start" };
        let pal = theme.resolve_tone(tone);
        let _ = writeln!(
            s,
            r#"    <text x="{tx:.1}" y="{ty:.1}" text-anchor="{anchor}" font-family="{}" font-size="11.5" font-weight="700" fill="{}" opacity="0.9">{}</text>"#,
            theme.font_sans,
            pal.badge_text.to_hex(),
            xml_esc(title)
        );
    }

    // X-axis bottom pole labels + arrow
    let axis_y = pr.bottom() + 26.0;
    if !q.x_low.is_empty() {
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{axis_y:.1}" text-anchor="start" font-family="{}" font-size="11.5" font-weight="600" fill="{}">{}</text>"#,
            pr.x + 4.0,
            theme.font_sans,
            theme.text_secondary.to_hex(),
            xml_esc(&q.x_low)
        );
    }
    if !q.x_high.is_empty() {
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{axis_y:.1}" text-anchor="end" font-family="{}" font-size="11.5" font-weight="600" fill="{}">{}</text>"#,
            pr.right() - 4.0,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&q.x_high)
        );
    }
    let _ = writeln!(
        s,
        r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1.3"/>"#,
        mx - 44.0,
        axis_y - 4.0,
        mx + 44.0,
        axis_y - 4.0,
        theme.text_muted.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <path d="M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1}" stroke="{}" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#,
        mx + 39.0,
        axis_y - 8.0,
        mx + 44.0,
        axis_y - 4.0,
        mx + 39.0,
        axis_y,
        theme.text_muted.to_hex()
    );

    // Y-axis left pole labels + vertical arrow
    let y_lbl_x = pr.x - 14.0;
    if !q.y_high.is_empty() {
        let _ = writeln!(
            s,
            r#"    <text x="{y_lbl_x:.1}" y="{:.1}" text-anchor="end" font-family="{}" font-size="11.5" font-weight="600" fill="{}">{}</text>"#,
            pr.y + 18.0,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&q.y_high)
        );
    }
    if !q.y_low.is_empty() {
        let _ = writeln!(
            s,
            r#"    <text x="{y_lbl_x:.1}" y="{:.1}" text-anchor="end" font-family="{}" font-size="11.5" font-weight="600" fill="{}">{}</text>"#,
            pr.bottom() - 8.0,
            theme.font_sans,
            theme.text_secondary.to_hex(),
            xml_esc(&q.y_low)
        );
    }
    let vy_x = pr.x - 24.0;
    let _ = writeln!(
        s,
        r#"    <line x1="{vy_x:.1}" y1="{:.1}" x2="{vy_x:.1}" y2="{:.1}" stroke="{}" stroke-width="1.3"/>"#,
        my + 42.0,
        my - 42.0,
        theme.text_muted.to_hex()
    );
    let _ = writeln!(
        s,
        r#"    <path d="M {:.1} {:.1} L {vy_x:.1} {:.1} L {:.1} {:.1}" stroke="{}" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>"#,
        vy_x - 4.0,
        my - 37.0,
        my - 42.0,
        vy_x + 4.0,
        my - 37.0,
        theme.text_muted.to_hex()
    );

    // Plotted points + optional leader lines + frosted label pills
    for pt in &q.points {
        let col = pt
            .custom_color
            .as_deref()
            .and_then(Color::parse_css)
            .unwrap_or_else(|| theme.tone_color(pt.tone));
        if pt.leader_needed {
            let _ = writeln!(
                s,
                r#"    <line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{}" stroke-width="1" opacity="0.65"/>"#,
                pt.pos.x,
                pt.pos.y,
                pt.label_rect.cx(),
                pt.label_rect.cy(),
                col.to_hex()
            );
        }
        let _ = writeln!(
            s,
            r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" opacity="0.24"/>"#,
            pt.pos.x,
            pt.pos.y,
            pt.radius + 5.0,
            col.to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}" stroke="{}" stroke-width="1.8"/>"#,
            pt.pos.x,
            pt.pos.y,
            pt.radius,
            col.to_hex(),
            theme.bg.to_hex()
        );
        let lr = pt.label_rect;
        let _ = writeln!(
            s,
            r#"    <rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="6" fill="{}" fill-opacity="0.90" stroke="{}" stroke-width="1"/>"#,
            lr.x,
            lr.y,
            lr.w,
            lr.h,
            theme.edge_label_bg.to_hex(),
            col.lerp(theme.card_border, 0.45).to_hex()
        );
        let _ = writeln!(
            s,
            r#"    <text x="{:.1}" y="{:.1}" text-anchor="middle" font-family="{}" font-size="11" font-weight="600" fill="{}">{}</text>"#,
            lr.cx(),
            lr.cy() + 3.8,
            theme.font_sans,
            theme.text_primary.to_hex(),
            xml_esc(&pt.label)
        );
    }

    let _ = writeln!(s, "  </g>");
}
