//! Pure-Rust zero-dependency anti-aliased HD 2D software rasterizer for `rulen` PNG export.
//! Uses analytical signed-distance-field (SDF) coverage for crisp rounded cards, shadows,
//! Bezier-filleted orthogonal edges, arrowheads, vector icons, and TrueType Latin+CJK text.

use rulen_ast::{
    ArrowKind, EdgeStyle, GanttStatus, LayoutActivation, LayoutEdge, LayoutGanttChart, LayoutGroup,
    LayoutLifeline, LayoutNode, LayoutNote, LayoutPieChart, LayoutQuadrantChart, LayoutScene,
    LayoutSeqBlock, NodeShape, Point, Rect, Tone,
};
use rulen_theme::icons::{resolve_icon, IconOp};
use rulen_theme::{Color, GridPattern, Theme};

use crate::png_codec::encode_rgba_png;
use crate::ttf::{fallback_advance, fallback_stroke_glyph, global_fonts, FontStack, FontStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextAlign {
    Left,
    Center,
    Right,
}

/// Render a laid-out `LayoutScene` into a compressed pure-Rust HD PNG byte buffer.
/// `scale = 2.0` produces Retina-crisp 2× HD output; `1.0` produces native 1× speed.
pub fn render_png(scene: &LayoutScene, theme: &Theme, scale: f64) -> Vec<u8> {
    render_png_with_fonts(scene, theme, scale, global_fonts())
}

/// Render a laid-out `LayoutScene` using an explicit `FontStack` (enables deterministic
/// fontless and Latin-only degradation testing across all operating systems).
pub fn render_png_with_fonts(
    scene: &LayoutScene,
    theme: &Theme,
    scale: f64,
    fonts: &FontStack,
) -> Vec<u8> {
    let scale = scale.clamp(0.5, 4.0) as f32;
    let logical_w = scene.width.max(240.0) as f32;
    let logical_h = scene.height.max(160.0) as f32;
    let pw = ((logical_w * scale).ceil() as u32).clamp(1, 8192);
    let ph = ((logical_h * scale).ceil() as u32).clamp(1, 8192);

    let mut c = Canvas::new(pw, ph, scale, theme.bg, fonts);
    draw_background(&mut c, logical_w, logical_h, theme);
    draw_title_header(&mut c, scene, logical_w, theme);

    for g in &scene.groups {
        draw_group_frame(&mut c, g, theme, scene.sketch);
    }
    for b in &scene.seq_blocks {
        draw_seq_block_frame(&mut c, b, theme);
    }
    for l in &scene.lifelines {
        c.draw_dashed_line(
            l.x as f32,
            l.line_y_start as f32,
            l.x as f32,
            l.line_y_end as f32,
            1.4,
            theme.edge_stroke.with_alpha(180),
            5.0,
            5.0,
        );
    }
    for a in &scene.activations {
        draw_activation(&mut c, a, theme);
    }
    let crossings = crate::svg::find_edge_crossing_halos(&scene.edges);
    for (i, e) in scene.edges.iter().enumerate() {
        if let Some(halos) = crossings.get(&i) {
            for &(pt, ux, uy) in halos {
                let halo_bg = crate::svg::halo_bg_at(pt, scene, theme);
                let len = 6.5;
                c.draw_line(
                    (pt.x - ux * len) as f32,
                    (pt.y - uy * len) as f32,
                    (pt.x + ux * len) as f32,
                    (pt.y + uy * len) as f32,
                    5.5,
                    halo_bg,
                );
            }
        }
        draw_edge(&mut c, e, theme, scene.sketch);
    }
    for g in &scene.groups {
        draw_group_header(&mut c, g, theme);
    }
    for n in &scene.nodes {
        draw_node(&mut c, n, theme, scene.sketch);
    }
    for l in &scene.lifelines {
        draw_participant_box(&mut c, l, l.top_rect, false, theme);
        draw_participant_box(&mut c, l, l.bottom_rect, true, theme);
    }
    for b in &scene.seq_blocks {
        draw_seq_block_labels(&mut c, b, theme);
    }
    for d in &scene.dividers {
        draw_seq_divider(&mut c, d, theme);
    }
    for note in &scene.notes {
        draw_seq_note(&mut c, note, theme);
    }
    for e in &scene.edges {
        if let Some(lr) = e.label_rect {
            draw_edge_label(&mut c, e, lr, theme);
        }
    }
    if !scene.timeline_cols.is_empty() {
        draw_timeline(&mut c, scene, theme);
    }
    if let Some(ref gantt) = scene.gantt {
        draw_gantt(&mut c, gantt, theme);
    }
    if let Some(ref pie) = scene.pie {
        draw_pie(&mut c, pie, theme);
    }
    if let Some(ref quad) = scene.quadrant {
        draw_quadrant(&mut c, quad, theme);
    }
    if !scene.legend_items.is_empty() {
        draw_legend_bar(&mut c, scene, logical_w, logical_h, theme);
    }

    encode_rgba_png(pw, ph, &c.buf)
}

struct Canvas<'a> {
    w: u32,
    h: u32,
    scale: f32,
    buf: Vec<u8>,
    fonts: &'a FontStack,
}

impl<'a> Canvas<'a> {
    fn new(w: u32, h: u32, scale: f32, bg: Color, fonts: &'a FontStack) -> Self {
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        for px in buf.as_chunks_mut::<4>().0 {
            px[0] = bg.r;
            px[1] = bg.g;
            px[2] = bg.b;
            px[3] = 255;
        }
        Self {
            w,
            h,
            scale,
            buf,
            fonts,
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, color: Color, cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let a = (color.a as f32 / 255.0) * cov.clamp(0.0, 1.0);
        if a <= 0.002 {
            return;
        }
        let idx = ((y as usize) * (self.w as usize) + (x as usize)) * 4;
        if a >= 0.996 {
            self.buf[idx] = color.r;
            self.buf[idx + 1] = color.g;
            self.buf[idx + 2] = color.b;
            self.buf[idx + 3] = 255;
            return;
        }
        let inv = 1.0 - a;
        self.buf[idx] = (color.r as f32 * a + self.buf[idx] as f32 * inv + 0.5) as u8;
        self.buf[idx + 1] = (color.g as f32 * a + self.buf[idx + 1] as f32 * inv + 0.5) as u8;
        self.buf[idx + 2] = (color.b as f32 * a + self.buf[idx + 2] as f32 * inv + 0.5) as u8;
        self.buf[idx + 3] = 255;
    }

    /// Soft analytical SDF drop shadow beneath a rounded rectangle (skips card-occluded interior!).
    fn draw_rrect_shadow(&mut self, r: Rect, rad: f32, color: Color, blur: f32, dy: f32) {
        let s = self.scale;
        let cx = (r.cx() as f32) * s;
        let cy = (r.cy() as f32 + dy) * s;
        let hw = (r.w as f32 * 0.5) * s;
        let hh = (r.h as f32 * 0.5) * s;
        let rr = (rad * s).min(hw).min(hh);
        let sigma = (blur * s).max(1.0);
        let pad = (sigma * 2.3).ceil() as i32;

        let x0 = ((cx - hw).floor() as i32 - pad).max(0);
        let y0 = ((cy - hh).floor() as i32 - pad).max(0);
        let x1 = ((cx + hw).ceil() as i32 + pad).min(self.w as i32 - 1);
        let y1 = ((cy + hh).ceil() as i32 + pad).min(self.h as i32 - 1);

        // Card-occluded inner rect (will be completely overwritten by opaque card right after)
        let card_x0 = ((r.x as f32) * s + rr + 2.0).ceil() as i32;
        let card_x1 = ((r.right() as f32) * s - rr - 2.0).floor() as i32;
        let card_y0 = ((r.y as f32) * s + rr + 2.0).ceil() as i32;
        let card_y1 = ((r.bottom() as f32) * s - rr - 2.0).floor() as i32;

        let inv_2sig2 = 0.5 / (sigma * sigma);
        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            let qy = ((fy - cy).abs() - (hh - rr)).max(0.0);
            let skip_inner = py >= card_y0 && py <= card_y1 && card_x0 < card_x1;
            let mut px = x0;
            while px <= x1 {
                if skip_inner && px == card_x0 {
                    px = card_x1;
                    continue;
                }
                let qx = ((px as f32 + 0.5 - cx).abs() - (hw - rr)).max(0.0);
                let d = if qx == 0.0 && qy == 0.0 {
                    -1.0
                } else {
                    (qx * qx + qy * qy).sqrt() - rr
                };
                if d <= 0.0 {
                    self.blend_px(px, py, color, 0.85);
                } else {
                    let falloff = (-d * d * inv_2sig2).exp() * 0.85;
                    if falloff > 0.008 {
                        self.blend_px(px, py, color, falloff);
                    }
                }
                px += 1;
            }
        }
    }

