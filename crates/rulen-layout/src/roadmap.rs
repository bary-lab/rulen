//! Dedicated studio layout engines for Mermaid `timeline` and `gantt` roadmap diagrams.

use std::collections::HashMap;

use rulen_ast::{
    Diagram, DiagramKind, LayoutGanttBar, LayoutGanttChart, LayoutRoadmapSection, LayoutScene,
    LayoutTimelineColumn, Point, Rect, Tone,
};

use crate::metrics::{max_lines_width, measure_line, wrap_text};

const SECTION_TONES: [Tone; 6] = [
    Tone::Primary,
    Tone::Accent,
    Tone::Success,
    Tone::Info,
    Tone::Warning,
    Tone::Danger,
];

/// Lay out a chronological `timeline` roadmap with section header bands, glowing spine,
/// period pills, and wrapped event cards.
pub fn layout_timeline(diag: &Diagram, seed: u64) -> LayoutScene {
    let header_height = match (&diag.title, &diag.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    if diag.timeline_periods.is_empty() {
        return LayoutScene {
            kind: DiagramKind::Timeline,
            title: diag.title.clone(),
            subtitle: diag.subtitle.clone(),
            width: 380.0,
            height: 200.0 + header_height,
            header_height,
            sketch: diag.sketch,
            seed_used: seed,
            ..LayoutScene::default()
        };
    }

    let margin_x = 44.0;
    let margin_top = 34.0 + header_height;
    let margin_bottom = 44.0;
    let col_gap = 26.0;
    let card_gap = 12.0;

    let has_sections = diag.timeline_periods.iter().any(|p| p.section.is_some());
    let section_band_h = if has_sections { 34.0 } else { 0.0 };
    let section_gap_below = if has_sections { 22.0 } else { 0.0 };
    let spine_y = margin_top + section_band_h + section_gap_below + 26.0;
    let cards_top = spine_y + 42.0;

    // Assign contiguous section tone indices
    let mut section_tones: Vec<Tone> = Vec::with_capacity(diag.timeline_periods.len());
    let mut last_sec: Option<&str> = None;
    let mut sec_idx: usize = 0;
    for (i, p) in diag.timeline_periods.iter().enumerate() {
        if i > 0 && p.section.as_deref() != last_sec {
            sec_idx += 1;
        }
        last_sec = p.section.as_deref();
        let tone = if has_sections {
            SECTION_TONES[sec_idx % SECTION_TONES.len()]
        } else {
            SECTION_TONES[i % SECTION_TONES.len()]
        };
        section_tones.push(tone);
    }

    // Measure column widths cleanly so bilingual CJK/English labels never clip
    let mut col_widths = Vec::with_capacity(diag.timeline_periods.len());
    for p in &diag.timeline_periods {
        let period_w = measure_line(&p.label, 12.5, true, false) + 34.0;
        let max_ev_w = p
            .events
            .iter()
            .map(|e| measure_line(e, 11.5, false, false) + 28.0)
            .fold(0.0_f64, f64::max)
            .min(228.0);
        col_widths.push(period_w.max(max_ev_w).clamp(156.0, 232.0).ceil());
    }

    let mut cols: Vec<LayoutTimelineColumn> = Vec::with_capacity(diag.timeline_periods.len());
    let mut cur_x = margin_x;
    let mut max_bottom = cards_top + 48.0;

    for (i, p) in diag.timeline_periods.iter().enumerate() {
        let cw = col_widths[i];
        let tone = section_tones[i];
        let pill_w = (measure_line(&p.label, 12.5, true, false) + 28.0).clamp(96.0, cw);
        let pill_h = 30.0;
        let period_rect = Rect::new(cur_x + (cw - pill_w) * 0.5, spine_y - pill_h * 0.5, pill_w, pill_h);

        let mut cards = Vec::with_capacity(p.events.len());
        let mut cy = cards_top;
        for ev in &p.events {
            let lines = wrap_text(ev, 11.5, false, false, cw - 24.0);
            let ch = ((lines.len().max(1) as f64) * 16.5 + 20.0).max(38.0).ceil();
            cards.push((Rect::new(cur_x, cy, cw, ch), lines));
            cy += ch + card_gap;
        }
        if let Some((last_r, _)) = cards.last() {
            max_bottom = max_bottom.max(last_r.bottom());
        }

        cols.push(LayoutTimelineColumn {
            section: p.section.clone(),
            period_label: p.label.clone(),
            period_rect,
            spine_y,
            tone,
            event_cards: cards,
        });

        cur_x += cw + col_gap;
    }

    // Build contiguous section header bands spanning their columns
    let mut sections: Vec<LayoutRoadmapSection> = Vec::new();
    if has_sections {
        let mut i = 0;
        while i < cols.len() {
            let sec_opt = cols[i].section.clone();
            let mut j = i + 1;
            while j < cols.len() && cols[j].section == sec_opt {
                j += 1;
            }
            if let Some(sec_label) = sec_opt {
                let x0 = cols[i]
                    .event_cards
                    .first()
                    .map(|(r, _)| r.x)
                    .unwrap_or(cols[i].period_rect.x);
                let x1 = cols[j - 1]
                    .event_cards
                    .first()
                    .map(|(r, _)| r.right())
                    .unwrap_or(cols[j - 1].period_rect.right());
                sections.push(LayoutRoadmapSection {
                    label: sec_label,
                    rect: Rect::new(x0, margin_top, (x1 - x0).max(120.0), section_band_h),
                    tone: cols[i].tone,
                });
            }
            i = j;
        }
    }

    let last_pill_right = cols
        .last()
        .map(|c| c.period_rect.right() + 38.0)
        .unwrap_or(margin_x + 240.0);
    let content_right = (cur_x - col_gap).max(last_pill_right).max(margin_x + 240.0);
    let min_title_w = diag
        .title
        .as_deref()
        .map(|t| measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);
    let width = (content_right + margin_x).max(min_title_w).ceil();
    let height = (max_bottom + margin_bottom).ceil();

    LayoutScene {
        kind: DiagramKind::Timeline,
        title: diag.title.clone(),
        subtitle: diag.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diag.sketch,
        timeline_sections: sections,
        timeline_cols: cols,
        seed_used: seed,
        ..LayoutScene::default()
    }
}

/// Lay out a scheduled `gantt` roadmap chart with calendar axis ticks, section headers,
/// status-styled rounded task bars, milestones, and dependency connectors.
pub fn layout_gantt(diag: &Diagram, seed: u64) -> LayoutScene {
    let header_height = match (&diag.title, &diag.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    if diag.gantt_tasks.is_empty() {
        return LayoutScene {
            kind: DiagramKind::Gantt,
            title: diag.title.clone(),
            subtitle: diag.subtitle.clone(),
            width: 420.0,
            height: 200.0 + header_height,
            header_height,
            sketch: diag.sketch,
            seed_used: seed,
            ..LayoutScene::default()
        };
    }

    let margin_x = 40.0;
    let margin_top = 30.0 + header_height;
    let margin_bottom = 42.0;

    // 1. Compute global timeline day range
    let mut min_day = f64::INFINITY;
    let mut max_day = f64::NEG_INFINITY;
    for t in &diag.gantt_tasks {
        min_day = min_day.min(t.start_day);
        max_day = max_day.max(t.start_day + t.duration_days);
    }
    if !min_day.is_finite() || !max_day.is_finite() {
        min_day = 0.0;
        max_day = 14.0;
    }
    let raw_span = (max_day - min_day).max(7.0);
    let axis_start = min_day;
    let axis_end = max_day + (raw_span * 0.08).max(2.0);
    let axis_span = (axis_end - axis_start).max(1.0);

    // 2. Measure left label column width cleanly
    let max_task_w = diag
        .gantt_tasks
        .iter()
        .map(|t| measure_line(&t.label, 12.0, false, false))
        .fold(140.0_f64, f64::max);
    let max_sec_w = diag
        .gantt_tasks
        .iter()
        .map(|t| measure_line(&t.section, 11.5, true, false))
        .fold(110.0_f64, f64::max);
    let label_col_w = (max_task_w.max(max_sec_w) + 38.0).clamp(180.0, 290.0).ceil();

    // Responsive chart grid width
    let grid_w = (raw_span * 15.0).clamp(560.0, 900.0).ceil();
    let chart_x = margin_x;
    let grid_x = chart_x + label_col_w;
    let axis_header_h = 38.0;
    let sec_row_h = 30.0;
    let task_row_h = 36.0;
    let bar_h = 22.0;

    let day_to_x = |d: f64| -> f64 { grid_x + ((d - axis_start) / axis_span) * grid_w };

    // 3. Build 5..9 clean time-axis ticks
    let tick_step = choose_tick_step(axis_span);
    let mut ticks = Vec::new();
    let mut d = axis_start;
    let mut last_tick_x = f64::NEG_INFINITY;
    while d <= axis_end + 0.01 && ticks.len() < 16 {
        let tx = day_to_x(d);
        if tx - last_tick_x >= 68.0 && tx <= grid_x + grid_w - 18.0 {
            let lbl = if diag.gantt_uses_dates {
                format_day_tick(d.round() as i64)
            } else {
                format!("Day {}", d.round() as i64)
            };
            ticks.push((tx, lbl));
            last_tick_x = tx;
        }
        d += tick_step;
    }

    // 4. Lay out sections and task rows vertically
    let mut sections: Vec<LayoutRoadmapSection> = Vec::new();
    let mut bars: Vec<LayoutGanttBar> = Vec::with_capacity(diag.gantt_tasks.len());
    let mut bar_by_id: HashMap<String, usize> = HashMap::new();

    let mut cur_y = margin_top + axis_header_h;
    let mut last_sec: Option<&str> = None;
    let mut sec_idx: usize = 0;

    for t in &diag.gantt_tasks {
        if last_sec != Some(t.section.as_str()) {
            if last_sec.is_some() {
                sec_idx += 1;
            }
            let tone = SECTION_TONES[sec_idx % SECTION_TONES.len()];
            sections.push(LayoutRoadmapSection {
                label: t.section.clone(),
                rect: Rect::new(chart_x, cur_y, label_col_w + grid_w, sec_row_h),
                tone,
            });
            cur_y += sec_row_h;
            last_sec = Some(t.section.as_str());
        }

        let tone = if t.is_crit {
            Tone::Danger
        } else {
            SECTION_TONES[sec_idx % SECTION_TONES.len()]
        };
        let row_rect = Rect::new(chart_x, cur_y, label_col_w + grid_w, task_row_h);
        let x0 = day_to_x(t.start_day);
        let x1 = day_to_x(t.start_day + t.duration_days);
        let bar_rect = if t.is_milestone {
            Rect::new(x0 - 8.0, cur_y + (task_row_h - 16.0) * 0.5, 16.0, 16.0)
        } else {
            Rect::new(x0, cur_y + (task_row_h - bar_h) * 0.5, (x1 - x0).max(16.0), bar_h)
        };
        let meta_label = if t.is_milestone {
            t.start_label.clone()
        } else if t.duration_days >= 1.0 {
            format!("{:.0}d", t.duration_days.round())
        } else {
            format!("{:.0}h", (t.duration_days * 24.0).round())
        };

        let bar_idx = bars.len();
        bar_by_id.insert(t.id.clone(), bar_idx);
        bars.push(LayoutGanttBar {
            id: t.id.clone(),
            label: t.label.clone(),
            row_rect,
            bar_rect,
            tone,
            status: t.status,
            is_crit: t.is_crit,
            is_milestone: t.is_milestone,
            meta_label,
        });
        cur_y += task_row_h;
    }

    // 5. Dependency connectors for `after <id>` relationships
    let mut deps = Vec::new();
    for (idx, t) in diag.gantt_tasks.iter().enumerate() {
        if let Some(ref dep_id) = t.after
            && let Some(&prev_idx) = bar_by_id.get(dep_id)
            && prev_idx != idx
        {
            let from_b = &bars[prev_idx];
            let to_b = &bars[idx];
            let p0 = Point::new(
                (from_b.bar_rect.right() - 8.0).max(from_b.bar_rect.cx()),
                from_b.bar_rect.bottom(),
            );
            let p1 = Point::new(to_b.bar_rect.x, to_b.bar_rect.cy());
            deps.push((p0, p1, to_b.tone));
        }
    }

    let chart_rect = Rect::new(chart_x, margin_top, label_col_w + grid_w, cur_y - margin_top);
    let min_title_w = diag
        .title
        .as_deref()
        .map(|t| measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);

    // Ensure right-hand meta labels on the latest bars stay comfortably inside canvas
    let mut max_right = chart_rect.right();
    for b in &bars {
        let mw = measure_line(&b.meta_label, 10.0, false, true);
        max_right = max_right.max(b.bar_rect.right() + mw + 16.0);
    }
    let width = (max_right + margin_x).max(min_title_w).ceil();
    let height = (chart_rect.bottom() + margin_bottom).ceil();

    // Suppress unused helper warning if wrap_text/max_lines_width used only by timeline
    let _ = max_lines_width(&[], 11.0, false, false);

    LayoutScene {
        kind: DiagramKind::Gantt,
        title: diag.title.clone(),
        subtitle: diag.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diag.sketch,
        gantt: Some(LayoutGanttChart {
            chart_rect,
            label_col_w,
            header_h: axis_header_h,
            ticks,
            sections,
            bars,
            deps,
        }),
        seed_used: seed,
        ..LayoutScene::default()
    }
}

fn choose_tick_step(span_days: f64) -> f64 {
    for &step in &[1.0, 2.0, 3.0, 5.0, 7.0, 14.0, 30.0, 60.0, 90.0, 180.0, 365.0] {
        if span_days / step <= 9.0 {
            return step;
        }
    }
    (span_days / 7.0).ceil()
}

fn format_day_tick(z: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let mon = MONTHS.get(m.saturating_sub(1) as usize).copied().unwrap_or("Jan");
    format!("{mon} {d:02}")
}
