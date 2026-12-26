//! Deterministic hand-drawn Excalidraw-meets-Linear organic sketch path generator.
//! Shared between SVG (`svg.rs`) and pure-Rust PNG (`png.rs`) renderers for 1:1 visual parity.

use rulen_ast::{Point, Rect};

/// Deterministic 32-bit hash returning a signed float in `[-1.0, 1.0]`.
#[inline]
fn hash_signed(seed: u64) -> f64 {
    let mut x = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let unit = (x & 0x00FF_FFFF) as f64 / 16_777_215.0;
    unit * 2.0 - 1.0
}

#[inline]
fn seed_from_pts(a: Point, b: Point, salt: u64) -> u64 {
    let ax = (a.x * 10.0).round() as i64 as u64;
    let ay = (a.y * 10.0).round() as i64 as u64;
    let bx = (b.x * 10.0).round() as i64 as u64;
    let by = (b.y * 10.0).round() as i64 as u64;
    ax.wrapping_mul(73856093)
        ^ ay.wrapping_mul(19349663)
        ^ bx.wrapping_mul(83492791)
        ^ by.wrapping_mul(2971215073)
        ^ salt.wrapping_mul(0x517C_C1B7_2722_0A95)
}

/// Generate a single organically bowed hand-inked stroke polyline between `a` and `b`.
pub fn sketch_segment(a: Point, b: Point, roughness: f64, salt: u64) -> Vec<Point> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 {
        return vec![a, b];
    }
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;

    let s = seed_from_pts(a, b, salt);
    // Bow scales softly with length and caps tightly so long lines stay clean and architectural
    let bow = (len * 0.011).min(2.2) * roughness * hash_signed(s ^ 1);
    let end_jit = (roughness * 0.85).min(1.4);

    let p0 = Point::new(
        a.x + hash_signed(s ^ 2) * end_jit,
        a.y + hash_signed(s ^ 3) * end_jit,
    );
    let p3 = Point::new(
        b.x + hash_signed(s ^ 4) * end_jit,
        b.y + hash_signed(s ^ 5) * end_jit,
    );
    let ctrl = Point::new(
        0.5 * (p0.x + p3.x) + px * bow + ux * (hash_signed(s ^ 6) * 1.2),
        0.5 * (p0.y + p3.y) + py * bow + uy * (hash_signed(s ^ 7) * 1.2),
    );

    let steps = ((len / 24.0).ceil() as usize).clamp(4, 14);
    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        out.push(Point::new(
            u * u * p0.x + 2.0 * u * t * ctrl.x + t * t * p3.x,
            u * u * p0.y + 2.0 * u * t * ctrl.y + t * t * p3.y,
        ));
    }
    out
}

/// Generate double-pass organic hand-drawn border strokes for a rounded rectangle
/// with smooth rounded corners and subtly bowed ink sides (Excalidraw-meets-Linear craft).
pub fn sketch_rrect_strokes(r: Rect, rad: f64, roughness: f64) -> [Vec<Point>; 2] {
    let rr = rad.min(r.w * 0.28).min(r.h * 0.28).max(2.0);
    let build_pass = |salt: u64, scale: f64| -> Vec<Point> {
        let mut pts = Vec::with_capacity(80);
        let jitter = |k: u64| hash_signed(salt.wrapping_mul(31) ^ k) * 0.75 * roughness * scale;

        // 4 straight sides (organic bowed strokes) interleaved with 4 smooth rounded corner arcs
        let sides = [
            (Point::new(r.x + rr, r.y), Point::new(r.right() - rr, r.y)),
            (Point::new(r.right(), r.y + rr), Point::new(r.right(), r.bottom() - rr)),
            (Point::new(r.right() - rr, r.bottom()), Point::new(r.x + rr, r.bottom())),
            (Point::new(r.x, r.bottom() - rr), Point::new(r.x, r.y + rr)),
        ];
        let corners = [
            (r.right() - rr, r.y + rr, -std::f64::consts::FRAC_PI_2, 0.0),
            (r.right() - rr, r.bottom() - rr, 0.0, std::f64::consts::FRAC_PI_2),
            (r.x + rr, r.bottom() - rr, std::f64::consts::FRAC_PI_2, std::f64::consts::PI),
            (r.x + rr, r.y + rr, std::f64::consts::PI, 1.5 * std::f64::consts::PI),
        ];

        for i in 0..4 {
            let seg = sketch_segment(sides[i].0, sides[i].1, roughness * scale, salt + i as u64 * 17);
            if pts.is_empty() {
                pts.extend(seg);
            } else {
                pts.extend(seg.into_iter().skip(1));
            }
            let (cx, cy, a0, a1) = corners[i];
            for s in 1..=4 {
                let t = s as f64 / 4.0;
                let ang = a0 + (a1 - a0) * t;
                let k = (i * 11 + s) as u64;
                pts.push(Point::new(
                    cx + rr * ang.cos() + jitter(k),
                    cy + rr * ang.sin() + jitter(k + 99),
                ));
            }
        }
        if let Some(&first) = pts.first() {
            pts.push(first);
        }
        pts
    };

    [build_pass(101, 1.0), build_pass(211, 1.25)]
}

/// Generate double-pass organic hand-drawn strokes around any closed polygon (diamond, hexagon, queue).
pub fn sketch_polygon_strokes(poly: &[Point], roughness: f64) -> [Vec<Point>; 2] {
    let build_pass = |salt: u64, scale: f64| -> Vec<Point> {
        let mut pts = Vec::with_capacity(poly.len() * 8);
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let seg = sketch_segment(a, b, roughness * scale, salt + i as u64 * 23);
            if pts.is_empty() {
                pts.extend(seg);
            } else {
                pts.extend(seg.into_iter().skip(1));
            }
        }
        pts
    };
    [build_pass(307, 1.0), build_pass(409, 1.2)]
}

/// Convert an orthogonal polyline into a smooth, hand-inked organic sketch polyline.
pub fn sketch_polyline(pts: &[Point], roughness: f64, salt: u64) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 8);
    for (i, w) in pts.windows(2).enumerate() {
        let seg = sketch_segment(w[0], w[1], roughness, salt + i as u64 * 31);
        if out.is_empty() {
            out.extend(seg);
        } else {
            out.extend(seg.into_iter().skip(1));
        }
    }
    // Pin exact start & end points so arrowheads still attach flush to cards!
    if let Some(first) = out.first_mut() {
        *first = pts[0];
    }
    if let Some(last) = out.last_mut() {
        *last = *pts.last().unwrap();
    }
    out
}

/// Format a dense polyline as a compact SVG path (`M x y L ...`).
pub fn polyline_to_svg_d(pts: &[Point]) -> String {
    use std::fmt::Write;
    if pts.is_empty() {
        return String::new();
    }
    let mut d = format!("M {:.1} {:.1}", pts[0].x, pts[0].y);
    for p in &pts[1..] {
        let _ = write!(d, " L {:.1} {:.1}", p.x, p.y);
    }
    d
}
