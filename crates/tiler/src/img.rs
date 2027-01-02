//! Square RGB tiles, 2:1 downsampling (box, Catmull-Rom or Lanczos3, #164), WebP encode
//! (libwebp) and decode (image-webp).

use std::sync::OnceLock;

/// A square RGB8 image, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgb {
    pub size: u32,
    pub data: Vec<u8>,
}

impl Rgb {
    pub fn filled(size: u32, c: [u8; 3]) -> Self {
        let n = size as usize * size as usize;
        let mut data = Vec::with_capacity(n * 3);
        for _ in 0..n {
            data.extend_from_slice(&c);
        }
        Self { size, data }
    }

    /// This image at half size (2 x 2 box filter, rounded).
    pub fn half(&self) -> Rgb {
        assert!(self.size.is_multiple_of(2));
        let (n, h) = (self.size as usize, self.size as usize / 2);
        let mut data = Vec::with_capacity(h * h * 3);
        for y in 0..h {
            for x in 0..h {
                let a = ((2 * y) * n + 2 * x) * 3;
                let b = a + n * 3;
                for c in 0..3 {
                    let s = u16::from(self.data[a + c])
                        + u16::from(self.data[a + 3 + c])
                        + u16::from(self.data[b + c])
                        + u16::from(self.data[b + 3 + c]);
                    data.push(((s + 2) / 4) as u8);
                }
            }
        }
        Rgb {
            size: h as u32,
            data,
        }
    }

    /// Copies `src` into this image with its top-left corner at (`ox`, `oy`).
    pub fn paste(&mut self, src: &Rgb, ox: u32, oy: u32) {
        assert!(
            ox.checked_add(src.size).is_some_and(|e| e <= self.size)
                && oy.checked_add(src.size).is_some_and(|e| e <= self.size)
        );
        if src.size == 0 {
            return;
        }
        let (n, m) = (self.size as usize, src.size as usize);
        for y in 0..m {
            let d = ((oy as usize + y) * n + ox as usize) * 3;
            self.data[d..d + m * 3].copy_from_slice(&src.data[y * m * 3..(y + 1) * m * 3]);
        }
    }
}

/// The filter that halves a pyramid level (`--filter`, #164). Filtering is in sRGB values, like
/// the box filter it replaces, and separable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// 2 x 2 average: soft, no ringing (the filter before #164).
    Box,
    /// Catmull-Rom cubic (B = 0, C = 0.5): 8 taps per axis.
    CatmullRom,
    /// Lanczos, a = 3: 12 taps per axis, the sharpest of the three, a little ringing.
    #[default]
    Lanczos3,
}

