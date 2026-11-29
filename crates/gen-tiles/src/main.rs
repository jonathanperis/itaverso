//! Placeholder asset generator for the Bevy viewer POC (issues #9 and #10).
//!
//! Everything is procedural: no imagery is downloaded. It renders a fake isometric
//! "island town" (sea, beach, road grid, lots, box buildings) at full resolution and
//! writes:
//!
//! * `tiles/{z}/{x}/{y}.png`  colour pyramid, 512 px tiles, z = 0..=4 (16x16 tiles at z4),
//!   each tile stamped with its `z x y` label and magenta corner ticks (seam check).
//! * `depth/{z}/{x}/{y}.png`  matching depth pyramid. R = depth high byte, G = depth low
//!   byte, B = 255 where a building covers the pixel. Depth is the isometric ground depth
//!   `u + v` of the surface under that pixel, so a sprite standing at ground point (u, v)
//!   is hidden where the stored depth is greater than its own `u + v`.
//! * `sprites.png`            256x64 RGBA atlas: car, boat, plane, spare.
//! * `planes.png`             768x128 RGBA atlas of the live aircraft groups (#58).
//! * `world.json`             the constants below, for reference.
//!
//! The constants must match `src/world.rs` in the viewer.

use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

const TILE: usize = 512;
const MAX_Z: u32 = 4;
const WORLD: usize = TILE << MAX_Z; // 8192 px
const ORIGIN_X: f32 = 4096.0; // screen X of ground (0,0)
const ORIGIN_Y: f32 = 2048.0; // screen Y of ground (0,0)
const BLOCK: f32 = 504.0; // road pitch in ground units
const ROAD: f32 = 40.0; // road width
const BLOCKS: usize = 8;
const GROUND: f32 = BLOCK * BLOCKS as f32 + ROAD; // 4072
const DEPTH_RANGE: f32 = 8192.0;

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
    let t0 = std::time::Instant::now();

    let mut color = vec![[0u8; 3]; WORLD * WORLD];
    let mut depth = vec![0u16; WORLD * WORLD];
    paint_ground(&mut color);
    let buildings = make_buildings();
    for b in &buildings {
        paint_building(b, &mut color, &mut depth);
    }
    eprintln!(
        "painted {} buildings in {:?}",
        buildings.len(),
        t0.elapsed()
    );

    // Pyramid, from z = MAX_Z down to 0.
    let mut level_color = color;
    let mut level_depth = depth;
    let mut size = WORLD;
    let mut total = 0usize;
    for z in (0..=MAX_Z).rev() {
        let n = size / TILE;
        write_level(&out, z, n, size, &level_color, &level_depth);
        total += n * n;
        if z > 0 {
            (level_color, level_depth) = downsample(&level_color, &level_depth, size);
            size /= 2;
        }
    }
    write_atlas(&out.join("sprites.png"));
    write_plane_atlas(&out.join("planes.png"));
    fs::write(
        out.join("world.json"),
        format!(
            "{{\"tile\":{TILE},\"max_z\":{MAX_Z},\"world\":{WORLD},\"origin\":[{ORIGIN_X},{ORIGIN_Y}],\
             \"block\":{BLOCK},\"road\":{ROAD},\"blocks\":{BLOCKS},\"depth_range\":{DEPTH_RANGE},\
             \"tiles\":{total},\"buildings\":{}}}\n",
            buildings.len()
        ),
    )
    .unwrap();
    eprintln!(
        "wrote {total} colour + {total} depth tiles to {} in {:?}",
        out.display(),
        t0.elapsed()
    );
}

// ---------------------------------------------------------------- ground

fn ground_of(x: f32, y: f32) -> (f32, f32) {
    let xp = x - ORIGIN_X;
    let yp = y - ORIGIN_Y;
    (yp + xp / 2.0, yp - xp / 2.0)
}

fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

fn paint_ground(color: &mut [[u8; 3]]) {
    std::thread::scope(|s| {
        for (band, rows) in color.chunks_mut(WORLD * 512).enumerate() {
            s.spawn(move || {
                for (i, px) in rows.iter_mut().enumerate() {
                    let x = (i % WORLD) as f32 + 0.5;
                    let y = (band * 512 + i / WORLD) as f32 + 0.5;
                    *px = ground_color(x, y);
                }
            });
        }
    });
}

