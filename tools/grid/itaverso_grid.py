"""Itaverso tile grid: projection maths shared by the base render (#33), the
stitcher (#35), the pyramid builder (#36) and the viewer (#40).

Python stdlib only. See docs/grid.md for the plain-language description.

Spaces
------
* geodetic   lon, lat (degrees, WGS84), h (metres above the WGS84 ellipsoid)
* ECEF       x, y, z (metres, WGS84)
* ENU        e, n, u (metres) in the tangent frame at the grid ORIGIN
* image      X right, Y up (metres) in the camera's image plane; D = depth
             along the view direction (metres, bigger = farther from camera)
* canvas px  px right, py down (pixels) at the deepest level, origin at ORIGIN
* cell       (i, j): generation cell, core = CELL_PX x CELL_PX px, centred on
             (i * CELL_PX, j * CELL_PX) in canvas px. Cell (0, 0) is the seed.
"""

import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(HERE, "params.json"), encoding="utf-8") as fh:
    P = json.load(fh)

LON0 = P["origin"]["lon"]
LAT0 = P["origin"]["lat"]
H0 = P["origin"]["h"]
HEADING = math.radians(P["camera"]["headingDeg"])
TILT = math.radians(-P["camera"]["pitchDeg"])  # 45 deg below horizontal
MPP = P["tile"]["metresPerPx"]
CELL_PX = P["tile"]["cellPx"]
FRAME_PX = P["tile"]["framePx"]
PYR_TILE_PX = P["pyramid"]["tilePx"]

# WGS84
A = 6378137.0
F = 1 / 298.257223563
E2 = F * (2 - F)


def geodetic_to_ecef(lon, lat, h):
    lo, la = math.radians(lon), math.radians(lat)
    n = A / math.sqrt(1 - E2 * math.sin(la) ** 2)
    return ((n + h) * math.cos(la) * math.cos(lo),
            (n + h) * math.cos(la) * math.sin(lo),
            (n * (1 - E2) + h) * math.sin(la))


def ecef_to_geodetic(x, y, z):
    lon = math.atan2(y, x)
    p = math.hypot(x, y)
    lat = math.atan2(z, p * (1 - E2))
    for _ in range(6):
        n = A / math.sqrt(1 - E2 * math.sin(lat) ** 2)
        h = p / math.cos(lat) - n
        lat = math.atan2(z, p * (1 - E2 * n / (n + h)))
    n = A / math.sqrt(1 - E2 * math.sin(lat) ** 2)
    h = p / math.cos(lat) - n
    return math.degrees(lon), math.degrees(lat), h


_O = geodetic_to_ecef(LON0, LAT0, H0)
_sl, _cl = math.sin(math.radians(LAT0)), math.cos(math.radians(LAT0))
_so, _co = math.sin(math.radians(LON0)), math.cos(math.radians(LON0))
# rows = unit vectors east, north, up expressed in ECEF
ENU_AXES = ((-_so, _co, 0.0),
            (-_sl * _co, -_sl * _so, _cl),
            (_cl * _co, _cl * _so, _sl))

# camera axes in ENU
_sh, _ch = math.sin(HEADING), math.cos(HEADING)
_st, _ct = math.sin(TILT), math.cos(TILT)
RIGHT = (_ch, -_sh, 0.0)
UP = (_sh * _st, _ch * _st, _ct)
DIR = (_sh * _ct, _ch * _ct, -_st)


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def ecef_to_enu(x, y, z):
    d = (x - _O[0], y - _O[1], z - _O[2])
    return tuple(_dot(ax, d) for ax in ENU_AXES)


def enu_to_ecef(e, n, u):
    return tuple(_O[k] + e * ENU_AXES[0][k] + n * ENU_AXES[1][k] + u * ENU_AXES[2][k]
                 for k in range(3))


def enu_vec_to_ecef(v):
    return tuple(v[0] * ENU_AXES[0][k] + v[1] * ENU_AXES[1][k] + v[2] * ENU_AXES[2][k]
                 for k in range(3))