impl Filter {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "box" => Ok(Self::Box),
            "catmull-rom" => Ok(Self::CatmullRom),
            "lanczos3" => Ok(Self::Lanczos3),
            o => Err(format!("--filter {o}: use lanczos3, catmull-rom or box")),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::CatmullRom => "catmull-rom",
            Self::Lanczos3 => "lanczos3",
        }
    }
    /// Kernel support in output px (the source is twice as dense).
    fn radius(self) -> usize {
        match self {
            Self::Box => 1,
            Self::CatmullRom => 2,
            Self::Lanczos3 => 3,
        }
    }
    fn kernel(self, x: f64) -> f64 {
        let x = x.abs();
        match self {
            Self::Box => f64::from(u8::from(x < 0.5)),
            Self::CatmullRom => {
                if x < 1.0 {
                    1.5 * x * x * x - 2.5 * x * x + 1.0
                } else if x < 2.0 {
                    -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0
                } else {
                    0.0
                }
            }
            Self::Lanczos3 => {
                let sinc = |v: f64| {
                    if v == 0.0 {
                        1.0
                    } else {
                        let p = std::f64::consts::PI * v;
                        p.sin() / p
                    }
                };
                if x < 3.0 {
                    sinc(x) * sinc(x / 3.0)
                } else {
                    0.0
                }
            }
        }
    }
    /// Normalised weights for a 2:1 reduction: output px `i` (centre at source `2i + 1`)
    /// takes source px `2i + 1 - 2r .. 2i + 2r` (`2r` taps each side, `r` = radius).
    fn compute_weights(self) -> Vec<f32> {
        let r = self.radius() as i64;
        let w: Vec<f64> = (-2 * r + 1..=2 * r)
            .map(|k| self.kernel((k as f64 - 0.5) / 2.0))
            .collect();
        let sum: f64 = w.iter().sum();
        w.iter().map(|v| (v / sum) as f32).collect()
    }

    fn weights(self) -> &'static [f32] {
        static BOX_W: [f32; 4] = [0.0, 0.5, 0.5, 0.0];
        static CATMULL_W: OnceLock<[f32; 8]> = OnceLock::new();
        static LANCZOS3_W: OnceLock<[f32; 12]> = OnceLock::new();
        match self {
            Self::Box => &BOX_W,
            Self::CatmullRom => CATMULL_W.get_or_init(|| {
                Self::CatmullRom
                    .compute_weights()
                    .try_into()
                    .expect("8 taps")
            }),
            Self::Lanczos3 => LANCZOS3_W.get_or_init(|| {
                Self::Lanczos3
                    .compute_weights()
                    .try_into()
                    .expect("12 taps")
            }),
        }
    }
}