    /// Anti-aliased rounded rectangle with vertical linear gradient fill, optional stroke,
    /// and zero-sqrt scanline fast path for flat interior spans.
    #[allow(clippy::too_many_arguments)]
    fn draw_rrect_grad(
        &mut self,
        r: Rect,
        rad: f32,
        top: Color,
        bot: Color,
        stroke: Option<(Color, f32)>,
        clip: Option<Rect>,
    ) {
        let s = self.scale;
        let cx = (r.cx() as f32) * s;
        let cy = (r.cy() as f32) * s;
        let hw = (r.w as f32 * 0.5) * s;
        let hh = (r.h as f32 * 0.5) * s;
        let rr = (rad * s).min(hw).min(hh);
        let sw = stroke.map(|(_, w)| w * s).unwrap_or(0.0);
        let half_sw = sw * 0.5;
        let pad = (half_sw + 2.0).ceil() as i32;

        let mut x0 = ((cx - hw).floor() as i32 - pad).max(0);
        let mut y0 = ((cy - hh).floor() as i32 - pad).max(0);
        let mut x1 = ((cx + hw).ceil() as i32 + pad).min(self.w as i32 - 1);
        let mut y1 = ((cy + hh).ceil() as i32 + pad).min(self.h as i32 - 1);

        if let Some(cl) = clip {
            x0 = x0.max((cl.x as f32 * s).floor() as i32);
            y0 = y0.max((cl.y as f32 * s).floor() as i32);
            x1 = x1.min((cl.right() as f32 * s).ceil() as i32);
            y1 = y1.min((cl.bottom() as f32 * s).ceil() as i32);
        }

        let top_px = (r.y as f32) * s;
        let inv_h = 1.0 / ((r.h as f32 * s).max(1.0));
        let inset = half_sw + 1.5;
        let inner_y0 = ((cy - hh + rr.max(inset)).ceil() as i32).max(y0);
        let inner_y1 = ((cy + hh - rr.max(inset)).floor() as i32).min(y1);
        let inner_x0 = ((cx - hw + rr.max(inset)).ceil() as i32).max(x0);
        let inner_x1 = ((cx + hw - rr.max(inset)).floor() as i32).min(x1);
        let has_fast_inner = inner_x0 < inner_x1 && inner_y0 <= inner_y1;

        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            let t = ((fy - top_px) * inv_h).clamp(0.0, 1.0);
            let fill_c = if top == bot {
                top
            } else {
                top.lerp(bot, t as f64)
            };
            let dy = (fy - cy).abs() - (hh - rr);

            if has_fast_inner && py >= inner_y0 && py <= inner_y1 {
                // Left edge strip (exact SDF)
                for px in x0..inner_x0 {
                    let dx = (px as f32 + 0.5 - cx).abs() - (hw - rr);
                    let sdf = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - rr;
                    if fill_c.a > 0 {
                        let cov = (0.5 - sdf).clamp(0.0, 1.0);
                        if cov > 0.002 {
                            self.blend_px(px, py, fill_c, cov);
                        }
                    }
                    if let Some((sc, _)) = stroke {
                        let cov = (half_sw + 0.5 - sdf.abs()).clamp(0.0, 1.0);
                        if cov > 0.002 {
                            self.blend_px(px, py, sc, cov);
                        }
                    }
                }
                // Fast interior horizontal span (ZERO sqrt, ZERO stroke check!)
                if fill_c.a == 255 {
                    let row_base = (py as usize) * (self.w as usize) * 4;
                    let start = row_base + (inner_x0 as usize) * 4;
                    let end = row_base + (inner_x1 as usize) * 4;
                    for px in self.buf[start..end].as_chunks_mut::<4>().0 {
                        px[0] = fill_c.r;
                        px[1] = fill_c.g;
                        px[2] = fill_c.b;
                        px[3] = 255;
                    }
                } else if fill_c.a > 0 {
                    let a = fill_c.a as f32 / 255.0;
                    let inv = 1.0 - a;
                    let fr = fill_c.r as f32 * a + 0.5;
                    let fg = fill_c.g as f32 * a + 0.5;
                    let fb = fill_c.b as f32 * a + 0.5;
                    let row_base = (py as usize) * (self.w as usize) * 4;
                    let start = row_base + (inner_x0 as usize) * 4;
                    let end = row_base + (inner_x1 as usize) * 4;
                    for px in self.buf[start..end].as_chunks_mut::<4>().0 {
                        px[0] = (fr + px[0] as f32 * inv) as u8;
                        px[1] = (fg + px[1] as f32 * inv) as u8;
                        px[2] = (fb + px[2] as f32 * inv) as u8;
                    }
                }
                // Right edge strip (exact SDF)
                for px in inner_x1..=x1 {
                    let dx = (px as f32 + 0.5 - cx).abs() - (hw - rr);
                    let sdf = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - rr;
                    if fill_c.a > 0 {
                        let cov = (0.5 - sdf).clamp(0.0, 1.0);
                        if cov > 0.002 {
                            self.blend_px(px, py, fill_c, cov);
                        }
                    }
                    if let Some((sc, _)) = stroke {
                        let cov = (half_sw + 0.5 - sdf.abs()).clamp(0.0, 1.0);
                        if cov > 0.002 {
                            self.blend_px(px, py, sc, cov);
                        }
                    }
                }
            } else {
                for px in x0..=x1 {
                    let dx = (px as f32 + 0.5 - cx).abs() - (hw - rr);
                    let out_d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                    let in_d = dx.max(dy).min(0.0);
                    let sdf = out_d + in_d - rr;

                    if fill_c.a > 0 {
                        let fill_cov = (0.5 - sdf).clamp(0.0, 1.0);
                        if fill_cov > 0.002 {
                            self.blend_px(px, py, fill_c, fill_cov);
                        }
                    }
                    if let Some((sc, _)) = stroke {
                        let stroke_cov = (half_sw + 0.5 - sdf.abs()).clamp(0.0, 1.0);
                        if stroke_cov > 0.002 {
                            self.blend_px(px, py, sc, stroke_cov);
                        }
                    }
                }
            }
        }
    }

    fn draw_rrect_fill(&mut self, r: Rect, rad: f32, color: Color) {
        self.draw_rrect_grad(r, rad, color, color, None, None);
    }

    fn draw_rrect_dashed_stroke(
        &mut self,
        r: Rect,
        rad: f32,
        color: Color,
        width: f32,
        dash: f32,
        gap: f32,
    ) {
        // Approximate rounded rect perimeter with clean polyline + draw dashed polyline
        let pts = sample_rrect_outline(r, rad as f64);
        self.draw_dashed_polyline(&pts, width, color, dash, gap);
    }

    fn draw_circle(&mut self, cx: f32, cy: f32, rad: f32, fill: Option<Color>, stroke: Option<(Color, f32)>) {
        let s = self.scale;
        let scx = cx * s;
        let scy = cy * s;
        let sr = rad * s;
        let sw = stroke.map(|(_, w)| w * s).unwrap_or(0.0);
        let pad = (sw * 0.5 + 2.0).ceil() as i32;

        let x0 = ((scx - sr).floor() as i32 - pad).max(0);
        let y0 = ((scy - sr).floor() as i32 - pad).max(0);
        let x1 = ((scx + sr).ceil() as i32 + pad).min(self.w as i32 - 1);
        let y1 = ((scy + sr).ceil() as i32 + pad).min(self.h as i32 - 1);

        for py in y0..=y1 {
            let dy = py as f32 + 0.5 - scy;
            for px in x0..=x1 {
                let dx = px as f32 + 0.5 - scx;
                let sdf = (dx * dx + dy * dy).sqrt() - sr;
                if let Some(fc) = fill {
                    let cov = (0.5 - sdf).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_px(px, py, fc, cov);
                    }
                }
                if let Some((sc, _)) = stroke {
                    let cov = (sw * 0.5 + 0.5 - sdf.abs()).clamp(0.0, 1.0);
                    if cov > 0.002 {
                        self.blend_px(px, py, sc, cov);
                    }
                }
            }
        }
    }

    fn draw_ellipse(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        fill: Option<Color>,
        stroke: Option<(Color, f32)>,
    ) {
        let mut pts = Vec::with_capacity(48);
        for i in 0..48 {
            let a = (i as f64) * std::f64::consts::TAU / 48.0;
            pts.push(Point::new(
                cx as f64 + (rx as f64) * a.cos(),
                cy as f64 + (ry as f64) * a.sin(),
            ));
        }
        if let Some(fc) = fill {
            self.fill_polygon(&pts, fc, fc);
        }
        if let Some((sc, sw)) = stroke {
            pts.push(pts[0]);
            self.draw_polyline(&pts, sw, sc);
        }
    }

    /// Anti-aliased capsule line segment with zero-sqrt fast paths for horizontal & vertical segments.
    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
        let s = self.scale;
        let ax = x0 * s;
        let ay = y0 * s;
        let bx = x1 * s;
        let by = y1 * s;
        let hr = (width * s * 0.5).max(0.45);
        let pad = (hr + 1.5).ceil() as i32;

        let min_x = (ax.min(bx).floor() as i32 - pad).max(0);
        let min_y = (ay.min(by).floor() as i32 - pad).max(0);
        let max_x = (ax.max(bx).ceil() as i32 + pad).min(self.w as i32 - 1);
        let max_y = (ay.max(by).ceil() as i32 + pad).min(self.h as i32 - 1);

        let vx = bx - ax;
        let vy = by - ay;
        let len2 = vx * vx + vy * vy;

        // Zero-sqrt fast path for pure horizontal segments (orthogonal wires & blueprint grid!)
        if vy.abs() < 0.01 && vx.abs() > 2.0 {
            let x_lo = ax.min(bx);
            let x_hi = ax.max(bx);
            let cy = 0.5 * (ay + by);
            for py in min_y..=max_y {
                let dy = (py as f32 + 0.5 - cy).abs();
                let cov_y = (hr + 0.5 - dy).clamp(0.0, 1.0);
                if cov_y <= 0.002 {
                    continue;
                }
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let cov = if fx >= x_lo && fx <= x_hi {
                        cov_y
                    } else {
                        let dx = if fx < x_lo { x_lo - fx } else { fx - x_hi };
                        (hr + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
                    };
                    if cov > 0.002 {
                        self.blend_px(px, py, color, cov);
                    }
                }
            }
            return;
        }
        // Zero-sqrt fast path for pure vertical segments
        if vx.abs() < 0.01 && vy.abs() > 2.0 {
            let y_lo = ay.min(by);
            let y_hi = ay.max(by);
            let cx = 0.5 * (ax + bx);
            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                let inside_y = fy >= y_lo && fy <= y_hi;
                for px in min_x..=max_x {
                    let dx = (px as f32 + 0.5 - cx).abs();
                    let cov = if inside_y {
                        (hr + 0.5 - dx).clamp(0.0, 1.0)
                    } else {
                        let dy = if fy < y_lo { y_lo - fy } else { fy - y_hi };
                        (hr + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
                    };
                    if cov > 0.002 {
                        self.blend_px(px, py, color, cov);
                    }
                }
            }
            return;
        }

        for py in min_y..=max_y {
            let fy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let t = if len2 < 1e-6 {
                    0.0
                } else {
                    (((fx - ax) * vx + (fy - ay) * vy) / len2).clamp(0.0, 1.0)
                };
                let cx = ax + vx * t;
                let cy = ay + vy * t;
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() - hr;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_px(px, py, color, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_dashed_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        width: f32,
        color: Color,
        dash: f32,
        gap: f32,
    ) {
        self.draw_dashed_polyline(
            &[Point::new(x0 as f64, y0 as f64), Point::new(x1 as f64, y1 as f64)],
            width,
            color,
            dash,
            gap,
        );
    }

    fn draw_polyline(&mut self, pts: &[Point], width: f32, color: Color) {
        for i in 0..pts.len().saturating_sub(1) {
            self.draw_line(
                pts[i].x as f32,
                pts[i].y as f32,
                pts[i + 1].x as f32,
                pts[i + 1].y as f32,
                width,
                color,
            );
        }
    }

    fn draw_dashed_polyline(
        &mut self,
        pts: &[Point],
        width: f32,
        color: Color,
        dash: f32,
        gap: f32,
    ) {
        let period = (dash + gap).max(1.0);
        let mut phase = 0.0_f32;
        for i in 0..pts.len().saturating_sub(1) {
            let a = pts[i];
            let b = pts[i + 1];
            let dx = (b.x - a.x) as f32;
            let dy = (b.y - a.y) as f32;
            let seg_len = (dx * dx + dy * dy).sqrt();
            if seg_len < 0.1 {
                continue;
            }
            let ux = dx / seg_len;
            let uy = dy / seg_len;
            let mut pos = 0.0_f32;
            while pos < seg_len {
                let in_cycle = phase % period;
                if in_cycle < dash {
                    let rem_dash = dash - in_cycle;
                    let step = rem_dash.min(seg_len - pos);
                    self.draw_line(
                        a.x as f32 + ux * pos,
                        a.y as f32 + uy * pos,
                        a.x as f32 + ux * (pos + step),
                        a.y as f32 + uy * (pos + step),
                        width,
                        color,
                    );
                    pos += step;
                    phase += step;
                } else {
                    let rem_gap = period - in_cycle;
                    let step = rem_gap.min(seg_len - pos);
                    pos += step;
                    phase += step;
                }
            }
        }
    }

    /// Anti-aliased polygon fill using 4× analytical scanline coverage (vertical gradient supported).
    fn fill_polygon(&mut self, pts: &[Point], top: Color, bot: Color) {
        if pts.len() < 3 {
            return;
        }
        let s = self.scale;
        let scaled: Vec<(f32, f32)> = pts.iter().map(|p| (p.x as f32 * s, p.y as f32 * s)).collect();
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &(x, y) in &scaled {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        let ix0 = (min_x.floor() as i32 - 1).max(0);
        let iy0 = (min_y.floor() as i32 - 1).max(0);
        let ix1 = (max_x.ceil() as i32 + 1).min(self.w as i32 - 1);
        let iy1 = (max_y.ceil() as i32 + 1).min(self.h as i32 - 1);
        if ix0 > ix1 || iy0 > iy1 {
            return;
        }
        let row_w = (ix1 - ix0 + 1) as usize;
        let mut row_cov = vec![0.0_f32; row_w + 1];
        let inv_h = 1.0 / (max_y - min_y).max(1.0);
        const SUB_Y: usize = 4;

        for py in iy0..=iy1 {
            row_cov.fill(0.0);
            for sy in 0..SUB_Y {
                let y = py as f32 + (sy as f32 + 0.5) / SUB_Y as f32;
                let n = scaled.len();
                for i in 0..n {
                    let (x0, y0) = scaled[i];
                    let (x1, y1) = scaled[(i + 1) % n];
                    if (y0 <= y && y1 <= y) || (y0 > y && y1 > y) {
                        continue;
                    }
                    let dir = if y1 > y0 { 1.0_f32 } else { -1.0_f32 };
                    let t = (y - y0) / (y1 - y0);
                    let x_hit = x0 + (x1 - x0) * t - (ix0 as f32);
                    let xi = x_hit.floor() as i32;
                    let frac = x_hit - xi as f32;
                    let w = dir / SUB_Y as f32;
                    if xi < 0 {
                        row_cov[0] += w;
                    } else if (xi as usize) < row_w {
                        row_cov[xi as usize] += w * (1.0 - frac);
                        row_cov[xi as usize + 1] += w * frac;
                    }
                }
            }
            let grad_t = (((py as f32 + 0.5) - min_y) * inv_h).clamp(0.0, 1.0);
            let col = top.lerp(bot, grad_t as f64);
            let mut acc = 0.0_f32;
            for (dx, &rc) in row_cov.iter().take(row_w).enumerate() {
                acc += rc;
                let cov = acc.abs().min(1.0);
                if cov > 0.002 {
                    self.blend_px(ix0 + dx as i32, py, col, cov);
                }
            }
        }
    }

    /// Draw anti-aliased text using system TrueType outlines (with Latin + CJK) or fallback strokes.
    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        text: &str,
        x: f32,
        baseline_y: f32,
        size: f32,
        style: FontStyle,
        align: TextAlign,
        color: Color,
    ) {
        if text.is_empty() {
            return;
        }
        let fonts = self.fonts;
        let px_size = size * self.scale;
        let is_mono = style == FontStyle::Mono;

        if fonts.has_system_fonts() {
            let total_w = fonts.measure_width(text, px_size, style);
            let mut pen_x = match align {
                TextAlign::Left => x * self.scale,
                TextAlign::Center => x * self.scale - total_w * 0.5,
                TextAlign::Right => x * self.scale - total_w,
            };
            let base_y = (baseline_y * self.scale).round() as i32;
            let mut prev_ch: Option<char> = None;

            for ch in text.chars() {
                if let Some(pch) = prev_ch {
                    pen_x += fonts.kern_offset(pch, ch, px_size, style);
                }
                if let Some(glyph) = fonts.rasterize(ch, px_size, style) {
                    let gx0 = pen_x.round() as i32 + glyph.offset_x;
                    let gy0 = base_y + glyph.offset_y;
                    for gy in 0..glyph.height {
                        let py = gy0 + gy as i32;
                        if py < 0 || py >= self.h as i32 {
                            continue;
                        }
                        let row = gy * glyph.width;
                        for gx in 0..glyph.width {
                            let a = glyph.alpha[row + gx];
                            if a > 2 {
                                self.blend_px(gx0 + gx as i32, py, color, a as f32 / 255.0);
                            }
                        }
                    }
                    pen_x += glyph.advance;
                } else {
                    // Graceful degradation when a glyph (e.g. CJK or emoji on Latin-only Linux/Windows)
                    // is absent from system TTFs: preserve exact advance matching `measure_width`
                    // and draw fallback strokes if available.
                    let adv = fallback_advance(ch, px_size, is_mono);
                    let strokes = fallback_stroke_glyph(ch);
                    if !strokes.is_empty() {
                        let cw = adv / self.scale;
                        let ch_h = size * 0.72;
                        let top_y = baseline_y - ch_h;
                        let sw = (size * if style == FontStyle::Bold { 0.11 } else { 0.085 }).max(1.0);
                        let lx = pen_x / self.scale;
                        for &(x0, y0, x1, y1) in strokes {
                            self.draw_line(
                                lx + x0 * (cw * 0.82),
                                top_y + y0 * ch_h,
                                lx + x1 * (cw * 0.82),
                                top_y + y1 * ch_h,
                                sw,
                                color,
                            );
                        }
                    }
                    pen_x += adv;
                }
                prev_ch = Some(ch);
            }
        } else {
            // Fontless container fallback: clean built-in geometric vector stroke font
            let ch_h = size * 0.72;
            let total_w = fonts.measure_width(text, size, style);
            let mut pen_x = match align {
                TextAlign::Left => x,
                TextAlign::Center => x - total_w * 0.5,
                TextAlign::Right => x - total_w,
            };
            let top_y = baseline_y - ch_h;
            let sw = (size * if style == FontStyle::Bold { 0.11 } else { 0.085 }).max(1.0);
            for ch in text.chars() {
                let cw = fallback_advance(ch, size, is_mono);
                for &(x0, y0, x1, y1) in fallback_stroke_glyph(ch) {
                    self.draw_line(
                        pen_x + x0 * (cw * 0.82),
                        top_y + y0 * ch_h,
                        pen_x + x1 * (cw * 0.82),
                        top_y + y1 * ch_h,
                        sw,
                        color,
                    );
                }
                pen_x += cw;
            }
        }
    }
}

