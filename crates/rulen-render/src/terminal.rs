//! Terminal Unicode box-drawing and pure 7-bit ASCII diagram renderer for `rulen`
//! with 4-bit junction mask resolution (`┌┐└┘├┤┬┴┼`), clean arrowheads, and box-safe edge labels.

use rulen_ast::{ArrowKind, DiagramKind, EdgeStyle, LayoutScene, NodeShape, Rect};

const DIR_UP: u8 = 1;
const DIR_DOWN: u8 = 2;
const DIR_LEFT: u8 = 4;
const DIR_RIGHT: u8 = 8;

struct CharGrid {
    w: usize,
    h: usize,
    cells: Vec<char>,
    wire_mask: Vec<u8>,
    wire_dashed: Vec<bool>,
    protected: Vec<bool>,
    ascii: bool,
}

impl CharGrid {
    fn new(w: usize, h: usize, ascii: bool) -> Self {
        let len = w.max(1) * h.max(1);
        Self {
            w: w.max(1),
            h: h.max(1),
            cells: vec![' '; len],
            wire_mask: vec![0; len],
            wire_dashed: vec![false; len],
            protected: vec![false; len],
            ascii,
        }
    }

    fn set(&mut self, x: usize, y: usize, ch: char) {
        if x < self.w && y < self.h {
            let ch = if self.ascii && !ch.is_ascii() {
                match ch {
                    '·' | '•' => '.',
                    '—' | '–' => '-',
                    '→' => '>',
                    '←' => '<',
                    '↔' => '-',
                    '×' => 'x',
                    '“' | '”' => '"',
                    '‘' | '’' => '\'',
                    _ => '?',
                }
            } else {
                ch
            };
            self.cells[y * self.w + x] = ch;
        }
    }

    fn set_protected(&mut self, x: usize, y: usize, ch: char) {
        if x < self.w && y < self.h {
            self.set(x, y, ch);
            self.protected[y * self.w + x] = true;
        }
    }

    fn is_protected(&self, x: usize, y: usize) -> bool {
        x < self.w && y < self.h && self.protected[y * self.w + x]
    }

    fn add_wire_bits(&mut self, x: usize, y: usize, bits: u8, dashed: bool) {
        if x < self.w && y < self.h {
            let idx = y * self.w + x;
            self.wire_mask[idx] |= bits;
            if dashed && self.wire_mask[idx] == bits {
                self.wire_dashed[idx] = true;
            } else if !dashed {
                self.wire_dashed[idx] = false;
            }
        }
    }

    fn flush_wires(&mut self) {
        for y in 0..self.h {
            for x in 0..self.w {
                let idx = y * self.w + x;
                let m = self.wire_mask[idx];
                if m == 0 || self.protected[idx] {
                    continue;
                }
                let dashed = self.wire_dashed[idx];
                let ch = mask_to_char(m, dashed, self.ascii);
                self.set(x, y, ch);
            }
        }
    }

    fn put_text_centered(&mut self, cx: usize, y: usize, text: &str, max_cols: usize, protect: bool) {
        let chars: Vec<char> = text.chars().collect();
        let vis = chars.len().min(max_cols);
        let start_x = cx.saturating_sub(vis / 2);
        for (i, &ch) in chars.iter().take(vis).enumerate() {
            if protect {
                self.set_protected(start_x + i, y, ch);
            } else {
                self.set(start_x + i, y, ch);
            }
        }
    }

    fn put_text_left(&mut self, x: usize, y: usize, text: &str, max_cols: usize, protect: bool) {
        for (i, ch) in text.chars().take(max_cols).enumerate() {
            if protect {
                self.set_protected(x + i, y, ch);
            } else {
                self.set(x + i, y, ch);
            }
        }
    }

