//! Procedural sprite, aircraft, vessel, easter-egg, and beach-life atlas generator for the viewer
//! (#9, #57, #58, #67, #79).
//!
//! Writes:
//!
//! * `sprites.png`            256x64 RGBA atlas: car, boat, plane, spare.
//! * `planes.png`             768x128 RGBA atlas of the live aircraft groups (#58).
//! * `ships.png`              896x128 RGBA atlas of the live vessel groups (#57).
//! * `easter_eggs.png`        512x128 RGBA atlas of landmarks & Festa de Sant'Ana (#79).
//! * `beach.png`              512x64 RGBA atlas of beach kiosks, umbrellas, sunbathers, walkers (#67).

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run_cli(&args);
}

fn run_cli(args: &[String]) {
    if args.iter().any(|a| a == "--only-benchmark") {
        let out = args
            .iter()
            .find(|a| *a != "--only-benchmark")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("assets"));
        write_atlas(&out.join("sprites.png"));
        return;
    }
    match args.first().map(String::as_str) {
        Some("--planes") => {
            // only the plane atlas, e.g. `gen-tiles --planes out/planes.png`
            let p = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("planes.png"));
            write_plane_atlas(&p);
        }
        Some("--ships") => {
            // only the ship atlas, e.g. `gen-tiles --ships out/ships.png`
            let p = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("ships.png"));
            write_ship_atlas(&p);
        }
        Some("--easter-eggs") => {
            // only the easter-eggs atlas, e.g. `gen-tiles --easter-eggs out/easter_eggs.png`
            let p = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("easter_eggs.png"));
            write_easter_egg_atlas(&p);
        }
        Some("--beach") => {
            // only the beach atlas, e.g. `gen-tiles --beach out/beach.png`
            let p = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("beach.png"));
            write_beach_atlas(&p);
        }
        arg => {
            let out = PathBuf::from(arg.unwrap_or("assets"));
            write_atlas(&out.join("sprites.png"));

            let planes_hd = render_plane_atlas_buf(CELL_PX);
            let pw = (6 * CELL_PX) as u32;
            let ph = (9 * CELL_PX) as u32;
            write_png(
                &out.join("planes.png"),
                pw,
                ph,
                png::ColorType::Rgba,
                &planes_hd,
            );
            let planes_low = half_premul_rgba(&planes_hd, pw as usize, ph as usize);
            write_png(
                &out.join("planes_low.png"),
                pw / 2,
                ph / 2,
                png::ColorType::Rgba,
                &planes_low,
            );

            let ships_shapes = ship_shapes();
            let ships_hd = render_octant_grid(CELL_PX, 8, 2.4, &ships_shapes);
            let sw = (ships_shapes.len() * CELL_PX) as u32;
            let sh = (8 * CELL_PX) as u32;
            write_png(
                &out.join("ships.png"),
                sw,
                sh,
                png::ColorType::Rgba,
                &ships_hd,
            );
            let ships_low = half_premul_rgba(&ships_hd, sw as usize, sh as usize);
            write_png(
                &out.join("ships_low.png"),
                sw / 2,
                sh / 2,
                png::ColorType::Rgba,
                &ships_low,
            );

            let ee_shapes = easter_egg_shapes();
            let ee_hd = render_tiled_grid(CELL_PX, CELL_PX, 8, 4, 2.4, &ee_shapes);
            let ew = (8 * CELL_PX) as u32;
            let eh = (4 * CELL_PX) as u32;
            write_png(
                &out.join("easter_eggs.png"),
                ew,
                eh,
                png::ColorType::Rgba,
                &ee_hd,
            );
            let ee_low = half_premul_rgba(&ee_hd, ew as usize, eh as usize);
            write_png(
                &out.join("easter_eggs_low.png"),
                ew / 2,
                eh / 2,
                png::ColorType::Rgba,
                &ee_low,
            );

            let beach_hd = render_beach_atlas_buf(BEACH_HD_CELL);
            let bw = (4 * BEACH_HD_CELL) as u32;
            let bh = (4 * BEACH_HD_CELL) as u32;
            write_png(
                &out.join("beach.png"),
                bw,
                bh,
                png::ColorType::Rgba,
                &beach_hd,
            );
            let beach_low = half_premul_rgba(&beach_hd, bw as usize, bh as usize);
            write_png(
                &out.join("beach_low.png"),
                bw / 2,
                bh / 2,
                png::ColorType::Rgba,
                &beach_low,
            );
        }
    }
}

/// Premultiplied 2x2 box downsample for `*_low.png` atlases (avoids dark alpha fringes and
/// eliminates redundant full SDF evaluations).
fn half_premul_rgba(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let hw = w / 2;
    let hh = h / 2;
    let mut out = vec![0u8; hw * hh * 4];
    for y in 0..hh {
        for x in 0..hw {
            let mut sum_rgb = [0u32; 3];
            let mut sum_a = 0u32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let p = ((2 * y + dy) * w + (2 * x + dx)) * 4;
                    let a = u32::from(src[p + 3]);
                    sum_a += a;
                    for (k, acc) in sum_rgb.iter_mut().enumerate() {
                        *acc += u32::from(src[p + k]) * a;
                    }
                }
            }
            let q = (y * hw + x) * 4;
            if sum_a == 0 {
                continue;
            }
            for (k, &acc) in sum_rgb.iter().enumerate() {
                out[q + k] = (acc + sum_a / 2).checked_div(sum_a).unwrap_or(0).min(255) as u8;
            }
            out[q + 3] = ((sum_a + 2) / 4).min(255) as u8;
        }
    }
    out
}

