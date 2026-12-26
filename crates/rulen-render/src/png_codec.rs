//! Zero-dependency pure-Rust PNG encoder with PNG Sub-filter, CRC32, Adler32,
//! and fast LZ77 + Fixed-Huffman DEFLATE compression (RFC 1951 / RFC 1950).

/// Encode an RGBA8 buffer (`width * height * 4` bytes) into a compact compressed PNG.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    debug_assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);

    // Apply PNG Sub filter (filter byte = 1) per scanline for great compression on flat UI fills
    let stride = (width as usize) * 4;
    let mut filtered = Vec::with_capacity((stride + 1) * (height as usize));
    for y in 0..(height as usize) {
        let row = &rgba[y * stride..(y + 1) * stride];
        filtered.push(1u8); // Filter type 1: Sub
        for i in 0..stride {
            let left = if i >= 4 { row[i - 4] } else { 0 };
            filtered.push(row[i].wrapping_sub(left));
        }
    }

    let compressed = zlib_compress_fixed(&filtered);

    let mut out = Vec::with_capacity(compressed.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    // IHDR
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0; // deflate
    ihdr[11] = 0; // adaptive filter
    ihdr[12] = 0; // non-interlaced
    write_chunk(&mut out, b"IHDR", &ihdr);

    // IDAT
    write_chunk(&mut out, b"IDAT", &compressed);

    // IEND
    write_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    crc = crc32_update(crc, chunk_type);
    crc = crc32_update(crc, data);
    out.extend_from_slice(&(!crc).to_be_bytes());
}

const CRC32_NIBBLE: [u32; 16] = [
    0x0000_0000, 0x1DB7_1064, 0x3B6E_20C8, 0x26D9_30AC,
    0x76DC_4190, 0x6B6B_51F4, 0x4DB2_6158, 0x5005_713C,
    0xEDB8_8320, 0xF00F_9344, 0xD6D6_A3E8, 0xCB61_B38C,
    0x9B64_C2B0, 0x86D3_D2D4, 0xA00A_E278, 0xBDBDF21C,
];

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc ^= b as u32;
        crc = (crc >> 4) ^ CRC32_NIBBLE[(crc & 0xF) as usize];
        crc = (crc >> 4) ^ CRC32_NIBBLE[(crc & 0xF) as usize];
    }
    crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for chunk in data.chunks(5552) {
        for &b in chunk {
            s1 += b as u32;
            s2 += s1;
        }
        s1 %= MOD;
        s2 %= MOD;
    }
    (s2 << 16) | s1
}

