//! Zero-dependency pure-Rust TrueType (`ttf` & `ttc` `glyf` outlines) font parser
//! and analytical anti-aliased scanline rasterizer (supporting Latin Regular/Bold, Monospace, and CJK),
//! plus a tiny embedded geometric stroke fallback for fontless environments.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontStyle {
    Regular,
    Bold,
    Mono,
}

#[derive(Debug, Clone)]
pub struct RasterGlyph {
    pub width: usize,
    pub height: usize,
    pub offset_x: i32,
    pub offset_y: i32,
    pub advance: f32,
    pub alpha: Vec<u8>,
}

/// Demand-paged TrueType (`glyf`) font face: reads only compact metadata tables upfront
/// and loads individual ~150-byte glyph slices on demand (slashing cold PNG startup by ~3-4×!).
struct TtfFace {
    file: Mutex<File>,
    units_per_em: f32,
    ascender: f32,
    descender: f32,
    num_glyphs: u16,
    num_hmetrics: u16,
    loca_is_long: bool,
    cmap: Vec<u8>,
    hmtx: Vec<u8>,
    loca: Vec<u8>,
    kern_pairs: Vec<(u32, i16)>,
    glyf_file_off: u64,
    glyf_len: usize,
}

fn read_file_range(f: &mut File, off: u64, len: usize) -> Option<Vec<u8>> {
    if len == 0 || len > 8 * 1024 * 1024 {
        return None;
    }
    f.seek(SeekFrom::Start(off)).ok()?;
    let mut buf = vec![0u8; len];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

impl TtfFace {
    fn from_file(path: &Path, face_index: usize) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut hdr12 = [0u8; 12];
        file.read_exact(&mut hdr12).ok()?;

        let sfnt_off = if &hdr12[0..4] == b"ttcf" {
            let num_fonts = read_u32(&hdr12, 8)? as usize;
            if num_fonts == 0 {
                return None;
            }
            let idx = face_index.min(num_fonts.saturating_sub(1));
            let off_bytes = read_file_range(&mut file, (12 + idx * 4) as u64, 4)?;
            read_u32(&off_bytes, 0)? as u64
        } else {
            0u64
        };

        let sfnt_hdr = read_file_range(&mut file, sfnt_off, 12)?;
        let tag = &sfnt_hdr[0..4];
        // Only TrueType (`glyf`) outlines (`0x00010000` or `true`), not CFF `OTTO`
        if tag != [0, 1, 0, 0] && tag != b"true" {
            return None;
        }

        let num_tables = read_u16(&sfnt_hdr, 4)? as usize;
        let dir_bytes = read_file_range(&mut file, sfnt_off + 12, num_tables * 16)?;

        let mut head = None;
        let mut hhea = None;
        let mut maxp = None;
        let mut hmtx = None;
        let mut cmap = None;
        let mut loca = None;
        let mut glyf = None;
        let mut kern = None;

        for i in 0..num_tables {
            let rec = i * 16;
            let ttag = dir_bytes.get(rec..rec + 4)?;
            let off = read_u32(&dir_bytes, rec + 8)? as u64;
            let len = read_u32(&dir_bytes, rec + 12)? as usize;
            match ttag {
                b"head" => head = Some((off, len)),
                b"hhea" => hhea = Some((off, len)),
                b"maxp" => maxp = Some((off, len)),
                b"hmtx" => hmtx = Some((off, len)),
                b"cmap" => cmap = Some((off, len)),
                b"loca" => loca = Some((off, len)),
                b"glyf" => glyf = Some((off, len)),
                b"kern" => kern = Some((off, len)),
                _ => {}
            }
        }

        let (head_off, head_len) = head?;
        let (hhea_off, hhea_len) = hhea?;
        let (maxp_off, maxp_len) = maxp?;
        let (hmtx_off, hmtx_len) = hmtx?;
        let (cmap_off, cmap_len) = cmap?;
        let (loca_off, loca_len) = loca?;
        let (glyf_file_off, glyf_len) = glyf?;

        let head_buf = read_file_range(&mut file, head_off, head_len.min(64))?;
        let hhea_buf = read_file_range(&mut file, hhea_off, hhea_len.min(40))?;
        let maxp_buf = read_file_range(&mut file, maxp_off, maxp_len.min(32))?;
        let hmtx_buf = read_file_range(&mut file, hmtx_off, hmtx_len)?;
        let cmap_buf = read_file_range(&mut file, cmap_off, cmap_len)?;
        let loca_buf = read_file_range(&mut file, loca_off, loca_len)?;
        let kern_pairs = kern
            .and_then(|(off, len)| {
                if len <= 512 * 1024 {
                    read_file_range(&mut file, off, len).map(|b| parse_kern_format0(&b))
                } else {
                    None
                }
            })
            .unwrap_or_default();

        let units_per_em = read_u16(&head_buf, 18)? as f32;
        if units_per_em <= 0.0 {
            return None;
        }
        let loca_is_long = read_i16(&head_buf, 50)? != 0;
        let ascender = read_i16(&hhea_buf, 4)? as f32;
        let descender = read_i16(&hhea_buf, 6)? as f32;
        let num_hmetrics = read_u16(&hhea_buf, 34)?;
        let num_glyphs = read_u16(&maxp_buf, 4)?;

        Some(Self {
            file: Mutex::new(file),
            units_per_em,
            ascender,
            descender,
            num_glyphs,
            num_hmetrics,
            loca_is_long,
            cmap: cmap_buf,
            hmtx: hmtx_buf,
            loca: loca_buf,
            kern_pairs,
            glyf_file_off,
            glyf_len,
        })
    }

    fn glyph_index(&self, ch: char) -> u16 {
        let cp = ch as u32;
        let d = &self.cmap;
        let Some(num_sub) = read_u16(d, 2) else {
            return 0;
        };
        let mut fmt4_off = None;
        let mut fmt12_off = None;
        for i in 0..(num_sub as usize) {
            let rec = 4 + i * 8;
            let Some(plat) = read_u16(d, rec) else { break };
            let Some(enc) = read_u16(d, rec + 2) else { break };
            let Some(rel) = read_u32(d, rec + 4) else { break };
            let sub_off = rel as usize;
            let Some(fmt) = read_u16(d, sub_off) else { continue };
            if (plat == 3 && enc == 10) || (plat == 0 && fmt == 12) {
                if fmt == 12 {
                    fmt12_off = Some(sub_off);
                }
            } else if ((plat == 3 && enc == 1) || plat == 0) && fmt == 4 && fmt4_off.is_none() {
                fmt4_off = Some(sub_off);
            }
        }

        if let Some(off) = fmt12_off
            && let Some(gid) = lookup_cmap_format12(d, off, cp)
            && gid != 0
        {
            return gid;
        }
        if cp <= 0xFFFF
            && let Some(off) = fmt4_off
            && let Some(gid) = lookup_cmap_format4(d, off, cp as u16)
        {
            return gid;
        }
        0
    }

    fn advance_units(&self, gid: u16) -> f32 {
        let idx = gid.min(self.num_hmetrics.saturating_sub(1)) as usize;
        read_u16(&self.hmtx, idx * 4).unwrap_or(500) as f32
    }

    fn kern_units(&self, left_gid: u16, right_gid: u16) -> f32 {
        if self.kern_pairs.is_empty() {
            return 0.0;
        }
        let key = ((left_gid as u32) << 16) | (right_gid as u32);
        match self.kern_pairs.binary_search_by_key(&key, |&(k, _)| k) {
            Ok(idx) => self.kern_pairs[idx].1 as f32,
            Err(_) => 0.0,
        }
    }

    fn load_glyph_bytes(&self, gid: u16) -> Option<Vec<u8>> {
        if gid >= self.num_glyphs {
            return None;
        }
        let (s, e) = if self.loca_is_long {
            let p = (gid as usize) * 4;
            (read_u32(&self.loca, p)? as usize, read_u32(&self.loca, p + 4)? as usize)
        } else {
            let p = (gid as usize) * 2;
            (
                (read_u16(&self.loca, p)? as usize) * 2,
                (read_u16(&self.loca, p + 2)? as usize) * 2,
            )
        };
        if s >= e || e > self.glyf_len {
            return None;
        }
        let len = e - s;
        if len > 256 * 1024 {
            return None;
        }
        let mut f = self.file.lock().ok()?;
        f.seek(SeekFrom::Start(self.glyf_file_off + s as u64)).ok()?;
        let mut buf = vec![0u8; len];
        f.read_exact(&mut buf).ok()?;
        Some(buf)
    }

    fn extract_contours(&self, gid: u16, depth: usize, out: &mut Vec<Vec<(f32, f32)>>) {
        if depth > 6 {
            return;
        }
        let Some(slice) = self.load_glyph_bytes(gid) else {
            return;
        };
        if slice.len() < 10 {
            return;
        }
        let num_contours = read_i16(&slice, 0).unwrap_or(0);
        if num_contours > 0 {
            extract_simple_contours(&slice, num_contours as usize, out);
        } else if num_contours < 0 {
            extract_compound_contours(self, &slice, depth + 1, out);
        }
    }

    fn rasterize_glyph(&self, gid: u16, px_size: f32) -> RasterGlyph {
        let scale = px_size / self.units_per_em;
        let advance = self.advance_units(gid) * scale;
        let mut contours = Vec::new();
        self.extract_contours(gid, 0, &mut contours);
        if contours.is_empty() {
            return RasterGlyph {
                width: 0,
                height: 0,
                offset_x: 0,
                offset_y: 0,
                advance,
                alpha: Vec::new(),
            };
        }

        // Convert contours from font units (Y-up) into pixel space (Y-down relative to baseline=0)
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;

        for contour in &mut contours {
            for p in contour.iter_mut() {
                p.0 *= scale;
                p.1 = -p.1 * scale;
                min_x = min_x.min(p.0);
                min_y = min_y.min(p.1);
                max_x = max_x.max(p.0);
                max_y = max_y.max(p.1);
            }
        }

        if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
            return RasterGlyph {
                width: 0,
                height: 0,
                offset_x: 0,
                offset_y: 0,
                advance,
                alpha: Vec::new(),
            };
        }

        let ix0 = min_x.floor() as i32 - 1;
        let iy0 = min_y.floor() as i32 - 1;
        let ix1 = max_x.ceil() as i32 + 1;
        let iy1 = max_y.ceil() as i32 + 1;
        let w = (ix1 - ix0).clamp(1, 512) as usize;
        let h = (iy1 - iy0).clamp(1, 512) as usize;

        // Analytical horizontal coverage across 4 vertical sub-scanlines per pixel row
        const SUB_Y: usize = 4;
        let mut alpha = vec![0u8; w * h];
        let mut row_cov = vec![0.0_f32; w + 1];

        for py in 0..h {
            row_cov.fill(0.0);
            for sy in 0..SUB_Y {
                let y = (iy0 + py as i32) as f32 + (sy as f32 + 0.5) / (SUB_Y as f32);
                for contour in &contours {
                    let n = contour.len();
                    if n < 2 {
                        continue;
                    }
                    for i in 0..n {
                        let (x0, y0) = contour[i];
                        let (x1, y1) = contour[(i + 1) % n];
                        if (y0 <= y && y1 <= y) || (y0 > y && y1 > y) {
                            continue;
                        }
                        let dir = if y1 > y0 { 1.0_f32 } else { -1.0_f32 };
                        let t = (y - y0) / (y1 - y0);
                        let x_hit = x0 + (x1 - x0) * t - (ix0 as f32);
                        let xi = x_hit.floor() as i32;
                        let frac = x_hit - (xi as f32);
                        let weight = dir / (SUB_Y as f32);
                        if xi < 0 {
                            row_cov[0] += weight;
                        } else if (xi as usize) < w {
                            // Fractional coverage inside the crossing pixel, full contribution to pixels right of it
                            row_cov[xi as usize] += weight * (1.0 - frac);
                            row_cov[xi as usize + 1] += weight * frac;
                        }
                    }
                }
            }
            let mut accum = 0.0_f32;
            for px in 0..w {
                accum += row_cov[px];
                let cov = accum.abs().min(1.0);
                // Slight gamma boost for crisp sub-16px UI text legibility
                let boosted = cov.powf(0.88);
                alpha[py * w + px] = (boosted * 255.0 + 0.5) as u8;
            }
        }

        RasterGlyph {
            width: w,
            height: h,
            offset_x: ix0,
            offset_y: iy0,
            advance,
            alpha,
        }
    }
}