fn draw_dot_grid_fast(c: &mut Canvas, w: f32, h: f32, step: f32, color: Color) {
    let s = c.scale;
    let r = (1.0 * s).max(1.0);
    let ri = r.ceil() as i32;
    let mut y = step * 0.5;
    while y < h {
        let cy = (y * s).round() as i32;
        let mut x = step * 0.5;
        while x < w {
            let cx = (x * s).round() as i32;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let d2 = (dx * dx + dy * dy) as f32;
                    if d2 <= r * r {
                        let cov = (1.0 - d2 / (r * r + 0.5)).clamp(0.25, 1.0);
                        c.blend_px(cx + dx, cy + dy, color, cov);
                    }
                }
            }
            x += step;
        }
        y += step;
    }
}

fn draw_background(c: &mut Canvas, w: f32, h: f32, theme: &Theme) {
    match theme.grid_pattern {
        GridPattern::Dots => {
            draw_dot_grid_fast(c, w, h, 22.0, theme.grid_color);
        }
        GridPattern::BlueprintLines => {
            let minor = 20.0;
            let major_col = theme.grid_color.with_alpha(52);
            let mut x = 0.0;
            let mut ix = 0;
            while x < w {
                let col = if ix % 4 == 0 { major_col } else { theme.grid_color };
                c.draw_line(x, 0.0, x, h, if ix % 4 == 0 { 0.9 } else { 0.5 }, col);
                x += minor;
                ix += 1;
            }
            let mut y = 0.0;
            let mut iy = 0;
            while y < h {
                let col = if iy % 4 == 0 { major_col } else { theme.grid_color };
                c.draw_line(0.0, y, w, y, if iy % 4 == 0 { 0.9 } else { 0.5 }, col);
                y += minor;
                iy += 1;
            }
            c.draw_rrect_dashed_stroke(
                Rect::new(10.0, 10.0, (w - 20.0) as f64, (h - 20.0) as f64),
                3.0,
                theme.card_border.with_alpha(95),
                1.0,
                6.0,
                4.0,
            );
            let tick = theme.accent.with_alpha(150);
            for &(cx, cy, dx, dy) in &[
                (18.0_f32, 18.0_f32, 12.0_f32, 12.0_f32),
                (w - 18.0, 18.0, -12.0, 12.0),
                (18.0, h - 18.0, 12.0, -12.0),
                (w - 18.0, h - 18.0, -12.0, -12.0),
            ] {
                c.draw_line(cx, cy, cx + dx, cy, 1.3, tick);
                c.draw_line(cx, cy, cx, cy + dy, 1.3, tick);
            }
        }
        GridPattern::SubtlePaper => {
            draw_dot_grid_fast(c, w, h, 28.0, theme.grid_color);
        }
    }
}

fn draw_legend_bar(c: &mut Canvas, scene: &LayoutScene, w: f32, h: f32, theme: &Theme) {
    let items = &scene.legend_items;
    if items.is_empty() {
        return;
    }
    let item_widths: Vec<f64> = items
        .iter()
        .map(|it| (it.label.chars().count() as f64 * 6.5) + 42.0)
        .collect();
    let total_w: f64 = item_widths.iter().sum::<f64>() + 24.0;
    let bar_w = total_w.min((w as f64) - 48.0);
    let bar_h = 30.0;
    let bx = ((w as f64) - bar_w) * 0.5;
    let by = (h as f64) - bar_h - 14.0;

    c.draw_rrect_grad(
        Rect::new(bx, by, bar_w, bar_h),
        15.0,
        theme.card_top.with_alpha(236),
        theme.card_top.with_alpha(236),
        Some((theme.card_border, 1.0)),
        None,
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
            match st {
                EdgeStyle::Dashed => c.draw_dashed_line(cx as f32, cy as f32, (cx + 18.0) as f32, cy as f32, sw, col, 5.0, 3.0),
                EdgeStyle::Dotted => c.draw_dashed_line(cx as f32, cy as f32, (cx + 18.0) as f32, cy as f32, sw, col, 2.0, 3.0),
                _ => c.draw_line(cx as f32, cy as f32, (cx + 18.0) as f32, cy as f32, sw, col),
            }
        } else {
            let col = theme.tone_color(it.tone);
            c.draw_circle((cx + 9.0) as f32, cy as f32, 4.5, Some(col), None);
        }
        c.draw_text(
            &it.label,
            (cx + 24.0) as f32,
            (cy + 3.6) as f32,
            10.5,
            FontStyle::Regular,
            TextAlign::Left,
            theme.text_secondary,
        );
        cx += iw;
    }
}

fn draw_title_header(c: &mut Canvas, scene: &LayoutScene, w: f32, theme: &Theme) {
    let Some(ref title) = scene.title else {
        return;
    };
    let bar_h = if scene.subtitle.is_some() { 38.0 } else { 22.0 };
    c.draw_rrect_fill(Rect::new(34.0, 24.0, 4.0, bar_h), 2.0, theme.primary);
    c.draw_text(
        title,
        48.0,
        42.0,
        19.0,
        FontStyle::Bold,
        TextAlign::Left,
        theme.text_primary,
    );
    if let Some(ref sub) = scene.subtitle {
        c.draw_text(
            sub,
            48.0,
            61.0,
            12.0,
            FontStyle::Regular,
            TextAlign::Left,
            theme.text_secondary,
        );
    }
    let div_y = if scene.subtitle.is_some() { 76.0 } else { 58.0 };
    c.draw_line(
        34.0,
        div_y,
        w - 34.0,
        div_y,
        1.0,
        theme.divider.with_alpha(150),
    );
}

fn draw_group_frame(c: &mut Canvas, g: &LayoutGroup, theme: &Theme, sketch: bool) {
    let pal = theme.resolve_tone(g.tone);
    let shift = ((g.depth as f64) * 0.055).min(0.22);
    let bg = if theme.is_dark {
        pal.group_bg.lerp(Color::hex(0xFFFFFF), shift * 0.45)
    } else {
        pal.group_bg.lerp(Color::hex(0x0F172A), shift * 0.25)
    }
    .with_alpha(if theme.is_dark { 184 } else { 174 });
    let rad = (theme.group_radius - (g.depth as f64) * 2.0).max(8.0) as f32;

    if sketch {
        c.draw_rrect_fill(g.rect, rad, bg);
        let strokes = crate::sketch::sketch_rrect_strokes(g.rect, rad as f64, 1.15);
        for (idx, pts) in strokes.iter().enumerate() {
            let col = pal.group_border.with_alpha(if idx == 0 { 235 } else { 110 });
            if g.dashed || g.depth > 0 {
                c.draw_dashed_polyline(pts, 1.4, col, 6.0, 4.0);
            } else {
                c.draw_polyline(pts, 1.4, col);
            }
        }
    } else if g.dashed || g.depth > 0 {
        c.draw_rrect_fill(g.rect, rad, bg);
        c.draw_rrect_dashed_stroke(g.rect, rad, pal.group_border, 1.3, 6.0, 4.0);
    } else {
        c.draw_rrect_grad(g.rect, rad, bg, bg, Some((pal.group_border, 1.3)), None);
    }
}

fn draw_group_header(c: &mut Canvas, g: &LayoutGroup, theme: &Theme) {
    let pal = theme.resolve_tone(g.tone);
    let shift = ((g.depth as f64) * 0.055).min(0.22);
    let bg = if theme.is_dark {
        pal.group_bg.lerp(Color::hex(0xFFFFFF), shift * 0.45)
    } else {
        pal.group_bg.lerp(Color::hex(0x0F172A), shift * 0.25)
    }
    .with_alpha(242);

    // Opaque frosted pill behind container title so wires pass cleanly behind it!
    let pill_w = g.header_rect.w.min(g.rect.w - 28.0);
    let pill_h = if g.subtitle.is_some() { 34.0 } else { 24.0 };
    c.draw_rrect_fill(Rect::new(g.rect.x + 10.0, g.rect.y + 8.0, pill_w, pill_h), 7.0, bg);

    let hx = g.rect.x as f32 + 15.0;
    let hy = g.rect.y as f32 + 11.0;
    let mut tx = hx;
    if let Some(ref ic) = g.icon
        && let Some(ops) = resolve_icon(ic)
    {
        draw_icon(c, ops, tx, hy + 1.0, 16.0, pal.accent, 1.75);
        tx += 22.0;
    }
    c.draw_text(
        &g.label,
        tx,
        hy + 13.5,
        12.5,
        FontStyle::Bold,
        TextAlign::Left,
        theme.text_primary,
    );
    if let Some(ref sub) = g.subtitle {
        c.draw_text(
            sub,
            tx,
            hy + 28.0,
            10.5,
            FontStyle::Regular,
            TextAlign::Left,
            theme.text_muted,
        );
    }
    if let Some(ref badge) = g.badge {
        let bw = (badge.chars().count() as f64 * 6.5 + 16.0).max(40.0);
        let bx = g.rect.right() - bw - 14.0;
        let by = g.rect.y + 10.0;
        c.draw_rrect_fill(Rect::new(bx, by, bw, 19.0), 9.5, pal.badge_bg);
        c.draw_text(
            badge,
            (bx + bw * 0.5) as f32,
            (by + 13.0) as f32,
            9.5,
            FontStyle::Mono,
            TextAlign::Center,
            pal.badge_text,
        );
    }
}