    fn put_label_unobstructed(&mut self, cx: usize, cy: usize, text: &str) {
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len().min(28);
        if len == 0 {
            return;
        }
        // Try cy, cy-1, cy+1 to avoid colliding with any protected node box
        for dy in [0isize, -1, 1, -2, 2] {
            let y_i = cy as isize + dy;
            if y_i < 0 || y_i >= self.h as isize {
                continue;
            }
            let y = y_i as usize;
            let sx = cx.saturating_sub(len / 2);
            if sx + len >= self.w {
                continue;
            }
            let clear = (sx..sx + len).all(|x| !self.is_protected(x, y));
            if clear {
                for (i, &ch) in chars.iter().take(len).enumerate() {
                    self.set(sx + i, y, ch);
                }
                return;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_box(
        &mut self,
        x0: usize,
        y0: usize,
        x1: usize,
        y1: usize,
        rounded: bool,
        dashed: bool,
        protect: bool,
    ) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (tl, tr, bl, br, hz, vt) = if self.ascii {
            ('+', '+', '+', '+', if dashed { '.' } else { '-' }, '|')
        } else if dashed {
            ('┌', '┐', '└', '┘', '┄', '┆')
        } else if rounded {
            ('╭', '╮', '╰', '╯', '─', '│')
        } else {
            ('┌', '┐', '└', '┘', '─', '│')
        };

        let mut put = |x: usize, y: usize, c: char| {
            if protect {
                self.set_protected(x, y, c);
            } else {
                self.set(x, y, c);
            }
        };

        put(x0, y0, tl);
        put(x1, y0, tr);
        put(x0, y1, bl);
        put(x1, y1, br);
        for x in (x0 + 1)..x1 {
            put(x, y0, hz);
            put(x, y1, hz);
        }
        for y in (y0 + 1)..y1 {
            put(x0, y, vt);
            put(x1, y, vt);
        }
    }

    fn draw_wire_seg(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, dashed: bool) {
        if y0 == y1 {
            if x0 == x1 {
                return;
            }
            let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
            for x in lo..=hi {
                let mut bits = 0u8;
                if x > lo {
                    bits |= DIR_LEFT;
                }
                if x < hi {
                    bits |= DIR_RIGHT;
                }
                self.add_wire_bits(x, y0, bits, dashed);
            }
        } else if x0 == x1 {
            let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
            for y in lo..=hi {
                let mut bits = 0u8;
                if y > lo {
                    bits |= DIR_UP;
                }
                if y < hi {
                    bits |= DIR_DOWN;
                }
                self.add_wire_bits(x0, y, bits, dashed);
            }
        } else {
            // Orthogonal L-elbow
            self.draw_wire_seg(x0, y0, x1, y0, dashed);
            self.draw_wire_seg(x1, y0, x1, y1, dashed);
        }
    }

    fn render_string(&self) -> String {
        let mut out = String::with_capacity(self.w * self.h + self.h);
        for y in 0..self.h {
            let row = &self.cells[y * self.w..(y + 1) * self.w];
            let line: String = row.iter().collect();
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out.trim_matches('\n').to_string() + "\n"
    }
}

fn mask_to_char(m: u8, dashed: bool, ascii: bool) -> char {
    if ascii {
        let h = m & (DIR_LEFT | DIR_RIGHT) != 0;
        let v = m & (DIR_UP | DIR_DOWN) != 0;
        return match (h, v) {
            (true, true) => '+',
            (true, false) => if dashed { '.' } else { '-' },
            (false, true) => if dashed { ':' } else { '|' },
            _ => ' ',
        };
    }
    match m {
        x if x == DIR_LEFT || x == DIR_RIGHT || x == (DIR_LEFT | DIR_RIGHT) => {
            if dashed { '┄' } else { '─' }
        }
        x if x == DIR_UP || x == DIR_DOWN || x == (DIR_UP | DIR_DOWN) => {
            if dashed { '┆' } else { '│' }
        }
        x if x == (DIR_DOWN | DIR_RIGHT) => '╭',
        x if x == (DIR_DOWN | DIR_LEFT) => '╮',
        x if x == (DIR_UP | DIR_RIGHT) => '╰',
        x if x == (DIR_UP | DIR_LEFT) => '╯',
        x if x == (DIR_UP | DIR_DOWN | DIR_RIGHT) => '├',
        x if x == (DIR_UP | DIR_DOWN | DIR_LEFT) => '┤',
        x if x == (DIR_LEFT | DIR_RIGHT | DIR_DOWN) => '┬',
        x if x == (DIR_LEFT | DIR_RIGHT | DIR_UP) => '┴',
        _ => '┼',
    }
}

pub fn render_terminal(scene: &LayoutScene, ascii: bool) -> String {
    if !scene.timeline_cols.is_empty() {
        return render_terminal_timeline(scene, ascii);
    }
    if let Some(ref gantt) = scene.gantt {
        return render_terminal_gantt(scene, gantt, ascii);
    }
    if scene.kind == DiagramKind::Mindmap {
        return render_terminal_mindmap(scene, ascii);
    }
    if let Some(ref pie) = scene.pie {
        return render_terminal_pie(scene, pie, ascii);
    }
    if let Some(ref quad) = scene.quadrant {
        return render_terminal_quadrant(scene, quad, ascii);
    }
    let sx = 1.0 / 8.0;
    let sy = 1.0 / 17.5;

    let cols = ((scene.width * sx).ceil() as usize + 8).clamp(40, 260);
    let rows = ((scene.height * sy).ceil() as usize + 4).clamp(12, 180);
    let mut grid = CharGrid::new(cols, rows, ascii);

    let to_x = |x: f64| -> usize { ((x * sx).round() as isize).clamp(0, cols as isize - 1) as usize };
    let to_y = |y: f64| -> usize { ((y * sy).round() as isize).clamp(0, rows as isize - 1) as usize };

    if let Some(ref title) = scene.title {
        grid.put_text_left(2, 0, title, cols.saturating_sub(4), true);
    }

    // 1. Containers & Sequence blocks (non-protected background frames)
    for g in &scene.groups {
        let (x0, y0, x1, y1) = rect_to_grid(g.rect, to_x, to_y);
        grid.draw_box(x0, y0, x1, y1, false, true, false);
        let tag = format!(" {} ", g.label);
        grid.put_text_left(x0 + 2, y0, &tag, x1.saturating_sub(x0 + 3), true);
    }
    for b in &scene.seq_blocks {
        let (x0, y0, x1, y1) = rect_to_grid(b.rect, to_x, to_y);
        grid.draw_box(x0, y0, x1, y1, false, true, false);
        let tag = format!(" [{}] {} ", b.kind.tag(), b.label);
        grid.put_text_left(x0 + 1, y0, &tag, x1.saturating_sub(x0 + 2), true);
    }

    // 2. Sequence lifelines
    for l in &scene.lifelines {
        let lx = to_x(l.x);
        let y0 = to_y(l.line_y_start);
        let y1 = to_y(l.line_y_end);
        grid.draw_wire_seg(lx, y0, lx, y1, true);
    }

    // 3. Accumulate edge wire masks
    for e in &scene.edges {
        if e.points.len() < 2 {
            continue;
        }
        let dashed = matches!(e.style, EdgeStyle::Dashed | EdgeStyle::Dotted);
        for i in 0..e.points.len() - 1 {
            let x0 = to_x(e.points[i].x);
            let y0 = to_y(e.points[i].y);
            let x1 = to_x(e.points[i + 1].x);
            let y1 = to_y(e.points[i + 1].y);
            grid.draw_wire_seg(x0, y0, x1, y1, dashed);
        }
    }

    // 4. Nodes & Sequence participant boxes (protected so wires & labels never overwrite them!)
    for n in &scene.nodes {
        let (x0, y0, x1, y1) = rect_to_grid(n.rect, to_x, to_y);
        if matches!(n.shape, NodeShape::Initial | NodeShape::Final) {
            let ch = if n.shape == NodeShape::Initial {
                if ascii { '*' } else { '●' }
            } else if ascii {
                '@'
            } else {
                '◎'
            };
            grid.set_protected((x0 + x1) / 2, (y0 + y1) / 2, ch);
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                grid.set_protected(x, y, ' ');
            }
        }
        grid.draw_box(x0, y0, x1, y1, true, false, true);
        let inner_w = x1.saturating_sub(x0 + 1);
        let cx = (x0 + x1) / 2;
        if n.shape == NodeShape::Table {
            grid.put_text_centered(cx, y0 + 1, &n.label, inner_w, true);
            for (i, f) in n.fields.iter().enumerate() {
                let row_y = y0 + 2 + i;
                if row_y >= y1 {
                    break;
                }
                let tag = if f.pk {
                    "PK "
                } else if f.fk {
                    "FK "
                } else {
                    "   "
                };
                let text = format!("{tag}{}: {}", f.name, f.ty);
                grid.put_text_left(x0 + 1, row_y, &text, inner_w, true);
            }
        } else {
            let mid_y = (y0 + y1) / 2;
            grid.put_text_centered(cx, mid_y, &n.label, inner_w, true);
            if let Some(ref sub) = n.subtitle
                && mid_y + 1 < y1
            {
                grid.put_text_centered(cx, mid_y + 1, sub, inner_w, true);
            }
        }
    }

    for l in &scene.lifelines {
        for rect in [l.top_rect, l.bottom_rect] {
            let (x0, y0, x1, y1) = rect_to_grid(rect, to_x, to_y);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.set_protected(x, y, ' ');
                }
            }
            grid.draw_box(x0, y0, x1, y1, true, false, true);
            grid.put_text_centered(
                (x0 + x1) / 2,
                (y0 + y1) / 2,
                &l.label,
                x1.saturating_sub(x0 + 1),
                true,
            );
        }
    }