fn ground_color(x: f32, y: f32) -> [u8; 3] {
    let (u, v) = ground_of(x, y);
    let inside = (0.0..GROUND).contains(&u) && (0.0..GROUND).contains(&v);
    if !inside {
        let edge = (-u).max(-v).max(u - GROUND).max(v - GROUND);
        if edge < 60.0 {
            return [222, 205, 160]; // beach
        }
        let w = ((x * 0.02 + y * 0.05).sin() * (y * 0.013 - x * 0.007).cos() * 10.0) as i32;
        let deep = (edge / 40.0).min(30.0) as i32;
        return [
            (70 - deep / 2 + w).clamp(0, 255) as u8,
            (145 - deep + w).clamp(0, 255) as u8,
            (195 - deep / 3 + w).clamp(0, 255) as u8,
        ];
    }
    let ru = u.rem_euclid(BLOCK);
    let rv = v.rem_euclid(BLOCK);
    let on_u_road = ru < ROAD;
    let on_v_road = rv < ROAD;
    if on_u_road || on_v_road {
        // centre dashes
        let dash_u =
            on_u_road && !on_v_road && (ru - ROAD / 2.0).abs() < 1.5 && (v / 24.0) as i32 % 2 == 0;
        let dash_v =
            on_v_road && !on_u_road && (rv - ROAD / 2.0).abs() < 1.5 && (u / 24.0) as i32 % 2 == 0;
        if dash_u || dash_v {
            return [235, 225, 150];
        }
        return [112, 114, 120];
    }
    let bi = (u / BLOCK) as u32;
    let bj = (v / BLOCK) as u32;
    let h = hash(bi, bj);
    let g = (h % 30) as i32;
    let mut c = [128 + g / 2, 172 + g, 98];
    // visible iso grid every 64 ground units
    if u.rem_euclid(64.0) < 1.5 || v.rem_euclid(64.0) < 1.5 {
        c = [c[0] - 18, c[1] - 18, c[2] - 14];
    }
    [c[0] as u8, c[1] as u8, c[2] as u8]
}

// ---------------------------------------------------------------- buildings

struct Building {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    h: f32,
    wall: [u8; 3],
    roof: [u8; 3],
}

fn make_buildings() -> Vec<Building> {
    let walls = [
        [236, 226, 208],
        [214, 200, 186],
        [190, 205, 220],
        [240, 214, 170],
        [205, 215, 190],
    ];
    let roofs = [
        [190, 92, 60],
        [170, 80, 55],
        [120, 120, 128],
        [200, 110, 70],
    ];
    let mut out = Vec::new();
    for bi in 0..BLOCKS as u32 {
        for bj in 0..BLOCKS as u32 {
            let h = hash(bi + 100, bj + 7);
            let bu = bi as f32 * BLOCK + ROAD;
            let bv = bj as f32 * BLOCK + ROAD;
            let inner = BLOCK - ROAD;
            if h.is_multiple_of(9) {
                continue; // park
            }
            if h.is_multiple_of(7) {
                // one tall tower filling the block
                out.push(Building {
                    u0: bu + 40.0,
                    v0: bv + 40.0,
                    u1: bu + inner - 40.0,
                    v1: bv + inner - 40.0,
                    h: 220.0 + (h >> 8) as f32 % 120.0,
                    wall: walls[(h >> 4) as usize % walls.len()],
                    roof: [120, 120, 128],
                });
                continue;
            }
            let lot = inner / 2.0;
            for li in 0..2u32 {
                for lj in 0..2u32 {
                    let hh = hash(bi * 2 + li + 31, bj * 2 + lj + 57);
                    if hh.is_multiple_of(6) {
                        continue;
                    }
                    let set = 18.0 + (hh >> 3) as f32 % 14.0;
                    out.push(Building {
                        u0: bu + li as f32 * lot + set,
                        v0: bv + lj as f32 * lot + set,
                        u1: bu + (li + 1) as f32 * lot - set,
                        v1: bv + (lj + 1) as f32 * lot - set,
                        h: 30.0 + (hh >> 10) as f32 % 170.0,
                        wall: walls[(hh >> 5) as usize % walls.len()],
                        roof: roofs[(hh >> 7) as usize % roofs.len()],
                    });
                }
            }
        }
    }
    // painter's order: back to front
    out.sort_by(|a, b| (a.u0 + a.v0 + a.u1 + a.v1).total_cmp(&(b.u0 + b.v0 + b.u1 + b.v1)));
    out
}

fn screen(u: f32, v: f32, h: f32) -> (f32, f32) {
    (ORIGIN_X + u - v, ORIGIN_Y + (u + v) / 2.0 - h)
}

