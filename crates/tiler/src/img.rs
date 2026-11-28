//! Square RGB tiles, 2:1 downsampling, WebP encode (libwebp) and decode (image-webp).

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
        assert!(ox + src.size <= self.size && oy + src.size <= self.size);
        let (n, m) = (self.size as usize, src.size as usize);
        for y in 0..m {
            let d = ((oy as usize + y) * n + ox as usize) * 3;
            self.data[d..d + m * 3].copy_from_slice(&src.data[y * m * 3..(y + 1) * m * 3]);
        }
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

/// Decodes a square WebP to RGB (alpha, if any, is dropped). Pure Rust (image-webp).
pub fn decode_webp(bytes: &[u8]) -> Result<Rgb, String> {
    let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("webp decode: {e}"))?;
    let (w, h) = dec.dimensions();
    if w != h {
        return Err(format!("not square: {w}x{h}"));
    }
    let mut buf = vec![0u8; dec.output_buffer_size().ok_or("webp too large")?];
    dec.read_image(&mut buf)
        .map_err(|e| format!("webp decode: {e}"))?;
    let data = if dec.has_alpha() {
        buf.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect()
    } else {
        buf
    };
    Ok(Rgb { size: w, data })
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
}