    // Flush resolved Unicode/ASCII wire junctions around protected boxes
    grid.flush_wires();

    // 5. Stamp crisp arrowheads just outside the destination box boundary
    for e in &scene.edges {
        if e.points.len() < 2 || e.end_arrow == ArrowKind::None {
            continue;
        }
        let n = e.points.len();
        let a = e.points[n - 2];
        let b = e.points[n - 1];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let (bx, by) = (to_x(b.x), to_y(b.y));
        let (arrow_ch, step_x, step_y) = if dx.abs() >= dy.abs() {
            if dx >= 0.0 {
                (if ascii { '>' } else { '▶' }, -1isize, 0isize)
            } else {
                (if ascii { '<' } else { '◀' }, 1, 0)
            }
        } else if dy >= 0.0 {
            (if ascii { 'v' } else { '▼' }, 0, -1)
        } else {
            (if ascii { '^' } else { '▲' }, 0, 1)
        };
        // Step back 1 cell if tip landed directly on box wall so arrow kisses outside!
        let (ax, ay) = if grid.is_protected(bx, by) {
            (
                (bx as isize + step_x).clamp(0, cols as isize - 1) as usize,
                (by as isize + step_y).clamp(0, rows as isize - 1) as usize,
            )
        } else {
            (bx, by)
        };
        if !grid.is_protected(ax, ay) {
            grid.set(ax, ay, arrow_ch);
        }
    }