struct BitWriter {
    buf: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
            acc: 0,
            bits: 0,
        }
    }

    #[inline]
    fn write_lsb(&mut self, val: u32, nbits: u32) {
        self.acc |= (val as u64) << self.bits;
        self.bits += nbits;
        while self.bits >= 8 {
            self.buf.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
    }

    /// Huffman codes in DEFLATE are written MSB-first.
    #[inline]
    fn write_huff_msb(&mut self, code: u32, nbits: u32) {
        let rev = (code.reverse_bits()) >> (32 - nbits);
        self.write_lsb(rev, nbits);
    }

    #[inline]
    fn write_lit_len(&mut self, sym: u32) {
        if sym <= 143 {
            self.write_huff_msb(0x30 + sym, 8);
        } else if sym <= 255 {
            self.write_huff_msb(0x190 + (sym - 144), 9);
        } else if sym <= 279 {
            self.write_huff_msb(sym - 256, 7);
        } else {
            self.write_huff_msb(0xC0 + (sym - 280), 8);
        }
    }

    fn flush_to_byte(&mut self) {
        if self.bits > 0 {
            self.buf.push((self.acc & 0xFF) as u8);
            self.acc = 0;
            self.bits = 0;
        }
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn encode_length(bw: &mut BitWriter, len: usize) {
    let l = len as u16;
    if l == 258 {
        bw.write_lit_len(285);
        return;
    }
    let mut idx = 0usize;
    while idx + 1 < 28 && LEN_BASE[idx + 1] <= l {
        idx += 1;
    }
    bw.write_lit_len(257 + idx as u32);
    let eb = LEN_EXTRA[idx] as u32;
    if eb > 0 {
        bw.write_lsb((l - LEN_BASE[idx]) as u32, eb);
    }
}

fn encode_distance(bw: &mut BitWriter, dist: usize) {
    let d = dist as u16;
    let mut idx = 0usize;
    while idx + 1 < 30 && DIST_BASE[idx + 1] <= d {
        idx += 1;
    }
    bw.write_huff_msb(idx as u32, 5);
    let eb = DIST_EXTRA[idx] as u32;
    if eb > 0 {
        bw.write_lsb((d - DIST_BASE[idx]) as u32, eb);
    }
}

fn zlib_compress_fixed(data: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new(data.len() / 4 + 32);
    // Zlib header (deflate, 32K window, fastest level, FCHECK valid: 0x7801 % 31 == 0)
    bw.buf.push(0x78);
    bw.buf.push(0x01);

    // Single final Fixed-Huffman DEFLATE block: BFINAL=1, BTYPE=01 (LSB-first -> 0b011)
    bw.write_lsb(0b011, 3);

    const HASH_BITS: usize = 15;
    const HASH_SIZE: usize = 1 << HASH_BITS;
    let mut head = vec![u32::MAX; HASH_SIZE];
    let len = data.len();
    let mut pos = 0usize;

    let hash3 = |p: usize| -> usize {
        let v = ((data[p] as usize) << 16) | ((data[p + 1] as usize) << 8) | (data[p + 2] as usize);
        ((v.wrapping_mul(2_654_435_761)) >> (32 - HASH_BITS)) & (HASH_SIZE - 1)
    };

    while pos < len {
        // Fast RLE detection for repeated zero/constant spans (huge speedup & compression on flat canvases!)
        if pos >= 4 && pos + 3 <= len {
            let h = hash3(pos);
            let prev = head[h];
            head[h] = pos as u32;

            let mut best_len = 0usize;
            let mut best_dist = 0usize;

            // Check distance-1 / distance-4 run first (common in RGBA Sub-filtered rows!)
            for cand_dist in [1usize, 4usize] {
                if pos >= cand_dist && data[pos] == data[pos - cand_dist] {
                    let max_m = (len - pos).min(258);
                    let mut m = 0;
                    while m < max_m && data[pos + m] == data[pos - cand_dist + m] {
                        m += 1;
                    }
                    if m >= 3 && m > best_len {
                        best_len = m;
                        best_dist = cand_dist;
                    }
                }
            }

            if best_len < 32 && prev != u32::MAX {
                let dist = pos - prev as usize;
                if dist > 0 && dist <= 32768 {
                    let p0 = prev as usize;
                    let max_m = (len - pos).min(258);
                    let mut m = 0;
                    while m < max_m && data[p0 + m] == data[pos + m] {
                        m += 1;
                    }
                    if m >= 3 && m > best_len {
                        best_len = m;
                        best_dist = dist;
                    }
                }
            }

            if best_len >= 3 {
                encode_length(&mut bw, best_len);
                encode_distance(&mut bw, best_dist);
                if best_dist > 4 {
                    let step = if best_len > 16 { 4 } else { 2 };
                    let mut k = 1;
                    while k < best_len && pos + k + 2 < len {
                        let hk = hash3(pos + k);
                        head[hk] = (pos + k) as u32;
                        k += step;
                    }
                }
                pos += best_len;
                continue;
            }
        } else if pos + 2 < len {
            let h = hash3(pos);
            head[h] = pos as u32;
        }

        bw.write_lit_len(data[pos] as u32);
        pos += 1;
    }

    // End-of-block symbol 256
    bw.write_lit_len(256);
    bw.flush_to_byte();

    // Adler-32 trailer
    let adler = adler32(data);
    bw.buf.extend_from_slice(&adler.to_be_bytes());
    bw.buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_png_signature_and_chunks() {
        let mut rgba = vec![0u8; 64 * 48 * 4];
        for y in 0..48 {
            for x in 0..64 {
                let i = (y * 64 + x) * 4;
                rgba[i] = (x * 4) as u8;
                rgba[i + 1] = (y * 5) as u8;
                rgba[i + 2] = 180;
                rgba[i + 3] = 255;
            }
        }
        let png = encode_rgba_png(64, 48, &rgba);
        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
        assert!(png.len() < rgba.len() / 2);
        assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
    }
}
