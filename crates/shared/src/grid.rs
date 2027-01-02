//! Projection and tile grid (docs/grid.md, #4).
//!
//! Spaces:
//!
//! - **geodetic**: lon, lat (degrees, WGS84), h (metres above the WGS84 ellipsoid)
//! - **ECEF**: x, y, z (metres, WGS84)
//! - **ENU**: e, n, u (metres) in the tangent frame at [`ORIGIN`], one frame for the whole city
//! - **image**: X right, Y up (metres) in the camera's image plane; depth along the view
//!   direction (metres, bigger = farther from the camera)
//! - **canvas px**: px right, py down at the deepest level (0.25 m/px), origin at [`ORIGIN`]
//! - **cell** (i, j): generation cell with a [`CELL_PX`]² core centred on (i·C, j·C) canvas px
//!
//! The constants mirror `tools/grid/params.json`; a test checks they still match.

use std::{f64::consts::PI, sync::OnceLock};

/// A point in geodetic coordinates (WGS84).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LonLat {
    /// Longitude, degrees.
    pub lon: f64,
    /// Latitude, degrees.
    pub lat: f64,
    /// Height above the WGS84 ellipsoid, metres.
    pub h: f64,
}

impl LonLat {
    pub const fn new(lon: f64, lat: f64, h: f64) -> Self {
        Self { lon, lat, h }
    }
}

/// Grid origin: Igreja Matriz de Sant'Ana (OSM way 444654386), centre of seed cell (0, 0).
pub const ORIGIN: LonLat = LonLat::new(-46.78859, -24.18321, 0.0);
/// Camera heading, degrees (looking NNW, sea at the bottom of the screen).
pub const HEADING_DEG: f64 = 330.0;
/// Camera pitch, degrees (negative = looking down).
pub const PITCH_DEG: f64 = -45.0;
/// Metres of image plane per canvas pixel at the deepest level.
pub const METRES_PER_PX: f64 = 0.25;
/// Cell core (grid step), px.
pub const CELL_PX: f64 = 896.0;
/// Generation frame, px. Neighbouring frames overlap by `FRAME_PX - CELL_PX`.
pub const FRAME_PX: f64 = 1024.0;
/// Overlap between neighbouring frames, px.
pub const OVERLAP_PX: f64 = FRAME_PX - CELL_PX;
/// Feather on each side of the seam (#35), px.
pub const FEATHER_PX: f64 = 14.0;

/// WGS84 semi-major axis, metres.
pub const WGS84_A: f64 = 6_378_137.0;
/// WGS84 flattening.
pub const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared.
pub const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

/// A 3-vector (ECEF or ENU metres, or a unit direction).
pub type Vec3 = [f64; 3];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

/// Geodetic → ECEF (docs/grid.md step 1).
pub fn geodetic_to_ecef(p: LonLat) -> Vec3 {
    let (sl, cl) = rad(p.lat).sin_cos();
    let (so, co) = rad(p.lon).sin_cos();
    let n = WGS84_A / (1.0 - WGS84_E2 * sl * sl).sqrt();
    [
        (n + p.h) * cl * co,
        (n + p.h) * cl * so,
        (n * (1.0 - WGS84_E2) + p.h) * sl,
    ]
}

/// ECEF → geodetic (iterative, sub-millimetre for points near the ellipsoid).
pub fn ecef_to_geodetic(x: Vec3) -> LonLat {
    let lon = x[1].atan2(x[0]);
    let p = x[0].hypot(x[1]);
    let mut lat = x[2].atan2(p * (1.0 - WGS84_E2));
    let height = |lat: f64| {
        let (sl, cl) = lat.sin_cos();
        let n = WGS84_A / (1.0 - WGS84_E2 * sl * sl).sqrt();
        (n, p / cl - n)
    };
    for _ in 0..6 {
        let (n, h) = height(lat);
        lat = x[2].atan2(p * (1.0 - WGS84_E2 * n / (n + h)));
    }
    let (_, h) = height(lat);
    LonLat::new(lon.to_degrees(), lat.to_degrees(), h)
}

/// The fixed frame: origin in ECEF and the east, north, up unit vectors in ECEF.
#[derive(Clone, Copy, Debug)]
struct Frame {
    origin: Vec3,
    /// Rows: east, north, up.
    enu: [Vec3; 3],
    /// Pre-multiplied ECEF→Image 3×3 matrix (rows: right, up, dir in ECEF).
    ecef_to_image: [Vec3; 3],
    right: Vec3,
    up: Vec3,
    dir: Vec3,
    sh: f64,
    ch: f64,
    st: f64,
    ct: f64,
}

static FRAME: OnceLock<Frame> = OnceLock::new();