fn lookup_cmap_format12(d: &[u8], off: usize, cp: u32) -> Option<u16> {
    let n_groups = read_u32(d, off + 12)? as usize;
    let mut lo = 0usize;
    let mut hi = n_groups;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let rec = off + 16 + mid * 12;
        let start = read_u32(d, rec)?;
        let end = read_u32(d, rec + 4)?;
        if cp < start {
            hi = mid;
        } else if cp > end {
            lo = mid + 1;
        } else {
            let start_gid = read_u32(d, rec + 8)?;
            return Some((start_gid + (cp - start)) as u16);
        }
    }
    None
}

fn lookup_cmap_format4(d: &[u8], off: usize, cp: u16) -> Option<u16> {
    let seg_count = (read_u16(d, off + 6)? / 2) as usize;
    let end_arr = off + 14;
    let start_arr = end_arr + seg_count * 2 + 2;
    let delta_arr = start_arr + seg_count * 2;
    let range_arr = delta_arr + seg_count * 2;

    for i in 0..seg_count {
        let end_code = read_u16(d, end_arr + i * 2)?;
        if cp > end_code {
            continue;
        }
        let start_code = read_u16(d, start_arr + i * 2)?;
        if cp < start_code {
            return Some(0);
        }
        let id_delta = read_i16(d, delta_arr + i * 2)?;
        let range_pos = range_arr + i * 2;
        let id_range_off = read_u16(d, range_pos)? as usize;
        if id_range_off == 0 {
            return Some(cp.wrapping_add_signed(id_delta));
        }
        let glyph_addr = range_pos + id_range_off + ((cp - start_code) as usize) * 2;
        let raw_gid = read_u16(d, glyph_addr)?;
        if raw_gid == 0 {
            return Some(0);
        }
        return Some(raw_gid.wrapping_add_signed(id_delta));
    }
    Some(0)
}

