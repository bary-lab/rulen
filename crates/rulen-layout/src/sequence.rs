//! Dedicated Sequence Diagram layout engine supporting lifelines, stacked activations,
//! self-calls, nested `alt`/`opt`/`loop`/`par` fragments, and notes.

use std::collections::HashMap;

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, LayoutActivation, LayoutDivider, LayoutEdge, LayoutLifeline,
    LayoutNote, LayoutScene, LayoutSeqBlock, NoteSide, Point, Rect, SeqBlockKind, SeqEvent, Tone,
};

use crate::metrics::{max_lines_width, measure_edge_label, measure_line, wrap_text};

pub fn layout_sequence(diag: &Diagram, seed: u64) -> LayoutScene {
    let header_height = match (&diag.title, &diag.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    if diag.participants.is_empty() {
        return LayoutScene {
            kind: DiagramKind::Sequence,
            title: diag.title.clone(),
            subtitle: diag.subtitle.clone(),
            width: 360.0,
            height: 200.0,
            header_height,
            seed_used: seed,
            ..LayoutScene::default()
        };
    }

    let p_count = diag.participants.len();
    let p_index: HashMap<&str, usize> = diag
        .participants
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), i))
        .collect();

    // 1. Measure each participant header box
    let mut box_w = vec![0.0_f64; p_count];
    let mut box_h = 56.0_f64;
    for (i, p) in diag.participants.iter().enumerate() {
        let icon_w = if p.icon.is_some() { 30.0 } else { 0.0 };
        let title_w = measure_line(&p.label, 13.0, true, false);
        let sub_w = p
            .subtitle
            .as_deref()
            .map(|s| measure_line(s, 10.5, false, false))
            .unwrap_or(0.0);
        if p.subtitle.is_some() {
            box_h = box_h.max(64.0);
        }
        box_w[i] = (title_w.max(sub_w) + icon_w + 34.0).max(128.0).ceil();
    }

    // 2. Compute minimum center-to-center gap between adjacent lifelines (i -> i+1)
    // taking into account header widths AND message labels spanning adjacent lifelines!
    let mut gap = vec![0.0_f64; p_count.saturating_sub(1)];
    for i in 0..gap.len() {
        gap[i] = (box_w[i] + box_w[i + 1]) * 0.5 + 44.0;
    }

    for ev in &diag.seq_events {
        if let SeqEvent::Message {
            from, to, label, ..
        } = ev
            && let (Some(&fi), Some(&ti)) = (p_index.get(from.as_str()), p_index.get(to.as_str()))
        {
            let (lw, _, _) = measure_edge_label(label);
            if fi == ti {
                // Self-call extends right of lifeline `fi`
                if fi < gap.len() {
                    gap[fi] = gap[fi].max(lw + 92.0);
                }
            } else {
                let lo = fi.min(ti);
                let hi = fi.max(ti);
                let span = hi - lo;
                let needed = lw + 58.0;
                let per_gap = needed / (span as f64);
                for g in &mut gap[lo..hi] {
                    *g = g.max(per_gap);
                }
            }
        }
    }

    // Assign X center positions for lifelines
    let margin_left = 56.0;
    let margin_right = 56.0;
    let mut xs = vec![0.0_f64; p_count];
    xs[0] = margin_left + box_w[0] * 0.5;
    for i in 1..p_count {
        xs[i] = xs[i - 1] + gap[i - 1];
    }

    // 3. Walk timeline events vertically
    let top_box_y = 34.0 + header_height;
    let mut cur_y = top_box_y + box_h + 34.0;

    let mut edges: Vec<LayoutEdge> = Vec::new();
    let mut notes: Vec<LayoutNote> = Vec::new();
    let mut activations: Vec<LayoutActivation> = Vec::new();
    let mut seq_blocks: Vec<LayoutSeqBlock> = Vec::new();
    let mut dividers: Vec<LayoutDivider> = Vec::new();
    let mut msg_counter: usize = 0;

    // Open activation stack per participant: Vec<(start_y, tone)>
    let mut open_acts: HashMap<String, Vec<(f64, Tone)>> = HashMap::new();

    struct OpenBlock {
        kind: SeqBlockKind,
        label: String,
        start_y: f64,
        min_x: f64,
        max_x: f64,
        dividers: Vec<(f64, String)>,
        depth: usize,
    }
    let mut block_stack: Vec<OpenBlock> = Vec::new();

    let mut max_right_seen = xs[p_count - 1] + box_w[p_count - 1] * 0.5;
    let mut min_left_seen = xs[0] - box_w[0] * 0.5;

    for ev in &diag.seq_events {
        match ev {
            SeqEvent::Activate(who) => {
                let tone = p_index
                    .get(who.as_str())
                    .map(|&i| diag.participants[i].tone)
                    .unwrap_or(Tone::Primary);
                open_acts
                    .entry(who.clone())
                    .or_default()
                    .push((cur_y - 10.0, tone));
            }
            SeqEvent::Deactivate(who) => {
                if let Some(stack) = open_acts.get_mut(who)
                    && let Some((start_y, tone)) = stack.pop()
                    && let Some(&pi) = p_index.get(who.as_str())
                {
                    let depth = stack.len();
                    let bar_w = 12.0;
                    let bx = xs[pi] - bar_w * 0.5 + (depth as f64) * 5.0;
                    activations.push(LayoutActivation {
                        participant: who.clone(),
                        rect: Rect::new(bx, start_y, bar_w, (cur_y - start_y).max(22.0)),
                        tone,
                        depth,
                    });
                }
            }
            SeqEvent::BlockStart { kind, label } => {
                let depth = block_stack.len();
                cur_y += 14.0;
                block_stack.push(OpenBlock {
                    kind: *kind,
                    label: label.clone(),
                    start_y: cur_y,
                    min_x: f64::INFINITY,
                    max_x: f64::NEG_INFINITY,
                    dividers: Vec::new(),
                    depth,
                });
                cur_y += 38.0; // Space for fragment header tab
            }
            SeqEvent::BlockDivider { label } => {
                cur_y += 12.0;
                if let Some(blk) = block_stack.last_mut() {
                    blk.dividers.push((cur_y, label.clone()));
                }
                cur_y += 30.0;
            }
            SeqEvent::BlockEnd => {
                cur_y += 14.0;
                if let Some(blk) = block_stack.pop() {
                    let pad = 28.0 + (blk.depth as f64) * 10.0;
                    let bx0 = if blk.min_x.is_finite() {
                        (blk.min_x - pad).max(18.0)
                    } else {
                        xs[0] - 40.0
                    };
                    let bx1 = if blk.max_x.is_finite() {
                        blk.max_x + pad
                    } else {
                        xs[p_count - 1] + 40.0
                    };
                    let rect = Rect::new(bx0, blk.start_y, (bx1 - bx0).max(160.0), cur_y - blk.start_y);
                    let tab_w = measure_line(blk.kind.tag(), 10.0, true, true) + 22.0;
                    let tab_rect = Rect::new(rect.x, rect.y, tab_w, 22.0);
                    // Ensure fragment header & branch pills clear the left-side activation bar cleanly
                    // without ever jumping across unrelated lifelines on the right!
                    let hdr_pill_w = measure_line(&format!("[{}]", blk.label), 11.0, true, false) + 18.0;
                    let max_div_w = blk
                        .dividers
                        .iter()
                        .map(|(_, dl)| measure_line(&format!("else [{dl}]"), 10.8, true, false) + 18.0)
                        .fold(64.0_f64, f64::max);
                    let mut label_x = tab_rect.right() + 6.0;
                    let mut divider_label_x = rect.x + 10.0;
                    for &lx in &xs {
                        if lx >= rect.x && lx <= label_x + 48.0 && label_x < lx + 14.0 {
                            label_x = (lx + 16.0).min((rect.right() - hdr_pill_w - 8.0).max(tab_rect.right() + 6.0));
                            break;
                        }
                    }
                    for &lx in &xs {
                        if lx >= rect.x && lx <= divider_label_x + 70.0 && divider_label_x < lx + 14.0 {
                            divider_label_x = (lx + 16.0).min((rect.right() - max_div_w - 8.0).max(rect.x + 10.0));
                            break;
                        }
                    }

                    // Propagate span to parent block
                    if let Some(parent) = block_stack.last_mut() {
                        parent.min_x = parent.min_x.min(rect.x);
                        parent.max_x = parent.max_x.max(rect.right());
                    }
                    min_left_seen = min_left_seen.min(rect.x);
                    max_right_seen = max_right_seen.max(rect.right());

                    seq_blocks.push(LayoutSeqBlock {
                        kind: blk.kind,
                        label: blk.label,
                        rect,
                        tab_rect,
                        label_x,
                        divider_label_x,
                        dividers: blk.dividers,
                    });
                }
                cur_y += 16.0;
            }
            SeqEvent::Divider(label) => {
                cur_y += 14.0;
                dividers.push(LayoutDivider {
                    y: cur_y + 12.0,
                    x0: xs[0] - box_w[0] * 0.45,
                    x1: xs[p_count - 1] + box_w[p_count - 1] * 0.45,
                    label: label.clone(),
                });
                cur_y += 38.0;
            }
            SeqEvent::Note {
                side,
                participants,
                text,
                tone,
            } => {
                let lines = wrap_text(text, 11.0, false, false, 210.0);
                let nw = (max_lines_width(&lines, 11.0, false, false) + 26.0).max(110.0);
                let nh = (lines.len().max(1) as f64) * 15.5 + 16.0;
                let idxs: Vec<usize> = participants
                    .iter()
                    .filter_map(|id| p_index.get(id.as_str()).copied())
                    .collect();
                let nx = if idxs.is_empty() {
                    xs[0] - nw * 0.5
                } else {
                    match side {
                        NoteSide::Over => {
                            let lo = idxs.iter().copied().min().unwrap();
                            let hi = idxs.iter().copied().max().unwrap();
                            let span_w = (xs[hi] - xs[lo]) + 46.0;
                            let final_w = nw.max(span_w.min(340.0));
                            0.5 * (xs[lo] + xs[hi]) - final_w * 0.5
                        }
                        NoteSide::Right => xs[idxs[0]] + 18.0,
                        NoteSide::Left => xs[idxs[0]] - nw - 18.0,
                    }
                };
                let rect = Rect::new(nx, cur_y, nw, nh);
                for blk in &mut block_stack {
                    blk.min_x = blk.min_x.min(rect.x);
                    blk.max_x = blk.max_x.max(rect.right());
                }
                min_left_seen = min_left_seen.min(rect.x);
                max_right_seen = max_right_seen.max(rect.right());
                notes.push(LayoutNote {
                    rect,
                    lines,
                    tone: *tone,
                });
                cur_y += nh + 20.0;
            }
            SeqEvent::Message {
                from,
                to,
                label,
                style,
                arrow,
                tone,
                activate_target,
                deactivate_source,
            } => {
                let (Some(&fi), Some(&ti)) =
                    (p_index.get(from.as_str()), p_index.get(to.as_str()))
                else {
                    continue;
                };
                msg_counter += 1;
                let seq_num = diag.autonumber.then_some(msg_counter);
                let num_extra_w = if seq_num.is_some() { 22.0 } else { 0.0 };
                let (lw, lh, lines) = if label.is_empty() {
                    if seq_num.is_some() {
                        (26.0, 22.0, Vec::new())
                    } else {
                        (0.0, 0.0, Vec::new())
                    }
                } else {
                    let (w, h, ls) = measure_edge_label(label);
                    (w + num_extra_w, h.max(24.0), ls)
                };

                let from_depth = open_acts.get(from).map(|s| s.len()).unwrap_or(0);
                let to_depth = open_acts.get(to).map(|s| s.len()).unwrap_or(0);
                let from_half = if from_depth > 0 { 6.0 + (from_depth - 1) as f64 * 5.0 } else { 0.0 };
                let to_half = if to_depth > 0 { 6.0 + (to_depth - 1) as f64 * 5.0 } else { 0.0 };

                if fi == ti {
                    // Self-message loop
                    let y0 = cur_y + 6.0;
                    let loop_h = lh.max(24.0) + 12.0;
                    let loop_w = 42.0;
                    let sx = xs[fi] + from_half;
                    let pts = vec![
                        Point::new(sx, y0),
                        Point::new(sx + loop_w, y0),
                        Point::new(sx + loop_w, y0 + loop_h),
                        Point::new(sx, y0 + loop_h),
                    ];
                    let lrect = if lw > 0.0 {
                        Some(Rect::new(sx + loop_w + 8.0, y0 + (loop_h - lh) * 0.5, lw, lh))
                    } else {
                        None
                    };
                    let right_edge = lrect.map(|r| r.right()).unwrap_or(sx + loop_w);
                    for blk in &mut block_stack {
                        blk.min_x = blk.min_x.min(xs[fi] - 24.0);
                        blk.max_x = blk.max_x.max(right_edge + 12.0);
                    }
                    max_right_seen = max_right_seen.max(right_edge);

                    edges.push(LayoutEdge {
                        id: edges.len(),
                        from: from.clone(),
                        to: to.clone(),
                        label: (!label.is_empty()).then(|| label.clone()),
                        label_lines: lines,
                        label_rect: lrect,
                        style: *style,
                        start_arrow: ArrowKind::None,
                        end_arrow: *arrow,
                        tone: *tone,
                        custom_stroke: None,
                        custom_stroke_width: None,
                        points: pts,
                        corner_radius: 8.0,
                        is_self_loop: true,
                        is_back_edge: false,
                        is_bezier: false,
                        seq_num,
                    });
                    cur_y += loop_h + 24.0;
                } else {
                    let going_right = ti > fi;
                    let x0 = if going_right {
                        xs[fi] + from_half
                    } else {
                        xs[fi] - from_half
                    };
                    let x1 = if going_right {
                        xs[ti] - to_half
                    } else {
                        xs[ti] + to_half
                    };

                    // Place label cleanly above the horizontal message arrow
                    let arrow_y = cur_y + lh + 10.0;
                    let lrect = if lw > 0.0 {
                        Some(Rect::new(0.5 * (x0 + x1) - lw * 0.5, arrow_y - lh - 6.0, lw, lh))
                    } else {
                        None
                    };
                    for blk in &mut block_stack {
                        blk.min_x = blk.min_x.min(xs[fi].min(xs[ti]) - 24.0);
                        blk.max_x = blk.max_x.max(xs[fi].max(xs[ti]) + 24.0);
                        if let Some(lr) = lrect {
                            blk.min_x = blk.min_x.min(lr.x - 10.0);
                            blk.max_x = blk.max_x.max(lr.right() + 10.0);
                        }
                    }

                    edges.push(LayoutEdge {
                        id: edges.len(),
                        from: from.clone(),
                        to: to.clone(),
                        label: (!label.is_empty()).then(|| label.clone()),
                        label_lines: lines,
                        label_rect: lrect,
                        style: *style,
                        start_arrow: ArrowKind::None,
                        end_arrow: *arrow,
                        tone: *tone,
                        custom_stroke: None,
                        custom_stroke_width: None,
                        points: vec![Point::new(x0, arrow_y), Point::new(x1, arrow_y)],
                        corner_radius: 0.0,
                        is_self_loop: false,
                        is_back_edge: !going_right,
                        is_bezier: false,
                        seq_num,
                    });

                    if *activate_target {
                        let t_tone = diag.participants[ti].tone;
                        open_acts
                            .entry(to.clone())
                            .or_default()
                            .push((arrow_y, if t_tone == Tone::Neutral { Tone::Primary } else { t_tone }));
                    }
                    if *deactivate_source
                        && let Some(stack) = open_acts.get_mut(from)
                        && let Some((start_y, a_tone)) = stack.pop()
                    {
                        let depth = stack.len();
                        let bar_w = 12.0;
                        let bx = xs[fi] - bar_w * 0.5 + (depth as f64) * 5.0;
                        activations.push(LayoutActivation {
                            participant: from.clone(),
                            rect: Rect::new(bx, start_y, bar_w, (arrow_y - start_y).max(20.0)),
                            tone: a_tone,
                            depth,
                        });
                    }

                    cur_y = arrow_y + 24.0;
                }
            }
        }
    }

    // Close any still-open activation bars cleanly at the bottom
    let end_line_y = cur_y + 18.0;
    for (who, mut stack) in open_acts {
        if let Some(&pi) = p_index.get(who.as_str()) {
            while let Some((start_y, tone)) = stack.pop() {
                let depth = stack.len();
                let bar_w = 12.0;
                let bx = xs[pi] - bar_w * 0.5 + (depth as f64) * 5.0;
                activations.push(LayoutActivation {
                    participant: who.clone(),
                    rect: Rect::new(bx, start_y, bar_w, (end_line_y - 10.0 - start_y).max(20.0)),
                    tone,
                    depth,
                });
            }
        }
    }

    // Shift everything right if any left note or fragment extended below margin_left
    let shift_x = (margin_left - min_left_seen).max(0.0);
    if shift_x > 0.0 {
        for x in &mut xs {
            *x += shift_x;
        }
        for e in &mut edges {
            for p in &mut e.points {
                p.x += shift_x;
            }
            if let Some(ref mut lr) = e.label_rect {
                lr.x += shift_x;
            }
        }
        for a in &mut activations {
            a.rect.x += shift_x;
        }
        for b in &mut seq_blocks {
            b.rect.x += shift_x;
            b.tab_rect.x += shift_x;
            b.label_x += shift_x;
            b.divider_label_x += shift_x;
        }
        for d in &mut dividers {
            d.x0 += shift_x;
            d.x1 += shift_x;
        }
        for n in &mut notes {
            n.rect.x += shift_x;
        }
        max_right_seen += shift_x;
    }

    let bot_box_y = end_line_y;
    let lifelines: Vec<LayoutLifeline> = diag
        .participants
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let w = box_w[i];
            LayoutLifeline {
                id: p.id.clone(),
                label: p.label.clone(),
                subtitle: p.subtitle.clone(),
                icon: p.icon.clone(),
                tone: p.tone,
                is_actor: p.is_actor,
                x: xs[i],
                top_rect: Rect::new(xs[i] - w * 0.5, top_box_y, w, box_h),
                bottom_rect: Rect::new(xs[i] - w * 0.5, bot_box_y, w, box_h * 0.78),
                line_y_start: top_box_y + box_h,
                line_y_end: bot_box_y,
            }
        })
        .collect();

    // Draw outer blocks before inner blocks (largest area first)
    seq_blocks.sort_by(|a, b| {
        (b.rect.w * b.rect.h)
            .partial_cmp(&(a.rect.w * a.rect.h))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let min_title_w = diag
        .title
        .as_deref()
        .map(|t| measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);
    let legend_items = if diag.legend {
        crate::collect_auto_legend(&[], &edges)
    } else {
        Vec::new()
    };
    let legend_extra = if legend_items.is_empty() { 0.0 } else { 50.0 };
    let width = (max_right_seen + margin_right).max(min_title_w).ceil();
    let height = (bot_box_y + box_h * 0.78 + 38.0 + legend_extra).ceil();

    LayoutScene {
        kind: DiagramKind::Sequence,
        title: diag.title.clone(),
        subtitle: diag.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diag.sketch,
        legend_items,
        groups: Vec::new(),
        nodes: Vec::new(),
        edges,
        lifelines,
        activations,
        seq_blocks,
        dividers,
        notes,
        timeline_sections: Vec::new(),
        timeline_cols: Vec::new(),
        gantt: None,
        pie: None,
        quadrant: None,
        seed_used: seed,
    }
}
