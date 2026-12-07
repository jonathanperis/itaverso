//! Procedural sprite and aircraft atlas generator for the viewer (issues #9, #58).
//!
//! Writes:
//!
//! * `sprites.png`            256x64 RGBA atlas: car, boat, plane, spare.
//! * `planes.png`             768x128 RGBA atlas of the live aircraft groups (#58).

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--planes") {
        // only the plane atlas, e.g. `gen-tiles --planes out/planes.png`
        let p = PathBuf::from(
            std::env::args()
                .nth(2)
                .unwrap_or_else(|| "planes.png".into()),
        );
        write_plane_atlas(&p);
        return;
    }
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "assets".into()));
    write_atlas(&out.join("sprites.png"));
    write_plane_atlas(&out.join("planes.png"));
}

fn write_png(path: &Path, w: u32, h: u32, ct: png::ColorType, data: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let f = fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(BufWriter::new(f), w, h);
    enc.set_color(ct);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    enc.write_header().unwrap().write_image_data(data).unwrap();
}

// ---------------------------------------------------------------- sprite atlas

fn write_atlas(path: &Path) {
    const C: usize = 64;
    let mut img = vec![0u8; 4 * C * C * 4];
    // signed-distance-ish shape functions in cell-local coords (-32..32), facing +x
    fn rbox(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
        let qx = x.abs() - hw + r;
        let qy = y.abs() - hh + r;
        (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - r
    }
    let shapes: [&dyn Fn(f32, f32) -> Option<[u8; 3]>; 4] = [
        // car: body + dark windshield + rear window
        &|x, y| {
            if rbox(x, y, 22.0, 11.0, 5.0) > 0.0 {
                return None;
            }
            let glass =
                (x > 5.0 && x < 12.0 && y.abs() < 8.5) || (x > -16.0 && x < -11.0 && y.abs() < 8.5);
            let edge = rbox(x, y, 22.0, 11.0, 5.0) > -1.5;
            Some(if edge {
                [60, 60, 60]
            } else if glass {
                [40, 50, 70]
            } else {
                [250, 250, 250]
            })
        },
        // boat: pointed hull, cabin
        &|x, y| {
            let hull = rbox(x, y, 24.0, 9.0, 8.0) <= 0.0
                || (x > 10.0 && x < 30.0 && y.abs() < 9.0 * (1.0 - (x - 10.0) / 20.0));
            if !hull {
                return None;
            }
            let cabin = rbox(x + 6.0, y, 8.0, 5.0, 2.0) <= 0.0;
            Some(if cabin {
                [90, 90, 100]
            } else {
                [250, 250, 250]
            })
        },
        // plane: fuselage + wings + tail
        &|x, y| {
            let fus = rbox(x, y, 28.0, 4.0, 4.0) <= 0.0;
            let wing = y.abs() < 27.0 && x < 6.0 - y.abs() * 0.35 && x > -6.0 - y.abs() * 0.35;
            let tail = y.abs() < 11.0 && x < -20.0 - y.abs() * 0.3 && x > -27.0 - y.abs() * 0.3;
            if fus || wing || tail {
                Some(if fus {
                    [255, 255, 255]
                } else {
                    [215, 215, 220]
                })
            } else {
                None
            }
        },
        // spare: round marker
        &|x, y| {
            if x.hypot(y) < 12.0 {
                Some([255, 255, 255])
            } else {
                None
            }
        },
    ];
    for (cell, shape) in shapes.iter().enumerate() {
        for py in 0..C {
            for px in 0..C {
                // 4x4 supersampling for antialiased edges
                let (mut cov, mut col) = (0u32, [0u32; 3]);
                for sy in 0..4 {
                    for sx in 0..4 {
                        let x = px as f32 + (sx as f32 + 0.5) / 4.0 - 32.0;
                        let y = py as f32 + (sy as f32 + 0.5) / 4.0 - 32.0;
                        if let Some(c) = shape(x, y) {
                            cov += 1;
                            for k in 0..3 {
                                col[k] += c[k] as u32;
                            }
                        }
                    }
                }
                let i = (py * 4 * C + cell * C + px) * 4;
                for k in 0..3 {
                    img[i + k] = col[k].checked_div(cov).unwrap_or(0) as u8;
                }
                img[i + 3] = (cov * 255 / 16) as u8;
            }
        }
    }
    write_png(path, (4 * C) as u32, C as u32, png::ColorType::Rgba, &img);
}

// ---------------------------------------------------------------- plane atlas (#58)

/// One cell of `planes.png`, px (cells side by side, nose towards +x).
const PLANE_CELL: usize = 128;

/// `planes.png`: 6 x 128 px cells, one per sprite group, in the order of
/// `itaverso_shared::aircraft::Group::ALL`: narrow-body, wide-body, turboprop, light,
/// helicopter, unknown. Seen from above, nose towards +x, in the map's palette: warm off-white
/// with a dark warm outline and the terracotta accent on the tail. The viewer foreshortens and
/// rotates them onto the ground, and uses the same alpha (blurred) for the shadow.
fn write_plane_atlas(path: &Path) {
    const N: usize = 6;
    const C: usize = PLANE_CELL;
    const BODY: [u8; 4] = [246, 242, 233, 255];
    const WING: [u8; 4] = [228, 221, 208, 255];
    const ENGINE: [u8; 4] = [150, 146, 142, 255];
    const GLASS: [u8; 4] = [58, 66, 84, 255];
    const ACCENT: [u8; 4] = [180, 83, 46, 255];
    const LINE: [u8; 4] = [74, 64, 56, 255];
    const GREY: [u8; 4] = [206, 206, 210, 255];
    const PROP: [u8; 4] = [90, 90, 96, 110];
    const ROTOR: [u8; 4] = [90, 90, 96, 40];
    const BLADE: [u8; 4] = [70, 66, 64, 235];

    fn rbox(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> bool {
        let qx = x.abs() - hw + r;
        let qy = y.abs() - hh + r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r <= 0.0
    }
    fn ell(x: f32, y: f32, rx: f32, ry: f32) -> bool {
        (x / rx).powi(2) + (y / ry).powi(2) <= 1.0
    }
    /// A tapered, swept wing pair: leading edge at `x0` on the centre line, swept back by
    /// `sweep` at the tip, `span` per side, chord `c0` at the root and `c1` at the tip.
    fn wing(x: f32, y: f32, x0: f32, span: f32, sweep: f32, c0: f32, c1: f32) -> bool {
        let f = y.abs() / span;
        if f > 1.0 {
            return false;
        }
        let le = x0 - sweep * f;
        let te = le - (c0 + (c1 - c0) * f);
        x <= le && x >= te
    }
    /// Fuselage: a long rounded box with a pointed nose and a tapered tail cone.
    fn fuselage(x: f32, y: f32, nose: f32, tail: f32, r: f32) -> bool {
        let len = nose - tail;
        let mid = (nose + tail) / 2.0;
        if !rbox(x - mid, y, len / 2.0, r, r) {
            return false;
        }
        // taper the last fifth to a narrower cone
        let cone = tail + len * 0.22;
        x >= cone || y.abs() <= r * (0.45 + 0.55 * (x - tail) / (cone - tail))
    }

    // Each shape: the solid parts in paint order (later wins) and any translucent overlay.
    type Shape = fn(f32, f32) -> Option<[u8; 4]>;
    fn jet(x: f32, y: f32, k: f32, engines: &[(f32, f32)]) -> Option<[u8; 4]> {
        // k: 1 narrow, larger is the wide-body's girth
        let r = 6.0 * k;
        if fuselage(x, y, 58.0, -58.0, r) {
            if x > 47.0 && x < 50.5 && y.abs() < r * 0.6 {
                return Some(GLASS);
            }
            if x < -40.0 && y.abs() < 2.2 * k {
                return Some(ACCENT);
            }
            return Some(BODY);
        }
        for &(ey, ex) in engines {
            if rbox(x - ex, y.abs() - ey, 7.5 * k, 3.4 * k, 3.0 * k) {
                return Some(ENGINE);
            }
        }
        if wing(x, y, 14.0, 52.0 + 8.0 * (k - 1.0), 26.0, 26.0 * k, 8.0) {
            return Some(WING);
        }
        if wing(x, y, -36.0, 20.0 + 6.0 * (k - 1.0), 12.0, 14.0, 6.0) {
            return Some(WING);
        }
        None
    }
    let shapes: [Shape; N] = [
        // narrow-body: twin engines under swept wings
        |x, y| jet(x, y, 1.0, &[(18.0, 7.0)]),
        // wide-body: wider fuselage, longer wings, bigger engines
        |x, y| jet(x, y, 1.45, &[(24.0, 5.0)]),
        // turboprop: straight wing, two nacelles with propeller discs, T-tail
        |x, y| {
            let r = 5.5;
            if (x - 27.0).abs() < 1.6 && (y.abs() - 17.0).abs() < 10.0 {
                return Some(PROP);
            }
            if rbox(x - 15.0, y.abs() - 17.0, 10.0, 3.6, 3.0) {
                return Some(ENGINE);
            }
            if fuselage(x, y, 48.0, -50.0, r) {
                if x > 37.0 && x < 42.0 && y.abs() < 4.0 {
                    return Some(GLASS);
                }
                if x < -38.0 && y.abs() < 2.0 {
                    return Some(ACCENT);
                }
                return Some(BODY);
            }
            if wing(x, y, 14.0, 54.0, 3.0, 15.0, 10.0) {
                return Some(WING);
            }
            if wing(x, y, -38.0, 17.0, 4.0, 11.0, 7.0) {
                return Some(WING);
            }
            None
        },
        // light aircraft: short body, straight high wing, propeller at the nose
        |x, y| {
            if (x - 37.0).abs() < 1.6 && y.abs() < 12.0 {
                return Some(PROP);
            }
            if fuselage(x, y, 36.0, -42.0, 5.5) {
                if x > 14.0 && x < 22.0 && y.abs() < 4.2 {
                    return Some(GLASS);
                }
                if x < -32.0 && y.abs() < 2.0 {
                    return Some(ACCENT);
                }
                return Some(BODY);
            }
            if rbox(x - 9.0, y, 7.0, 56.0, 4.0) {
                return Some(WING);
            }
            if rbox(x + 36.0, y, 5.0, 17.0, 2.5) {
                return Some(WING);
            }
            None
        },
        // helicopter: cabin, tail boom with a fin and tail rotor, main rotor disc and blades
        |x, y| {
            let (bx, by) = (x - 6.0, y);
            let a = 0.45f32;
            let (u, v) = (bx * a.cos() + by * a.sin(), -bx * a.sin() + by * a.cos());
            let blade = (u.abs() < 52.0 && v.abs() < 1.8) || (v.abs() < 52.0 && u.abs() < 1.8);
            if blade {
                return Some(BLADE);
            }
            if ell(x - 16.0, y, 26.0, 14.0) {
                if x > 32.0 && y.abs() < 9.0 {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if x > -54.0 && x < -4.0 && y.abs() < 3.2 {
                return Some(if x < -44.0 { ACCENT } else { BODY });
            }
            if rbox(x + 50.0, y - 6.0, 2.0, 7.0, 1.0) {
                return Some(LINE);
            }
            if bx.hypot(by) < 53.0 {
                return Some(ROTOR);
            }
            None
        },
        // unknown: a plain grey aircraft
        |x, y| {
            if fuselage(x, y, 50.0, -50.0, 5.5) {
                return Some(GREY);
            }
            if wing(x, y, 10.0, 46.0, 18.0, 22.0, 8.0) || wing(x, y, -32.0, 18.0, 9.0, 12.0, 6.0) {
                return Some([186, 186, 192, 255]);
            }
            None
        },
    ];

    // solid = opaque part of the shape; the outline is drawn on its inner edge
    let solid = |s: Shape, x: f32, y: f32| s(x, y).is_some_and(|c| c[3] == 255);
    let mut img = vec![0u8; 4 * N * C * C];
    let half = C as f32 / 2.0;
    const OUTLINE: f32 = 2.4;
    for (cell, &shape) in shapes.iter().enumerate() {
        for py in 0..C {
            for px in 0..C {
                // 4x4 supersampling, premultiplied
                let mut acc = [0f32; 4];
                for sy in 0..4 {
                    for sx in 0..4 {
                        let x = px as f32 + (sx as f32 + 0.5) / 4.0 - half;
                        let y = py as f32 + (sy as f32 + 0.5) / 4.0 - half;
                        let Some(mut c) = shape(x, y) else { continue };
                        if c[3] == 255 {
                            let edge = (0..12).any(|i| {
                                let (s, co) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                                !solid(shape, x + co * OUTLINE, y + s * OUTLINE)
                            });
                            if edge {
                                c = LINE;
                            }
                        }
                        let a = c[3] as f32 / 255.0;
                        for k in 0..3 {
                            acc[k] += c[k] as f32 * a;
                        }
                        acc[3] += a;
                    }
                }
                let i = (py * N * C + cell * C + px) * 4;
                if acc[3] > 0.0 {
                    for k in 0..3 {
                        img[i + k] = (acc[k] / acc[3]).round() as u8;
                    }
                }
                img[i + 3] = (acc[3] / 16.0 * 255.0).round() as u8;
            }
        }
    }
    write_png(path, (N * C) as u32, C as u32, png::ColorType::Rgba, &img);
}