fn extract_simple_contours(slice: &[u8], num_contours: usize, out: &mut Vec<Vec<(f32, f32)>>) {
    if slice.len() < 10 + num_contours * 2 + 2 {
        return;
    }
    let mut end_pts = Vec::with_capacity(num_contours);
    for i in 0..num_contours {
        let Some(ep) = read_u16(slice, 10 + i * 2) else {
            return;
        };
        end_pts.push(ep as usize);
    }
    let num_pts = end_pts.last().copied().unwrap_or(0) + 1;
    let ins_len_off = 10 + num_contours * 2;
    let Some(ins_len) = read_u16(slice, ins_len_off) else {
        return;
    };
    let mut cursor = ins_len_off + 2 + ins_len as usize;

    // Decode flags
    let mut flags = Vec::with_capacity(num_pts);
    while flags.len() < num_pts && cursor < slice.len() {
        let fl = slice[cursor];
        cursor += 1;
        flags.push(fl);
        if fl & 0x08 != 0 && cursor < slice.len() {
            let rep = slice[cursor] as usize;
            cursor += 1;
            for _ in 0..rep {
                if flags.len() < num_pts {
                    flags.push(fl);
                }
            }
        }
    }
    if flags.len() < num_pts {
        return;
    }

    // Decode X coordinates
    let mut xs = Vec::with_capacity(num_pts);
    let mut cur_x = 0i32;
    for &fl in &flags {
        let dx = if fl & 0x02 != 0 {
            if cursor >= slice.len() {
                return;
            }
            let v = slice[cursor] as i32;
            cursor += 1;
            if fl & 0x10 != 0 { v } else { -v }
        } else if fl & 0x10 != 0 {
            0
        } else {
            let Some(v) = read_i16(slice, cursor) else {
                return;
            };
            cursor += 2;
            v as i32
        };
        cur_x += dx;
        xs.push(cur_x as f32);
    }

    // Decode Y coordinates
    let mut ys = Vec::with_capacity(num_pts);
    let mut cur_y = 0i32;
    for &fl in &flags {
        let dy = if fl & 0x04 != 0 {
            if cursor >= slice.len() {
                return;
            }
            let v = slice[cursor] as i32;
            cursor += 1;
            if fl & 0x20 != 0 { v } else { -v }
        } else if fl & 0x20 != 0 {
            0
        } else {
            let Some(v) = read_i16(slice, cursor) else {
                return;
            };
            cursor += 2;
            v as i32
        };
        cur_y += dy;
        ys.push(cur_y as f32);
    }

    // Flatten each quadratic TrueType contour into crisp polygons
    let mut start = 0usize;
    for end in end_pts {
        if end < start || end >= num_pts {
            break;
        }
        let cnt = end - start + 1;
        if cnt < 2 {
            start = end + 1;
            continue;
        }
        let mut raw: Vec<(f32, f32, bool)> = Vec::with_capacity(cnt);
        for i in start..=end {
            raw.push((xs[i], ys[i], (flags[i] & 0x01) != 0));
        }

        let poly = flatten_ttf_contour(&raw);
        if poly.len() >= 3 {
            out.push(poly);
        }
        start = end + 1;
    }
}

fn flatten_ttf_contour(raw: &[(f32, f32, bool)]) -> Vec<(f32, f32)> {
    let n = raw.len();
    // Build explicit sequence of (on-curve start, optional off-curve control, on-curve end)
    let mut poly = Vec::with_capacity(n * 3);

    // Find starting on-curve point
    let first_on = raw.iter().position(|p| p.2);
    let (start_pt, start_idx) = match first_on {
        Some(idx) => ((raw[idx].0, raw[idx].1), idx),
        None => {
            let last = raw[n - 1];
            let first = raw[0];
            (((last.0 + first.0) * 0.5, (last.1 + first.1) * 0.5), 0)
        }
    };

    let mut cur = start_pt;
    poly.push(cur);

    let mut step = if first_on.is_some() { 1 } else { 0 };
    while step < n {
        let p = raw[(start_idx + step) % n];
        if p.2 {
            cur = (p.0, p.1);
            poly.push(cur);
            step += 1;
        } else {
            let ctrl = (p.0, p.1);
            let next_p = if step + 1 < n {
                raw[(start_idx + step + 1) % n]
            } else {
                (start_pt.0, start_pt.1, true)
            };
            let end_pt = if next_p.2 {
                step += 2;
                (next_p.0, next_p.1)
            } else {
                step += 1;
                ((ctrl.0 + next_p.0) * 0.5, (ctrl.1 + next_p.1) * 0.5)
            };
            emit_quad_bezier(cur, ctrl, end_pt, &mut poly);
            cur = end_pt;
        }
    }
    poly
}