/// An `n` x `n` RGB8 image (`n` even) halved with `filter`, edges clamped. The box filter gives
/// exactly [`Rgb::half`].
pub fn downsample(img: &Rgb, filter: Filter) -> Rgb {
    if filter == Filter::Box {
        return img.half();
    }
    let n = img.size as usize;
    assert!(n.is_multiple_of(2));
    if n == 0 {
        return Rgb {
            size: 0,
            data: Vec::new(),
        };
    }
    let h = n / 2;
    let w = filter.weights();
    let taps = w.len();
    let first = 1 - taps as i64 / 2; // offset of tap 0 from 2i
    let src = |k: i64| k.clamp(0, n as i64 - 1) as usize;
    // horizontal: n rows x h columns, f32
    let mut tmp = vec![0f32; n * h * 3];
    let x_int_start = ((-first).max(0) as usize).div_ceil(2).min(h);
    let x_int_end = {
        let max_sx = n as i64 - (first + taps as i64 - 1);
        if max_sx <= 0 {
            0
        } else {
            ((max_sx + 1) / 2) as usize
        }
    }
    .min(h)
    .max(x_int_start);
    for y in 0..n {
        let row = &img.data[y * n * 3..(y + 1) * n * 3];
        let trow = &mut tmp[y * h * 3..(y + 1) * h * 3];
        for x in 0..x_int_start {
            let mut acc = [0f32; 3];
            let base = 2 * x as i64 + first;
            for (t, &wt) in w.iter().enumerate() {
                let sx = src(base + t as i64) * 3;
                acc[0] += wt * f32::from(row[sx]);
                acc[1] += wt * f32::from(row[sx + 1]);
                acc[2] += wt * f32::from(row[sx + 2]);
            }
            let d = x * 3;
            trow[d..d + 3].copy_from_slice(&acc);
        }
        for x in x_int_start..x_int_end {
            let mut acc = [0f32; 3];
            let base = (2 * x as i64 + first) as usize;
            for (t, &wt) in w.iter().enumerate() {
                let sx = (base + t) * 3;
                acc[0] += wt * f32::from(row[sx]);
                acc[1] += wt * f32::from(row[sx + 1]);
                acc[2] += wt * f32::from(row[sx + 2]);
            }
            let d = x * 3;
            trow[d..d + 3].copy_from_slice(&acc);
        }
        for x in x_int_end..h {
            let mut acc = [0f32; 3];
            let base = 2 * x as i64 + first;
            for (t, &wt) in w.iter().enumerate() {
                let sx = src(base + t as i64) * 3;
                acc[0] += wt * f32::from(row[sx]);
                acc[1] += wt * f32::from(row[sx + 1]);
                acc[2] += wt * f32::from(row[sx + 2]);
            }
            let d = x * 3;
            trow[d..d + 3].copy_from_slice(&acc);
        }
    }
    // vertical: row-major (y, t, x) sweep accumulating into an L1-resident row buffer
    let mut data = vec![0u8; h * h * 3];
    let mut row_acc = vec![0f32; h * 3];
    let row_len = h * 3;
    for y in 0..h {
        row_acc.fill(0.0);
        let base_y = 2 * y as i64 + first;
        for (t, &wt) in w.iter().enumerate() {
            let sy = src(base_y + t as i64);
            let srow = &tmp[sy * row_len..(sy + 1) * row_len];
            for (acc, &s) in row_acc.iter_mut().zip(srow) {
                *acc += wt * s;
            }
        }
        let drow = &mut data[y * row_len..(y + 1) * row_len];
        for (dst, &v) in drow.iter_mut().zip(&row_acc) {
            *dst = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    Rgb {
        size: h as u32,
        data,
    }
}

/// Unsharp mask: `img + amount * (img - blur)`, blur a 3 x 3 binomial kernel, edges clamped.
/// A very light amount (0.1-0.3) restores some crispness after downsampling.
pub fn unsharp(img: &Rgb, amount: f32) -> Rgb {
    if amount <= 0.0 || img.size == 0 {
        return img.clone();
    }
    let n = img.size as usize;
    let stride = n * 3;
    let at = |x: i64, y: i64, c: usize| {
        let (x, y) = (x.clamp(0, n as i64 - 1), y.clamp(0, n as i64 - 1));
        f32::from(img.data[(y as usize * n + x as usize) * 3 + c])
    };
    let mut data = vec![0u8; n * stride];
    let eval_clamped = |x: usize, y: usize, out: &mut [u8]| {
        let (xi, yi) = (x as i64, y as i64);
        for (c, slot) in out.iter_mut().enumerate().take(3) {
            let blur = (4.0 * at(xi, yi, c)
                + 2.0
                    * (at(xi - 1, yi, c)
                        + at(xi + 1, yi, c)
                        + at(xi, yi - 1, c)
                        + at(xi, yi + 1, c))
                + at(xi - 1, yi - 1, c)
                + at(xi + 1, yi - 1, c)
                + at(xi - 1, yi + 1, c)
                + at(xi + 1, yi + 1, c))
                / 16.0;
            let v = at(xi, yi, c);
            *slot = (v + amount * (v - blur)).round().clamp(0.0, 255.0) as u8;
        }
    };
    if n < 3 {
        for y in 0..n {
            for x in 0..n {
                let d = (y * n + x) * 3;
                eval_clamped(x, y, &mut data[d..d + 3]);
            }
        }
        return Rgb {
            size: img.size,
            data,
        };
    }
    // Top and bottom border rows
    for y in [0, n - 1] {
        for x in 0..n {
            let d = (y * n + x) * 3;
            eval_clamped(x, y, &mut data[d..d + 3]);
        }
    }
    // Interior rows with direct row slices
    for y in 1..n - 1 {
        let prev = &img.data[(y - 1) * stride..y * stride];
        let curr = &img.data[y * stride..(y + 1) * stride];
        let next = &img.data[(y + 1) * stride..(y + 2) * stride];
        let drow = &mut data[y * stride..(y + 1) * stride];
        eval_clamped(0, y, &mut drow[0..3]);
        for x in 1..n - 1 {
            let o = x * 3;
            let l = o - 3;
            let r = o + 3;
            for c in 0..3 {
                let v = f32::from(curr[o + c]);
                let blur = (4.0 * v
                    + 2.0
                        * (f32::from(curr[l + c])
                            + f32::from(curr[r + c])
                            + f32::from(prev[o + c])
                            + f32::from(next[o + c]))
                    + f32::from(prev[l + c])
                    + f32::from(prev[r + c])
                    + f32::from(next[l + c])
                    + f32::from(next[r + c]))
                    / 16.0;
                drow[o + c] = (v + amount * (v - blur)).round().clamp(0.0, 255.0) as u8;
            }
        }
        eval_clamped(n - 1, y, &mut drow[(n - 1) * 3..n * 3]);
    }
    Rgb {
        size: img.size,
        data,
    }
}

/// Nearest-neighbour 2x upscale (filter context for missing children, see `build.rs`).
pub fn double(img: &Rgb) -> Rgb {
    let n = img.size as usize;
    let m = 2 * n;
    let mut data = vec![0u8; m * m * 3];
    for y in 0..m {
        for x in 0..m {
            let s = ((y / 2) * n + x / 2) * 3;
            data[(y * m + x) * 3..(y * m + x) * 3 + 3].copy_from_slice(&img.data[s..s + 3]);
        }
    }
    Rgb {
        size: m as u32,
        data,
    }
}

/// Lossy WebP at `quality` (0-100), libwebp `method` 5 (slower, smaller).
pub fn encode_webp(img: &Rgb, quality: f32) -> Result<Vec<u8>, String> {
    let mut cfg = webp::WebPConfig::new().map_err(|()| "libwebp config")?;
    cfg.quality = quality;
    cfg.method = 5;
    let enc = webp::Encoder::from_rgb(&img.data, img.size, img.size);
    let mem = enc
        .encode_advanced(&cfg)
        .map_err(|e| format!("webp encode: {e:?}"))?;
    Ok(mem.to_vec())
}

/// Square RGBA image, row-major (for `aux/` bitfields and `fg/` transparent cutouts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub size: u32,
    pub data: Vec<u8>,
}

impl Rgba {
    pub fn filled(size: u32, c: [u8; 4]) -> Self {
        let n = size as usize * size as usize;
        let mut data = Vec::with_capacity(n * 4);
        for _ in 0..n {
            data.extend_from_slice(&c);
        }
        Self { size, data }
    }

    /// Premultiplied 2 x 2 box downsample so transparent fringes stay halo-free.
    pub fn half_premul(&self) -> Rgba {
        assert!(self.size.is_multiple_of(2));
        let (n, h) = (self.size as usize, self.size as usize / 2);
        let mut out = vec![0u8; h * h * 4];
        for y in 0..h {
            for x in 0..h {
                let mut sum_rgb = [0u32; 3];
                let mut sum_a = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let p = ((2 * y + dy) * n + (2 * x + dx)) * 4;
                        let a = u32::from(self.data[p + 3]);
                        sum_a += a;
                        for (k, acc) in sum_rgb.iter_mut().enumerate() {
                            *acc += u32::from(self.data[p + k]) * a;
                        }
                    }
                }
                let q = (y * h + x) * 4;
                if sum_a == 0 {
                    continue;
                }
                for (k, &acc) in sum_rgb.iter().enumerate() {
                    out[q + k] = (acc + sum_a / 2).checked_div(sum_a).unwrap_or(0).min(255) as u8;
                }
                out[q + 3] = ((sum_a + 2) / 4).min(255) as u8;
            }
        }
        Rgba {
            size: h as u32,
            data: out,
        }
    }

    pub fn paste(&mut self, src: &Rgba, ox: u32, oy: u32) {
        assert!(
            ox.checked_add(src.size).is_some_and(|e| e <= self.size)
                && oy.checked_add(src.size).is_some_and(|e| e <= self.size)
        );
        if src.size == 0 {
            return;
        }
        let (dn, sn) = (self.size as usize, src.size as usize);
        let row_bytes = sn * 4;
        for y in 0..sn {
            let s = y * row_bytes;
            let d = ((oy as usize + y) * dn + ox as usize) * 4;
            self.data[d..d + row_bytes].copy_from_slice(&src.data[s..s + row_bytes]);
        }
    }
}