    // 6. Box-safe edge labels
    for e in &scene.edges {
        if let (Some(lbl), Some(lr)) = (&e.label, e.label_rect) {
            let cx = to_x(lr.cx());
            let cy = to_y(lr.cy());
            let compact = format!(" {lbl} ");
            grid.put_label_unobstructed(cx, cy, &compact);
        }
    }

    grid.render_string()
}

fn rect_to_grid(
    r: Rect,
    to_x: impl Fn(f64) -> usize,
    to_y: impl Fn(f64) -> usize,
) -> (usize, usize, usize, usize) {
    let x0 = to_x(r.x);
    let y0 = to_y(r.y);
    let x1 = to_x(r.right()).max(x0 + 4);
    let y1 = to_y(r.bottom()).max(y0 + 2);
    (x0, y0, x1, y1)
}

fn sanitize_term_str(s: &str, ascii: bool) -> String {
    if !ascii {
        return s.to_string();
    }
    s.chars()
        .map(|ch| {
            if ch.is_ascii() {
                ch
            } else {
                match ch {
                    '·' | '•' => '.',
                    '—' | '–' => '-',
                    '→' => '>',
                    '←' => '<',
                    _ => '?',
                }
            }
        })
        .collect()
}

fn render_terminal_timeline(scene: &LayoutScene, ascii: bool) -> String {
    let mut out = String::new();
    if let Some(ref title) = scene.title {
        out.push_str(&sanitize_term_str(title, ascii));
        out.push('\n');
    }
    let bullet = if ascii { "*" } else { "●" };
    let stem = if ascii { "|" } else { "│" };
    let arrow = if ascii { "->" } else { "─▸" };
    let mut last_sec: Option<&str> = None;
    for col in &scene.timeline_cols {
        if col.section.as_deref() != last_sec {
            if let Some(ref sec) = col.section {
                out.push_str(&format!("\n[{}]\n", sanitize_term_str(sec, ascii)));
            }
            last_sec = col.section.as_deref();
        }
        out.push_str(&format!(
            "  {bullet} {} {arrow}\n",
            sanitize_term_str(&col.period_label, ascii)
        ));
        for (_, lines) in &col.event_cards {
            out.push_str(&format!(
                "  {stem}   - {}\n",
                sanitize_term_str(&lines.join(" "), ascii)
            ));
        }
    }
    if out.is_empty() {
        out.push_str("(empty timeline)\n");
    }
    out
}