fn emit_quad_bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), out: &mut Vec<(f32, f32)>) {
    const STEPS: usize = 6;
    for s in 1..=STEPS {
        let t = (s as f32) / (STEPS as f32);
        let u = 1.0 - t;
        let x = u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0;
        let y = u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1;
        out.push((x, y));
    }
}

fn extract_compound_contours(
    face: &TtfFace,
    slice: &[u8],
    depth: usize,
    out: &mut Vec<Vec<(f32, f32)>>,
) {
    let mut cursor = 10usize;
    while let Some(flags) = read_u16(slice, cursor) {
        let Some(sub_gid) = read_u16(slice, cursor + 2) else {
            break;
        };
        cursor += 4;

        let (arg1, arg2) = if flags & 0x0001 != 0 {
            let Some(a1) = read_i16(slice, cursor) else { break };
            let Some(a2) = read_i16(slice, cursor + 2) else { break };
            cursor += 4;
            (a1 as f32, a2 as f32)
        } else {
            if cursor + 2 > slice.len() {
                break;
            }
            let a1 = slice[cursor] as i8 as f32;
            let a2 = slice[cursor + 1] as i8 as f32;
            cursor += 2;
            (a1, a2)
        };

        let (mut m00, mut m01, mut m10, mut m11) = (1.0_f32, 0.0_f32, 0.0_f32, 1.0_f32);
        if flags & 0x0008 != 0 {
            let s = read_i16(slice, cursor).unwrap_or(16384) as f32 / 16384.0;
            cursor += 2;
            m00 = s;
            m11 = s;
        } else if flags & 0x0040 != 0 {
            m00 = read_i16(slice, cursor).unwrap_or(16384) as f32 / 16384.0;
            m11 = read_i16(slice, cursor + 2).unwrap_or(16384) as f32 / 16384.0;
            cursor += 4;
        } else if flags & 0x0080 != 0 {
            m00 = read_i16(slice, cursor).unwrap_or(16384) as f32 / 16384.0;
            m01 = read_i16(slice, cursor + 2).unwrap_or(0) as f32 / 16384.0;
            m10 = read_i16(slice, cursor + 4).unwrap_or(0) as f32 / 16384.0;
            m11 = read_i16(slice, cursor + 6).unwrap_or(16384) as f32 / 16384.0;
            cursor += 8;
        }

        let (dx, dy) = if flags & 0x0002 != 0 {
            (arg1, arg2)
        } else {
            (0.0, 0.0)
        };

        let mut sub = Vec::new();
        face.extract_contours(sub_gid, depth, &mut sub);
        for mut c in sub {
            for p in &mut c {
                let nx = m00 * p.0 + m10 * p.1 + dx;
                let ny = m01 * p.0 + m11 * p.1 + dy;
                *p = (nx, ny);
            }
            out.push(c);
        }

        if flags & 0x0020 == 0 {
            break;
        }
    }
}

