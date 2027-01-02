//! `--demo`: a fake feed so the protocol can be tested before the real ingestors (#51–#53).
//!
//! One vessel of each AIS sprite group (#57), one aircraft of each sprite group (#58) and one
//! weather point move on fixed paths around Itanhaém. Every position is a pure function of the time
//! since start ([`entities_at`]), so runs are reproducible. Nothing here touches the network.

use std::{f64::consts::TAU, sync::Arc, time::Duration};

use itaverso_proto::{
    Kind, entity_id,
    live::{Aircraft, CloudMask, Entity, LonLatBox, Payload, Vessel, Weather},
    pos_from_lonlat,
};
use tokio::sync::watch;

use crate::{clouds, world::World};

/// The demo feed updates once per second, like a typical AIS / ADS-B poll.
pub const STEP: Duration = Duration::from_secs(1);

/// Metres per degree of latitude (and of longitude at the equator): close enough for a demo.
const M_PER_DEG: f64 = 111_320.0;
const LAT0: f64 = -24.2;

/// The ids the demo feed uses, so they can be removed when the airliner leaves.
pub const AIRLINER: u64 = entity_id(Kind::Aircraft, 0xe4_80_01);

/// What a path gives at time t (seconds): lon, lat.
type Path = fn(f64) -> (f64, f64);

fn circle(t: f64, lon: f64, lat: f64, r_deg: f64, period_s: f64) -> (f64, f64) {
    let a = TAU * t / period_s;
    (
        lon + r_deg * a.cos() / LAT0.to_radians().cos(),
        lat + r_deg * a.sin(),
    )
}