fn write_png(path: &Path, w: u32, h: u32, ct: png::ColorType, data: &[u8]) {
    if let Some(p) = path.parent()
        && !p.as_os_str().is_empty()
    {
        fs::create_dir_all(p).unwrap();
    }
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

// ---------------------------------------------------------------- plane, ship, and beach atlases (#58, #57, #67)

/// One cell of `planes.png` and `ships.png`, px (`Standard` tier).
const CELL_PX: usize = 128;

/// Screen-space target directions (radians clockwise from `+x` with `+y` down) for compass
/// octants `0..8` (N, NE, E, SE, S, SW, W, NW). Shapes are defined facing `+x`.
const OCTANT_ANGLES: [f32; 8] = [
    -std::f32::consts::FRAC_PI_2,
    -std::f32::consts::FRAC_PI_4,
    0.0,
    std::f32::consts::FRAC_PI_4,
    std::f32::consts::FRAC_PI_2,
    3.0 * std::f32::consts::FRAC_PI_4,
    std::f32::consts::PI,
    -3.0 * std::f32::consts::FRAC_PI_4,
];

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

type Shape = fn(f32, f32) -> Option<[u8; 4]>;

fn rbox_hit(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> bool {
    let qx = x.abs() - hw + r;
    let qy = y.abs() - hh + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r <= 0.0
}

fn ell_hit(x: f32, y: f32, rx: f32, ry: f32) -> bool {
    (x / rx).powi(2) + (y / ry).powi(2) <= 1.0
}

fn outline_offsets(outline: f32) -> [(f32, f32); 12] {
    std::array::from_fn(|i| {
        let (s, co) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
        (co * outline, s * outline)
    })
}

/// Renders one `cell_px × cell_px` sprite cell with 4x4 supersampling and dark warm outline.
/// Pass 1 evaluates `shape` once per subpixel into a `4*cell_px × 4*cell_px` colour + solid mask;
/// Pass 2 checks the 12 outline offsets via O(1) mask lookups instead of 12x redundant SDF calls.
fn render_cell_buf(
    cell_px: usize,
    half: f32,
    scale: f32,
    offsets: &[(f32, f32); 12],
    ang: Option<f32>,
    shape: Shape,
) -> Vec<u8> {
    let (sin_a, cos_a) = ang.unwrap_or(0.0).sin_cos();
    render_cell_buf_trig(
        cell_px,
        half,
        scale,
        offsets,
        sin_a,
        cos_a,
        ang.is_some(),
        shape,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_cell_buf_trig(
    cell_px: usize,
    half: f32,
    scale: f32,
    offsets: &[(f32, f32); 12],
    sin_a: f32,
    cos_a: f32,
    rotated: bool,
    shape: Shape,
) -> Vec<u8> {
    let ss = cell_px * 4;
    let inv_step = 4.0 / scale;

    // Rotate shape-space outline offsets into screen-space subpixel grid offsets once per cell.
    let sub_offsets: [(isize, isize); 12] = std::array::from_fn(|i| {
        let (ox, oy) = offsets[i];
        let (sdx, sdy) = if rotated {
            (cos_a * ox - sin_a * oy, sin_a * ox + cos_a * oy)
        } else {
            (ox, oy)
        };
        (
            (sdx * inv_step).round() as isize,
            (sdy * inv_step).round() as isize,
        )
    });

    // Pass 1: evaluate SDF once per subpixel.
    let mut colors = vec![[0u8; 4]; ss * ss];
    let mut solid = vec![0u8; ss * ss];
    let step = 0.25 * scale;
    let origin = (0.125 - half) * scale;
    for gy in 0..ss {
        let dy = origin + gy as f32 * step;
        let row = gy * ss;
        if rotated {
            let sin_dy = sin_a * dy;
            let cos_dy = cos_a * dy;
            for gx in 0..ss {
                let dx = origin + gx as f32 * step;
                let x = cos_a * dx + sin_dy;
                let y = -sin_a * dx + cos_dy;
                if let Some(col) = shape(x, y) {
                    colors[row + gx] = col;
                    if col[3] == 255 {
                        solid[row + gx] = 1;
                    }
                }
            }
        } else {
            for gx in 0..ss {
                let dx = origin + gx as f32 * step;
                if let Some(col) = shape(dx, dy) {
                    colors[row + gx] = col;
                    if col[3] == 255 {
                        solid[row + gx] = 1;
                    }
                }
            }
        }
    }

    // Pass 2: resolve outlines from the precomputed solid mask and downsample 4x4 -> 1 pixel.
    let ss_i = ss as isize;
    let mut buf = vec![0u8; cell_px * cell_px * 4];
    for py in 0..cell_px {
        let by = py * 4;
        for px in 0..cell_px {
            let bx = px * 4;
            let mut acc = [0f32; 4];
            for sy in 0..4 {
                let gy = by + sy;
                let row = gy * ss;
                for sx in 0..4 {
                    let gx = bx + sx;
                    let mut col = colors[row + gx];
                    if col[3] == 0 {
                        continue;
                    }
                    if col[3] == 255 {
                        let mut edge = false;
                        for &(odx, ody) in &sub_offsets {
                            let nx = gx as isize + odx;
                            let ny = gy as isize + ody;
                            if nx < 0
                                || ny < 0
                                || nx >= ss_i
                                || ny >= ss_i
                                || solid[ny as usize * ss + nx as usize] == 0
                            {
                                edge = true;
                                break;
                            }
                        }
                        if edge {
                            col = LINE;
                        }
                    }
                    let a = col[3] as f32 / 255.0;
                    acc[0] += col[0] as f32 * a;
                    acc[1] += col[1] as f32 * a;
                    acc[2] += col[2] as f32 * a;
                    acc[3] += a;
                }
            }
            let i = (py * cell_px + px) * 4;
            if acc[3] > 0.0 {
                let inv_a = 1.0 / acc[3];
                buf[i] = (acc[0] * inv_a).round() as u8;
                buf[i + 1] = (acc[1] * inv_a).round() as u8;
                buf[i + 2] = (acc[2] * inv_a).round() as u8;
            }
            buf[i + 3] = (acc[3] * (255.0 / 16.0)).round() as u8;
        }
    }
    buf
}

fn rotate_cell_cw90(src: &[u8], n: usize) -> Vec<u8> {
    let mut dst = vec![0u8; n * n * 4];
    for py in 0..n {
        for px in 0..n {
            let sx = py;
            let sy = n - 1 - px;
            let s = (sy * n + sx) * 4;
            let d = (py * n + px) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    dst
}

fn rotate_cell_180(src: &[u8], n: usize) -> Vec<u8> {
    let mut dst = vec![0u8; n * n * 4];
    for py in 0..n {
        let sy = n - 1 - py;
        for px in 0..n {
            let sx = n - 1 - px;
            let s = (sy * n + sx) * 4;
            let d = (py * n + px) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    dst
}

fn rotate_cell_ccw90(src: &[u8], n: usize) -> Vec<u8> {
    let mut dst = vec![0u8; n * n * 4];
    for py in 0..n {
        for px in 0..n {
            let sx = n - 1 - py;
            let sy = px;
            let s = (sy * n + sx) * 4;
            let d = (py * n + px) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    dst
}

fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    if n <= 1 {
        return items.iter().enumerate().map(|(i, x)| f(i, x)).collect();
    }
    let workers = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1)
        .min(n);
    if workers <= 1 {
        return items.iter().enumerate().map(|(i, x)| f(i, x)).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<R>>> =
        (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let res = f(i, &items[i]);
                    *slots[i].lock().unwrap() = Some(res);
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect()
}

/// Renders `cols` shapes rotated through `rows` rows (rows `0..8` follow [`OCTANT_ANGLES`],
/// optional row `8` duplicates row `0` as a plane shadow silhouette reference) in normalized
/// [`CELL_PX`] coordinates scaled down cleanly to `cell_px`.
fn render_octant_grid(cell_px: usize, rows: usize, outline: f32, shapes: &[Shape]) -> Vec<u8> {
    let cols = shapes.len();
    let mut img = vec![0u8; 4 * cols * cell_px * rows * cell_px];
    let half = cell_px as f32 / 2.0;
    let scale = CELL_PX as f32 / cell_px as f32;
    let offsets = outline_offsets(outline);

    let render_rows = rows.min(8);
    // Render only canonical rows 2 (0°) and 3 (45°) per shape, then derive the other 6 octants
    // via exact 90°/180°/270° pixel rotations (the 12-offset outline ring is 90°-invariant).
    let mut base_jobs = Vec::with_capacity(2 * cols);
    for col in 0..cols {
        base_jobs.push((2usize, col));
        base_jobs.push((3usize, col));
    }
    let base_rendered = parallel_map(&base_jobs, |_, &(row, col)| {
        let ang = Some(OCTANT_ANGLES[row]);
        render_cell_buf(cell_px, half, scale, &offsets, ang, shapes[col])
    });
    let stride = cols * cell_px * 4;
    let blit = |img: &mut [u8], row: usize, col: usize, cell_buf: &[u8]| {
        if row >= render_rows {
            return;
        }
        for py in 0..cell_px {
            let gy = row * cell_px + py;
            let dst = gy * stride + col * cell_px * 4;
            let src = py * cell_px * 4;
            img[dst..dst + cell_px * 4].copy_from_slice(&cell_buf[src..src + cell_px * 4]);
        }
    };
    for col in 0..cols {
        let r2 = &base_rendered[col * 2];
        let r3 = &base_rendered[col * 2 + 1];
        blit(&mut img, 2, col, r2);
        blit(&mut img, 4, col, &rotate_cell_cw90(r2, cell_px));
        blit(&mut img, 6, col, &rotate_cell_180(r2, cell_px));
        blit(&mut img, 0, col, &rotate_cell_ccw90(r2, cell_px));
        blit(&mut img, 3, col, r3);
        blit(&mut img, 5, col, &rotate_cell_cw90(r3, cell_px));
        blit(&mut img, 7, col, &rotate_cell_180(r3, cell_px));
        blit(&mut img, 1, col, &rotate_cell_ccw90(r3, cell_px));
    }

    // Row >= 8 reuses row (row % 8) silhouette directly, recolored to dark shadow ink.
    for row in 8..rows {
        let src_row = row % 8;
        for py in 0..cell_px {
            let src_gy = src_row * cell_px + py;
            let dst_gy = row * cell_px + py;
            let s0 = src_gy * stride;
            let d0 = dst_gy * stride;
            img.copy_within(s0..s0 + stride, d0);
            for px in img[d0..d0 + stride].as_chunks_mut::<4>().0 {
                if px[3] > 0 {
                    px[0] = 48;
                    px[1] = 42;
                    px[2] = 38;
                }
            }
        }
    }
    img
}

/// Renders `cols * rows` cells scaled from `base_cell_px` down to `out_cell_px`.
/// Renders each unique shape in `shapes` once and copies across repeated tiles.
fn render_tiled_grid(
    out_cell_px: usize,
    base_cell_px: usize,
    cols: usize,
    rows: usize,
    outline: f32,
    shapes: &[Shape],
) -> Vec<u8> {
    let mut img = vec![0u8; 4 * cols * out_cell_px * rows * out_cell_px];
    let half = out_cell_px as f32 / 2.0;
    let scale = base_cell_px as f32 / out_cell_px as f32;
    let offsets = outline_offsets(outline);

    let unique_cells = parallel_map(shapes, |_, &shape| {
        render_cell_buf(out_cell_px, half, scale, &offsets, None, shape)
    });
    let stride = cols * out_cell_px * 4;
    for row in 0..rows {
        for col_idx in 0..cols {
            let cell_buf = &unique_cells[(row * cols + col_idx) % shapes.len()];
            for py in 0..out_cell_px {
                let gy = row * out_cell_px + py;
                let dst = gy * stride + col_idx * out_cell_px * 4;
                let src = py * out_cell_px * 4;
                img[dst..dst + out_cell_px * 4]
                    .copy_from_slice(&cell_buf[src..src + out_cell_px * 4]);
            }
        }
    }
    img
}

fn write_plane_atlas(path: &Path) {
    write_plane_atlas_grid(path, CELL_PX);
}

fn write_plane_atlas_grid(path: &Path, cell_px: usize) {
    let img = render_plane_atlas_buf(cell_px);
    write_png(
        path,
        (6 * cell_px) as u32,
        (9 * cell_px) as u32,
        png::ColorType::Rgba,
        &img,
    );
}

fn render_plane_atlas_buf(cell_px: usize) -> Vec<u8> {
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
        if !rbox_hit(x - mid, y, len / 2.0, r, r) {
            return false;
        }
        // taper the last fifth to a narrower cone
        let cone = tail + len * 0.22;
        x >= cone || y.abs() <= r * (0.45 + 0.55 * (x - tail) / (cone - tail))
    }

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
            if rbox_hit(x - ex, y.abs() - ey, 7.5 * k, 3.4 * k, 3.0 * k) {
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
    let shapes: [Shape; 6] = [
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
            if rbox_hit(x - 15.0, y.abs() - 17.0, 10.0, 3.6, 3.0) {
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
            if rbox_hit(x - 9.0, y, 7.0, 56.0, 4.0) {
                return Some(WING);
            }
            if rbox_hit(x + 36.0, y, 5.0, 17.0, 2.5) {
                return Some(WING);
            }
            None
        },
        // helicopter: cabin, tail boom with a fin and tail rotor, main rotor disc and blades
        |x, y| {
            const COS_045: f32 = 0.900_447_1;
            const SIN_045: f32 = 0.434_965_52;
            let (bx, by) = (x - 6.0, y);
            let (u, v) = (bx * COS_045 + by * SIN_045, -bx * SIN_045 + by * COS_045);
            let blade = (u.abs() < 52.0 && v.abs() < 1.8) || (v.abs() < 52.0 && u.abs() < 1.8);
            if blade {
                return Some(BLADE);
            }
            if ell_hit(x - 16.0, y, 26.0, 14.0) {
                if x > 32.0 && y.abs() < 9.0 {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if x > -54.0 && x < -4.0 && y.abs() < 3.2 {
                return Some(if x < -44.0 { ACCENT } else { BODY });
            }
            if rbox_hit(x + 50.0, y - 6.0, 2.0, 7.0, 1.0) {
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
    render_octant_grid(cell_px, 9, 2.4, &shapes)
}

/// `ships.png`: 7 x 128 px cells, one per AIS vessel group, in the order of
/// `itaverso_shared::vessel::Group::ALL`: fishing (30), sailing/pleasure (36–37),
/// tug/service (31–32, 50–59), passenger (60–69), cargo (70–79), tanker (80–89), other.
/// Seen from above, bow towards +x, starboard towards +y, in the map's warm palette.
fn ship_shapes() -> [Shape; 7] {
    const TEAK: [u8; 4] = [204, 170, 126, 255];
    const DECK_DARK: [u8; 4] = [116, 108, 100, 255];
    const STEEL: [u8; 4] = [146, 140, 134, 255];
    const BUFF: [u8; 4] = [232, 224, 208, 255];
    const FENDER: [u8; 4] = [62, 56, 52, 255];
    const SAIL: [u8; 4] = [252, 250, 245, 255];
    const SAIL_SHADE: [u8; 4] = [224, 217, 204, 255];
    const CONT_TEAL: [u8; 4] = [76, 126, 118, 255];
    const CONT_OCHRE: [u8; 4] = [204, 158, 86, 255];
    const CONT_SLATE: [u8; 4] = [132, 142, 150, 255];
    const TANK_OXIDE: [u8; 4] = [166, 76, 52, 255];

    fn hull_half_w(
        x: f32,
        bow: f32,
        stern: f32,
        beam: f32,
        bow_len: f32,
        stern_r: f32,
        pow: f32,
    ) -> f32 {
        if x > bow || x < stern {
            return -1.0;
        }
        let bw = if x > bow - bow_len {
            beam * ((bow - x) / bow_len).max(0.0).powf(pow)
        } else {
            beam
        };
        let sw = if x < stern + stern_r {
            let t = ((x - stern) / stern_r).clamp(0.0, 1.0);
            beam * (0.65 + 0.35 * (1.0 - (1.0 - t).powi(2)).sqrt())
        } else {
            beam
        };
        bw.min(sw)
    }

    fn in_hull(
        x: f32,
        y: f32,
        bow: f32,
        stern: f32,
        beam: f32,
        bow_len: f32,
        stern_r: f32,
        pow: f32,
    ) -> Option<f32> {
        let hw = hull_half_w(x, bow, stern, beam, bow_len, stern_r, pow);
        (hw > 0.0 && y.abs() <= hw).then_some(hw - y.abs())
    }

    [
        // 0. Fishing (30): compact trawler with forward pilothouse, open timber aft deck, gantry
        |x, y| {
            let inset = in_hull(x, y, 48.0, -44.0, 18.0, 34.0, 7.0, 0.60)?;
            if rbox_hit(x - 12.0, y, 11.0, 10.0, 3.0) {
                if x > 16.5 && x < 21.5 && y.abs() < 8.0 {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if rbox_hit(x + 26.0, y, 3.0, 10.5, 1.5) {
                return Some(STEEL);
            }
            if rbox_hit(x + 8.0, y, 6.5, 6.0, 1.5) {
                return Some(ACCENT);
            }
            if inset < 3.2 {
                return Some(ACCENT);
            }
            Some(if x < 4.0 { TEAK } else { BUFF })
        },
        // 1. Sailing / pleasure (36-37): sleek hull with angled white mainsail and jib
        |x, y| {
            // Mainsail sweeping diagonally aft and to starboard so it reads from overhead
            if (-28.0..=10.0).contains(&x) {
                let t = (10.0 - x) / 38.0;
                let lo = -1.5 + 2.0 * t;
                let hi = 2.0 + 22.0 * (t * (1.25 - 0.25 * t));
                if y >= lo && y <= hi {
                    return Some(if y > hi - 3.5 { SAIL_SHADE } else { SAIL });
                }
            }
            // Forward jib sail
            if (12.0..=40.0).contains(&x) {
                let t = (40.0 - x) / 28.0;
                let lo = -1.2;
                let hi = 1.2 + 10.5 * t;
                if y >= lo && y <= hi {
                    return Some(SAIL);
                }
            }
            if ell_hit(x - 10.0, y, 2.5, 2.5) {
                return Some(LINE);
            }
            let inset = in_hull(x, y, 52.0, -48.0, 13.5, 48.0, 8.0, 0.68)?;
            if inset < 2.6 {
                return Some(BODY);
            }
            if rbox_hit(x + 24.0, y, 10.0, 6.5, 2.5) {
                return Some(TEAK);
            }
            Some(BUFF)
        },
        // 2. Tug / service (31-32, 50-59): broad beamy hull, rubber bow fender, twin funnels
        |x, y| {
            let inset = in_hull(x, y, 44.0, -44.0, 21.5, 22.0, 10.0, 0.48)?;
            if x > 36.0 || (x > 26.0 && inset < 4.5) {
                return Some(FENDER);
            }
            if ell_hit(x + 12.0, y.abs() - 6.0, 4.0, 3.2) {
                return Some(if (x + 12.0).abs() < 2.2 {
                    ACCENT
                } else {
                    FENDER
                });
            }
            if rbox_hit(x - 6.0, y, 12.0, 11.5, 3.5) {
                if (x > 1.5 && x < 5.0 && y.abs() < 9.0) || (x > -8.0 && y.abs() > 8.0) {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if rbox_hit(x + 26.0, y, 4.5, 7.0, 2.0) {
                return Some(STEEL);
            }
            if inset < 3.4 {
                return Some(ACCENT);
            }
            Some(if x < -12.0 { DECK_DARK } else { BUFF })
        },
        // 3. Passenger (60-69): long white ferry with promenade decks and terracotta funnel
        |x, y| {
            let inset = in_hull(x, y, 54.0, -54.0, 16.5, 36.0, 8.0, 0.56)?;
            if rbox_hit(x + 28.0, y, 6.0, 4.2, 2.0) {
                return Some(ACCENT);
            }
            if rbox_hit(x - 2.0, y, 27.0, 11.5, 5.0) {
                if x > 18.0 && x < 23.0 && y.abs() < 9.5 {
                    return Some(GLASS);
                }
                if (-22.0..=16.0).contains(&x) && y.abs() > 8.2 {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if inset < 2.8 {
                return Some(BODY);
            }
            Some(if x < -32.0 { TEAK } else { BUFF })
        },
        // 4. Cargo (70-79): long freighter with aft bridge and coloured container bays
        |x, y| {
            let inset = in_hull(x, y, 58.0, -58.0, 18.0, 26.0, 6.0, 0.48)?;
            if rbox_hit(x + 41.0, y, 8.5, 13.5, 2.5) {
                if x > -36.0 && x < -33.0 && y.abs() < 11.0 {
                    return Some(GLASS);
                }
                if x < -45.0 && y.abs() < 4.5 {
                    return Some(ACCENT);
                }
                return Some(BODY);
            }
            // Four container bays separated by transverse deck walkways
            for (bx, bw, ca, cb) in [
                (23.0, 7.5, CONT_TEAL, ACCENT),
                (7.0, 7.0, CONT_OCHRE, CONT_SLATE),
                (-9.0, 7.0, ACCENT, CONT_TEAL),
                (-24.0, 6.5, CONT_SLATE, CONT_OCHRE),
            ] {
                if rbox_hit(x - bx, y, bw, 12.5, 1.2) {
                    if y.abs() < 1.2 {
                        return Some(DECK_DARK);
                    }
                    return Some(if y > 0.0 { ca } else { cb });
                }
            }
            if inset < 2.8 {
                return Some(BODY);
            }
            Some(DECK_DARK)
        },
        // 5. Tanker (80-89): heavy oxide-red deck, aft bridge, central pipe spine + manifolds
        |x, y| {
            let inset = in_hull(x, y, 58.0, -58.0, 19.5, 22.0, 8.0, 0.44)?;
            if rbox_hit(x + 42.0, y, 8.0, 14.0, 2.5) {
                if x > -37.0 && x < -34.0 && y.abs() < 11.5 {
                    return Some(GLASS);
                }
                if x < -46.0 && y.abs() < 4.5 {
                    return Some(ACCENT);
                }
                return Some(BODY);
            }
            if (-32.0..=36.0).contains(&x) && y.abs() < 2.2 {
                return Some(BUFF);
            }
            for mx in [-18.0, 2.0, 22.0] {
                if rbox_hit(x - mx, y, 2.2, 13.0, 1.0) {
                    return Some(STEEL);
                }
            }
            if inset < 3.0 {
                return Some(BUFF);
            }
            Some(TANK_OXIDE)
        },
        // 6. Other: neutral warm utility/motor boat with central cabin
        |x, y| {
            let inset = in_hull(x, y, 48.0, -48.0, 15.5, 30.0, 7.0, 0.56)?;
            if rbox_hit(x - 4.0, y, 12.5, 9.0, 3.0) {
                if x > 4.0 && x < 8.0 && y.abs() < 7.2 {
                    return Some(GLASS);
                }
                return Some(BODY);
            }
            if inset < 2.8 {
                return Some(BODY);
            }
            Some(if x < -14.0 { TEAK } else { BUFF })
        },
    ]
}

fn write_ship_atlas(path: &Path) {
    let shapes = ship_shapes();
    let img = render_octant_grid(CELL_PX, 8, 2.4, &shapes);
    write_png(
        path,
        (shapes.len() * CELL_PX) as u32,
        (8 * CELL_PX) as u32,
        png::ColorType::Rgba,
        &img,
    );
}

// ---------------------------------------------------------------- bus atlas (#66)

// ---------------------------------------------------------------- easter-egg & landmark atlas (#79)

const ROCK_DARK: [u8; 4] = [166, 156, 140, 255];
const ROCK_TOP: [u8; 4] = [204, 195, 178, 255];
const STONE_SHADOW: [u8; 4] = [44, 38, 34, 82];
const WOOD: [u8; 4] = [146, 92, 54, 255];
const SKIN: [u8; 4] = [214, 172, 138, 255];
const HAIR: [u8; 4] = [70, 54, 44, 255];
const PANTS: [u8; 4] = [74, 84, 102, 255];
const STRAW: [u8; 4] = [226, 194, 122, 255];
const BANNER_COLORS: [[u8; 4]; 5] = [
    [202, 74, 52, 255],
    [236, 184, 56, 255],
    [58, 144, 146, 255],
    [68, 100, 170, 255],
    [244, 236, 218, 255],
];

/// Four 128x128 cells for `easter_eggs.png`:
/// 0: Cama de Anchieta stone ledge + trail marker;
/// 1: Festa de Sant'Ana bandeirinhas garland span;
/// 2: Festivalgoer A (isometric figure, light base for cloth tint);
/// 3: Festivalgoer B (isometric figure with straw sun hat).
fn easter_egg_shapes() -> [Shape; 4] {
    [
        // 0. Cama de Anchieta: flat sculpted coastal boulder + warm wooden landmark plaque
        |x, y| {
            // small cedar sign standing on the headland ledge (centred at x = +10)
            if rbox_hit(x - 10.0, y + 23.0, 22.0, 13.0, 3.0) {
                if rbox_hit(x - 10.0, y + 23.0, 17.5, 9.0, 2.0) {
                    // small cross emblem on the right side of the plaque
                    let cx = x - 20.0;
                    let cy = y + 23.0;
                    if (cx.abs() < 1.8 && cy.abs() < 5.5)
                        || (cx.abs() < 4.2 && (cy + 1.4).abs() < 1.5)
                    {
                        return Some(ACCENT);
                    }
                    // subtle engraved lines on the left side
                    if (-4.0..=11.0).contains(&x)
                        && ((y + 26.0).abs() < 1.3 || (y + 20.5).abs() < 1.3)
                    {
                        return Some(LINE);
                    }
                    return Some(BODY);
                }
                return Some(WOOD);
            }
            if rbox_hit(x - 10.0, y - 1.0, 3.2, 12.0, 1.0) {
                return Some(WOOD);
            }
            // natural curved coastal stone bed
            if ell_hit(x + 2.0, y - 16.0, 40.0, 19.0)
                || rbox_hit(x + 6.0, y - 14.0, 30.0, 12.0, 9.0)
            {
                if ell_hit(x + 6.0, y - 13.0, 28.0, 11.5) {
                    return Some(ROCK_TOP);
                }
                return Some(ROCK_DARK);
            }
            if ell_hit(x + 2.0, y - 22.0, 44.0, 19.0) {
                return Some(STONE_SHADOW);
            }
            None
        },
        // 1. Festa de Sant'Ana bandeirinhas garland (catenary cord + 5 notched flags)
        |x, y| {
            if x.abs() > 62.0 {
                return None;
            }
            let u = x / 62.0;
            let cord_y = -24.0 + 14.0 * (1.0 - u * u);
            // pennant bodies
            for (idx, cx) in [-46.0f32, -23.0, 0.0, 23.0, 46.0].iter().enumerate() {
                let top = -24.0 + 14.0 * (1.0 - (*cx / 62.0).powi(2));
                let dx = x - cx;
                let dy = y - top;
                if dx.abs() <= 9.0 && (0.0..=30.0).contains(&dy) {
                    // notched V-cut at the bottom edge of each bandeirinha
                    let notch = 21.0 + 9.0 * (dx.abs() / 9.0);
                    if dy <= notch {
                        return Some(BANNER_COLORS[idx % BANNER_COLORS.len()]);
                    }
                }
            }
            if (y - cord_y).abs() <= 2.2 {
                return Some(LINE);
            }
            None
        },
        // 2. Festivalgoer A: light tunic (vertex-tinted per person) + trousers + soft shadow
        |x, y| {
            if ell_hit(x, y + 25.0, 9.5, 9.5) {
                return Some(if y < -24.0 && x.abs() < 7.0 {
                    HAIR
                } else {
                    SKIN
                });
            }
            if rbox_hit(x, y + 4.0, 12.5, 12.0, 5.0) {
                return Some(BODY);
            }
            if rbox_hit(x - 5.5, y - 16.0, 4.5, 11.0, 3.0)
                || rbox_hit(x + 5.5, y - 16.0, 4.5, 11.0, 3.0)
            {
                return Some(PANTS);
            }
            if ell_hit(x, y - 28.0, 16.0, 9.0) {
                return Some(STONE_SHADOW);
            }
            None
        },
        // 3. Festivalgoer B: straw coastal hat + light festive dress/tunic + soft shadow
        |x, y| {
            if ell_hit(x, y + 21.0, 15.5, 11.5) {
                if ell_hit(x, y + 22.0, 8.2, 6.2) {
                    return Some(WOOD);
                }
                if ell_hit(x, y + 21.5, 10.2, 7.6) {
                    return Some(ACCENT);
                }
                return Some(STRAW);
            }
            if ell_hit(x, y + 12.0, 8.0, 7.0) {
                return Some(SKIN);
            }
            if rbox_hit(x, y - 5.0, 13.0, 15.0, 6.0) {
                return Some(BODY);
            }
            if rbox_hit(x - 4.5, y - 20.0, 3.2, 5.0, 2.0)
                || rbox_hit(x + 4.5, y - 20.0, 3.2, 5.0, 2.0)
            {
                return Some(PANTS);
            }
            if ell_hit(x, y - 26.0, 16.0, 8.5) {
                return Some(STONE_SHADOW);
            }
            None
        },
    ]
}

fn write_easter_egg_atlas(path: &Path) {
    let shapes = easter_egg_shapes();
    let img = render_tiled_grid(CELL_PX, CELL_PX, 8, 4, 2.4, &shapes);
    write_png(
        path,
        (8 * CELL_PX) as u32,
        (4 * CELL_PX) as u32,
        png::ColorType::Rgba,
        &img,
    );
}

// ---------------------------------------------------------------- beach life atlas (#67)

/// One cell of `beach.png`, px.
#[allow(dead_code)]
const BEACH_CELL: usize = 64;

/// `beach.png`: 4 x 4 grid of 128 px cells (`64 px` on low tier) in the illustrated palette:
/// 0..2 umbrellas, 3 beach kiosk, 4 shade pavilion, 5 sunbather on towel, 6 chair sitter,
/// 7..8 shoreline walkers, 9 sandcastle, 10 chair+cooler, 11 beach shower, 12 coconut cart,
/// 13 lifeguard stand, 14 chair pair, 15 palm shades.
const BEACH_HD_CELL: usize = 128;

fn write_beach_atlas(path: &Path) {
    let img = render_beach_atlas_buf(BEACH_HD_CELL);
    write_png(
        path,
        (4 * BEACH_HD_CELL) as u32,
        (4 * BEACH_HD_CELL) as u32,
        png::ColorType::Rgba,
        &img,
    );
}

fn render_beach_atlas_buf(cell_px: usize) -> Vec<u8> {
    const CREAM: [u8; 4] = [246, 240, 226, 255];
    const TERRACOTTA: [u8; 4] = [180, 83, 46, 255];
    const BLUE: [u8; 4] = [46, 118, 168, 255];
    const TEAL: [u8; 4] = [42, 132, 122, 255];
    const OCHRE: [u8; 4] = [226, 172, 54, 255];
    const WOOD: [u8; 4] = [142, 98, 62, 255];
    const SKIN: [u8; 4] = [212, 160, 118, 255];
    const STRAW: [u8; 4] = [232, 206, 148, 255];
    const HAIR: [u8; 4] = [68, 54, 44, 255];
    const SHIRT: [u8; 4] = [246, 243, 238, 255];
    const SHORTS: [u8; 4] = [56, 74, 102, 255];
    const SHADOW: [u8; 4] = [59, 42, 30, 82];

    fn umbrella(x: f32, y: f32, primary: [u8; 4], secondary: [u8; 4]) -> Option<[u8; 4]> {
        let (ux, uy) = (x, y + 3.0);
        // isometric octagonal dome (45° foreshortening in y)
        let r = (ux / 21.0).hypot(uy / 16.5);
        if r <= 1.0 {
            if r <= 0.14 {
                return Some(WOOD);
            }
            let ang = uy.atan2(ux).rem_euclid(std::f32::consts::TAU);
            let wedge = (ang / (std::f32::consts::TAU / 8.0)).floor() as i32;
            let mut c = if wedge % 2 == 0 { primary } else { secondary };
            // subtle sun shading on lower/right half of dome
            if ux + uy * 1.2 > 6.0 {
                for ch in c[..3].iter_mut() {
                    *ch = (*ch as f32 * 0.88).round() as u8;
                }
            }
            return Some(c);
        }
        // short pole stub and soft sand shadow underneath
        if x.abs() < 1.6 && y > 9.0 && y < 18.0 {
            return Some(WOOD);
        }
        if ell_hit(x - 3.5, y - 9.0, 17.0, 11.5) {
            return Some(SHADOW);
        }
        None
    }

    fn person(x: f32, y: f32, hat: [u8; 4], stride: f32) -> Option<[u8; 4]> {
        // head / sunhat at top
        if ell_hit(x, y + 9.0, 6.2, 5.2) {
            if ell_hit(x, y + 9.5, 3.0, 2.5) && hat == STRAW {
                return Some(TERRACOTTA);
            }
            return Some(hat);
        }
        // shoulders / torso (light neutral so instance tint gives natural clothing variety)
        if rbox_hit(x, y + 1.0, 6.5, 5.5, 4.0) {
            return Some(SHIRT);
        }
        // striding or standing legs
        if rbox_hit(x - 2.6, y - 6.0 + stride, 2.4, 5.0, 1.5)
            || rbox_hit(x + 2.6, y - 6.0 - stride, 2.4, 5.0, 1.5)
        {
            return Some(SHORTS);
        }
        // soft ground shadow
        if ell_hit(x - 2.5, y - 10.5, 8.5, 4.8) {
            return Some(SHADOW);
        }
        None
    }

    let shapes: [Shape; 16] = [
        // 0: terracotta & cream umbrella
        |x, y| umbrella(x, y, TERRACOTTA, CREAM),
        // 1: coastal blue & cream umbrella
        |x, y| umbrella(x, y, BLUE, CREAM),
        // 2: golden ochre & sea teal umbrella
        |x, y| umbrella(x, y, OCHRE, TEAL),
        // 3: beach kiosk / barraca with striped roof, wood counter and two front tables
        |x, y| {
            // pitched striped awning roof
            if rbox_hit(x, y + 5.0, 21.0, 13.5, 3.5) {
                let stripe = ((x + 24.0) / 6.0).floor() as i32;
                let mut c = if stripe % 2 == 0 { TERRACOTTA } else { CREAM };
                if y + 5.0 > 1.0 {
                    for ch in c[..3].iter_mut() {
                        *ch = (*ch as f32 * 0.90).round() as u8;
                    }
                }
                return Some(c);
            }
            // shaded timber counter below eaves
            if rbox_hit(x, y - 10.0, 17.5, 3.5, 1.5) {
                return Some(WOOD);
            }
            // two round café tables / parasols out front
            if ell_hit(x + 9.0, y - 17.5, 4.5, 3.4) || ell_hit(x - 9.0, y - 17.5, 4.5, 3.4) {
                return Some(CREAM);
            }
            // soft drop shadow
            if rbox_hit(x - 3.0, y - 6.0, 22.0, 16.0, 4.0) {
                return Some(SHADOW);
            }
            None
        },
        // 4: beach gazebo / shade pavilion
        |x, y| {
            if rbox_hit(x, y, 18.0, 13.0, 3.0) {
                let seam = x.abs() < 1.5 || y.abs() < 1.5;
                return Some(if seam { TEAL } else { CREAM });
            }
            if ell_hit(x - 16.0, y - 11.0, 2.2, 2.2) || ell_hit(x + 16.0, y - 11.0, 2.2, 2.2) {
                return Some(WOOD);
            }
            if rbox_hit(x - 2.0, y - 3.0, 19.0, 14.0, 3.0) {
                return Some(SHADOW);
            }
            None
        },
        // 5: beach towel + reclining sunbather
        |x, y| {
            const COS_034: f32 = 0.942_754_7;
            const SIN_034: f32 = 0.333_487_1;
            let (u, v) = (x * COS_034 + y * SIN_034, -x * SIN_034 + y * COS_034);
            // person lying on towel
            if ell_hit(u + 6.5, v, 4.0, 3.6) {
                return Some(HAIR);
            }
            if rbox_hit(u - 1.5, v, 6.0, 3.4, 2.5) {
                return Some(TERRACOTTA);
            }
            if rbox_hit(u - 8.0, v, 4.5, 2.4, 1.8) {
                return Some(SKIN);
            }
            // patterned beach mat / canga
            if rbox_hit(u, v, 17.0, 8.5, 2.2) {
                return Some(if u.abs() > 14.0 || v.abs() > 6.5 {
                    CREAM
                } else {
                    TEAL
                });
            }
            if rbox_hit(u - 2.0, v - 2.0, 17.5, 9.0, 2.5) {
                return Some(SHADOW);
            }
            None
        },
        // 6: seated beachgoer on lounger
        |x, y| person(x, y, HAIR, 0.0),
        // 7: shoreline walker stride A (straw sunhat)
        |x, y| person(x, y, STRAW, 2.2),
        // 8: shoreline walker stride B (dark hair)
        |x, y| person(x, y, HAIR, -2.2),
        // 9: sandcastle with central turret and flag
        |x, y| {
            if rbox_hit(x - 0.5, y + 9.0, 1.2, 4.5, 0.5) {
                return Some(WOOD);
            }
            if rbox_hit(x + 3.0, y + 11.5, 3.5, 2.0, 0.5) {
                return Some(TERRACOTTA);
            }
            if rbox_hit(x, y + 3.0, 6.5, 5.5, 2.0) || rbox_hit(x, y - 5.0, 13.0, 6.5, 2.5) {
                return Some(STRAW);
            }
            if ell_hit(x - 2.0, y - 9.0, 14.0, 6.5) {
                return Some(SHADOW);
            }
            None
        },
        // 10: beach chair + insulated cooler
        |x, y| {
            if rbox_hit(x - 8.0, y - 3.0, 5.5, 4.5, 1.2) {
                return Some(TERRACOTTA);
            }
            if rbox_hit(x - 8.0, y + 2.0, 5.8, 1.6, 0.8) {
                return Some(CREAM);
            }
            if rbox_hit(x + 6.0, y, 7.0, 9.5, 2.2) {
                return Some(if y > 0.0 { BLUE } else { CREAM });
            }
            None
        },
        // 11: wooden-deck beach shower
        |x, y| {
            if ell_hit(x + 3.0, y + 9.0, 3.2, 2.4) {
                return Some(BLUE);
            }
            if rbox_hit(x, y + 2.0, 1.8, 11.0, 0.8) {
                return Some(CREAM);
            }
            if rbox_hit(x, y - 9.0, 10.5, 6.5, 1.5) {
                return Some(WOOD);
            }
            None
        },
        // 12: coconut / street vendor cart
        |x, y| {
            if rbox_hit(x, y + 6.0, 16.0, 7.5, 2.5) {
                let stripe = ((x + 20.0) / 5.0).floor() as i32;
                return Some(if stripe % 2 == 0 { TEAL } else { CREAM });
            }
            if rbox_hit(x - 2.0, y - 4.0, 13.0, 5.0, 1.5) {
                return Some(WOOD);
            }
            if ell_hit(x + 12.0, y - 8.0, 3.4, 3.4) || ell_hit(x - 10.0, y - 8.0, 3.4, 3.4) {
                return Some(HAIR);
            }
            None
        },
        // 13: elevated lifeguard watchtower
        |x, y| {
            if rbox_hit(x, y + 9.0, 15.0, 6.5, 2.0) {
                return Some(TERRACOTTA);
            }
            if rbox_hit(x, y + 1.0, 11.5, 5.5, 1.5) {
                return Some(CREAM);
            }
            if rbox_hit(x - 7.5, y - 9.5, 1.8, 6.5, 0.5)
                || rbox_hit(x + 7.5, y - 9.5, 1.8, 6.5, 0.5)
            {
                return Some(WOOD);
            }
            None
        },
        // 14: pair of beach lounge chairs
        |x, y| {
            if rbox_hit(x - 8.0, y, 5.5, 11.5, 2.0) {
                return Some(BLUE);
            }
            if rbox_hit(x + 8.0, y, 5.5, 11.5, 2.0) {
                return Some(OCHRE);
            }
            None
        },
        // 15: thatched palm-frond shade parasol
        |x, y| {
            if ell_hit(x, y + 1.0, 18.0, 13.5) {
                let rad = (x / 18.0).hypot((y + 1.0) / 13.5);
                return Some(if rad < 0.25 { WOOD } else { STRAW });
            }
            if ell_hit(x - 3.0, y - 8.0, 16.0, 10.0) {
                return Some(SHADOW);
            }
            None
        },
    ];

    render_tiled_grid(cell_px, BEACH_CELL, 4, 4, 1.8, &shapes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[test]
    fn ship_atlas_renders_seven_oriented_non_empty_cells() {
        let shapes = ship_shapes();
        let img = render_octant_grid(CELL_PX, 8, 2.4, &shapes);
        assert_eq!(img.len(), 4 * shapes.len() * CELL_PX * 8 * CELL_PX);
        for cell in 0..shapes.len() {
            let mut opaque = 0usize;
            for py in 0..CELL_PX {
                for px in 0..CELL_PX {
                    let a = img[(py * shapes.len() * CELL_PX + cell * CELL_PX + px) * 4 + 3];
                    if a > 128 {
                        opaque += 1;
                    }
                }
            }
            assert!(
                opaque > 1500 && opaque < CELL_PX * CELL_PX,
                "cell {cell} opaque pixels: {opaque}"
            );
        }
    }

    #[test]
    fn easter_egg_atlas_renders_four_non_empty_cells() {
        let shapes = easter_egg_shapes();
        let img = render_tiled_grid(CELL_PX, CELL_PX, 8, 4, 2.4, &shapes);
        assert_eq!(img.len(), 4 * 8 * CELL_PX * 4 * CELL_PX);
        for cell in 0..shapes.len() {
            let mut opaque = 0usize;
            for py in 0..CELL_PX {
                for px in 0..CELL_PX {
                    let a = img[(py * 8 * CELL_PX + cell * CELL_PX + px) * 4 + 3];
                    if a > 128 {
                        opaque += 1;
                    }
                }
            }
            assert!(
                opaque > 1000 && opaque < CELL_PX * CELL_PX,
                "easter egg cell {cell} opaque pixels: {opaque}"
            );
        }
    }

    #[test]
    fn beach_and_plane_atlases_write_clean_rgba_pngs() {
        let dir = std::env::temp_dir().join(format!("itaverso-gen-tiles-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let beach = dir.join("beach.png");
        write_beach_atlas(&beach);
        let dec = png::Decoder::new(BufReader::new(fs::File::open(&beach).unwrap()));
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (4 * 128, 4 * 128));
        for cell in 0..16 {
            let col = cell % 4;
            let row = cell / 4;
            let mut opaque = 0;
            for py in 0..128 {
                for px in 0..128 {
                    let gy = row * 128 + py;
                    let i = (gy * info.width as usize + col * 128 + px) * 4;
                    if buf[i + 3] > 200 {
                        opaque += 1;
                    }
                }
            }
            assert!(opaque > 320, "beach cell {cell} too empty ({opaque} px)");
        }

        let planes = dir.join("planes.png");
        write_plane_atlas(&planes);
        let pdec = png::Decoder::new(BufReader::new(fs::File::open(&planes).unwrap()));
        let preader = pdec.read_info().unwrap();
        assert_eq!(
            (preader.info().width, preader.info().height),
            (6 * CELL_PX as u32, 9 * CELL_PX as u32)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_benchmark_writes_only_sprites_and_default_writes_low_atlases() {
        let dir = std::env::temp_dir().join(format!("itaverso-gen-bench-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let only_dir = dir.join("only");
        run_cli(&[
            "--only-benchmark".into(),
            only_dir.to_string_lossy().into_owned(),
        ]);
        assert!(only_dir.join("sprites.png").exists());
        assert!(!only_dir.join("planes.png").exists());
        assert!(!only_dir.join("ships.png").exists());
        assert!(!only_dir.join("easter_eggs.png").exists());
        assert!(!only_dir.join("beach.png").exists());

        let all_dir = dir.join("all");
        run_cli(&[all_dir.to_string_lossy().into_owned()]);
        for (hd, low) in [
            ("planes.png", "planes_low.png"),
            ("ships.png", "ships_low.png"),
            ("easter_eggs.png", "easter_eggs_low.png"),
            ("beach.png", "beach_low.png"),
        ] {
            let hd_dec =
                png::Decoder::new(BufReader::new(fs::File::open(all_dir.join(hd)).unwrap()));
            let low_dec =
                png::Decoder::new(BufReader::new(fs::File::open(all_dir.join(low)).unwrap()));
            let hd_r = hd_dec.read_info().unwrap();
            let low_r = low_dec.read_info().unwrap();
            assert_eq!(hd_r.info().width, low_r.info().width * 2, "{hd}");
            assert_eq!(hd_r.info().height, low_r.info().height * 2, "{hd}");
        }

        // Verify planes row 8 is an exact shadow recoloring of row 0, and easter_eggs repeats 4 cells.
        let p_buf = render_plane_atlas_buf(CELL_PX);
        let p_stride = 6 * CELL_PX * 4;
        for py in 0..CELL_PX {
            for px in 0..6 * CELL_PX {
                let r0 = &p_buf[(py * p_stride + px * 4)..][..4];
                let r8 = &p_buf[((8 * CELL_PX + py) * p_stride + px * 4)..][..4];
                assert_eq!(r0[3], r8[3]);
                if r0[3] > 0 {
                    assert_eq!(&r8[..3], &[48, 42, 38]);
                }
            }
        }
        let ee_shapes = easter_egg_shapes();
        let ee_buf = render_tiled_grid(CELL_PX, CELL_PX, 8, 4, 2.4, &ee_shapes);
        let ee_stride = 8 * CELL_PX * 4;
        for k in 0..4usize {
            for rep in 1..8usize {
                let slot_a = k;
                let slot_b = rep * 4 + k;
                let (ra, ca) = (slot_a / 8, slot_a % 8);
                let (rb, cb) = (slot_b / 8, slot_b % 8);
                for py in 0..CELL_PX {
                    let a0 = (ra * CELL_PX + py) * ee_stride + ca * CELL_PX * 4;
                    let b0 = (rb * CELL_PX + py) * ee_stride + cb * CELL_PX * 4;
                    assert_eq!(
                        &ee_buf[a0..a0 + CELL_PX * 4],
                        &ee_buf[b0..b0 + CELL_PX * 4],
                        "easter_eggs cell {k} rep {rep}"
                    );
                }
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn octant_rotation_matches_direct_eight_row_render_byte_for_byte() {
        let shapes = ship_shapes();
        let fast = render_octant_grid(CELL_PX, 8, 2.4, &shapes);
        let half = CELL_PX as f32 / 2.0;
        let offsets = outline_offsets(2.4);
        let cols = shapes.len();
        let stride = cols * CELL_PX * 4;
        let d45 = std::f32::consts::FRAC_1_SQRT_2;
        let exact_trig: [(f32, f32); 8] = [
            (-1.0, 0.0),  // 0: -90°
            (-d45, d45),  // 1: -45°
            (0.0, 1.0),   // 2: 0°
            (d45, d45),   // 3: +45°
            (1.0, 0.0),   // 4: +90°
            (d45, -d45),  // 5: +135°
            (0.0, -1.0),  // 6: 180°
            (-d45, -d45), // 7: -135°
        ];
        for (row, &(sin_a, cos_a)) in exact_trig.iter().enumerate() {
            for (col, &shape) in shapes.iter().enumerate() {
                let direct =
                    render_cell_buf_trig(CELL_PX, half, 1.0, &offsets, sin_a, cos_a, true, shape);
                for py in 0..CELL_PX {
                    let gy = row * CELL_PX + py;
                    let a = gy * stride + col * CELL_PX * 4;
                    let b = py * CELL_PX * 4;
                    assert_eq!(
                        &fast[a..a + CELL_PX * 4],
                        &direct[b..b + CELL_PX * 4],
                        "mismatch at row {row} col {col} py {py}"
                    );
                }
            }
        }
    }
}
