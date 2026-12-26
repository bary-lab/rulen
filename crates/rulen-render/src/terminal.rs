//! Terminal Unicode box-drawing and pure 7-bit ASCII diagram renderer for `rulen`.

use rulen_ast::{ArrowKind, EdgeStyle, LayoutScene, NodeShape, Rect};

struct CharGrid {
    w: usize,
    h: usize,
    cells: Vec<char>,
    ascii: bool,
}

impl CharGrid {
    fn new(w: usize, h: usize, ascii: bool) -> Self {
        Self {
            w: w.max(1),
            h: h.max(1),
            cells: vec![' '; w.max(1) * h.max(1)],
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

    fn get(&self, x: usize, y: usize) -> char {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x]
        } else {
            ' '
        }
    }

    fn put_text_centered(&mut self, cx: usize, y: usize, text: &str, max_cols: usize) {
        let chars: Vec<char> = text.chars().collect();
        let vis = chars.len().min(max_cols);
        let start_x = cx.saturating_sub(vis / 2);
        for (i, &ch) in chars.iter().take(vis).enumerate() {
            self.set(start_x + i, y, ch);
        }
    }

    fn put_text_left(&mut self, x: usize, y: usize, text: &str, max_cols: usize) {
        for (i, ch) in text.chars().take(max_cols).enumerate() {
            self.set(x + i, y, ch);
        }
    }

    fn draw_box(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, rounded: bool, dashed: bool) {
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

        self.set(x0, y0, tl);
        self.set(x1, y0, tr);
        self.set(x0, y1, bl);
        self.set(x1, y1, br);
        for x in (x0 + 1)..x1 {
            self.set(x, y0, hz);
            self.set(x, y1, hz);
        }
        for y in (y0 + 1)..y1 {
            self.set(x0, y, vt);
            self.set(x1, y, vt);
        }
    }

    fn draw_wire_seg(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, dashed: bool) {
        let hz = if self.ascii {
            if dashed { '.' } else { '-' }
        } else if dashed {
            '┄'
        } else {
            '─'
        };
        let vt = if self.ascii {
            if dashed { ':' } else { '|' }
        } else if dashed {
            '┆'
        } else {
            '│'
        };

        if y0 == y1 {
            let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
            for x in lo..=hi {
                let prev = self.get(x, y0);
                let ch = if prev == ' ' {
                    hz
                } else if matches!(prev, '│' | '┆' | '|') {
                    if self.ascii { '+' } else { '┼' }
                } else {
                    prev
                };
                self.set(x, y0, ch);
            }
        } else if x0 == x1 {
            let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
            for y in lo..=hi {
                let prev = self.get(x0, y);
                let ch = if prev == ' ' {
                    vt
                } else if matches!(prev, '─' | '┄' | '-') {
                    if self.ascii { '+' } else { '┼' }
                } else {
                    prev
                };
                self.set(x0, y, ch);
            }
        } else {
            // Manhattan elbow fallback
            self.draw_wire_seg(x0, y0, x1, y0, dashed);
            self.draw_wire_seg(x1, y0, x1, y1, dashed);
            if !self.ascii {
                self.set(x1, y0, '┼');
            }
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
        out.trim_end_matches('\n').to_string() + "\n"
    }
}

pub fn render_terminal(scene: &LayoutScene, ascii: bool) -> String {
    let sx = 1.0 / 9.5;
    let sy = 1.0 / 18.5;

    let cols = ((scene.width * sx).ceil() as usize + 6).clamp(36, 220);
    let rows = ((scene.height * sy).ceil() as usize + 4).clamp(12, 160);
    let mut grid = CharGrid::new(cols, rows, ascii);

    let to_x = |x: f64| -> usize { ((x * sx).round() as isize).clamp(0, cols as isize - 1) as usize };
    let to_y = |y: f64| -> usize { ((y * sy).round() as isize).clamp(0, rows as isize - 1) as usize };

    // Title banner
    if let Some(ref title) = scene.title {
        grid.put_text_left(2, 0, title, cols.saturating_sub(4));
    }

    // 1. Containers & Sequence blocks
    for g in &scene.groups {
        let (x0, y0, x1, y1) = rect_to_grid(g.rect, to_x, to_y);
        grid.draw_box(x0, y0, x1, y1, false, true);
        let tag = format!(" {} ", g.label);
        grid.put_text_left(x0 + 2, y0, &tag, x1.saturating_sub(x0 + 3));
    }
    for b in &scene.seq_blocks {
        let (x0, y0, x1, y1) = rect_to_grid(b.rect, to_x, to_y);
        grid.draw_box(x0, y0, x1, y1, false, true);
        let tag = format!(" [{}] {} ", b.kind.tag(), b.label);
        grid.put_text_left(x0 + 1, y0, &tag, x1.saturating_sub(x0 + 2));
    }

    // 2. Sequence lifelines
    for l in &scene.lifelines {
        let lx = to_x(l.x);
        let y0 = to_y(l.line_y_start);
        let y1 = to_y(l.line_y_end);
        grid.draw_wire_seg(lx, y0, lx, y1, true);
    }

    // 3. Edges & arrowheads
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
        if e.end_arrow != ArrowKind::None {
            let n = e.points.len();
            let a = e.points[n - 2];
            let b = e.points[n - 1];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let arrow_ch = if dx.abs() >= dy.abs() {
                if dx >= 0.0 {
                    if ascii { '>' } else { '▶' }
                } else if ascii {
                    '<'
                } else {
                    '◀'
                }
            } else if dy >= 0.0 {
                if ascii { 'v' } else { '▼' }
            } else if ascii {
                '^'
            } else {
                '▲'
            };
            grid.set(to_x(b.x), to_y(b.y), arrow_ch);
        }
    }

    // 4. Nodes & Sequence participant boxes (drawn over wire endpoints cleanly)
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
            grid.set((x0 + x1) / 2, (y0 + y1) / 2, ch);
            continue;
        }
        // Clear interior so wires behind never bleed into card text
        for y in y0..=y1 {
            for x in x0..=x1 {
                grid.set(x, y, ' ');
            }
        }
        grid.draw_box(x0, y0, x1, y1, true, false);
        let inner_w = x1.saturating_sub(x0 + 1);
        let cx = (x0 + x1) / 2;
        if n.shape == NodeShape::Table {
            grid.put_text_centered(cx, y0 + 1, &n.label, inner_w);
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
                grid.put_text_left(x0 + 1, row_y, &text, inner_w);
            }
        } else {
            let mid_y = (y0 + y1) / 2;
            grid.put_text_centered(cx, mid_y, &n.label, inner_w);
            if let Some(ref sub) = n.subtitle
                && mid_y + 1 < y1
            {
                grid.put_text_centered(cx, mid_y + 1, sub, inner_w);
            }
        }
    }

    for l in &scene.lifelines {
        for rect in [l.top_rect, l.bottom_rect] {
            let (x0, y0, x1, y1) = rect_to_grid(rect, to_x, to_y);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.set(x, y, ' ');
                }
            }
            grid.draw_box(x0, y0, x1, y1, true, false);
            grid.put_text_centered((x0 + x1) / 2, (y0 + y1) / 2, &l.label, x1.saturating_sub(x0 + 1));
        }
    }

    // 5. Edge labels
    for e in &scene.edges {
        if let (Some(lbl), Some(lr)) = (&e.label, e.label_rect) {
            let cx = to_x(lr.cx());
            let cy = to_y(lr.cy());
            let compact = format!(" {lbl} ");
            grid.put_text_centered(cx, cy, &compact, 26);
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