/// Back and forth between two points.
fn shuttle(t: f64, a: (f64, f64), b: (f64, f64), period_s: f64) -> (f64, f64) {
    let phase = (t / period_s).fract();
    let f = if phase < 0.5 {
        2.0 * phase
    } else {
        2.0 - 2.0 * phase
    };
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

// The map shows only a thin strip of sea: the coast sits at canvas py ≈ 1,100–2,300 and the
// canvas ends at py 4,032. The ships below stay between them (points picked with
// `px_to_lonlat`); the aircraft cross the whole canvas.

/// A fishing boat circling slowly off the Matriz (canvas ≈ (0, 3,600)), ~1.5 m/s.
const FISHING: Path = |t| circle(t, -46.78233, -24.19316, 0.001, 450.0);
/// A coaster shuttling along the coast between canvas x ≈ −30,000 and +20,000, ~6 m/s.
const COASTER: Path = |t| shuttle(t, (-46.84612, -24.22725), (-46.73973, -24.17057), 4200.0);
/// A vessel at anchor (canvas ≈ (−10,000, 3,700)).
const ANCHORED: Path = |_| (-46.80347, -24.20472);
/// A sailboat circling off the Matriz, ~2.1 m/s.
const SAILING: Path = |t| circle(t, -46.7845, -24.1945, 0.0012, 360.0);
/// A tug shuttling off the Matriz, ~2.3 m/s.
const TUG: Path = |t| shuttle(t, (-46.792, -24.198), (-46.774, -24.189), 1800.0);
/// A passenger boat shuttling off Praia dos Sonhos, ~2.0 m/s.
const PASSENGER: Path = |t| shuttle(t, (-46.808, -24.207), (-46.788, -24.196), 2400.0);
/// A moored utility boat off the Matriz.
const MOORED: Path = |_| (-46.7795, -24.1915);
/// A trainer circling Itanhaém airfield (SDIM), ~60 m/s.
const TRAINER: Path = |t| circle(t, -46.7906, -24.1597, 0.02, 240.0);
/// An airliner crossing the canvas west → east (x ≈ −57,000 → +36,000) in 100 s at ~230 m/s,
/// then gone for 50 s, so viewers see a removal.
const AIRLINER_PERIOD_S: f64 = 150.0;
const AIRLINER_VISIBLE_S: f64 = 100.0;
const AIRLINER_PATH: Path = |t| {
    let f = (t % AIRLINER_PERIOD_S) / AIRLINER_VISIBLE_S;
    (-46.92409 + 0.19823 * f, -24.22523 + 0.10483 * f)
};

/// A helicopter circling low over the beach by the Matriz, ~20 m/s at 150 m.
const HELI: Path = |t| circle(t, -46.7870, -24.1880, 0.004, 120.0);
/// A turboprop shuttling inland of the coast at 3,000 m, ~110 m/s.
const TURBOPROP: Path = |t| shuttle(t, (-46.86, -24.17), (-46.74, -24.15), 240.0);
/// A wide-body crossing high, east → west, ~120 m/s at 11,500 m.
const WIDEBODY: Path = |t| shuttle(t, (-46.76, -24.13), (-46.88, -24.19), 240.0);
/// An aircraft with no type designator circling at 2,000 m.
const UNTYPED: Path = |t| circle(t, -46.80, -24.175, 0.012, 300.0);

/// Heading (degrees from true north) and speed (m/s) from the path's motion over one second.
fn motion(path: Path, t: f64) -> (f32, f32) {
    let (lon0, lat0) = path(t);
    let (lon1, lat1) = path(t + 1.0);
    let east = (lon1 - lon0) * M_PER_DEG * lat0.to_radians().cos();
    let north = (lat1 - lat0) * M_PER_DEG;
    let heading = east.atan2(north).to_degrees().rem_euclid(360.0);
    (heading as f32, east.hypot(north) as f32)
}

fn moving(id: u64, path: Path, t: f64, updated_ms: u64, payload: Payload) -> Entity {
    let (lon, lat) = path(t);
    let (heading, speed) = motion(path, t);
    let still = speed < 0.01;
    Entity {
        id,
        pos: Some(pos_from_lonlat(lon, lat)),
        heading_deg: (!still).then_some(heading),
        speed_ms: Some(speed),
        altitude_m: None,
        updated_ms,
        payload: Some(payload),
    }
}

fn vessel(mmsi: u32, name: &str, ship_type: u8, nav_status: u8) -> Payload {
    Payload::Vessel(Box::new(Vessel {
        mmsi,
        name: Some(name.into()),
        ship_type,
        nav_status,
    }))
}

fn aircraft(icao24: u32, callsign: &str, type_code: Option<&str>) -> Payload {
    Payload::Aircraft(Box::new(Aircraft {
        icao24,
        callsign: Some(callsign.into()),
        type_code: type_code.map(Into::into),
        on_ground: false,
    }))
}

/// The demo world at `t` seconds after start. `start_ms` (Unix ms) only sets `updated_ms`.
pub fn entities_at(t: f64, start_ms: u64) -> Vec<Entity> {
    let ms = start_ms + (t * 1000.0) as u64;
    // Fake MMSIs in the 9xx "not assigned" range and ICAO addresses near the Brazilian block.
    let mut out = vec![
        moving(
            entity_id(Kind::Vessel, 900_000_001),
            FISHING,
            t,
            ms,
            vessel(900_000_001, "DEMO PESQUEIRO", 30, 7),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_002),
            COASTER,
            t,
            ms,
            vessel(900_000_002, "DEMO CABOTAGEM", 70, 0),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_003),
            ANCHORED,
            t,
            ms,
            vessel(900_000_003, "DEMO FUNDEADO", 80, 1),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_004),
            SAILING,
            t,
            ms,
            vessel(900_000_004, "DEMO VELEIRO", 36, 0),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_005),
            TUG,
            t,
            ms,
            vessel(900_000_005, "DEMO REBOCADOR", 52, 0),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_006),
            PASSENGER,
            t,
            ms,
            vessel(900_000_006, "DEMO ESCUNA", 60, 0),
        ),
        moving(
            entity_id(Kind::Vessel, 900_000_007),
            MOORED,
            t,
            ms,
            vessel(900_000_007, "DEMO ATRACADO", 90, 5),
        ),
        Entity {
            altitude_m: Some(450.0),
            ..moving(
                entity_id(Kind::Aircraft, 0xe4_80_02),
                TRAINER,
                t,
                ms,
                aircraft(0xe4_80_02, "PTDEM", Some("C152")),
            )
        },
    ];
    // one of each other sprite group (#58)
    for (n, path, callsign, type_code, alt) in [
        (3, HELI, "PRHEL", Some("AS50"), 150.0),
        (4, TURBOPROP, "DEM2041", Some("AT76"), 3_000.0),
        (5, WIDEBODY, "DEM8090", Some("B77W"), 11_500.0),
        (6, UNTYPED, "DEM0006", None, 2_000.0),
    ] {
        let icao24 = 0xe4_80_00 + n;
        out.push(Entity {
            altitude_m: Some(alt),
            ..moving(
                entity_id(Kind::Aircraft, u64::from(icao24)),
                path,
                t,
                ms,
                aircraft(icao24, callsign, type_code),
            )
        });
    }
    if t % AIRLINER_PERIOD_S < AIRLINER_VISIBLE_S {
        out.push(Entity {
            altitude_m: Some(11_000.0),
            ..moving(
                AIRLINER,
                AIRLINER_PATH,
                t,
                ms,
                aircraft(0xe4_80_01, "DEM1234", Some("A320")),
            )
        });
    }
    // One weather/tide point at sea off the Matriz; values drift slowly (tide period 12.42 h).
    let tide = TAU * t / (12.42 * 3600.0);
    out.push(Entity {
        id: entity_id(Kind::Weather, 1),
        pos: Some(pos_from_lonlat(-46.78233, -24.19316)),
        heading_deg: None,
        speed_ms: None,
        altitude_m: None,
        updated_ms: ms,
        payload: Some(Payload::Weather(Box::new(Weather {
            temperature_c: Some(24.0 + (t / 3600.0).sin() as f32),
            wind_speed_ms: Some(4.0),
            wind_from_deg: Some(120.0),
            cloud_cover_pct: Some(40.0),
            precipitation_mm_h: Some(0.0),
            wave_height_m: Some(1.5),
            sea_level_m: Some((0.6 * tide.sin()) as f32),
            is_day: None,
            clouds: Some(Box::new(demo_clouds(t, ms))),
        }))),
    });
    out
}