fn read_u16(d: &[u8], off: usize) -> Option<u16> {
    let s = d.get(off..off + 2)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

fn read_i16(d: &[u8], off: usize) -> Option<i16> {
    let s = d.get(off..off + 2)?;
    Some(i16::from_be_bytes([s[0], s[1]]))
}

fn read_u32(d: &[u8], off: usize) -> Option<u32> {
    let s = d.get(off..off + 4)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

/// Parse Format-0 horizontal pair kerning from Windows (`v0`) or Apple (`v1`) `kern` tables.
fn parse_kern_format0(d: &[u8]) -> Vec<(u32, i16)> {
    let mut pairs = Vec::new();
    if d.len() < 12 {
        return pairs;
    }
    let ver16 = read_u16(d, 0).unwrap_or(0);
    if ver16 == 0 {
        let n_tables = read_u16(d, 2).unwrap_or(0) as usize;
        let mut off = 4usize;
        for _ in 0..n_tables {
            let Some(len) = read_u16(d, off + 2).map(|v| v as usize) else { break };
            let Some(cov) = read_u16(d, off + 4) else { break };
            let fmt = cov >> 8;
            let horiz = (cov & 1) != 0;
            if fmt == 0 && horiz && off + 14 <= d.len() {
                let n_pairs = read_u16(d, off + 6).unwrap_or(0) as usize;
                let base = off + 14;
                for i in 0..n_pairs {
                    let p = base + i * 6;
                    if p + 6 > d.len() {
                        break;
                    }
                    let l = read_u16(d, p).unwrap_or(0) as u32;
                    let r = read_u16(d, p + 2).unwrap_or(0) as u32;
                    let val = read_i16(d, p + 4).unwrap_or(0);
                    pairs.push(((l << 16) | r, val));
                }
                break;
            }
            if len == 0 {
                break;
            }
            off += len;
        }
    } else if read_u32(d, 0) == Some(0x0001_0000) {
        let n_tables = read_u32(d, 4).unwrap_or(0) as usize;
        let mut off = 8usize;
        for _ in 0..n_tables {
            let Some(len) = read_u32(d, off).map(|v| v as usize) else { break };
            let Some(cov) = read_u16(d, off + 4) else { break };
            let fmt = cov & 0xFF;
            let vertical = (cov & 0x8000) != 0;
            if fmt == 0 && !vertical && off + 16 <= d.len() {
                let n_pairs = read_u16(d, off + 8).unwrap_or(0) as usize;
                let base = off + 16;
                for i in 0..n_pairs {
                    let p = base + i * 6;
                    if p + 6 > d.len() {
                        break;
                    }
                    let l = read_u16(d, p).unwrap_or(0) as u32;
                    let r = read_u16(d, p + 2).unwrap_or(0) as u32;
                    let val = read_i16(d, p + 4).unwrap_or(0);
                    pairs.push(((l << 16) | r, val));
                }
                break;
            }
            if len == 0 {
                break;
            }
            off += len;
        }
    }
    pairs.sort_unstable_by_key(|&(k, _)| k);
    pairs
}

// ---------------------------------------------------------------------------
// Global lazily-loaded System Font Stack (Regular + Bold + Mono + CJK)
// ---------------------------------------------------------------------------

pub struct FontStack {
    regular: OnceLock<Option<TtfFace>>,
    bold: OnceLock<Option<TtfFace>>,
    mono: OnceLock<Option<TtfFace>>,
    cjk: OnceLock<Option<TtfFace>>,
    cache: Mutex<HashMap<(u8, u16, u16), RasterGlyph>>,
}

static GLOBAL_FONTS: OnceLock<FontStack> = OnceLock::new();

pub fn global_fonts() -> &'static FontStack {
    GLOBAL_FONTS.get_or_init(|| FontStack {
        regular: OnceLock::new(),
        bold: OnceLock::new(),
        mono: OnceLock::new(),
        cjk: OnceLock::new(),
        cache: Mutex::new(HashMap::new()),
    })
}

#[derive(Clone, Copy)]
enum FontSlot {
    Regular,
    Bold,
    Mono,
    Cjk,
}

impl FontStack {
    /// Construct a completely empty font stack (simulates zero-font minimal containers).
    pub fn empty() -> Self {
        Self {
            regular: OnceLock::from(None),
            bold: OnceLock::from(None),
            mono: OnceLock::from(None),
            cjk: OnceLock::from(None),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Construct a font stack that loads Latin/Mono system fonts lazily but disables CJK fonts
    /// (simulates Linux environments with only `DejaVu`/`Liberation` installed).
    pub fn without_cjk() -> Self {
        Self {
            regular: OnceLock::new(),
            bold: OnceLock::new(),
            mono: OnceLock::new(),
            cjk: OnceLock::from(None),
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn regular_face(&self) -> Option<&TtfFace> {
        self.regular
            .get_or_init(|| load_system_slot(FontSlot::Regular))
            .as_ref()
    }

    fn bold_face(&self) -> Option<&TtfFace> {
        self.bold
            .get_or_init(|| load_system_slot(FontSlot::Bold))
            .as_ref()
    }

    fn mono_face(&self) -> Option<&TtfFace> {
        self.mono
            .get_or_init(|| load_system_slot(FontSlot::Mono))
            .as_ref()
    }

    fn cjk_face(&self) -> Option<&TtfFace> {
        self.cjk
            .get_or_init(|| load_system_slot(FontSlot::Cjk))
            .as_ref()
    }

    pub fn has_system_fonts(&self) -> bool {
        self.regular_face().is_some()
    }

    /// Kerning pixel offset between two adjacent characters in the same font face.
    pub fn kern_offset(&self, left: char, right: char, px_size: f32, style: FontStyle) -> f32 {
        if let (Some((f1, id1, g1)), Some((_, id2, g2))) =
            (self.select_face(left, style), self.select_face(right, style))
            && id1 == id2
        {
            return f1.kern_units(g1, g2) * (px_size / f1.units_per_em);
        }
        0.0
    }

    /// Measure exact text pixel width (including optical `kern` pair kerning).
    pub fn measure_width(&self, text: &str, px_size: f32, style: FontStyle) -> f32 {
        let mut total = 0.0_f32;
        let mut prev: Option<(u8, u16)> = None;
        for ch in text.chars() {
            if let Some((face, id, gid)) = self.select_face(ch, style) {
                if let Some((pid, pgid)) = prev
                    && pid == id
                {
                    total += face.kern_units(pgid, gid) * (px_size / face.units_per_em);
                }
                total += face.advance_units(gid) * (px_size / face.units_per_em);
                prev = Some((id, gid));
            } else {
                total += fallback_advance(ch, px_size, style == FontStyle::Mono);
                prev = None;
            }
        }
        total
    }

    /// Fetch or rasterize a cached anti-aliased glyph bitmap.
    pub fn rasterize(&self, ch: char, px_size: f32, style: FontStyle) -> Option<RasterGlyph> {
        if !px_size.is_finite() || px_size <= 0.0 {
            return None;
        }
        let px_size = px_size.clamp(1.0, 2048.0);
        let (face, face_id, gid) = self.select_face(ch, style)?;
        let size_key = (px_size * 4.0).round() as u16;
        let key = (face_id, gid, size_key);
        if let Ok(guard) = self.cache.lock()
            && let Some(cached) = guard.get(&key)
        {
            return Some(cached.clone());
        }
        let glyph = face.rasterize_glyph(gid, px_size);
        if let Ok(mut guard) = self.cache.lock() {
            if guard.len() > 8192 {
                guard.clear();
            }
            guard.insert(key, glyph.clone());
        }
        Some(glyph)
    }

    /// Ascent/descent baseline helper.
    pub fn metrics_ratio(&self, style: FontStyle) -> (f32, f32) {
        let face = match style {
            FontStyle::Bold => self.bold_face().or_else(|| self.regular_face()),
            FontStyle::Mono => self.mono_face().or_else(|| self.regular_face()),
            FontStyle::Regular => self.regular_face(),
        };
        if let Some(f) = face {
            (f.ascender / f.units_per_em, f.descender / f.units_per_em)
        } else {
            (0.80, -0.20)
        }
    }

    fn select_face(&self, ch: char, style: FontStyle) -> Option<(&TtfFace, u8, u16)> {
        let primary: Option<(&TtfFace, u8)> = match style {
            FontStyle::Bold => self
                .bold_face()
                .map(|f| (f, 1))
                .or_else(|| self.regular_face().map(|f| (f, 0))),
            FontStyle::Mono => self
                .mono_face()
                .map(|f| (f, 2))
                .or_else(|| self.regular_face().map(|f| (f, 0))),
            FontStyle::Regular => self.regular_face().map(|f| (f, 0)),
        };

        if let Some((f, id)) = primary {
            let gid = f.glyph_index(ch);
            if gid != 0 || ch == ' ' {
                return Some((f, id, gid));
            }
        }
        // Only open CJK font lazily when a glyph isn't present in the primary Latin/Mono face!
        if let Some(f) = self.cjk_face() {
            let gid = f.glyph_index(ch);
            if gid != 0 {
                return Some((f, 3, gid));
            }
        }
        if let Some(f) = self.regular_face() {
            let gid = f.glyph_index(ch);
            if gid != 0 {
                return Some((f, 0, gid));
            }
        }
        None
    }
}

fn load_first_paths(candidates: impl IntoIterator<Item = (PathBuf, usize)>) -> Option<TtfFace> {
    for (path, idx) in candidates {
        if let Some(f) = TtfFace::from_file(&path, idx) {
            return Some(f);
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn load_system_slot(slot: FontSlot) -> Option<TtfFace> {
    let list: &[(&str, usize)] = match slot {
        FontSlot::Regular => &[
            ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
            ("/System/Library/Fonts/Supplemental/Arial.ttf", 0),
            ("/System/Library/Fonts/Helvetica.ttc", 0),
            ("/System/Library/Fonts/SFNS.ttf", 0),
        ],
        FontSlot::Bold => &[
            ("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 0),
            ("/System/Library/Fonts/HelveticaNeue.ttc", 1),
            ("/System/Library/Fonts/Helvetica.ttc", 1),
        ],
        FontSlot::Mono => &[
            ("/System/Library/Fonts/Menlo.ttc", 0),
            ("/System/Library/Fonts/Supplemental/Courier New.ttf", 0),
        ],
        FontSlot::Cjk => &[
            ("/System/Library/Fonts/STHeiti Medium.ttc", 0),
            ("/System/Library/Fonts/STHeiti Light.ttc", 0),
            ("/System/Library/Fonts/Supplemental/Arial Unicode.ttf", 0),
        ],
    };
    load_first_paths(list.iter().map(|&(p, idx)| (PathBuf::from(p), idx)))
}

#[cfg(target_os = "windows")]
fn load_system_slot(slot: FontSlot) -> Option<TtfFace> {
    let fonts_dir = std::env::var_os("WINDIR")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("Fonts");
    let list: &[(&str, usize)] = match slot {
        FontSlot::Regular => &[
            ("segoeui.ttf", 0),
            ("arial.ttf", 0),
            ("calibri.ttf", 0),
            ("tahoma.ttf", 0),
        ],
        FontSlot::Bold => &[
            ("segoeuib.ttf", 0),
            ("arialbd.ttf", 0),
            ("calibrib.ttf", 0),
            ("tahomabd.ttf", 0),
        ],
        FontSlot::Mono => &[
            ("consola.ttf", 0),
            ("cour.ttf", 0),
            ("lucon.ttf", 0),
        ],
        FontSlot::Cjk => &[
            ("msyh.ttc", 0),
            ("simsun.ttc", 0),
            ("simhei.ttf", 0),
            ("YuGothR.ttc", 0),
            ("malgun.ttf", 0),
        ],
    };
    load_first_paths(list.iter().map(|&(name, idx)| (fonts_dir.join(name), idx)))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn load_system_slot(slot: FontSlot) -> Option<TtfFace> {
    let list: &[(&str, usize)] = match slot {
        FontSlot::Regular => &[
            ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
            ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", 0),
            ("/usr/share/fonts/TTF/DejaVuSans.ttf", 0),
            ("/usr/share/fonts/ttf-dejavu/DejaVuSans.ttf", 0),
            ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf", 0),
            ("/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/freefont/FreeSans.ttf", 0),
            ("/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf", 0),
        ],
        FontSlot::Bold => &[
            ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
            ("/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf", 0),
            ("/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", 0),
            ("/usr/share/fonts/ttf-dejavu/DejaVuSans-Bold.ttf", 0),
            ("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", 0),
            ("/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf", 0),
            ("/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf", 0),
            ("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf", 0),
            ("/usr/share/fonts/truetype/freefont/FreeSansBold.ttf", 0),
            ("/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf", 0),
        ],
        FontSlot::Mono => &[
            ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
            ("/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf", 0),
            ("/usr/share/fonts/TTF/DejaVuSansMono.ttf", 0),
            ("/usr/share/fonts/ttf-dejavu/DejaVuSansMono.ttf", 0),
            ("/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/liberation2/LiberationMono-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf", 0),
            ("/usr/share/fonts/truetype/freefont/FreeMono.ttf", 0),
            ("/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf", 0),
        ],
        FontSlot::Cjk => &[
            ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
            ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
            ("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", 0),
            ("/usr/share/fonts/truetype/arphic/uming.ttc", 0),
            ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 0),
        ],
    };
    load_first_paths(list.iter().map(|&(p, idx)| (PathBuf::from(p), idx)))
}

pub fn fallback_advance(ch: char, px_size: f32, mono: bool) -> f32 {
    let cp = ch as u32;
    if cp >= 0x2E80 || matches!(cp, 0x1100..=0x115F | 0x2600..=0x27BF) {
        px_size * 1.0
    } else if mono {
        px_size * 0.62
    } else {
        px_size * 0.56
    }
}

/// Compact built-in geometric vector stroke segments (`0..1` unit box) for fontless environments.
pub fn fallback_stroke_glyph(ch: char) -> &'static [(f32, f32, f32, f32)] {
    match ch.to_ascii_uppercase() {
        'A' => &[(0.1, 1.0, 0.5, 0.0), (0.5, 0.0, 0.9, 1.0), (0.25, 0.65, 0.75, 0.65)],
        'B' => &[(0.15, 0.0, 0.15, 1.0), (0.15, 0.0, 0.75, 0.0), (0.75, 0.0, 0.85, 0.25), (0.85, 0.25, 0.7, 0.48), (0.15, 0.48, 0.75, 0.48), (0.75, 0.48, 0.88, 0.74), (0.88, 0.74, 0.72, 1.0), (0.15, 1.0, 0.72, 1.0)],
        'C' => &[(0.85, 0.2, 0.65, 0.0), (0.65, 0.0, 0.3, 0.0), (0.3, 0.0, 0.15, 0.3), (0.15, 0.3, 0.15, 0.7), (0.15, 0.7, 0.3, 1.0), (0.3, 1.0, 0.65, 1.0), (0.65, 1.0, 0.85, 0.8)],
        'D' => &[(0.15, 0.0, 0.15, 1.0), (0.15, 0.0, 0.6, 0.0), (0.6, 0.0, 0.85, 0.3), (0.85, 0.3, 0.85, 0.7), (0.85, 0.7, 0.6, 1.0), (0.15, 1.0, 0.6, 1.0)],
        'E' => &[(0.18, 0.0, 0.18, 1.0), (0.18, 0.0, 0.82, 0.0), (0.18, 0.5, 0.72, 0.5), (0.18, 1.0, 0.82, 1.0)],
        'F' => &[(0.18, 0.0, 0.18, 1.0), (0.18, 0.0, 0.82, 0.0), (0.18, 0.5, 0.72, 0.5)],
        'G' => &[(0.85, 0.2, 0.65, 0.0), (0.65, 0.0, 0.3, 0.0), (0.3, 0.0, 0.15, 0.3), (0.15, 0.3, 0.15, 0.7), (0.15, 0.7, 0.3, 1.0), (0.3, 1.0, 0.8, 1.0), (0.8, 1.0, 0.8, 0.52), (0.52, 0.52, 0.8, 0.52)],
        'H' => &[(0.18, 0.0, 0.18, 1.0), (0.82, 0.0, 0.82, 1.0), (0.18, 0.5, 0.82, 0.5)],
        'I' => &[(0.5, 0.0, 0.5, 1.0), (0.28, 0.0, 0.72, 0.0), (0.28, 1.0, 0.72, 1.0)],
        'J' => &[(0.72, 0.0, 0.72, 0.75), (0.72, 0.75, 0.52, 1.0), (0.52, 1.0, 0.25, 0.9), (0.25, 0.9, 0.18, 0.72)],
        'K' => &[(0.18, 0.0, 0.18, 1.0), (0.82, 0.0, 0.22, 0.52), (0.36, 0.42, 0.85, 1.0)],
        'L' => &[(0.18, 0.0, 0.18, 1.0), (0.18, 1.0, 0.82, 1.0)],
        'M' => &[(0.12, 1.0, 0.12, 0.0), (0.12, 0.0, 0.5, 0.6), (0.5, 0.6, 0.88, 0.0), (0.88, 0.0, 0.88, 1.0)],
        'N' => &[(0.18, 1.0, 0.18, 0.0), (0.18, 0.0, 0.82, 1.0), (0.82, 1.0, 0.82, 0.0)],
        'O' | '0' => &[(0.3, 0.0, 0.7, 0.0), (0.7, 0.0, 0.86, 0.28), (0.86, 0.28, 0.86, 0.72), (0.86, 0.72, 0.7, 1.0), (0.7, 1.0, 0.3, 1.0), (0.3, 1.0, 0.14, 0.72), (0.14, 0.72, 0.14, 0.28), (0.14, 0.28, 0.3, 0.0)],
        'P' => &[(0.18, 0.0, 0.18, 1.0), (0.18, 0.0, 0.72, 0.0), (0.72, 0.0, 0.85, 0.25), (0.85, 0.25, 0.72, 0.52), (0.18, 0.52, 0.72, 0.52)],
        'Q' => &[(0.3, 0.0, 0.7, 0.0), (0.7, 0.0, 0.86, 0.28), (0.86, 0.28, 0.86, 0.72), (0.86, 0.72, 0.7, 1.0), (0.7, 1.0, 0.3, 1.0), (0.3, 1.0, 0.14, 0.72), (0.14, 0.72, 0.14, 0.28), (0.14, 0.28, 0.3, 0.0), (0.56, 0.68, 0.90, 1.0)],
        'R' => &[(0.18, 0.0, 0.18, 1.0), (0.18, 0.0, 0.72, 0.0), (0.72, 0.0, 0.85, 0.25), (0.85, 0.25, 0.72, 0.5), (0.18, 0.5, 0.72, 0.5), (0.52, 0.5, 0.85, 1.0)],
        'S' => &[(0.82, 0.18, 0.65, 0.0), (0.65, 0.0, 0.32, 0.0), (0.32, 0.0, 0.16, 0.22), (0.16, 0.22, 0.32, 0.48), (0.32, 0.48, 0.7, 0.54), (0.7, 0.54, 0.84, 0.78), (0.84, 0.78, 0.68, 1.0), (0.68, 1.0, 0.3, 1.0), (0.3, 1.0, 0.15, 0.82)],
        'T' => &[(0.12, 0.0, 0.88, 0.0), (0.5, 0.0, 0.5, 1.0)],
        'U' => &[(0.18, 0.0, 0.18, 0.75), (0.18, 0.75, 0.35, 1.0), (0.35, 1.0, 0.65, 1.0), (0.65, 1.0, 0.82, 0.75), (0.82, 0.75, 0.82, 0.0)],
        'V' => &[(0.14, 0.0, 0.5, 1.0), (0.5, 1.0, 0.86, 0.0)],
        'W' => &[(0.1, 0.0, 0.3, 1.0), (0.3, 1.0, 0.5, 0.45), (0.5, 0.45, 0.7, 1.0), (0.7, 1.0, 0.9, 0.0)],
        'X' => &[(0.16, 0.0, 0.84, 1.0), (0.84, 0.0, 0.16, 1.0)],
        'Y' => &[(0.16, 0.0, 0.5, 0.5), (0.84, 0.0, 0.5, 0.5), (0.5, 0.5, 0.5, 1.0)],
        'Z' => &[(0.16, 0.0, 0.84, 0.0), (0.84, 0.0, 0.16, 1.0), (0.16, 1.0, 0.84, 1.0)],
        '1' => &[(0.32, 0.2, 0.54, 0.0), (0.54, 0.0, 0.54, 1.0), (0.3, 1.0, 0.76, 1.0)],
        '2' => &[(0.2, 0.22, 0.42, 0.0), (0.42, 0.0, 0.75, 0.0), (0.75, 0.0, 0.82, 0.26), (0.82, 0.26, 0.18, 1.0), (0.18, 1.0, 0.84, 1.0)],
        '3' => &[(0.2, 0.14, 0.74, 0.0), (0.74, 0.0, 0.82, 0.26), (0.82, 0.26, 0.5, 0.48), (0.5, 0.48, 0.84, 0.72), (0.84, 0.72, 0.72, 1.0), (0.72, 1.0, 0.2, 0.88)],
        '4' => &[(0.68, 1.0, 0.68, 0.0), (0.68, 0.0, 0.16, 0.68), (0.16, 0.68, 0.86, 0.68)],
        '5' => &[(0.8, 0.0, 0.22, 0.0), (0.22, 0.0, 0.2, 0.46), (0.2, 0.46, 0.72, 0.46), (0.72, 0.46, 0.84, 0.74), (0.84, 0.74, 0.68, 1.0), (0.68, 1.0, 0.2, 0.9)],
        '6' => &[(0.76, 0.08, 0.34, 0.0), (0.34, 0.0, 0.18, 0.45), (0.18, 0.45, 0.18, 0.82), (0.18, 0.82, 0.45, 1.0), (0.45, 1.0, 0.82, 0.82), (0.82, 0.82, 0.76, 0.52), (0.76, 0.52, 0.18, 0.52)],
        '7' => &[(0.18, 0.0, 0.84, 0.0), (0.84, 0.0, 0.4, 1.0)],
        '8' => &[(0.3, 0.0, 0.7, 0.0), (0.7, 0.0, 0.82, 0.25), (0.82, 0.25, 0.2, 0.74), (0.2, 0.74, 0.32, 1.0), (0.32, 1.0, 0.68, 1.0), (0.68, 1.0, 0.82, 0.74), (0.82, 0.74, 0.2, 0.25), (0.2, 0.25, 0.3, 0.0)],
        '9' => &[(0.82, 0.48, 0.24, 0.48), (0.24, 0.48, 0.18, 0.18), (0.18, 0.18, 0.5, 0.0), (0.5, 0.0, 0.82, 0.18), (0.82, 0.18, 0.82, 0.75), (0.82, 0.75, 0.46, 1.0), (0.46, 1.0, 0.2, 0.92)],
        '-' => &[(0.2, 0.52, 0.8, 0.52)],
        '+' => &[(0.2, 0.52, 0.8, 0.52), (0.5, 0.22, 0.5, 0.82)],
        '=' => &[(0.2, 0.38, 0.8, 0.38), (0.2, 0.66, 0.8, 0.66)],
        '_' => &[(0.12, 0.96, 0.88, 0.96)],
        '/' => &[(0.24, 1.0, 0.76, 0.0)],
        '.' => &[(0.46, 0.9, 0.54, 0.98)],
        ',' => &[(0.52, 0.86, 0.42, 1.0)],
        ':' => &[(0.46, 0.32, 0.54, 0.4), (0.46, 0.82, 0.54, 0.9)],
        '(' => &[(0.66, 0.0, 0.36, 0.3), (0.36, 0.3, 0.36, 0.7), (0.36, 0.7, 0.66, 1.0)],
        ')' => &[(0.34, 0.0, 0.64, 0.3), (0.64, 0.3, 0.64, 0.7), (0.64, 0.7, 0.34, 1.0)],
        '[' => &[(0.66, 0.0, 0.36, 0.0), (0.36, 0.0, 0.36, 1.0), (0.36, 1.0, 0.66, 1.0)],
        ']' => &[(0.34, 0.0, 0.64, 0.0), (0.64, 0.0, 0.64, 1.0), (0.64, 1.0, 0.34, 1.0)],
        '<' => &[(0.74, 0.16, 0.24, 0.5), (0.24, 0.5, 0.74, 0.84)],
        '>' => &[(0.26, 0.16, 0.76, 0.5), (0.76, 0.5, 0.26, 0.84)],
        '!' => &[(0.5, 0.0, 0.5, 0.68), (0.48, 0.88, 0.52, 0.96)],
        '?' => &[(0.22, 0.22, 0.42, 0.0), (0.42, 0.0, 0.74, 0.0), (0.74, 0.0, 0.8, 0.26), (0.8, 0.26, 0.5, 0.54), (0.5, 0.54, 0.5, 0.72), (0.48, 0.9, 0.52, 0.98)],
        '*' => &[(0.5, 0.16, 0.5, 0.84), (0.2, 0.34, 0.8, 0.66), (0.8, 0.34, 0.2, 0.66)],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_latin_and_cjk_glyphs_from_system_ttf() {
        let fonts = global_fonts();
        if fonts.has_system_fonts() {
            let g_a = fonts.rasterize('A', 24.0, FontStyle::Bold).expect("glyph A");
            assert!(g_a.width > 8 && g_a.height > 10);
            assert!(g_a.alpha.iter().any(|&a| a > 200));

            let g_cn = fonts.rasterize('云', 24.0, FontStyle::Regular);
            if let Some(cn) = g_cn {
                assert!(cn.width > 8 && cn.alpha.iter().any(|&a| a > 180));
            }
        }
    }

    #[test]
    fn fontless_stack_degrades_gracefully_for_latin_cjk_and_emoji() {
        let empty = FontStack::empty();
        assert!(!empty.has_system_fonts());
        assert_eq!(empty.metrics_ratio(FontStyle::Regular), (0.80, -0.20));
        assert_eq!(empty.kern_offset('A', 'V', 16.0, FontStyle::Regular), 0.0);
        assert!(empty.rasterize('A', 16.0, FontStyle::Regular).is_none());
        assert!(empty.rasterize('云', 16.0, FontStyle::Regular).is_none());
        assert!(empty.rasterize('🚀', 16.0, FontStyle::Regular).is_none());

        let w = empty.measure_width("Hello 世界 🚀", 14.0, FontStyle::Regular);
        assert!(w.is_finite() && w > 60.0);
        for ch in ('A'..='Z').chain('0'..='9') {
            assert!(
                !fallback_stroke_glyph(ch).is_empty(),
                "missing fallback stroke for '{ch}'"
            );
        }
    }

    #[test]
    fn latin_only_stack_degrades_gracefully_for_cjk_and_emoji() {
        let latin_only = FontStack::without_cjk();
        let w = latin_only.measure_width("API 网关 🔥 v4.1", 16.0, FontStyle::Bold);
        assert!(w.is_finite() && w > 50.0);
        assert!(latin_only.rasterize('A', 0.0, FontStyle::Regular).is_none());
        assert!(latin_only.rasterize('A', f32::NAN, FontStyle::Regular).is_none());
        // Should never panic even if CJK or emoji glyph is absent from Latin font
        let _ = latin_only.rasterize('云', 18.0, FontStyle::Regular);
        let _ = latin_only.rasterize('🚀', 18.0, FontStyle::Regular);
    }
}