fn frame() -> &'static Frame {
    FRAME.get_or_init(|| {
        let (sl, cl) = rad(ORIGIN.lat).sin_cos();
        let (so, co) = rad(ORIGIN.lon).sin_cos();
        let (sh, ch) = rad(HEADING_DEG).sin_cos();
        let (st, ct) = rad(-PITCH_DEG).sin_cos();
        let enu = [
            [-so, co, 0.0],
            [-sl * co, -sl * so, cl],
            [cl * co, cl * so, sl],
        ];
        let right = [ch, -sh, 0.0];
        let up = [sh * st, ch * st, ct];
        let dir = [sh * ct, ch * ct, -st];
        let enu_dir_to_ecef = |v: Vec3| -> Vec3 {
            std::array::from_fn(|k| v[0] * enu[0][k] + v[1] * enu[1][k] + v[2] * enu[2][k])
        };
        Frame {
            origin: geodetic_to_ecef(ORIGIN),
            enu,
            ecef_to_image: [
                enu_dir_to_ecef(right),
                enu_dir_to_ecef(up),
                enu_dir_to_ecef(dir),
            ],
            right,
            up,
            dir,
            sh,
            ch,
            st,
            ct,
        }
    })
}

fn ecef_to_enu_with(f: &Frame, x: Vec3) -> Vec3 {
    let d = [x[0] - f.origin[0], x[1] - f.origin[1], x[2] - f.origin[2]];
    [dot(f.enu[0], d), dot(f.enu[1], d), dot(f.enu[2], d)]
}

fn enu_vec_to_ecef_with(f: &Frame, v: Vec3) -> Vec3 {
    std::array::from_fn(|k| v[0] * f.enu[0][k] + v[1] * f.enu[1][k] + v[2] * f.enu[2][k])
}

fn enu_to_ecef_with(f: &Frame, v: Vec3) -> Vec3 {
    let d = enu_vec_to_ecef_with(f, v);
    std::array::from_fn(|k| f.origin[k] + d[k])
}

/// ECEF → ENU at [`ORIGIN`] (step 2).
pub fn ecef_to_enu(x: Vec3) -> Vec3 {
    ecef_to_enu_with(frame(), x)
}

/// ENU direction → ECEF direction (no translation).
pub fn enu_vec_to_ecef(v: Vec3) -> Vec3 {
    enu_vec_to_ecef_with(frame(), v)
}

/// ENU point → ECEF point.
pub fn enu_to_ecef(v: Vec3) -> Vec3 {
    enu_to_ecef_with(frame(), v)
}

/// Camera right, up and view direction in ENU (step 3).
pub fn camera_axes_enu() -> (Vec3, Vec3, Vec3) {
    let f = frame();
    (f.right, f.up, f.dir)
}

/// Where north points on the map, in degrees clockwise from screen-up (the compass, #41).
///
/// The ground direction north is projected onto the image plane with the camera's right and up
/// axes. Heading 330° puts north 30° clockwise of the view direction on the ground; the −45°
/// pitch foreshortens the up-screen component by sin 45°, so on screen it is about 39.2°.
pub fn north_on_screen_deg() -> f64 {
    let f = frame();
    let north = [0.0, 1.0, 0.0];
    dot(north, f.right).atan2(dot(north, f.up)).to_degrees()
}

/// Position in the camera's image plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePoint {
    /// Metres to the right of the origin.
    pub x: f64,
    /// Metres up the screen.
    pub y: f64,
    /// Metres along the view direction (for depth maps, #33).
    pub depth: f64,
}

/// Geodetic → image plane (steps 1–3).
pub fn lonlat_to_image(p: LonLat) -> ImagePoint {
    let f = frame();
    let x = geodetic_to_ecef(p);
    let d = [x[0] - f.origin[0], x[1] - f.origin[1], x[2] - f.origin[2]];
    ImagePoint {
        x: dot(f.ecef_to_image[0], d),
        y: dot(f.ecef_to_image[1], d),
        depth: dot(f.ecef_to_image[2], d),
    }
}

/// Geodetic → canvas px at the deepest level, y down (step 4).
pub fn lonlat_to_px(p: LonLat) -> (f64, f64) {
    let im = lonlat_to_image(p);
    (im.x / METRES_PER_PX, -im.y / METRES_PER_PX)
}

/// A generation cell (i, j). `i` grows toward Mongaguá, `j` toward the sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub i: i32,
    pub j: i32,
}

impl Cell {
    pub const fn new(i: i32, j: i32) -> Self {
        Self { i, j }
    }
}

/// Canvas px → the cell whose core contains it.
pub fn px_to_cell(px: f64, py: f64) -> Cell {
    Cell::new(
        (px / CELL_PX + 0.5).floor() as i32,
        (py / CELL_PX + 0.5).floor() as i32,
    )
}

/// Geodetic → cell.
pub fn lonlat_to_cell(p: LonLat) -> Cell {
    let (px, py) = lonlat_to_px(p);
    px_to_cell(px, py)
}