fn depth_key(d: f32) -> u16 {
    1 + ((d / DEPTH_RANGE).clamp(0.0, 1.0) * 65534.0).round() as u16
}

/// Fill a convex polygon (pixel-centre rule), calling `f(x, y)` per covered pixel.
fn fill_convex(poly: &[(f32, f32)], mut f: impl FnMut(usize, usize)) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &(x, y) in poly {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (x0, y0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
    let (x1, y1) = (
        (x1.ceil() as usize).min(WORLD),
        (y1.ceil() as usize).min(WORLD),
    );
    // orientation
    let mut area = 0.0;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        area += a.0 * b.1 - b.0 * a.1;
    }
    let sign = area.signum();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = (0..poly.len()).all(|i| {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) * sign >= 0.0
            });
            if inside {
                f(x, y);
            }
        }
    }
}

fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (c[0] as f32 * k) as u8,
        (c[1] as f32 * k) as u8,
        (c[2] as f32 * k) as u8,
    ]
}

fn paint_building(b: &Building, color: &mut [[u8; 3]], depth: &mut [u16]) {
    let Building {
        u0, v0, u1, v1, h, ..
    } = *b;
    // left face: v = v1 (faces the viewer's lower-left)
    let left = [
        screen(u0, v1, 0.0),
        screen(u1, v1, 0.0),
        screen(u1, v1, h),
        screen(u0, v1, h),
    ];
    fill_convex(&left, |x, y| {
        let xp = x as f32 + 0.5 - ORIGIN_X;
        let u = xp + v1;
        let ground_y = ORIGIN_Y + (u + v1) / 2.0;
        let above = ground_y - (y as f32 + 0.5);
        let window = (above as i32 % 22) > 8
            && (above as i32 % 22) < 16
            && (u as i32 % 18) > 5
            && above < h - 6.0;
        let i = y * WORLD + x;
        color[i] = if window {
            [70, 92, 120]
        } else {
            shade(b.wall, 0.78)
        };
        depth[i] = depth_key(xp + 2.0 * v1);
    });
    // right face: u = u1 (faces the viewer's lower-right)
    let right = [
        screen(u1, v1, 0.0),
        screen(u1, v0, 0.0),
        screen(u1, v0, h),
        screen(u1, v1, h),
    ];
    fill_convex(&right, |x, y| {
        let xp = x as f32 + 0.5 - ORIGIN_X;
        let v = u1 - xp;
        let ground_y = ORIGIN_Y + (u1 + v) / 2.0;
        let above = ground_y - (y as f32 + 0.5);
        let window = (above as i32 % 22) > 8
            && (above as i32 % 22) < 16
            && (v as i32 % 18) > 5
            && above < h - 6.0;
        let i = y * WORLD + x;
        color[i] = if window {
            [80, 104, 134]
        } else {
            shade(b.wall, 0.92)
        };
        depth[i] = depth_key(2.0 * u1 - xp);
    });
    // roof
    let top = [
        screen(u0, v0, h),
        screen(u1, v0, h),
        screen(u1, v1, h),
        screen(u0, v1, h),
    ];
    fill_convex(&top, |x, y| {
        let yp = y as f32 + 0.5 - ORIGIN_Y;
        let (gu, gv) = ground_of(x as f32 + 0.5, y as f32 + 0.5 + h);
        let rim = (gu - u0).min(u1 - gu).min(gv - v0).min(v1 - gv) < 5.0;
        let i = y * WORLD + x;
        color[i] = if rim { shade(b.roof, 0.8) } else { b.roof };
        depth[i] = depth_key(2.0 * (yp + h));
    });
}

// ---------------------------------------------------------------- pyramid

fn downsample(c: &[[u8; 3]], d: &[u16], size: usize) -> (Vec<[u8; 3]>, Vec<u16>) {
    let half = size / 2;
    let mut oc = vec![[0u8; 3]; half * half];
    let mut od = vec![0u16; half * half];
    for y in 0..half {
        for x in 0..half {
            let i = [
                (2 * y) * size + 2 * x,
                (2 * y) * size + 2 * x + 1,
                (2 * y + 1) * size + 2 * x,
                (2 * y + 1) * size + 2 * x + 1,
            ];
            let mut acc = [0u32; 3];
            for &j in &i {
                for k in 0..3 {
                    acc[k] += c[j][k] as u32;
                }
            }
            oc[y * half + x] = [(acc[0] / 4) as u8, (acc[1] / 4) as u8, (acc[2] / 4) as u8];
            // depth must not be averaged: keep the front-most occluder
            od[y * half + x] = i.iter().map(|&j| d[j]).max().unwrap();
        }
    }
    (oc, od)
}