fn render_terminal_gantt(
    scene: &LayoutScene,
    gantt: &rulen_ast::LayoutGanttChart,
    ascii: bool,
) -> String {
    let mut out = String::new();
    if let Some(ref title) = scene.title {
        out.push_str(&sanitize_term_str(title, ascii));
        out.push('\n');
    }
    let grid_x = gantt.chart_rect.x + gantt.label_col_w;
    let grid_w = (gantt.chart_rect.w - gantt.label_col_w).max(1.0);
    let track_cols = 42usize;
    let fill_ch = if ascii { '#' } else { '█' };
    let mile_ch = if ascii { '*' } else { '◆' };
    let dot_ch = if ascii { '.' } else { '·' };

    for b in &gantt.bars {
        let mut track = vec![dot_ch; track_cols];
        let s_col = (((b.bar_rect.x - grid_x) / grid_w) * (track_cols as f64))
            .round()
            .clamp(0.0, (track_cols - 1) as f64) as usize;
        if b.is_milestone {
            track[s_col] = mile_ch;
        } else {
            let e_col = (((b.bar_rect.right() - grid_x) / grid_w) * (track_cols as f64))
                .ceil()
                .clamp((s_col + 1) as f64, track_cols as f64) as usize;
            for cell in &mut track[s_col..e_col] {
                *cell = fill_ch;
            }
        }
        let bar_s: String = track.into_iter().collect();
        let lbl = sanitize_term_str(&b.label, ascii);
        let meta = sanitize_term_str(&b.meta_label, ascii);
        out.push_str(&format!("{lbl:<24} |{bar_s}| {meta}\n"));
    }
    if out.is_empty() {
        out.push_str("(empty gantt)\n");
    }
    out
}

