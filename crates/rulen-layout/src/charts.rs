//! Studio chart layout engines for Mermaid `pie` (donut) and `quadrantChart` dialects.

use std::f64::consts::{FRAC_PI_2, TAU};

use rulen_ast::{
    Diagram, DiagramKind, LayoutPieChart, LayoutPieSlice, LayoutQuadrantChart, LayoutQuadrantPoint,
    LayoutScene, Point, Rect, Tone,
};

use crate::metrics::measure_line;

const PIE_TONES: [Tone; 6] = [
    Tone::Primary,
    Tone::Accent,
    Tone::Success,
    Tone::Warning,
    Tone::Info,
    Tone::Danger,
];

/// Lay out a Mermaid `pie` / donut chart with percentage callouts and a right-hand studio legend card.
pub fn layout_pie(diag: &Diagram, seed: u64) -> LayoutScene {
    let header_height = match (&diag.title, &diag.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    let total: f64 = diag
        .pie_slices
        .iter()
        .filter(|s| s.value.is_finite() && s.value > 0.0)
        .map(|s| s.value)
        .sum();

    if diag.pie_slices.is_empty() || total <= 0.0 {
        return LayoutScene {
            kind: DiagramKind::Pie,
            title: diag.title.clone(),
            subtitle: diag.subtitle.clone(),
            width: 420.0,
            height: 220.0 + header_height,
            header_height,
            sketch: diag.sketch,
            seed_used: seed,
            ..LayoutScene::default()
        };
    }

    let outer_r = 148.0_f64;
    let inner_r = 74.0_f64;
    let margin_x = 46.0;
    let margin_top = 34.0 + header_height;
    let margin_bottom = 42.0;

    let row_h = 30.0;
    let legend_pad_y = 14.0;
    let legend_h = (diag.pie_slices.len() as f64) * row_h + legend_pad_y * 2.0;
    let donut_d = outer_r * 2.0;
    let body_h = donut_d.max(legend_h);

    let center = Point::new(margin_x + outer_r + 12.0, margin_top + body_h * 0.5);
    let legend_x = center.x + outer_r + 52.0;

    let max_lbl_w = diag
        .pie_slices
        .iter()
        .map(|s| measure_line(&s.label, 12.2, true, false))
        .fold(110.0_f64, f64::max)
        .min(240.0);
    let val_col_w = if diag.pie_show_data { 116.0 } else { 58.0 };
    let legend_w = (36.0 + max_lbl_w + 18.0 + val_col_w + 16.0).max(230.0);
    let legend_y = center.y - legend_h * 0.5;
    let legend_box = Rect::new(legend_x, legend_y, legend_w, legend_h);

    let mut angle = -FRAC_PI_2;
    let mid_r = (outer_r + inner_r) * 0.5;
    let mut slices = Vec::with_capacity(diag.pie_slices.len());

    for (idx, s) in diag.pie_slices.iter().enumerate() {
        let frac = (s.value / total).clamp(0.0, 1.0);
        let sweep = frac * TAU;
        let end_angle = angle + sweep;
        let mid_angle = angle + sweep * 0.5;
        let label_pos = Point::new(
            center.x + mid_r * mid_angle.cos(),
            center.y + mid_r * mid_angle.sin(),
        );
        let ry = legend_y + legend_pad_y + (idx as f64) * row_h;
        slices.push(LayoutPieSlice {
            label: s.label.clone(),
            value: s.value,
            percent: frac * 100.0,
            start_angle: angle,
            end_angle,
            tone: PIE_TONES[idx % PIE_TONES.len()],
            palette_idx: idx,
            label_pos,
            legend_rect: Rect::new(legend_x + 12.0, ry, legend_w - 24.0, row_h),
        });
        angle = end_angle;
    }

    let min_title_w = diag
        .title
        .as_deref()
        .map(|t| measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);
    let width = (legend_box.right() + margin_x).max(min_title_w).ceil();
    let height = (margin_top + body_h + margin_bottom).ceil();

    LayoutScene {
        kind: DiagramKind::Pie,
        title: diag.title.clone(),
        subtitle: diag.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diag.sketch,
        pie: Some(LayoutPieChart {
            center,
            outer_r,
            inner_r,
            total,
            show_data: diag.pie_show_data,
            legend_box,
            slices,
        }),
        seed_used: seed,
        ..LayoutScene::default()
    }
}

/// Lay out a Mermaid `quadrantChart` with tinted quadrants, pole axes, and anti-overlap point labels.
pub fn layout_quadrant(diag: &Diagram, seed: u64) -> LayoutScene {
    let header_height = match (&diag.title, &diag.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    let spec = diag.quadrant.clone().unwrap_or_default();

    let y_pole_w = measure_line(&spec.y_low, 11.5, true, false)
        .max(measure_line(&spec.y_high, 11.5, true, false))
        .clamp(78.0, 156.0);
    let left_margin = 34.0 + y_pole_w + 18.0;
    let right_margin = 46.0;
    let top_margin = 34.0 + header_height;
    let bottom_margin = 66.0;

    let plot_w = 580.0;
    let plot_h = 430.0;
    let plot_rect = Rect::new(left_margin, top_margin, plot_w, plot_h);
    let inner = plot_rect.inset(30.0);

    // Reserve the 4 corner quadrant title banners so point labels never collide with them
    let corner_obstacles = build_quadrant_title_boxes(plot_rect, &spec);

    // Map all point positions first so label placement avoids every plotted dot too
    let raw_pts: Vec<(usize, Point, f64, Tone)> = spec
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let x = p.x.clamp(0.0, 1.0);
            let y = p.y.clamp(0.0, 1.0);
            let px = inner.x + x * inner.w;
            let py = inner.bottom() - y * inner.h;
            let tone = match (x >= 0.5, y >= 0.5) {
                (true, true) => Tone::Success,   // Q1: top-right (Leaders)
                (false, true) => Tone::Info,     // Q2: top-left (Challengers)
                (false, false) => Tone::Muted,   // Q3: bottom-left (Niche)
                (true, false) => Tone::Warning,  // Q4: bottom-right (Visionaries)
            };
            let radius = p.radius.unwrap_or(7.0);
            (i, Point::new(px, py), radius, tone)
        })
        .collect();

    let dot_rects: Vec<Rect> = raw_pts
        .iter()
        .map(|&(_, pos, r, _)| Rect::new(pos.x - r - 2.0, pos.y - r - 2.0, (r + 2.0) * 2.0, (r + 2.0) * 2.0))
        .collect();

    // Place point labels with multi-ring 8-direction anti-overlap search
    let mut placed_labels: Vec<Rect> = Vec::with_capacity(spec.points.len());
    let mut out_points = Vec::with_capacity(spec.points.len());
    let safe_bounds = plot_rect.inset(8.0);

    for &(idx, pos, radius, tone) in &raw_pts {
        let p = &spec.points[idx];
        let lw = (measure_line(&p.label, 11.0, true, false) + 16.0).clamp(42.0, 180.0);
        let lh = 22.0;

        let mut best_rect = Rect::new(pos.x - lw * 0.5, pos.y - radius - lh - 6.0, lw, lh);
        let mut best_cost = f64::INFINITY;

        for ring in 0..3 {
            let pad = radius + 7.0 + (ring as f64) * 14.0;
            let candidates = [
                // Above (preferred)
                (Rect::new(pos.x - lw * 0.5, pos.y - pad - lh, lw, lh), -2.5),
                // Below
                (Rect::new(pos.x - lw * 0.5, pos.y + pad, lw, lh), -1.0),
                // Right
                (Rect::new(pos.x + pad, pos.y - lh * 0.5, lw, lh), -0.8),
                // Left
                (Rect::new(pos.x - pad - lw, pos.y - lh * 0.5, lw, lh), -0.8),
                // Top-Right
                (Rect::new(pos.x + pad * 0.72, pos.y - pad * 0.72 - lh, lw, lh), 0.5),
                // Top-Left
                (Rect::new(pos.x - pad * 0.72 - lw, pos.y - pad * 0.72 - lh, lw, lh), 0.5),
                // Bottom-Right
                (Rect::new(pos.x + pad * 0.72, pos.y + pad * 0.72, lw, lh), 0.8),
                // Bottom-Left
                (Rect::new(pos.x - pad * 0.72 - lw, pos.y + pad * 0.72, lw, lh), 0.8),
            ];

            for (cand, pref) in candidates {
                let mut cost = pref + (ring as f64) * 18.0;

                // Keep cleanly inside plot bounds
                if cand.x < safe_bounds.x
                    || cand.right() > safe_bounds.right()
                    || cand.y < safe_bounds.y
                    || cand.bottom() > safe_bounds.bottom()
                {
                    cost += 8_000.0;
                }
                // Avoid other placed labels
                for prev in &placed_labels {
                    if cand.expand(2.0).intersects(*prev) {
                        cost += 12_000.0 + cand.overlap_area(*prev) * 10.0;
                    }
                }
                // Avoid any plotted dot
                for dr in &dot_rects {
                    if cand.intersects(*dr) {
                        cost += 6_000.0;
                    }
                }
                // Avoid corner quadrant titles
                for co in &corner_obstacles {
                    if cand.expand(2.0).intersects(*co) {
                        cost += 4_000.0;
                    }
                }

                if cost < best_cost {
                    best_cost = cost;
                    best_rect = cand;
                }
            }
            if best_cost < 100.0 {
                break;
            }
        }

        // Clamp final rect strictly inside plot bounds as a last resort
        best_rect.x = best_rect
            .x
            .clamp(safe_bounds.x, (safe_bounds.right() - best_rect.w).max(safe_bounds.x));
        best_rect.y = best_rect
            .y
            .clamp(safe_bounds.y, (safe_bounds.bottom() - best_rect.h).max(safe_bounds.y));

        let nearest_x = pos.x.clamp(best_rect.x, best_rect.right());
        let nearest_y = pos.y.clamp(best_rect.y, best_rect.bottom());
        let gap_dist = pos.dist(Point::new(nearest_x, nearest_y)) - radius;
        let leader_needed = gap_dist > 12.0;

        placed_labels.push(best_rect);
        out_points.push(LayoutQuadrantPoint {
            label: p.label.clone(),
            x_norm: p.x.clamp(0.0, 1.0),
            y_norm: p.y.clamp(0.0, 1.0),
            pos,
            radius,
            tone,
            custom_color: p.custom_color.clone(),
            label_rect: best_rect,
            leader_needed,
        });
    }

    let min_title_w = diag
        .title
        .as_deref()
        .map(|t| measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);
    let width = (plot_rect.right() + right_margin).max(min_title_w).ceil();
    let height = (plot_rect.bottom() + bottom_margin).ceil();

    LayoutScene {
        kind: DiagramKind::Quadrant,
        title: diag.title.clone(),
        subtitle: diag.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diag.sketch,
        quadrant: Some(LayoutQuadrantChart {
            plot_rect,
            x_low: spec.x_low,
            x_high: spec.x_high,
            y_low: spec.y_low,
            y_high: spec.y_high,
            q1: spec.q1,
            q2: spec.q2,
            q3: spec.q3,
            q4: spec.q4,
            points: out_points,
        }),
        seed_used: seed,
        ..LayoutScene::default()
    }
}

fn build_quadrant_title_boxes(plot: Rect, spec: &rulen_ast::QuadrantSpec) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let h = 24.0;
    if !spec.q2.is_empty() {
        let w = measure_line(&spec.q2, 11.5, true, false) + 20.0;
        boxes.push(Rect::new(plot.x + 12.0, plot.y + 10.0, w, h));
    }
    if !spec.q1.is_empty() {
        let w = measure_line(&spec.q1, 11.5, true, false) + 20.0;
        boxes.push(Rect::new(plot.right() - w - 12.0, plot.y + 10.0, w, h));
    }
    if !spec.q3.is_empty() {
        let w = measure_line(&spec.q3, 11.5, true, false) + 20.0;
        boxes.push(Rect::new(plot.x + 12.0, plot.bottom() - h - 10.0, w, h));
    }
    if !spec.q4.is_empty() {
        let w = measure_line(&spec.q4, 11.5, true, false) + 20.0;
        boxes.push(Rect::new(plot.right() - w - 12.0, plot.bottom() - h - 10.0, w, h));
    }
    boxes
}