/// Inverse: canvas px plus a known ellipsoidal height → lon, lat (h is returned unchanged).
/// Four iterations round-trip to well under 1 mm inside the coverage area.
pub fn px_to_lonlat(px: f64, py: f64, h: f64) -> LonLat {
    let f = frame();
    let (x, y) = (px * METRES_PER_PX, -py * METRES_PER_PX);
    let mut u = h;
    let mut out = ORIGIN;
    for _ in 0..4 {
        let s = (y - u * f.ct) / f.st; // ground distance along the view heading
        let e = x * f.right[0] + s * f.sh;
        let n = x * f.right[1] + s * f.ch;
        let g = ecef_to_geodetic(enu_to_ecef_with(f, [e, n, u]));
        out = LonLat::new(g.lon, g.lat, h);
        u += h - g.h;
    }
    out
}

/// An axis-aligned rectangle in canvas px: `[x0, y0)` to `[x1, y1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PxRect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// The core of cell (i, j): the part of the stitched canvas this cell owns.
pub fn cell_core_px(c: Cell) -> PxRect {
    rect_around(c, CELL_PX)
}

/// The frame of cell (i, j): what the image model sees, core plus half the overlap each side.
pub fn cell_frame_px(c: Cell) -> PxRect {
    rect_around(c, FRAME_PX)
}

fn rect_around(c: Cell, size: f64) -> PxRect {
    let (cx, cy) = (f64::from(c.i) * CELL_PX, f64::from(c.j) * CELL_PX);
    let half = size / 2.0;
    PxRect {
        x0: cx - half,
        y0: cy - half,
        x1: cx + half,
        y1: cy + half,
    }
}

/// Camera for the base render of one cell (#33), in ECEF. The orientation is the same for every
/// cell; only the position moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellCamera {
    pub position: Vec3,
    pub direction: Vec3,
    pub up: Vec3,
    /// Orthographic frustum width, metres (aspect 1:1).
    pub frustum_width_m: f64,
}