/// Lossless WebP (VP8L) with exact RGB round-trip for depth tiles (#68).
pub fn encode_webp_lossless(img: &Rgb) -> Result<Vec<u8>, String> {
    let enc = webp::Encoder::from_rgb(&img.data, img.size, img.size);
    Ok(enc.encode_lossless().to_vec())
}

/// Lossy RGBA WebP at `quality` (0-100), libwebp `method` 5 (#262 `fg/`).
pub fn encode_webp_rgba(img: &Rgba, quality: f32) -> Result<Vec<u8>, String> {
    let mut cfg = webp::WebPConfig::new().map_err(|()| "libwebp config")?;
    cfg.quality = quality;
    cfg.method = 5;
    let enc = webp::Encoder::from_rgba(&img.data, img.size, img.size);
    let mem = enc
        .encode_advanced(&cfg)
        .map_err(|e| format!("webp encode: {e:?}"))?;
    Ok(mem.to_vec())
}

/// Lossless RGBA WebP (`VP8L`) with exact byte round-trip (#262 `aux/`).
pub fn encode_webp_rgba_lossless(img: &Rgba) -> Result<Vec<u8>, String> {
    let enc = webp::Encoder::from_rgba(&img.data, img.size, img.size);
    Ok(enc.encode_lossless().to_vec())
}