def lonlat_to_image(lon, lat, h=0.0):
    """-> (X, Y, D) metres in the image plane."""
    enu = ecef_to_enu(*geodetic_to_ecef(lon, lat, h))
    return _dot(enu, RIGHT), _dot(enu, UP), _dot(enu, DIR)


def lonlat_to_px(lon, lat, h=0.0):
    """-> (px, py) canvas pixels at the deepest level (y down)."""
    x, y, _ = lonlat_to_image(lon, lat, h)
    return x / MPP, -y / MPP


def px_to_cell(px, py):
    return math.floor(px / CELL_PX + 0.5), math.floor(py / CELL_PX + 0.5)


def lonlat_to_cell(lon, lat, h=0.0):
    return px_to_cell(*lonlat_to_px(lon, lat, h))


def px_to_lonlat(px, py, h=0.0, iters=4):
    """Inverse: canvas px + a known ellipsoidal height -> lon, lat."""
    X, Y = px * MPP, -py * MPP
    u = h  # first guess: ENU up ~ ellipsoidal height; refine for curvature
    for _ in range(iters):
        s = (Y - u * _ct) / _st          # ground distance along the view heading
        e = X * RIGHT[0] + s * _sh
        n = X * RIGHT[1] + s * _ch
        lon, lat, hh = ecef_to_geodetic(*enu_to_ecef(e, n, u))
        u += h - hh
    return lon, lat


def cell_frame_px(i, j):
    """Frame (what the image model sees) of cell (i, j): (px0, py0, px1, py1)."""
    half = FRAME_PX / 2
    return (i * CELL_PX - half, j * CELL_PX - half, i * CELL_PX + half, j * CELL_PX + half)


def cell_camera(i, j, back_m=3000.0):
    """Cesium-ready camera for the frame of cell (i, j): ECEF position, direction,
    up, and orthographic frustum width. Orientation is the same for every cell."""
    X, Y = i * CELL_PX * MPP, -j * CELL_PX * MPP
    enu = tuple(X * RIGHT[k] + Y * UP[k] - back_m * DIR[k] for k in range(3))
    return {
        "position": enu_to_ecef(*enu),
        "direction": enu_vec_to_ecef(DIR),
        "up": enu_vec_to_ecef(UP),
        "frustumWidthM": FRAME_PX * MPP,
    }


if __name__ == "__main__":
    # Reference values ("test vectors") for other implementations (#33, #36, #40).
    points = [
        ("Igreja Matriz de Sant'Ana", -46.78859, -24.18321, 0.0),
        ("same point, 10 m higher", -46.78859, -24.18321, 10.0),
        ("Boca da Barra (river mouth)", -46.78925, -24.18845, 0.0),
        ("Cama de Anchieta", -46.80240, -24.19757, 0.0),
        ("Posto Cibratel 2", -46.82454, -24.20494, 0.0),
        ("Suarão (place node)", -46.75329, -24.16198, 0.0),
    ]
    print("| Point | lon, lat, h | X, Y (m) | px, py | cell (i, j) |")
    print("|---|---|---|---|---|")
    for name, lon, lat, h in points:
        x, y, _ = lonlat_to_image(lon, lat, h)
        px, py = lonlat_to_px(lon, lat, h)
        i, j = px_to_cell(px, py)
        print(f"| {name} | {lon}, {lat}, {h:g} | {x:.2f}, {y:.2f} | {px:.1f}, {py:.1f} | {i}, {j} |")
    cam = cell_camera(0, 0)
    print()
    print("Seed cell (0, 0) camera, ECEF metres:")
    print("  position  ", ", ".join(f"{v:.3f}" for v in cam["position"]))
    print("  direction ", ", ".join(f"{v:.6f}" for v in cam["direction"]))
    print("  up        ", ", ".join(f"{v:.6f}" for v in cam["up"]))
    print(f"  orthographic frustum width {cam['frustumWidthM']:g} m, aspect 1:1")