/// Camera for cell `c`, placed `back_m` metres back along the view direction (3000 in docs/grid.md).
pub fn cell_camera(c: Cell, back_m: f64) -> CellCamera {
    let f = frame();
    let x = f64::from(c.i) * CELL_PX * METRES_PER_PX;
    let y = -f64::from(c.j) * CELL_PX * METRES_PER_PX;
    let enu: Vec3 = std::array::from_fn(|k| x * f.right[k] + y * f.up[k] - back_m * f.dir[k]);
    CellCamera {
        position: enu_to_ecef_with(f, enu),
        direction: f.ecef_to_image[2],
        up: f.ecef_to_image[1],
        frustum_width_m: FRAME_PX * METRES_PER_PX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test vectors from docs/grid.md ("Test vectors"), extra digits from
    /// `tools/grid/itaverso_grid.py`. Columns: lon, lat, h, X, Y, depth, px, py, i, j.
    const POINTS: [(&str, [f64; 8], [i32; 2]); 6] = [
        (
            "Igreja Matriz",
            [-46.78859, -24.18321, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0, 0],
        ),
        (
            "Matriz +10 m",
            [
                -46.78859, -24.18321, 10.0, 0.0, 7.0711, -7.0711, 0.0, -28.2843,
            ],
            [0, 0],
        ),
        (
            "Boca da Barra",
            [
                -46.78925, -24.18845, 0.0, -348.2676, -331.7236, -331.6856, -1393.0704, 1326.8945,
            ],
            [-2, 1],
        ),
        (
            "Cama de Anchieta",
            [
                -46.8024, -24.19757, 0.0, -2010.3653, -478.2387, -477.7387, -8041.4613, 1912.9548,
            ],
            [-9, 2],
        ),
        (
            "Posto Cibratel 2",
            [
                -46.82454,
                -24.20494,
                0.0,
                -4366.5165,
                -183.9964,
                -181.8728,
                -17466.0660,
                735.9858,
            ],
            [-19, 1],
        ),
        (
            "Suarão",
            [
                -46.75329, -24.16198, 0.0, 4282.2153, 170.3533, 172.3951, 17128.8611, -681.4132,
            ],
            [19, -1],
        ),
    ];

    fn close(a: f64, b: f64, tol: f64, what: &str) {
        assert!(
            (a - b).abs() <= tol,
            "{what}: got {a}, want {b} (tol {tol})"
        );
    }

    #[test]
    fn test_vectors_match_reference() {
        for (name, v, [i, j]) in POINTS {
            let p = LonLat::new(v[0], v[1], v[2]);
            let im = lonlat_to_image(p);
            close(im.x, v[3], 1e-3, &format!("{name} X"));
            close(im.y, v[4], 1e-3, &format!("{name} Y"));
            close(im.depth, v[5], 1e-3, &format!("{name} depth"));
            let (px, py) = lonlat_to_px(p);
            // docs/grid.md: other implementations must match to within 0.01 px.
            close(px, v[6], 0.01, &format!("{name} px"));
            close(py, v[7], 0.01, &format!("{name} py"));
            assert_eq!(lonlat_to_cell(p), Cell::new(i, j), "{name} cell");
        }
    }

    #[test]
    fn inverse_round_trips_under_a_millimetre() {
        for (name, v, _) in POINTS {
            let p = LonLat::new(v[0], v[1], v[2]);
            let (px, py) = lonlat_to_px(p);
            let back = px_to_lonlat(px, py, p.h);
            let (bx, by) = lonlat_to_px(back);
            // 1 mm = 0.004 px at 0.25 m/px.
            close(bx, px, 0.004, &format!("{name} px round trip"));
            close(by, py, 0.004, &format!("{name} py round trip"));
            close(back.lon, p.lon, 1e-8, &format!("{name} lon"));
            close(back.lat, p.lat, 1e-8, &format!("{name} lat"));
        }
    }

    #[test]
    fn geodetic_ecef_round_trip() {
        let p = LonLat::new(-46.8, -24.2, 35.0);
        let back = ecef_to_geodetic(geodetic_to_ecef(p));
        close(back.lon, p.lon, 1e-10, "lon");
        close(back.lat, p.lat, 1e-10, "lat");
        close(back.h, p.h, 1e-4, "h");
    }

    fn close3(a: Vec3, b: Vec3, tol: f64, what: &str) {
        for (x, y) in a.into_iter().zip(b) {
            close(x, y, tol, what);
        }
    }

    #[test]
    fn camera_axes() {
        use std::f64::consts::FRAC_1_SQRT_2 as S;
        let (r, u, d) = camera_axes_enu();
        // docs/grid.md step 3: R = (0.866, 0.5, 0), U = (−0.354, 0.612, 0.707), D = (…, −0.707).
        close3(r, [3f64.sqrt() / 2.0, 0.5, 0.0], 1e-12, "right");
        close3(u, [-0.5 * S, 3f64.sqrt() / 2.0 * S, S], 1e-12, "up");
        close3(d, [-0.5 * S, 3f64.sqrt() / 2.0 * S, -S], 1e-12, "dir");
        close(dot(r, u), 0.0, 1e-12, "right·up");
        close(dot(u, d), 0.0, 1e-12, "up·dir");
    }

    #[test]
    fn seed_cell_camera_matches_reference() {
        let cam = cell_camera(Cell::new(0, 0), 3000.0);
        close3(
            cam.position,
            [3_987_631.046, -4_243_152.402, -2_599_352.996],
            1e-3,
            "position",
        );
        close3(
            cam.direction,
            [-0.527_580, 0.045_223, 0.848_301],
            1e-6,
            "direction",
        );
        close3(cam.up, [0.355_744, -0.895_046, 0.268_960], 1e-6, "up");
        close(cam.frustum_width_m, 256.0, 0.0, "frustum");
        // Another cell: same orientation, moved position (from the Python reference).
        let other = cell_camera(Cell::new(3, -2), 3000.0);
        close3(
            other.position,
            [3_988_308.821, -4_243_255.232, -2_598_925.989],
            1e-3,
            "(3, -2)",
        );
        assert_eq!((other.direction, other.up), (cam.direction, cam.up));
    }

    #[test]
    fn north_on_screen() {
        // ground: 360 - 330 = 30 degrees right of the view direction; screen: the depth axis
        // is foreshortened by sin 45
        let want = (30f64.to_radians().sin())
            .atan2(30f64.to_radians().cos() * 45f64.to_radians().sin())
            .to_degrees();
        close(north_on_screen_deg(), want, 1e-9, "north on screen");
        close(north_on_screen_deg(), 39.23, 0.01, "north on screen");
    }

    #[test]
    fn cell_rectangles() {
        let c = Cell::new(-2, 1);
        assert_eq!(
            cell_frame_px(c),
            PxRect {
                x0: -2304.0,
                y0: 384.0,
                x1: -1280.0,
                y1: 1408.0
            }
        );
        assert_eq!(
            cell_core_px(c),
            PxRect {
                x0: -2240.0,
                y0: 448.0,
                x1: -1344.0,
                y1: 1344.0
            }
        );
        assert_eq!(OVERLAP_PX, 128.0);
        // Core edges belong to the cell on their right/bottom.
        assert_eq!(px_to_cell(-448.0, -448.0), Cell::new(0, 0));
        assert_eq!(px_to_cell(448.0, 448.0), Cell::new(1, 1));
        assert_eq!(px_to_cell(447.999, 447.999), Cell::new(0, 0));
    }
}