fn render_terminal_mindmap(scene: &LayoutScene, ascii: bool) -> String {
    let mut out = String::new();
    if let Some(ref title) = scene.title {
        out.push_str(&sanitize_term_str(title, ascii));
        out.push('\n');
    }
    if scene.nodes.is_empty() {
        out.push_str("(empty mindmap)\n");
        return out;
    }
    let id_to_idx: std::collections::HashMap<&str, usize> = scene
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); scene.nodes.len()];
    let mut in_deg = vec![0usize; scene.nodes.len()];
    for e in &scene.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
            && u != v
            && !children[u].contains(&v)
        {
            children[u].push(v);
            in_deg[v] += 1;
        }
    }
    let root = (0..scene.nodes.len()).find(|&i| in_deg[i] == 0).unwrap_or(0);
    let mut visited = vec![false; scene.nodes.len()];
    let root_mark = if ascii { "(*)" } else { "◉" };
    out.push_str(&format!(
        "{root_mark} {}\n",
        sanitize_term_str(&scene.nodes[root].label.replace('\n', " "), ascii)
    ));
    visited[root] = true;
    let kids = &children[root];
    for (ci, &c) in kids.iter().enumerate() {
        render_mindmap_branch(
            scene,
            &children,
            c,
            "",
            ci + 1 == kids.len(),
            ascii,
            &mut visited,
            &mut out,
        );
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_mindmap_branch(
    scene: &LayoutScene,
    children: &[Vec<usize>],
    idx: usize,
    prefix: &str,
    is_last: bool,
    ascii: bool,
    visited: &mut [bool],
    out: &mut String,
) {
    if visited[idx] {
        return;
    }
    visited[idx] = true;
    let branch = if ascii {
        if is_last { "`-- " } else { "|-- " }
    } else if is_last {
        "╰─ "
    } else {
        "├─ "
    };
    let lbl = sanitize_term_str(&scene.nodes[idx].label.replace('\n', " "), ascii);
    out.push_str(&format!("{prefix}{branch}{lbl}\n"));
    let next_prefix = if ascii {
        format!("{prefix}{}", if is_last { "    " } else { "|   " })
    } else {
        format!("{prefix}{}", if is_last { "   " } else { "│  " })
    };
    let kids = &children[idx];
    for (ci, &c) in kids.iter().enumerate() {
        render_mindmap_branch(
            scene,
            children,
            c,
            &next_prefix,
            ci + 1 == kids.len(),
            ascii,
            visited,
            out,
        );
    }
}

fn render_terminal_pie(
    scene: &LayoutScene,
    pie: &rulen_ast::LayoutPieChart,
    ascii: bool,
) -> String {
    let mut out = String::new();
    if let Some(ref title) = scene.title {
        out.push_str(&sanitize_term_str(title, ascii));
        out.push('\n');
    }
    let fill_ch = if ascii { '#' } else { '█' };
    let empty_ch = if ascii { '.' } else { '░' };
    let bar_w = 28usize;
    for sl in &pie.slices {
        let filled = ((sl.percent / 100.0) * (bar_w as f64))
            .round()
            .clamp(0.0, bar_w as f64) as usize;
        let bar: String = (0..bar_w)
            .map(|i| if i < filled { fill_ch } else { empty_ch })
            .collect();
        let lbl = sanitize_term_str(&sl.label, ascii);
        if pie.show_data {
            out.push_str(&format!(
                "{lbl:<22} |{bar}| {:>5.1}% ({})\n",
                sl.percent,
                crate::svg::format_chart_num(sl.value)
            ));
        } else {
            out.push_str(&format!("{lbl:<22} |{bar}| {:>5.1}%\n", sl.percent));
        }
    }
    if out.is_empty() {
        out.push_str("(empty pie)\n");
    }
    out
}

fn render_terminal_quadrant(
    scene: &LayoutScene,
    quad: &rulen_ast::LayoutQuadrantChart,
    ascii: bool,
) -> String {
    let mut out = String::new();
    if let Some(ref title) = scene.title {
        out.push_str(&sanitize_term_str(title, ascii));
        out.push('\n');
    }
    let arrow = if ascii { "->" } else { "→" };
    if !quad.x_low.is_empty() || !quad.x_high.is_empty() {
        out.push_str(&format!(
            "X: {} {arrow} {}\n",
            sanitize_term_str(&quad.x_low, ascii),
            sanitize_term_str(&quad.x_high, ascii)
        ));
    }
    if !quad.y_low.is_empty() || !quad.y_high.is_empty() {
        out.push_str(&format!(
            "Y: {} {arrow} {}\n",
            sanitize_term_str(&quad.y_low, ascii),
            sanitize_term_str(&quad.y_high, ascii)
        ));
    }
    let bullet = if ascii { "*" } else { "•" };
    for (qname, q_match) in [
        (if quad.q1.is_empty() { "Q1 (Top-Right)" } else { quad.q1.as_str() }, (true, true)),
        (if quad.q2.is_empty() { "Q2 (Top-Left)" } else { quad.q2.as_str() }, (false, true)),
        (if quad.q3.is_empty() { "Q3 (Bottom-Left)" } else { quad.q3.as_str() }, (false, false)),
        (if quad.q4.is_empty() { "Q4 (Bottom-Right)" } else { quad.q4.as_str() }, (true, false)),
    ] {
        out.push_str(&format!("\n[{}]\n", sanitize_term_str(qname, ascii)));
        for pt in &quad.points {
            if (pt.x_norm >= 0.5, pt.y_norm >= 0.5) == q_match {
                out.push_str(&format!(
                    "  {bullet} {} ({:.2}, {:.2})\n",
                    sanitize_term_str(&pt.label, ascii),
                    pt.x_norm,
                    pt.y_norm
                ));
            }
        }
    }
    out
}