fn decode_webp_raw(bytes: &[u8]) -> Result<(u32, bool, Vec<u8>), String> {
    let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("webp decode: {e}"))?;
    let (w, h) = dec.dimensions();
    if w != h {
        return Err(format!("not square: {w}x{h}"));
    }
    let mut buf = vec![0u8; dec.output_buffer_size().ok_or("webp too large")?];
    dec.read_image(&mut buf)
        .map_err(|e| format!("webp decode: {e}"))?;
    Ok((w, dec.has_alpha(), buf))
}

/// Decodes a square WebP to RGB (alpha, if any, is dropped). Pure Rust (image-webp).
pub fn decode_webp(bytes: &[u8]) -> Result<Rgb, String> {
    let (size, has_alpha, buf) = decode_webp_raw(bytes)?;
    let data = if has_alpha {
        buf.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    } else {
        buf
    };
    Ok(Rgb { size, data })
}

/// Decodes a square WebP to RGBA (opaque `a = 255` when the input has no alpha).
pub fn decode_webp_rgba(bytes: &[u8]) -> Result<Rgba, String> {
    let (size, has_alpha, buf) = decode_webp_raw(bytes)?;
    let data = if has_alpha {
        buf
    } else {
        buf.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect()
    };
    Ok(Rgba { size, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_then_paste_into_quadrant() {
        let mut child = Rgb::filled(4, [0, 0, 0]);
        // top-left 2 x 2 block: 0, 10, 20, 30 → mean 15
        for (k, v) in [(0usize, 0u8), (1, 10), (4, 20), (5, 30)] {
            child.data[k * 3] = v;
        }
        let h = child.half();
        assert_eq!(h.size, 2);
        assert_eq!(h.data[0], 15);
        let mut parent = Rgb::filled(4, [9, 9, 9]);
        parent.paste(&h, 2, 0);
        // quadrant (1, 0) = columns 2..4, rows 0..2
        assert_eq!(parent.data[2 * 3], 15);
        assert_eq!(parent.data[0], 9, "other quadrants untouched");
        assert_eq!(parent.data[(2 * 4) * 3], 9);
    }

    #[test]
    fn filters_keep_flat_colour_and_box_matches_half() {
        let flat = Rgb::filled(16, [200, 120, 40]);
        for f in [Filter::Box, Filter::CatmullRom, Filter::Lanczos3] {
            let h = downsample(&flat, f);
            assert_eq!(h.size, 8);
            assert!(h.data.chunks(3).all(|p| p == [200, 120, 40]), "{f:?}");
            let w = f.weights();
            assert_eq!(w.len(), 4 * f.radius());
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
        let mut img = Rgb::filled(8, [0, 0, 0]);
        for (k, v) in img.data.iter_mut().enumerate() {
            *v = (k * 37 % 251) as u8;
        }
        assert_eq!(downsample(&img, Filter::Box), img.half());
        assert_eq!(Filter::parse("lanczos3"), Ok(Filter::Lanczos3));
        assert!(Filter::parse("bicubic").is_err());
    }

    #[test]
    fn lanczos_keeps_more_detail_contrast_than_box() {
        // vertical stripes with an 8 px period, amplitude 100: the output samples them at
        // +-cos(pi / 4), a range of 141 for a perfect filter. Box keeps cos(pi / 8) of that
        // (130), Lanczos3 all of it
        let n = 64usize;
        let mut img = Rgb::filled(n as u32, [0, 0, 0]);
        for y in 0..n {
            for x in 0..n {
                let v = 128.0 + 100.0 * (std::f64::consts::TAU * (x as f64 + 0.5) / 8.0).cos();
                img.data[(y * n + x) * 3..(y * n + x) * 3 + 3].fill(v.round() as u8);
            }
        }
        let contrast = |f: Filter| {
            let h = downsample(&img, f);
            let row: Vec<u8> = (8..24).map(|x| h.data[(16 * 32 + x) * 3]).collect();
            row.iter().max().unwrap() - row.iter().min().unwrap()
        };
        let (b, c, l) = (
            contrast(Filter::Box),
            contrast(Filter::CatmullRom),
            contrast(Filter::Lanczos3),
        );
        assert!(b < c && c <= l, "box {b} catmull-rom {c} lanczos3 {l}");
        assert!(b <= 131 && l >= 139, "box {b} catmull-rom {c} lanczos3 {l}");
    }

    #[test]
    fn unsharp_leaves_flat_colour_and_double_is_nearest() {
        let flat = Rgb::filled(8, [10, 20, 30]);
        assert_eq!(unsharp(&flat, 0.3), flat);
        let d = double(&Rgb {
            size: 1,
            data: vec![1, 2, 3],
        });
        assert_eq!(d.size, 2);
        assert!(d.data.chunks(3).all(|p| p == [1, 2, 3]));
    }

    #[test]
    fn webp_round_trip() {
        let img = Rgb::filled(64, [200, 120, 40]);
        let bytes = encode_webp(&img, 80.0).unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        let back = decode_webp(&bytes).unwrap();
        assert_eq!(back.size, 64);
        let d = back
            .data
            .iter()
            .zip(&img.data)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(d.unwrap() <= 4, "lossy error {d:?}");
    }

    #[test]
    fn webp_lossless_is_exact() {
        let mut img = Rgb::filled(32, [0, 0, 0]);
        for (i, ch) in img.data.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            ch[0] = ((i >> 8) & 0x0f) as u8;
            ch[1] = (i & 0xff) as u8;
            ch[2] = if i % 7 == 0 { 0 } else { 34 };
        }
        let bytes = encode_webp_lossless(&img).unwrap();
        let back = decode_webp(&bytes).unwrap();
        assert_eq!(back, img);
    }

    #[test]
    fn rgba_half_premul_and_vp8l_roundtrip() {
        let mut child = Rgba::filled(4, [0, 0, 0, 0]);
        // 1 opaque bright terracotta pixel in top-left 2x2 block; 3 empty transparent pixels:
        // premultiplied halving must preserve exact RGB without dark fringe!
        child.data[0..4].copy_from_slice(&[200, 100, 60, 255]);
        let half = child.half_premul();
        assert_eq!(half.size, 2);
        assert_eq!(&half.data[0..4], &[200, 100, 60, 64]);
        assert_eq!(&half.data[4..8], &[0, 0, 0, 0]);

        let bytes = encode_webp_rgba_lossless(&child).unwrap();
        assert_eq!(&bytes[12..16], b"VP8L");
        assert_eq!(decode_webp_rgba(&bytes).unwrap(), child);
    }
}