fn write_level(out: &Path, z: u32, n: usize, size: usize, c: &[[u8; 3]], d: &[u16]) {
    std::thread::scope(|s| {
        for ty in 0..n {
            s.spawn(move || {
                for tx in 0..n {
                    let mut rgb = vec![0u8; TILE * TILE * 3];
                    let mut dep = vec![0u8; TILE * TILE * 3];
                    for y in 0..TILE {
                        for x in 0..TILE {
                            let src = (ty * TILE + y) * size + tx * TILE + x;
                            let dst = (y * TILE + x) * 3;
                            rgb[dst..dst + 3].copy_from_slice(&c[src]);
                            let k = d[src];
                            dep[dst] = (k >> 8) as u8;
                            dep[dst + 1] = (k & 0xff) as u8;
                            dep[dst + 2] = if k > 0 { 255 } else { 0 };
                        }
                    }
                    decorate_tile(&mut rgb, z, tx, ty);
                    let cp = out.join(format!("tiles/{z}/{tx}/{ty}.png"));
                    let dp = out.join(format!("depth/{z}/{tx}/{ty}.png"));
                    write_png(&cp, TILE as u32, TILE as u32, png::ColorType::Rgb, &rgb);
                    write_png(&dp, TILE as u32, TILE as u32, png::ColorType::Rgb, &dep);
                }
            });
        }
    });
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

// ---------------------------------------------------------------- labels & ticks

const GLYPHS: &[(char, [u8; 7])] = &[
    (
        '0',
        [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
    ),
    (
        '1',
        [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
    ),
    (
        '2',
        [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
    ),
    (
        '3',
        [
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
    ),
    (
        '4',
        [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
    ),
    (
        '5',
        [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
    ),
    (
        '6',
        [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        '7',
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
    ),
    (
        '8',
        [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        '9',
        [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
    ),
    (
        'z',
        [
            0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
    ),
    (
        'x',
        [
            0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001,
        ],
    ),
    (
        'y',
        [
            0b00000, 0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110,
        ],
    ),
    (' ', [0; 7]),
];

fn decorate_tile(rgb: &mut [u8], z: u32, tx: usize, ty: usize) {
    let put = |rgb: &mut [u8], x: usize, y: usize, c: [u8; 3], a: f32| {
        if x < TILE && y < TILE {
            let i = (y * TILE + x) * 3;
            for k in 0..3 {
                rgb[i + k] = (rgb[i + k] as f32 * (1.0 - a) + c[k] as f32 * a) as u8;
            }
        }
    };
    // corner ticks: together with the neighbours they form a "+" at every tile corner,
    // so a seam or a misplaced tile is obvious.
    let tick = [230, 40, 160];
    for i in 0..18 {
        for w in 0..2 {
            for (cx, cy, dx, dy) in [
                (0, 0, 1, 1),
                (TILE - 1, 0, -1, 1),
                (0, TILE - 1, 1, -1),
                (TILE - 1, TILE - 1, -1, -1),
            ] {
                let x = (cx as i32 + dx * i) as usize;
                let y = (cy as i32 + dy * w) as usize;
                put(rgb, x, y, tick, 1.0);
                let x = (cx as i32 + dx * w) as usize;
                let y = (cy as i32 + dy * i) as usize;
                put(rgb, x, y, tick, 1.0);
            }
        }
    }
    // label
    let text = format!("z{z} x{tx} y{ty}");
    let scale = 3;
    let (ox, oy) = (12, 12);
    let w = text.len() * 6 * scale + 10;
    let h = 7 * scale + 10;
    for y in 0..h {
        for x in 0..w {
            put(rgb, ox - 5 + x, oy - 5 + y, [20, 20, 30], 0.65);
        }
    }
    for (ci, ch) in text.chars().enumerate() {
        let g = GLYPHS
            .iter()
            .find(|(c, _)| *c == ch)
            .map(|(_, g)| g)
            .unwrap();
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            put(
                                rgb,
                                ox + ci * 6 * scale + col * scale + sx,
                                oy + row * scale + sy,
                                [255, 255, 255],
                                1.0,
                            );
                        }
                    }
                }
            }
        }
    }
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