/// A fake cloud mask for viewers to draw (#60): soft cloud banks drifting east at ~10 m/s, fog
/// along the coast in the early hours of each 6 h, and an image time 35 min old (GIBS' usual lag).
fn demo_clouds(t: f64, ms: u64) -> CloudMask {
    let (cols, rows) = (clouds::COLS, clouds::ROWS);
    let shift = t * 10.0 / 1100.0; // cells (~1.1 km) drifted
    let fog_phase = ((TAU * t / (6.0 * 3600.0)).cos() * 0.5 + 0.5) as f32;
    let (mut cover, mut low) = (Vec::new(), Vec::new());
    for row in 0..rows {
        for col in 0..cols {
            let (x, y) = (f64::from(col) - shift, f64::from(row));
            let c = ((x / 7.0).sin() * (y / 5.0 + x / 13.0).cos()).max(0.0) as f32;
            // the coast runs from the north-east corner to about two thirds down the west edge
            let coast = (f64::from(row) - (f64::from(cols - col) * 0.55)).abs();
            let f = fog_phase * (1.0 - (coast / 4.0).min(1.0)) as f32;
            cover.push((c.max(f) * 255.0) as u8);
            low.push((f * 255.0) as u8);
        }
    }
    CloudMask {
        image_ms: ms.saturating_sub(35 * 60_000),
        bbox: Some(LonLatBox {
            west: clouds::WEST,
            south: clouds::SOUTH,
            east: clouds::EAST,
            north: clouds::NORTH,
        }),
        cols,
        rows,
        cover: Some(cover),
        low: Some(low),
    }
}

/// Runs the demo feed into `world` until `shutdown` flips.
pub async fn run(world: Arc<World>, mut shutdown: watch::Receiver<bool>) {
    let start = tokio::time::Instant::now();
    let start_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut step = tokio::time::interval(STEP);
    loop {
        tokio::select! {
            _ = step.tick() => {}
            r = shutdown.changed() => if r.is_err() || *shutdown.borrow() { return },
        }
        let t = start.elapsed().as_secs_f64();
        let now = entities_at(t, start_ms);
        let removals = if now.iter().any(|e| e.id == AIRLINER) {
            Vec::new()
        } else {
            vec![AIRLINER]
        };
        world.apply_batch(now, removals);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use itaverso_shared::pyramid::{CANVAS_PX, ORIGIN_PX};

    #[test]
    fn deterministic() {
        assert_eq!(entities_at(42.5, 0), entities_at(42.5, 0));
        assert_ne!(entities_at(42.5, 0), entities_at(43.5, 0));
    }

    #[test]
    fn everything_stays_on_the_map_canvas() {
        let (x0, y0) = (ORIGIN_PX.0 as f32, ORIGIN_PX.1 as f32);
        let (x1, y1) = (x0 + CANVAS_PX.0 as f32, y0 + CANVAS_PX.1 as f32);
        for s in (0..9000).step_by(7) {
            for e in entities_at(f64::from(s), 0) {
                let p = e.pos.unwrap();
                assert!(
                    (x0..x1).contains(&p.x) && (y0..y1).contains(&p.y),
                    "{} at {p:?} (t={s})",
                    e.id
                );
                // Ships stay below the coast (py > 2,300 is sea everywhere they go).
                if matches!(e.payload, Some(Payload::Vessel(_))) {
                    assert!(p.y > 2_300.0, "{} on land at {p:?} (t={s})", e.id);
                }
            }
        }
    }

    #[test]
    fn airliner_comes_and_goes() {
        let has = |t: f64| entities_at(t, 0).iter().any(|e| e.id == AIRLINER);
        assert!(has(10.0));
        assert!(!has(AIRLINER_VISIBLE_S + 10.0));
        assert!(has(AIRLINER_PERIOD_S + 10.0));
    }

    #[test]
    fn headings_follow_the_paths() {
        // Both run along the coast, which points ~60° (ENE) on the ground (grid.md).
        let (h, v) = motion(COASTER, 10.0);
        assert!((h - 60.0).abs() < 5.0 && (4.0..8.0).contains(&v), "{h} {v}");
        let (h, v) = motion(AIRLINER_PATH, 10.0);
        assert!(
            (h - 60.0).abs() < 5.0 && (180.0..280.0).contains(&v),
            "{h} {v}"
        );
        assert_eq!(motion(ANCHORED, 10.0).1, 0.0);
    }
}