fn draw_node(c: &mut Canvas, n: &LayoutNode, theme: &Theme, sketch: bool) {
    let pal = theme.resolve_tone(n.tone);
    let stroke = n
        .custom_stroke
        .as_deref()
        .and_then(Color::parse_css)
        .unwrap_or(pal.border);
    let has_custom_fill = n.custom_fill.as_deref().and_then(Color::parse_css).is_some();
    let (fill_top, fill_bot) = if let Some(col) = n.custom_fill.as_deref().and_then(Color::parse_css) {
        (col, col)
    } else {
        (pal.fill_top, pal.fill_bottom)
    };
    let sw = n.custom_stroke_width.unwrap_or(1.45) as f32;
    let r = n.rect;

    match n.shape {
        NodeShape::Initial => {
            c.draw_circle(
                r.cx() as f32,
                r.cy() as f32,
                (r.w * 0.45) as f32,
                Some(theme.primary),
                Some((theme.text_primary, 2.0)),
            );
            return;
        }
        NodeShape::Final => {
            let rad = (r.w * 0.46) as f32;
            c.draw_circle(
                r.cx() as f32,
                r.cy() as f32,
                rad,
                Some(theme.card_top),
                Some((theme.primary, 2.2)),
            );
            c.draw_circle(r.cx() as f32, r.cy() as f32, rad * 0.52, Some(theme.primary), None);
            return;
        }
        NodeShape::Table => {
            draw_table_node(c, n, theme);
            return;
        }
        NodeShape::Diamond => {
            let pts = [
                Point::new(r.cx(), r.y),
                Point::new(r.right(), r.cy()),
                Point::new(r.cx(), r.bottom()),
                Point::new(r.x, r.cy()),
            ];
            let sh_pts: Vec<Point> = pts.iter().map(|p| Point::new(p.x, p.y + 4.0)).collect();
            c.fill_polygon(&sh_pts, theme.card_shadow.with_alpha(theme.card_shadow.a / 2), theme.card_shadow.with_alpha(theme.card_shadow.a / 2));
            c.fill_polygon(&pts, fill_top, fill_bot);
            if sketch {
                for (idx, sp) in crate::sketch::sketch_polygon_strokes(&pts, 1.1).iter().enumerate() {
                    c.draw_polyline(sp, if idx == 0 { 1.6 } else { 1.2 }, stroke.with_alpha(if idx == 0 { 242 } else { 120 }));
                }
            } else {
                let closed = [pts[0], pts[1], pts[2], pts[3], pts[0]];
                if n.custom_dashed {
                    c.draw_dashed_polyline(&closed, sw, stroke, 5.0, 4.0);
                } else {
                    c.draw_polyline(&closed, sw, stroke);
                }
            }
        }
        NodeShape::Hexagon => {
            let dx = 16.0_f64.min(r.w * 0.16);
            let pts = [
                Point::new(r.x + dx, r.y),
                Point::new(r.right() - dx, r.y),
                Point::new(r.right(), r.cy()),
                Point::new(r.right() - dx, r.bottom()),
                Point::new(r.x + dx, r.bottom()),
                Point::new(r.x, r.cy()),
            ];
            c.fill_polygon(&pts, fill_top, fill_bot);
            let mut closed = pts.to_vec();
            closed.push(pts[0]);
            if n.custom_dashed {
                c.draw_dashed_polyline(&closed, sw, stroke, 5.0, 4.0);
            } else {
                c.draw_polyline(&closed, sw, stroke);
            }
        }
        NodeShape::Queue => {
            let sk = 14.0;
            let pts = [
                Point::new(r.x + sk, r.y),
                Point::new(r.right(), r.y),
                Point::new(r.right() - sk, r.bottom()),
                Point::new(r.x, r.bottom()),
            ];
            c.fill_polygon(&pts, fill_top, fill_bot);
            let closed = [pts[0], pts[1], pts[2], pts[3], pts[0]];
            if n.custom_dashed {
                c.draw_dashed_polyline(&closed, sw, stroke, 5.0, 4.0);
            } else {
                c.draw_polyline(&closed, sw, stroke);
            }
        }
        NodeShape::Cylinder => {
            let ry = 10.0_f64.min(r.h * 0.16);
            let rx = r.w * 0.5;
            let top_y = r.y + ry;
            let bot_y = r.bottom() - ry;
            let cap_fill = if has_custom_fill {
                fill_top.lerp(stroke, 0.18)
            } else {
                pal.fill_top.lerp(pal.accent, 0.12)
            };
            c.draw_rrect_shadow(r, 14.0, theme.card_shadow, 7.0, 4.0);
            // Body rectangle + bottom half-ellipse
            let mut body = vec![Point::new(r.x, top_y), Point::new(r.x, bot_y)];
            for i in 0..=24 {
                let a = std::f64::consts::PI - (i as f64) * std::f64::consts::PI / 24.0;
                body.push(Point::new(r.cx() + rx * a.cos(), bot_y + ry * a.sin()));
            }
            body.push(Point::new(r.right(), top_y));
            c.fill_polygon(&body, fill_top, fill_bot);
            if n.custom_dashed {
                c.draw_dashed_polyline(&body, sw, stroke, 5.0, 4.0);
                // Top cap fill + dashed ellipse outline
                c.draw_ellipse(
                    r.cx() as f32,
                    top_y as f32,
                    rx as f32,
                    ry as f32,
                    Some(cap_fill),
                    None,
                );
                let mut cap_pts = Vec::with_capacity(49);
                for i in 0..=48 {
                    let a = (i as f64) * std::f64::consts::TAU / 48.0;
                    cap_pts.push(Point::new(r.cx() + rx * a.cos(), top_y + ry * a.sin()));
                }
                c.draw_dashed_polyline(&cap_pts, sw, stroke, 5.0, 4.0);
            } else {
                c.draw_polyline(&body, sw, stroke);
                // Top cap ellipse
                c.draw_ellipse(
                    r.cx() as f32,
                    top_y as f32,
                    rx as f32,
                    ry as f32,
                    Some(cap_fill),
                    Some((stroke, sw)),
                );
            }
        }
        NodeShape::Circle => {
            let rad = (r.w.min(r.h) * 0.5) as f32;
            c.draw_circle(r.cx() as f32, r.cy() as f32 + 3.0, rad, Some(theme.card_shadow.with_alpha(theme.card_shadow.a / 2)), None);
            c.draw_circle(r.cx() as f32, r.cy() as f32, rad, Some(fill_top), Some((stroke, sw)));
        }
        NodeShape::DoubleCircle => {
            let rad = (r.w.min(r.h) * 0.5) as f32;
            c.draw_circle(r.cx() as f32, r.cy() as f32, rad, Some(fill_top), Some((stroke, sw)));
            c.draw_circle(r.cx() as f32, r.cy() as f32, rad - 5.0, None, Some((stroke.with_alpha(190), 1.2)));
        }
        NodeShape::Cloud => {
            let rad = (r.h * 0.42).min(24.0) as f32;
            c.draw_rrect_shadow(r, rad, theme.card_shadow, 6.0, 3.0);
            c.draw_rrect_grad(r, rad, fill_top, fill_bot, None, None);
            c.draw_rrect_dashed_stroke(r, rad, stroke, sw, 5.0, 3.0);
        }
        NodeShape::Bang => {
            let pts = crate::svg::bang_polygon(r);
            c.fill_polygon(&pts, fill_top, fill_bot);
            let mut closed = pts;
            if let Some(&first) = closed.first() {
                closed.push(first);
            }
            if n.custom_dashed {
                c.draw_dashed_polyline(&closed, sw, stroke, 5.0, 4.0);
            } else {
                c.draw_polyline(&closed, sw, stroke);
            }
        }
        NodeShape::Pill => {
            let rad = (r.h * 0.5) as f32;
            c.draw_rrect_shadow(r, rad, theme.card_shadow, 6.0, 3.0);
            if n.custom_dashed {
                c.draw_rrect_grad(r, rad, fill_top, fill_bot, None, None);
                c.draw_rrect_dashed_stroke(r, rad, stroke, sw, 5.0, 4.0);
            } else {
                c.draw_rrect_grad(r, rad, fill_top, fill_bot, Some((stroke, sw)), None);
            }
        }
        NodeShape::Note => {
            let fold = 12.0;
            let pts = [
                Point::new(r.x, r.y),
                Point::new(r.right() - fold, r.y),
                Point::new(r.right(), r.y + fold),
                Point::new(r.right(), r.bottom()),
                Point::new(r.x, r.bottom()),
            ];
            c.fill_polygon(&pts, fill_top, fill_bot);
            let mut closed = pts.to_vec();
            closed.push(pts[0]);
            c.draw_polyline(&closed, 1.4, stroke);
            c.draw_polyline(
                &[
                    Point::new(r.right() - fold, r.y),
                    Point::new(r.right() - fold, r.y + fold),
                    Point::new(r.right(), r.y + fold),
                ],
                1.2,
                stroke,
            );
        }
        _ => {
            let rad = if n.shape == NodeShape::Rect {
                4.0
            } else {
                theme.card_radius as f32
            };
            c.draw_rrect_shadow(r, rad, theme.card_shadow, 6.5, 3.5);
            if sketch {
                c.draw_rrect_grad(r, rad, fill_top, fill_bot, None, None);
                let strokes = crate::sketch::sketch_rrect_strokes(r, rad as f64, 1.15);
                for (idx, sp) in strokes.iter().enumerate() {
                    let sw = if idx == 0 { 1.65 } else { 1.2 };
                    let col = stroke.with_alpha(if idx == 0 { 242 } else { 120 });
                    c.draw_polyline(sp, sw, col);
                }
            } else {
                if n.custom_dashed {
                    c.draw_rrect_grad(r, rad, fill_top, fill_bot, None, None);
                    c.draw_rrect_dashed_stroke(r, rad, stroke, sw, 5.0, 4.0);
                } else {
                    c.draw_rrect_grad(r, rad, fill_top, fill_bot, Some((stroke, sw)), None);
                }
                if theme.is_dark && !has_custom_fill {
                    c.draw_line(
                        (r.x + rad as f64) as f32,
                        r.y as f32 + 1.0,
                        (r.right() - rad as f64) as f32,
                        r.y as f32 + 1.0,
                        0.9,
                        Color::rgba(255, 255, 255, 30),
                    );
                }
            }
            if !has_custom_fill
                && n.tone != Tone::Neutral
                && matches!(n.shape, NodeShape::Card | NodeShape::Rounded)
            {
                c.draw_rrect_fill(
                    Rect::new(r.x + 1.5, r.y + 8.0, 3.5, (r.h - 16.0).max(12.0)),
                    1.75,
                    pal.accent,
                );
            }
        }
    }

    draw_node_content(c, n, theme);
}

fn resolve_png_node_text_colors(n: &LayoutNode, theme: &Theme) -> (Color, Color) {
    if let Some(col) = n.custom_text.as_deref().and_then(Color::parse_css) {
        let sub = col.lerp(
            if col.luminance() > 140.0 {
                Color::hex(0x94A3B8)
            } else {
                Color::hex(0x64748B)
            },
            0.35,
        );
        return (col, sub);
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

fn draw_node_content(c: &mut Canvas, n: &LayoutNode, theme: &Theme) {
    let pal = theme.resolve_tone(n.tone);
    let (fg_primary, fg_secondary) = resolve_png_node_text_colors(n, theme);
    let r = n.rect;
    let cy_off = if n.shape == NodeShape::Cylinder { 6.0 } else { 0.0 };

    let title_h = (n.label_lines.len().max(1) as f64) * 17.5;
    let sub_h = if n.subtitle_lines.is_empty() {
        0.0
    } else {
        4.0 + (n.subtitle_lines.len() as f64) * 14.5
    };
    let text_top = r.cy() + cy_off - (title_h + sub_h) * 0.5;

    let centered = matches!(
        n.shape,
        NodeShape::Diamond | NodeShape::Circle | NodeShape::DoubleCircle | NodeShape::Pill
    );

    if let Some(ref ic) = n.icon
        && let Some(ops) = resolve_icon(ic)
        && !centered
    {
        let chip = 28.0;
        let cx = r.x + 14.0;
        let cy = r.cy() + cy_off - chip * 0.5;
        c.draw_rrect_fill(Rect::new(cx, cy, chip, chip), 7.5, pal.badge_bg);
        draw_icon(c, ops, cx as f32 + 5.0, cy as f32 + 5.0, 18.0, pal.accent, 1.7);

        let tx = (cx + chip + 11.0) as f32;
        for (i, line) in n.label_lines.iter().enumerate() {
            c.draw_text(
                line,
                tx,
                (text_top + 13.0 + (i as f64) * 17.5) as f32,
                13.0,
                FontStyle::Bold,
                TextAlign::Left,
                fg_primary,
            );
        }
        for (i, line) in n.subtitle_lines.iter().enumerate() {
            c.draw_text(
                line,
                tx,
                (text_top + title_h + 13.0 + (i as f64) * 14.5) as f32,
                10.8,
                FontStyle::Regular,
                TextAlign::Left,
                fg_secondary,
            );
        }
    } else {
        let tx = r.cx() as f32;
        for (i, line) in n.label_lines.iter().enumerate() {
            c.draw_text(
                line,
                tx,
                (text_top + 13.0 + (i as f64) * 17.5) as f32,
                13.0,
                FontStyle::Bold,
                TextAlign::Center,
                fg_primary,
            );
        }
        for (i, line) in n.subtitle_lines.iter().enumerate() {
            c.draw_text(
                line,
                tx,
                (text_top + title_h + 13.0 + (i as f64) * 14.5) as f32,
                10.8,
                FontStyle::Regular,
                TextAlign::Center,
                fg_secondary,
            );
        }
    }

    if let Some(ref badge) = n.badge
        && !centered
    {
        let bw = (badge.chars().count() as f64 * 6.0 + 14.0).max(32.0);
        let bx = r.right() - bw - 10.0;
        let extra_y = if n.shape == NodeShape::Cylinder { 14.0 } else { 0.0 };
        let by = r.y + 9.0 + cy_off + extra_y;
        c.draw_rrect_fill(Rect::new(bx, by, bw, 17.0), 8.5, pal.badge_bg);
        c.draw_text(
            badge,
            (bx + bw * 0.5) as f32,
            (by + 11.8) as f32,
            9.0,
            FontStyle::Mono,
            TextAlign::Center,
            pal.badge_text,
        );
    }
}

fn draw_table_node(c: &mut Canvas, n: &LayoutNode, theme: &Theme) {
    let pal = theme.resolve_tone(n.tone);
    let r = n.rect;
    let rad = theme.card_radius as f32;
    let header_h = if n.subtitle.is_some() { 50.0 } else { 38.0 };

    c.draw_rrect_shadow(r, rad, theme.card_shadow, 7.0, 4.0);
    c.draw_rrect_grad(r, rad, theme.card_bottom, theme.card_bottom, None, None);

    // Header band clipped to top of card
    let header_bg = theme
        .table_header_bg
        .lerp(pal.accent, if theme.is_dark { 0.16 } else { 0.08 });
    let header_clip = Rect::new(r.x, r.y, r.w, header_h);
    c.draw_rrect_grad(r, rad, header_bg, header_bg, None, Some(header_clip));
    // Accent bar along top of table
    c.draw_rrect_grad(
        r,
        rad,
        pal.accent,
        pal.accent,
        None,
        Some(Rect::new(r.x, r.y, r.w, 3.5)),
    );

    let mut tx = r.x as f32 + 12.0;
    if let Some(ref ic) = n.icon
        && let Some(ops) = resolve_icon(ic)
    {
        draw_icon(c, ops, tx, r.y as f32 + 11.0, 16.0, pal.accent, 1.7);
        tx += 22.0;
    }
    c.draw_text(
        &n.label,
        tx,
        r.y as f32 + 24.0,
        13.0,
        FontStyle::Bold,
        TextAlign::Left,
        theme.text_primary,
    );
    if let Some(ref sub) = n.subtitle {
        c.draw_text(
            sub,
            tx,
            r.y as f32 + 41.5,
            10.0,
            FontStyle::Mono,
            TextAlign::Left,
            theme.text_muted,
        );
    }

    c.draw_line(
        r.x as f32,
        (r.y + header_h) as f32,
        r.right() as f32,
        (r.y + header_h) as f32,
        1.0,
        theme.divider,
    );

    let row_h = 25.0;
    for (idx, f) in n.fields.iter().enumerate() {
        let ry = r.y + header_h + (idx as f64) * row_h;
        if idx % 2 == 1 {
            c.draw_rrect_grad(
                r,
                rad,
                theme.table_row_alt,
                theme.table_row_alt,
                None,
                Some(Rect::new(r.x, ry, r.w, row_h)),
            );
        }
        let mut cx = r.x + 12.0;
        if f.pk {
            draw_micro_badge(c, cx, ry + 5.0, "PK", theme.warning, theme);
            cx += 26.0;
        }
        if f.fk {
            draw_micro_badge(c, cx, ry + 5.0, "FK", theme.info, theme);
            cx += 26.0;
        }
        if f.uk {
            draw_micro_badge(c, cx, ry + 5.0, "UK", theme.success, theme);
            cx += 26.0;
        }
        if f.pk || f.fk || f.uk {
            cx += 4.0;
        }
        c.draw_text(
            &f.name,
            cx as f32,
            (ry + 16.5) as f32,
            11.5,
            if f.pk { FontStyle::Bold } else { FontStyle::Regular },
            TextAlign::Left,
            theme.text_primary,
        );
        let ty_s = if f.nullable {
            format!("{}?", f.ty)
        } else {
            f.ty.clone()
        };
        c.draw_text(
            &ty_s,
            (r.right() - 12.0) as f32,
            (ry + 16.5) as f32,
            10.5,
            FontStyle::Mono,
            TextAlign::Right,
            theme.text_muted,
        );
    }

    // Crisp outer border on top
    c.draw_rrect_grad(
        r,
        rad,
        Color::rgba(0, 0, 0, 0),
        Color::rgba(0, 0, 0, 0),
        Some((pal.border, 1.5)),
        None,
    );
}

fn draw_micro_badge(c: &mut Canvas, x: f64, y: f64, text: &str, color: Color, theme: &Theme) {
    let bg = theme
        .card_top
        .lerp(color, if theme.is_dark { 0.25 } else { 0.14 });
    let fg = if theme.is_dark {
        color.lerp(Color::hex(0xFFFFFF), 0.25)
    } else {
        color.lerp(Color::hex(0x000000), 0.18)
    };
    c.draw_rrect_fill(Rect::new(x, y, 22.0, 15.0), 4.0, bg);
    c.draw_text(
        text,
        (x + 11.0) as f32,
        (y + 10.8) as f32,
        8.5,
        FontStyle::Mono,
        TextAlign::Center,
        fg,
    );
}

fn draw_edge(c: &mut Canvas, e: &LayoutEdge, theme: &Theme, sketch: bool) {
    if e.points.len() < 2 {
        return;
    }
    let color = e
        .custom_stroke
        .as_deref()
        .and_then(Color::parse_css)
        .unwrap_or_else(|| theme.edge_color(e.tone));
    let sw = e
        .custom_stroke_width
        .map(|w| w as f32)
        .unwrap_or(match e.style {
            EdgeStyle::Thick => 2.5,
            _ => 1.65,
        });

    let sampled = if e.is_bezier && e.points.len() == 4 {
        let curve = crate::svg::sample_cubic_bezier(
            e.points[0],
            e.points[1],
            e.points[2],
            e.points[3],
            28,
        );
        if sketch {
            crate::sketch::sketch_polyline(&curve, 1.05, (e.id as u64) * 41 + 7)
        } else {
            curve
        }
    } else if sketch {
        crate::sketch::sketch_polyline(&e.points, 1.15, (e.id as u64) * 41 + 7)
    } else {
        sample_rounded_polyline(&e.points, e.corner_radius)
    };
    let sw = if sketch { sw + 0.15 } else { sw };
    match e.style {
        EdgeStyle::Solid | EdgeStyle::Thick => c.draw_polyline(&sampled, sw, color),
        EdgeStyle::Dashed => c.draw_dashed_polyline(&sampled, sw, color, 6.0, 4.0),
        EdgeStyle::Dotted => c.draw_dashed_polyline(&sampled, sw, color, 2.0, 4.0),
    }
    if e.is_bezier
        && let Some(&last) = e.points.last()
    {
        c.draw_circle(last.x as f32, last.y as f32, 2.7, Some(color), None);
    }

    let n = e.points.len();
    if e.end_arrow != ArrowKind::None {
        draw_arrow_marker(c, e.points[n - 2], e.points[n - 1], e.end_arrow, color, theme);
    }
    if e.start_arrow != ArrowKind::None {
        draw_arrow_marker(c, e.points[1], e.points[0], e.start_arrow, color, theme);
    }
}

fn draw_arrow_marker(
    c: &mut Canvas,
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

    match kind {
        ArrowKind::None => {}
        ArrowKind::Filled => {
            let l = 9.5;
            let w = 4.5;
            let bx = tip.x - ux * l;
            let by = tip.y - uy * l;
            let nx = tip.x - ux * (l * 0.78);
            let ny = tip.y - uy * (l * 0.78);
            let poly = [
                tip,
                Point::new(bx + px * w, by + py * w),
                Point::new(nx, ny),
                Point::new(bx - px * w, by - py * w),
            ];
            c.fill_polygon(&poly, color, color);
        }
        ArrowKind::Open => {
            let l = 9.0;
            let w = 4.8;
            let bx = tip.x - ux * l;
            let by = tip.y - uy * l;
            c.draw_polyline(
                &[
                    Point::new(bx + px * w, by + py * w),
                    tip,
                    Point::new(bx - px * w, by - py * w),
                ],
                1.8,
                color,
            );
        }
        ArrowKind::Cross => {
            let cx = (tip.x - ux * 6.0) as f32;
            let cy = (tip.y - uy * 6.0) as f32;
            c.draw_line(cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, 1.8, color);
            c.draw_line(cx + 4.5, cy - 4.5, cx - 4.5, cy + 4.5, 1.8, color);
        }
        ArrowKind::Circle => {
            let cx = (tip.x - ux * 5.0) as f32;
            let cy = (tip.y - uy * 5.0) as f32;
            c.draw_circle(cx, cy, 4.2, Some(theme.bg), Some((color, 1.7)));
        }
        ArrowKind::CrowOne => {
            for &dist in &[5.0, 9.5] {
                let cx = tip.x - ux * dist;
                let cy = tip.y - uy * dist;
                c.draw_line(
                    (cx + px * 5.5) as f32,
                    (cy + py * 5.5) as f32,
                    (cx - px * 5.5) as f32,
                    (cy - py * 5.5) as f32,
                    1.7,
                    color,
                );
            }
        }
        ArrowKind::CrowZeroOne => {
            let cx = tip.x - ux * 5.5;
            let cy = tip.y - uy * 5.5;
            c.draw_line(
                (cx + px * 5.5) as f32,
                (cy + py * 5.5) as f32,
                (cx - px * 5.5) as f32,
                (cy - py * 5.5) as f32,
                1.7,
                color,
            );
            c.draw_circle(
                (tip.x - ux * 12.5) as f32,
                (tip.y - uy * 12.5) as f32,
                3.8,
                Some(theme.bg),
                Some((color, 1.6)),
            );
        }
        ArrowKind::CrowMany => {
            let bx = tip.x - ux * 11.0;
            let by = tip.y - uy * 11.0;
            c.draw_polyline(
                &[
                    Point::new(tip.x + px * 6.0, tip.y + py * 6.0),
                    Point::new(bx, by),
                    Point::new(tip.x - px * 6.0, tip.y - py * 6.0),
                ],
                1.7,
                color,
            );
            c.draw_line(
                (bx + px * 5.5) as f32,
                (by + py * 5.5) as f32,
                (bx - px * 5.5) as f32,
                (by - py * 5.5) as f32,
                1.7,
                color,
            );
        }
        ArrowKind::CrowZeroMany => {
            let bx = tip.x - ux * 11.0;
            let by = tip.y - uy * 11.0;
            c.draw_polyline(
                &[
                    Point::new(tip.x + px * 6.0, tip.y + py * 6.0),
                    Point::new(bx, by),
                    Point::new(tip.x - px * 6.0, tip.y - py * 6.0),
                ],
                1.7,
                color,
            );
            c.draw_circle(
                (tip.x - ux * 15.5) as f32,
                (tip.y - uy * 15.5) as f32,
                3.8,
                Some(theme.bg),
                Some((color, 1.6)),
            );
        }
    }
}

fn draw_edge_label(c: &mut Canvas, e: &LayoutEdge, r: Rect, theme: &Theme) {
    let border = if e.tone == Tone::Neutral {
        theme.edge_label_border
    } else {
        theme.tone_color(e.tone).with_alpha(185)
    };
    c.draw_rrect_grad(
        r,
        6.0,
        theme.edge_label_bg,
        theme.edge_label_bg,
        Some((border, 1.0)),
        None,
    );
    let mut text_cx = r.cx();
    if let Some(num) = e.seq_num {
        let bx = (r.x + 12.0) as f32;
        let by = r.cy() as f32;
        let pal = theme.resolve_tone(if e.tone == Tone::Neutral {
            Tone::Primary
        } else {
            e.tone
        });
        c.draw_circle(bx, by, 8.0, Some(pal.accent), None);
        c.draw_text(
            &num.to_string(),
            bx,
            by + 3.0,
            8.8,
            FontStyle::Mono,
            TextAlign::Center,
            if theme.is_dark {
                Color::hex(0x0B0E14)
            } else {
                Color::hex(0xFFFFFF)
            },
        );
        text_cx = r.x + 22.0 + (r.w - 22.0) * 0.5;
    }
    let line_h = 15.0;
    let total_h = (e.label_lines.len().max(1) as f64) * line_h;
    let top_y = r.cy() - total_h * 0.5 + 11.2;
    for (i, line) in e.label_lines.iter().enumerate() {
        c.draw_text(
            line,
            text_cx as f32,
            (top_y + (i as f64) * line_h) as f32,
            11.0,
            FontStyle::Regular,
            TextAlign::Center,
            theme.edge_label_text,
        );
    }
}

fn draw_participant_box(
    c: &mut Canvas,
    l: &LayoutLifeline,
    r: Rect,
    compact: bool,
    theme: &Theme,
) {
    let pal = theme.resolve_tone(l.tone);
    let rad = theme.card_radius as f32;
    c.draw_rrect_shadow(r, rad, theme.card_shadow, 6.0, 3.0);
    c.draw_rrect_grad(r, rad, pal.fill_top, pal.fill_bottom, Some((pal.border, 1.5)), None);
    let cap_y = if compact { r.bottom() - 4.0 } else { r.y + 1.0 };
    c.draw_rrect_fill(
        Rect::new(r.x + 12.0, cap_y, (r.w - 24.0).max(16.0), 3.0),
        1.5,
        pal.accent,
    );

    let has_sub = !compact && l.subtitle.is_some();
    if let Some(ref ic) = l.icon
        && let Some(ops) = resolve_icon(ic)
    {
        let chip = if compact { 20.0 } else { 24.0 };
        let cx = r.x + 12.0;
        let cy = r.cy() - chip * 0.5;
        c.draw_rrect_fill(Rect::new(cx, cy, chip, chip), 6.0, pal.badge_bg);
        let icon_s = if compact { 13.0 } else { 16.0 };
        let icon_off = ((chip - icon_s as f64) * 0.5) as f32;
        draw_icon(c, ops, cx as f32 + icon_off, cy as f32 + icon_off, icon_s, pal.accent, 1.7);
        let tx = (cx + chip + 9.0) as f32;
        let ty = if has_sub { r.cy() - 2.0 } else { r.cy() + 4.5 };
        c.draw_text(
            &l.label,
            tx,
            ty as f32,
            12.5,
            FontStyle::Bold,
            TextAlign::Left,
            theme.text_primary,
        );
        if has_sub && let Some(ref sub) = l.subtitle {
            c.draw_text(
                sub,
                tx,
                (r.cy() + 13.0) as f32,
                10.0,
                FontStyle::Regular,
                TextAlign::Left,
                theme.text_secondary,
            );
        }
    } else {
        let ty = if has_sub { r.cy() - 2.0 } else { r.cy() + 4.5 };
        c.draw_text(
            &l.label,
            r.cx() as f32,
            ty as f32,
            12.5,
            FontStyle::Bold,
            TextAlign::Center,
            theme.text_primary,
        );
        if has_sub && let Some(ref sub) = l.subtitle {
            c.draw_text(
                sub,
                r.cx() as f32,
                (r.cy() + 13.0) as f32,
                10.0,
                FontStyle::Regular,
                TextAlign::Center,
                theme.text_secondary,
            );
        }
    }
}

fn draw_activation(c: &mut Canvas, a: &LayoutActivation, theme: &Theme) {
    let pal = theme.resolve_tone(if a.tone == Tone::Neutral {
        Tone::Primary
    } else {
        a.tone
    });
    c.draw_rrect_grad(
        a.rect,
        3.5,
        pal.badge_bg,
        pal.badge_bg,
        Some((pal.accent, 1.3)),
        None,
    );
}

fn draw_seq_block_frame(c: &mut Canvas, b: &LayoutSeqBlock, theme: &Theme) {
    let pal = theme.resolve_tone(png_seq_block_tone(b.kind));
    c.draw_rrect_fill(b.rect, 10.0, pal.group_bg.with_alpha(120));
    c.draw_rrect_dashed_stroke(b.rect, 10.0, pal.group_border, 1.3, 5.0, 3.0);
    for (dy, _) in &b.dividers {
        c.draw_dashed_line(
            b.rect.x as f32,
            *dy as f32,
            b.rect.right() as f32,
            *dy as f32,
            1.2,
            pal.group_border,
            4.0,
            4.0,
        );
    }
}

fn draw_seq_block_labels(c: &mut Canvas, b: &LayoutSeqBlock, theme: &Theme) {
    let pal = theme.resolve_tone(png_seq_block_tone(b.kind));
    let t = b.tab_rect;
    let tab_poly = [
        Point::new(t.x, t.y),
        Point::new(t.right(), t.y),
        Point::new(t.right(), t.bottom() - 6.0),
        Point::new(t.right() - 6.0, t.bottom()),
        Point::new(t.x, t.bottom()),
    ];
    c.fill_polygon(&tab_poly, pal.accent, pal.accent);
    c.draw_text(
        b.kind.tag(),
        (t.cx() - 1.5) as f32,
        (t.y + 14.5) as f32,
        9.5,
        FontStyle::Mono,
        TextAlign::Center,
        if theme.is_dark {
            Color::hex(0x0B0E14)
        } else {
            Color::hex(0xFFFFFF)
        },
    );
    if !b.label.is_empty() {
        let lbl = format!("[{}]", b.label);
        let tw = c.fonts.measure_width(&lbl, 11.0, FontStyle::Bold) as f64;
        let lw = (tw + 16.0).max(48.0);
        let lx = b.label_x;
        let ly = t.y + 2.0;
        c.draw_rrect_grad(
            Rect::new(lx, ly, lw, 19.0),
            5.0,
            theme.edge_label_bg,
            theme.edge_label_bg,
            Some((pal.group_border.with_alpha(150), 0.9)),
            None,
        );
        c.draw_text(
            &lbl,
            (lx + 8.0) as f32,
            (ly + 13.0) as f32,
            11.0,
            FontStyle::Bold,
            TextAlign::Left,
            theme.text_primary,
        );
    }
    let div_kw = match b.kind {
        rulen_ast::SeqBlockKind::Par => "and",
        _ => "else",
    };
    for (dy, dlbl) in &b.dividers {
        if !dlbl.is_empty() {
            let lbl = format!("{div_kw} [{dlbl}]");
            let tw = c.fonts.measure_width(&lbl, 10.8, FontStyle::Bold) as f64;
            let lw = (tw + 16.0).max(48.0);
            let lx = b.divider_label_x;
            let ly = *dy + 4.0;
            c.draw_rrect_grad(
                Rect::new(lx, ly, lw, 18.0),
                5.0,
                theme.edge_label_bg,
                theme.edge_label_bg,
                Some((pal.group_border.with_alpha(150), 0.9)),
                None,
            );
            c.draw_text(
                &lbl,
                (lx + 8.0) as f32,
                (ly + 12.5) as f32,
                10.8,
                FontStyle::Bold,
                TextAlign::Left,
                pal.badge_text,
            );
        }
    }
}

fn png_seq_block_tone(kind: rulen_ast::SeqBlockKind) -> Tone {
    match kind {
        rulen_ast::SeqBlockKind::Alt => Tone::Primary,
        rulen_ast::SeqBlockKind::Loop => Tone::Accent,
        rulen_ast::SeqBlockKind::Par => Tone::Success,
        rulen_ast::SeqBlockKind::Opt => Tone::Info,
        rulen_ast::SeqBlockKind::Critical => Tone::Danger,
        rulen_ast::SeqBlockKind::Break => Tone::Warning,
    }
}

fn draw_seq_divider(c: &mut Canvas, d: &rulen_ast::LayoutDivider, theme: &Theme) {
    let col = theme.divider.with_alpha(190);
    c.draw_line(d.x0 as f32, (d.y - 2.0) as f32, d.x1 as f32, (d.y - 2.0) as f32, 1.0, col);
    c.draw_line(d.x0 as f32, (d.y + 2.0) as f32, d.x1 as f32, (d.y + 2.0) as f32, 1.0, col);
    let tw = c.fonts.measure_width(&d.label, 10.5, FontStyle::Bold) as f64;
    let bw = (tw + 28.0).max(110.0);
    let cx = 0.5 * (d.x0 + d.x1);
    c.draw_rrect_grad(
        Rect::new(cx - bw * 0.5, d.y - 11.0, bw, 22.0),
        11.0,
        theme.edge_label_bg,
        theme.edge_label_bg,
        Some((theme.primary.with_alpha(160), 1.1)),
        None,
    );
    c.draw_text(
        &d.label,
        cx as f32,
        (d.y + 3.8) as f32,
        10.5,
        FontStyle::Bold,
        TextAlign::Center,
        theme.primary,
    );
}

fn draw_seq_note(c: &mut Canvas, note: &LayoutNote, theme: &Theme) {
    let pal = theme.resolve_tone(note.tone);
    let r = note.rect;
    let fold = 11.0;
    c.draw_rrect_shadow(r, 4.0, theme.card_shadow, 5.0, 2.5);
    let body = [
        Point::new(r.x, r.y),
        Point::new(r.right() - fold, r.y),
        Point::new(r.right(), r.y + fold),
        Point::new(r.right(), r.bottom()),
        Point::new(r.x, r.bottom()),
    ];
    c.fill_polygon(&body, pal.fill_top, pal.fill_bottom);
    let mut outline = body.to_vec();
    outline.push(body[0]);
    c.draw_polyline(&outline, 1.2, pal.border);
    let ear = [
        Point::new(r.right() - fold, r.y),
        Point::new(r.right(), r.y + fold),
        Point::new(r.right() - fold, r.y + fold),
    ];
    c.fill_polygon(&ear, pal.badge_bg, pal.badge_bg);
    c.draw_polyline(
        &[
            Point::new(r.right() - fold, r.y),
            Point::new(r.right() - fold, r.y + fold),
            Point::new(r.right(), r.y + fold),
        ],
        1.0,
        pal.border,
    );
    let line_h = 15.5;
    let total_h = (note.lines.len().max(1) as f64) * line_h;
    let top_y = r.cy() - total_h * 0.5 + 11.5;
    for (i, line) in note.lines.iter().enumerate() {
        c.draw_text(
            line,
            (r.cx() - 2.0) as f32,
            (top_y + (i as f64) * line_h) as f32,
            11.0,
            FontStyle::Regular,
            TextAlign::Center,
            theme.text_primary,
        );
    }
}

fn draw_icon(
    c: &mut Canvas,
    ops: &[IconOp],
    ox: f32,
    oy: f32,
    size: f32,
    color: Color,
    stroke_w: f32,
) {
    let sc = size / 24.0;
    let sw = (stroke_w * sc).max(1.0);
    for op in ops {
        match *op {
            IconOp::Line(x1, y1, x2, y2) => {
                c.draw_line(
                    ox + x1 as f32 * sc,
                    oy + y1 as f32 * sc,
                    ox + x2 as f32 * sc,
                    oy + y2 as f32 * sc,
                    sw,
                    color,
                );
            }
            IconOp::Rect {
                x,
                y,
                w,
                h,
                r,
                fill,
            } => {
                let rect = Rect::new(
                    (ox + x as f32 * sc) as f64,
                    (oy + y as f32 * sc) as f64,
                    (w as f32 * sc) as f64,
                    (h as f32 * sc) as f64,
                );
                if fill {
                    c.draw_rrect_fill(rect, r as f32 * sc, color);
                } else {
                    c.draw_rrect_grad(
                        rect,
                        r as f32 * sc,
                        Color::rgba(0, 0, 0, 0),
                        Color::rgba(0, 0, 0, 0),
                        Some((color, sw)),
                        None,
                    );
                }
            }
            IconOp::Circle { cx, cy, r, fill } => {
                c.draw_circle(
                    ox + cx as f32 * sc,
                    oy + cy as f32 * sc,
                    r as f32 * sc,
                    fill.then_some(color),
                    (!fill).then_some((color, sw)),
                );
            }
            IconOp::Ellipse { cx, cy, rx, ry } => {
                c.draw_ellipse(
                    ox + cx as f32 * sc,
                    oy + cy as f32 * sc,
                    rx as f32 * sc,
                    ry as f32 * sc,
                    None,
                    Some((color, sw)),
                );
            }
            IconOp::Polyline(pts, closed) => {
                let mut v: Vec<Point> = pts
                    .iter()
                    .map(|&(px, py)| Point::new((ox + px as f32 * sc) as f64, (oy + py as f32 * sc) as f64))
                    .collect();
                if closed && !v.is_empty() {
                    v.push(v[0]);
                }
                c.draw_polyline(&v, sw, color);
            }
        }
    }
}

fn sample_rounded_polyline(pts: &[Point], radius: f64) -> Vec<Point> {
    if pts.len() <= 2 || radius <= 0.1 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 6);
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let prev = pts[i - 1];
        let curr = pts[i];
        let next = pts[i + 1];
        let len1 = prev.dist(curr);
        let len2 = curr.dist(next);
        if len1 < 1.0 || len2 < 1.0 {
            out.push(curr);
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
        out.push(p_in);
        for s in 1..=6 {
            let t = s as f64 / 6.0;
            let u = 1.0 - t;
            out.push(Point::new(
                u * u * p_in.x + 2.0 * u * t * curr.x + t * t * p_out.x,
                u * u * p_in.y + 2.0 * u * t * curr.y + t * t * p_out.y,
            ));
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn sample_rrect_outline(r: Rect, rad: f64) -> Vec<Point> {
    let rr = rad.min(r.w * 0.5).min(r.h * 0.5);
    let mut pts = Vec::with_capacity(32);
    let corners = [
        (r.right() - rr, r.y + rr, -std::f64::consts::FRAC_PI_2, 0.0),
        (r.right() - rr, r.bottom() - rr, 0.0, std::f64::consts::FRAC_PI_2),
        (r.x + rr, r.bottom() - rr, std::f64::consts::FRAC_PI_2, std::f64::consts::PI),
        (r.x + rr, r.y + rr, std::f64::consts::PI, 1.5 * std::f64::consts::PI),
    ];
    for (cx, cy, a0, a1) in corners {
        for s in 0..=4 {
            let a = a0 + (a1 - a0) * (s as f64 / 4.0);
            pts.push(Point::new(cx + rr * a.cos(), cy + rr * a.sin()));
        }
    }
    if let Some(&first) = pts.first() {
        pts.push(first);
    }
    pts
}

fn draw_timeline(c: &mut Canvas, scene: &LayoutScene, theme: &Theme) {
    for sec in &scene.timeline_sections {
        let pal = theme.resolve_tone(sec.tone);
        let r = sec.rect;
        c.draw_rrect_grad(
            r,
            10.0,
            pal.group_bg,
            pal.group_bg,
            Some((pal.group_border, 1.2)),
            None,
        );
        c.draw_rrect_fill(
            Rect::new(r.x + 1.5, r.y + 6.0, 4.0, (r.h - 12.0).max(8.0)),
            2.0,
            pal.accent,
        );
        c.draw_text(
            &sec.label,
            (r.x + 14.0) as f32,
            (r.cy() + 4.2) as f32,
            12.0,
            FontStyle::Bold,
            TextAlign::Left,
            pal.badge_text,
        );
    }

    if let (Some(first), Some(last)) = (scene.timeline_cols.first(), scene.timeline_cols.last()) {
        let sy = first.spine_y;
        let x0 = first.period_rect.x - 18.0;
        let x1 = last.period_rect.right() + 26.0;
        c.draw_line(x0 as f32, sy as f32, x1 as f32, sy as f32, 3.0, theme.divider);
        let tip = [
            Point::new(x1 + 9.0, sy),
            Point::new(x1 - 2.0, sy - 5.5),
            Point::new(x1 - 2.0, sy + 5.5),
        ];
        c.fill_polygon(&tip, theme.primary, theme.primary);
    }

    for col in &scene.timeline_cols {
        let pal = theme.resolve_tone(col.tone);
        let pr = col.period_rect;
        if let Some((last_card, _)) = col.event_cards.last() {
            c.draw_dashed_line(
                pr.cx() as f32,
                pr.bottom() as f32,
                pr.cx() as f32,
                last_card.y as f32,
                1.6,
                pal.border,
                4.0,
                3.0,
            );
        }
        c.draw_rrect_shadow(pr, 15.0, theme.card_shadow, 5.5, 3.0);
        c.draw_rrect_grad(pr, 15.0, pal.accent, pal.accent, Some((pal.border, 1.6)), None);
        let pill_fg = if pal.accent.luminance() > 155.0 {
            Color::hex(0x0B0E14)
        } else {
            Color::hex(0xFFFFFF)
        };
        c.draw_text(
            &col.period_label,
            pr.cx() as f32,
            (pr.cy() + 4.2) as f32,
            12.0,
            FontStyle::Bold,
            TextAlign::Center,
            pill_fg,
        );

        let rad = theme.card_radius.min(10.0) as f32;
        for (cr, lines) in &col.event_cards {
            c.draw_rrect_shadow(*cr, rad, theme.card_shadow, 5.0, 3.0);
            c.draw_rrect_grad(*cr, rad, pal.fill_top, pal.fill_bottom, Some((pal.border, 1.35)), None);
            c.draw_rrect_fill(
                Rect::new(cr.x + 1.5, cr.y + 7.0, 3.5, (cr.h - 14.0).max(8.0)),
                1.75,
                pal.accent,
            );
            let total_h = (lines.len().max(1) as f64) * 16.5;
            let ty0 = cr.cy() - total_h * 0.5 + 12.2;
            for (li, line) in lines.iter().enumerate() {
                c.draw_text(
                    line,
                    (cr.x + 13.0) as f32,
                    (ty0 + (li as f64) * 16.5) as f32,
                    11.5,
                    FontStyle::Regular,
                    TextAlign::Left,
                    theme.text_primary,
                );
            }
        }
    }
}

fn draw_gantt(c: &mut Canvas, gantt: &LayoutGanttChart, theme: &Theme) {
    let cr = gantt.chart_rect;
    let grid_x = cr.x + gantt.label_col_w;

    c.draw_rrect_shadow(cr, 12.0, theme.card_shadow, 7.0, 4.0);
    c.draw_rrect_grad(
        cr,
        12.0,
        theme.card_bottom,
        theme.card_bottom,
        Some((theme.card_border, 1.4)),
        None,
    );
    // Axis header band clipped cleanly to rounded top
    c.draw_rrect_grad(
        Rect::new(cr.x, cr.y, cr.w, gantt.header_h),
        12.0,
        theme.table_header_bg,
        theme.table_header_bg,
        None,
        Some(Rect::new(cr.x, cr.y, cr.w, gantt.header_h)),
    );
    c.draw_text(
        "TASK / MILESTONE",
        (cr.x + 16.0) as f32,
        (cr.y + gantt.header_h * 0.5 + 4.0) as f32,
        11.0,
        FontStyle::Mono,
        TextAlign::Left,
        theme.text_muted,
    );

    for (idx, b) in gantt.bars.iter().enumerate() {
        if idx % 2 == 1 {
            c.draw_rrect_fill(
                Rect::new(b.row_rect.x + 1.0, b.row_rect.y, b.row_rect.w - 2.0, b.row_rect.h),
                0.0,
                theme.table_row_alt,
            );
        }
    }

    for sec in &gantt.sections {
        let pal = theme.resolve_tone(sec.tone);
        let sr = sec.rect;
        c.draw_rrect_fill(
            Rect::new(sr.x + 1.0, sr.y, sr.w - 2.0, sr.h),
            0.0,
            pal.group_bg,
        );
        c.draw_rrect_fill(Rect::new(sr.x + 1.0, sr.y, 3.5, sr.h), 0.0, pal.accent);
        c.draw_text(
            &sec.label,
            (sr.x + 14.0) as f32,
            (sr.cy() + 4.0) as f32,
            11.5,
            FontStyle::Bold,
            TextAlign::Left,
            pal.badge_text,
        );
    }

    c.draw_line(
        grid_x as f32,
        cr.y as f32,
        grid_x as f32,
        cr.bottom() as f32,
        1.2,
        theme.card_border,
    );
    c.draw_line(
        cr.x as f32,
        (cr.y + gantt.header_h) as f32,
        cr.right() as f32,
        (cr.y + gantt.header_h) as f32,
        1.2,
        theme.card_border,
    );
    for (tx, lbl) in &gantt.ticks {
        c.draw_dashed_line(
            *tx as f32,
            (cr.y + gantt.header_h) as f32,
            *tx as f32,
            cr.bottom() as f32,
            1.0,
            theme.divider,
            3.0,
            4.0,
        );
        c.draw_text(
            lbl,
            (*tx + 4.0) as f32,
            (cr.y + gantt.header_h * 0.5 + 4.0) as f32,
            10.5,
            FontStyle::Mono,
            TextAlign::Left,
            theme.text_secondary,
        );
    }

    for &(p0, p1, tone) in &gantt.deps {
        let col = theme.resolve_tone(tone).border;
        let raw = if p1.x >= p0.x - 1.0 {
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
        let pts = sample_rounded_polyline(&raw, 5.0);
        c.draw_dashed_polyline(&pts, 1.25, col, 3.0, 3.0);
    }

    for b in &gantt.bars {
        let pal = theme.resolve_tone(b.tone);
        c.draw_text(
            &b.label,
            (b.row_rect.x + 16.0) as f32,
            (b.row_rect.cy() + 4.0) as f32,
            11.8,
            FontStyle::Regular,
            TextAlign::Left,
            theme.text_primary,
        );
        let br = b.bar_rect;
        if b.is_milestone {
            let pts = [
                Point::new(br.cx(), br.y),
                Point::new(br.right(), br.cy()),
                Point::new(br.cx(), br.bottom()),
                Point::new(br.x, br.cy()),
            ];
            c.fill_polygon(&pts, pal.accent, pal.accent);
            let mut closed = pts.to_vec();
            closed.push(pts[0]);
            c.draw_polyline(&closed, 1.6, theme.text_primary);
            c.draw_text(
                &b.meta_label,
                (br.right() + 7.0) as f32,
                (br.cy() + 3.5) as f32,
                10.0,
                FontStyle::Mono,
                TextAlign::Left,
                pal.badge_text,
            );
        } else {
            let (fill, stroke) = match b.status {
                GanttStatus::Done => (pal.accent.lerp(theme.card_bottom, 0.42), pal.accent),
                GanttStatus::Critical => (theme.danger, theme.danger.lerp(Color::hex(0xFFFFFF), 0.3)),
                GanttStatus::Active => (pal.accent, pal.accent.lerp(Color::hex(0xFFFFFF), 0.35)),
                _ => (pal.accent.lerp(pal.fill_top, 0.22), pal.border),
            };
            c.draw_rrect_grad(
                br,
                6.0,
                fill,
                fill,
                Some((stroke, if b.is_crit { 2.0 } else { 1.3 })),
                None,
            );
            if b.status == GanttStatus::Done && br.w >= 26.0 {
                c.draw_rrect_fill(
                    Rect::new(br.x + 1.5, br.y + 3.0, 4.0, (br.h - 6.0).max(6.0)),
                    2.0,
                    theme.success,
                );
            }
            if br.w >= 46.0 {
                let tag_fg = if fill.luminance() > 155.0 {
                    Color::hex(0x0B0E14)
                } else {
                    Color::hex(0xF8FAFC)
                };
                c.draw_text(
                    &b.meta_label,
                    (br.right() - 8.0) as f32,
                    (br.cy() + 3.5) as f32,
                    10.0,
                    FontStyle::Mono,
                    TextAlign::Right,
                    tag_fg,
                );
            } else {
                c.draw_text(
                    &b.meta_label,
                    (br.right() + 7.0) as f32,
                    (br.cy() + 3.5) as f32,
                    10.0,
                    FontStyle::Mono,
                    TextAlign::Left,
                    theme.text_muted,
                );
            }
        }
    }

    // Crisp outer border on top
    c.draw_rrect_grad(
        cr,
        12.0,
        Color::rgba(0, 0, 0, 0),
        Color::rgba(0, 0, 0, 0),
        Some((theme.card_border, 1.4)),
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_donut_wedge(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    inner_r: f32,
    outer_r: f32,
    start_a: f32,
    end_a: f32,
    color: Color,
) {
    let s = c.scale;
    let scx = cx * s;
    let scy = cy * s;
    let sir = inner_r * s;
    let sor = outer_r * s;
    let sweep = end_a - start_a;
    let full = sweep >= std::f32::consts::TAU - 1e-3;
    let pad = 2;
    let x0 = ((scx - sor).floor() as i32 - pad).max(0);
    let y0 = ((scy - sor).floor() as i32 - pad).max(0);
    let x1 = ((scx + sor).ceil() as i32 + pad).min(c.w as i32 - 1);
    let y1 = ((scy + sor).ceil() as i32 + pad).min(c.h as i32 - 1);

    for py in y0..=y1 {
        let dy = py as f32 + 0.5 - scy;
        for px in x0..=x1 {
            let dx = px as f32 + 0.5 - scx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > sor + 1.0 || dist < sir - 1.0 {
                continue;
            }
            let cov_out = (sor - dist + 0.5).clamp(0.0, 1.0);
            let cov_in = (dist - sir + 0.5).clamp(0.0, 1.0);
            let mut cov = cov_out * cov_in;
            if cov <= 0.002 {
                continue;
            }
            if !full {
                let mut rel = dy.atan2(dx) - start_a;
                while rel < 0.0 {
                    rel += std::f32::consts::TAU;
                }
                while rel >= std::f32::consts::TAU {
                    rel -= std::f32::consts::TAU;
                }
                // Crisp 1.0px radial seam gap between adjacent slices
                let seam = 0.85 * s;
                let d_start = rel * dist;
                let d_end = (sweep - rel) * dist;
                let cov_a = (d_start - seam + 0.5).clamp(0.0, 1.0)
                    * (d_end - seam + 0.5).clamp(0.0, 1.0);
                cov *= cov_a;
            }
            if cov > 0.002 {
                c.blend_px(px, py, color, cov);
            }
        }
    }
}

fn draw_pie(c: &mut Canvas, pie: &LayoutPieChart, theme: &Theme) {
    let ctr = pie.center;
    c.draw_circle(
        ctr.x as f32,
        ctr.y as f32,
        (pie.outer_r + 3.0) as f32,
        Some(theme.card_top),
        Some((theme.card_border, 1.0)),
    );

    for slice in &pie.slices {
        let col = crate::svg::pie_slice_color(theme, slice);
        draw_donut_wedge(
            c,
            ctr.x as f32,
            ctr.y as f32,
            pie.inner_r as f32,
            pie.outer_r as f32,
            slice.start_angle as f32,
            slice.end_angle as f32,
            col,
        );
        if slice.percent >= 6.0 {
            let ink = if col.luminance() > 155.0 {
                Color::hex(0x0F172A)
            } else {
                Color::hex(0xF8FAFC)
            };
            c.draw_text(
                &format!("{:.0}%", slice.percent),
                slice.label_pos.x as f32,
                (slice.label_pos.y + 4.0) as f32,
                11.0,
                FontStyle::Mono,
                TextAlign::Center,
                ink,
            );
        }
    }

    // Center hole & readout
    c.draw_circle(
        ctr.x as f32,
        ctr.y as f32,
        (pie.inner_r - 1.0) as f32,
        Some(theme.bg),
        Some((theme.divider, 1.0)),
    );
    let (top_tag, main_val) = if pie.show_data {
        ("TOTAL", crate::svg::format_chart_num(pie.total))
    } else {
        ("SLICES", format!("{}", pie.slices.len()))
    };
    c.draw_text(
        top_tag,
        ctr.x as f32,
        (ctr.y - 8.0) as f32,
        10.0,
        FontStyle::Mono,
        TextAlign::Center,
        theme.text_muted,
    );
    c.draw_text(
        &main_val,
        ctr.x as f32,
        (ctr.y + 16.0) as f32,
        20.0,
        FontStyle::Bold,
        TextAlign::Center,
        theme.text_primary,
    );

    // Legend card
    let lb = pie.legend_box;
    c.draw_rrect_shadow(lb, 12.0, theme.card_shadow, 7.0, 3.0);
    c.draw_rrect_grad(
        lb,
        12.0,
        theme.card_top,
        theme.card_bottom,
        Some((theme.card_border, 1.3)),
        None,
    );
    for (idx, slice) in pie.slices.iter().enumerate() {
        let lr = slice.legend_rect;
        let col = crate::svg::pie_slice_color(theme, slice);
        if idx > 0 {
            c.draw_line(
                lr.x as f32,
                lr.y as f32,
                lr.right() as f32,
                lr.y as f32,
                0.8,
                theme.divider.with_alpha(150),
            );
        }
        c.draw_circle((lr.x + 8.0) as f32, lr.cy() as f32, 5.5, Some(col), None);
        c.draw_text(
            &slice.label,
            (lr.x + 22.0) as f32,
            (lr.cy() + 4.2) as f32,
            12.0,
            FontStyle::Bold,
            TextAlign::Left,
            theme.text_primary,
        );
        let pct_str = if pie.show_data {
            format!(
                "{} ({:.1}%)",
                crate::svg::format_chart_num(slice.value),
                slice.percent
            )
        } else {
            format!("{:.1}%", slice.percent)
        };
        c.draw_text(
            &pct_str,
            (lr.right() - 2.0) as f32,
            (lr.cy() + 4.0) as f32,
            11.0,
            FontStyle::Mono,
            TextAlign::Right,
            theme.text_secondary,
        );
    }
}

fn draw_quadrant(c: &mut Canvas, q: &LayoutQuadrantChart, theme: &Theme) {
    let pr = q.plot_rect;
    let mx = pr.cx();
    let my = pr.cy();
    let hw = pr.w * 0.5;
    let hh = pr.h * 0.5;

    c.draw_rrect_shadow(pr, 12.0, theme.card_shadow, 7.0, 3.5);
    c.draw_rrect_fill(pr, 12.0, theme.card_top);

    let tint_t = if theme.is_dark { 0.12 } else { 0.07 };
    let quads = [
        (Rect::new(pr.x, pr.y, hw, hh), Tone::Info, &q.q2, false, true),
        (Rect::new(mx, pr.y, hw, hh), Tone::Success, &q.q1, true, true),
        (Rect::new(pr.x, my, hw, hh), Tone::Muted, &q.q3, false, false),
        (Rect::new(mx, my, hw, hh), Tone::Warning, &q.q4, true, false),
    ];

    for &(qr, tone, _, _, _) in &quads {
        let bg = theme.card_top.lerp(theme.tone_color(tone), tint_t);
        c.draw_rrect_grad(pr, 12.0, bg, bg, None, Some(qr));
    }

    for frac in [0.25, 0.75] {
        let gx = (pr.x + pr.w * frac) as f32;
        let gy = (pr.y + pr.h * frac) as f32;
        c.draw_dashed_line(
            gx,
            pr.y as f32,
            gx,
            pr.bottom() as f32,
            0.9,
            theme.divider.with_alpha(145),
            4.0,
            4.0,
        );
        c.draw_dashed_line(
            pr.x as f32,
            gy,
            pr.right() as f32,
            gy,
            0.9,
            theme.divider.with_alpha(145),
            4.0,
            4.0,
        );
    }
    c.draw_line(
        mx as f32,
        pr.y as f32,
        mx as f32,
        pr.bottom() as f32,
        1.4,
        theme.card_border,
    );
    c.draw_line(
        pr.x as f32,
        my as f32,
        pr.right() as f32,
        my as f32,
        1.4,
        theme.card_border,
    );

    // Outer frame border
    c.draw_rrect_grad(
        pr,
        12.0,
        Color::rgba(0, 0, 0, 0),
        Color::rgba(0, 0, 0, 0),
        Some((theme.card_border, 1.4)),
        None,
    );

    // Quadrant corner titles
    for &(_, tone, title, is_right, is_top) in &quads {
        if title.is_empty() {
            continue;
        }
        let tx = if is_right { pr.right() - 14.0 } else { pr.x + 14.0 };
        let ty = if is_top { pr.y + 24.0 } else { pr.bottom() - 14.0 };
        let align = if is_right { TextAlign::Right } else { TextAlign::Left };
        let pal = theme.resolve_tone(tone);
        c.draw_text(
            title,
            tx as f32,
            ty as f32,
            11.5,
            FontStyle::Bold,
            align,
            pal.badge_text,
        );
    }

    // X-axis poles & arrow
    let axis_y = pr.bottom() + 26.0;
    if !q.x_low.is_empty() {
        c.draw_text(
            &q.x_low,
            (pr.x + 4.0) as f32,
            axis_y as f32,
            11.5,
            FontStyle::Bold,
            TextAlign::Left,
            theme.text_secondary,
        );
    }
    if !q.x_high.is_empty() {
        c.draw_text(
            &q.x_high,
            (pr.right() - 4.0) as f32,
            axis_y as f32,
            11.5,
            FontStyle::Bold,
            TextAlign::Right,
            theme.text_primary,
        );
    }
    let ay = (axis_y - 4.0) as f32;
    c.draw_line((mx - 44.0) as f32, ay, (mx + 44.0) as f32, ay, 1.3, theme.text_muted);
    c.draw_line((mx + 39.0) as f32, ay - 4.0, (mx + 44.0) as f32, ay, 1.3, theme.text_muted);
    c.draw_line((mx + 39.0) as f32, ay + 4.0, (mx + 44.0) as f32, ay, 1.3, theme.text_muted);

    // Y-axis poles & arrow
    let y_lbl_x = (pr.x - 14.0) as f32;
    if !q.y_high.is_empty() {
        c.draw_text(
            &q.y_high,
            y_lbl_x,
            (pr.y + 18.0) as f32,
            11.5,
            FontStyle::Bold,
            TextAlign::Right,
            theme.text_primary,
        );
    }
    if !q.y_low.is_empty() {
        c.draw_text(
            &q.y_low,
            y_lbl_x,
            (pr.bottom() - 8.0) as f32,
            11.5,
            FontStyle::Bold,
            TextAlign::Right,
            theme.text_secondary,
        );
    }
    let vy_x = (pr.x - 24.0) as f32;
    c.draw_line(vy_x, (my + 42.0) as f32, vy_x, (my - 42.0) as f32, 1.3, theme.text_muted);
    c.draw_line(vy_x - 4.0, (my - 37.0) as f32, vy_x, (my - 42.0) as f32, 1.3, theme.text_muted);
    c.draw_line(vy_x + 4.0, (my - 37.0) as f32, vy_x, (my - 42.0) as f32, 1.3, theme.text_muted);

    // Plotted points & anti-overlap frosted labels
    for pt in &q.points {
        let col = pt
            .custom_color
            .as_deref()
            .and_then(Color::parse_css)
            .unwrap_or_else(|| theme.tone_color(pt.tone));
        if pt.leader_needed {
            c.draw_line(
                pt.pos.x as f32,
                pt.pos.y as f32,
                pt.label_rect.cx() as f32,
                pt.label_rect.cy() as f32,
                1.0,
                col.with_alpha(165),
            );
        }
        c.draw_circle(
            pt.pos.x as f32,
            pt.pos.y as f32,
            (pt.radius + 5.0) as f32,
            Some(col.with_alpha(62)),
            None,
        );
        c.draw_circle(
            pt.pos.x as f32,
            pt.pos.y as f32,
            pt.radius as f32,
            Some(col),
            Some((theme.bg, 1.8)),
        );
        let lr = pt.label_rect;
        let bg = theme.edge_label_bg.with_alpha(232);
        let bd = col.lerp(theme.card_border, 0.45);
        c.draw_rrect_grad(lr, 6.0, bg, bg, Some((bd, 1.0)), None);
        c.draw_text(
            &pt.label,
            lr.cx() as f32,
            (lr.cy() + 3.8) as f32,
            11.0,
            FontStyle::Bold,
            TextAlign::Center,
            theme.text_primary,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rulen_ast::{DiagramKind, LayoutEdge, LayoutNode, LayoutScene};

    fn sample_multilingual_scene() -> LayoutScene {
        LayoutScene {
            kind: DiagramKind::Flow,
            title: Some("Edge Gateway 网关 🚀".to_string()),
            subtitle: Some("Latin + 中文 + Emoji".to_string()),
            width: 420.0,
            height: 220.0,
            header_height: 68.0,
            nodes: vec![LayoutNode {
                id: "gw".to_string(),
                label: "Query API 查询 🔥".to_string(),
                subtitle: Some("QPS 10k · 零依赖".to_string()),
                badge: Some("v4.1".to_string()),
                shape: NodeShape::Card,
                icon: Some("server".to_string()),
                tone: Tone::Primary,
                custom_fill: None,
                custom_stroke: None,
                custom_text: None,
                custom_stroke_width: None,
                custom_dashed: false,
                parent: None,
                fields: Vec::new(),
                rect: Rect::new(60.0, 96.0, 260.0, 72.0),
                label_lines: vec!["Query API 查询 🔥".to_string()],
                subtitle_lines: vec!["QPS 10k · 零依赖".to_string()],
            }],
            edges: vec![LayoutEdge {
                id: 0,
                from: "gw".to_string(),
                to: "gw".to_string(),
                label: Some("TLS 1.3 🔒".to_string()),
                label_lines: vec!["TLS 1.3 🔒".to_string()],
                label_rect: Some(Rect::new(140.0, 178.0, 96.0, 22.0)),
                style: EdgeStyle::Solid,
                start_arrow: ArrowKind::None,
                end_arrow: ArrowKind::Filled,
                tone: Tone::Accent,
                custom_stroke: None,
                custom_stroke_width: None,
                points: vec![Point::new(320.0, 120.0), Point::new(360.0, 120.0), Point::new(360.0, 150.0)],
                corner_radius: 6.0,
                is_self_loop: true,
                is_back_edge: false,
                is_bezier: false,
                seq_num: None,
            }],
            ..LayoutScene::default()
        }
    }

    #[test]
    fn renders_valid_png_with_zero_system_fonts_fallback() {
        let scene = sample_multilingual_scene();
        let empty = FontStack::empty();
        let png = render_png_with_fonts(&scene, &Theme::linear_dark(), 1.0, &empty);
        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
        assert!(png.len() > 2000);
    }

    #[test]
    fn renders_valid_png_with_latin_only_fonts_for_cjk_and_emoji() {
        let scene = sample_multilingual_scene();
        let latin_only = FontStack::without_cjk();
        let png = render_png_with_fonts(&scene, &Theme::stripe_light(), 1.0, &latin_only);
        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
        assert!(png.len() > 2000);
    }
}
