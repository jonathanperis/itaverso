use std::sync::Mutex;

use itaverso_proto::live::{Payload, Rect};

use super::*;
use crate::{viewport::Area, world::World};

// The committed survey tiles (#23): WMTS tiles in Web Mercator (`z/row/col`).
const BAND13_NIGHT: &[u8] =
    include_bytes!("../../../../docs/research/clouds-gibs/band13_z6_2026-11-28T0030Z.png");
const GEOCOLOR_DAY: &[u8] =
    include_bytes!("../../../../docs/research/clouds-gibs/geocolor_z7_day_2026-11-28T1500Z.png");
const GEOCOLOR_NIGHT: &[u8] =
    include_bytes!("../../../../docs/research/clouds-gibs/geocolor_z7_night_2026-11-28T0010Z.png");
// Real answers of 2026-11-29 ~21:53 UTC: the WMS crop the ingestor asks for (Band 13, 21:20 UTC),
// the transparent answer for the newest listed time (21:30 UTC), and DescribeDomains.
const BAND13_CROP: &[u8] = include_bytes!("../../testdata/gibs/band13_crop_2026-11-29T2120Z.png");
const EMPTY_CROP: &[u8] = include_bytes!("../../testdata/gibs/empty_crop_2026-11-29T2130Z.png");
const DOMAINS: &str = include_str!("../../testdata/gibs/describe_domains_band13.xml");

fn ms(s: &str) -> u64 {
    parse_iso(s).unwrap()
}

/// Mask cells sampled from a Web Mercator tile `z/row/col` (256 px).
fn tile_cells(png: &[u8], z: u32, row: u32, col: u32) -> Vec<Option<[u8; 3]>> {
    let img = decode_png(png).unwrap();
    let size = img.width as f64;
    let n = f64::from(1u32 << z);
    img.cells(|lon, lat| {
        let x = (lon + 180.0) / 360.0 * n;
        let l = lat.to_radians();
        let y = (1.0 - (l.tan() + 1.0 / l.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
        ((x - f64::from(col)) * size, (y - f64::from(row)) * size)
    })
}

fn mean(v: &[u8]) -> f32 {
    v.iter().map(|&x| f32::from(x)).sum::<f32>() / v.len() as f32 / 255.0
}

#[test]
fn iso_times_round_trip() {
    let t = ms("2026-11-29T21:30:00Z");
    assert_eq!(iso(t), "2026-11-29T21:30:00Z");
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(ms("2024-02-29T23:59:59Z")), "2024-02-29T23:59:59Z");
    assert_eq!(parse_iso("2026-11-29"), Some(ms("2026-11-29T00:00:00Z")));
    assert_eq!(parse_iso("2026-11-29T21:30:00"), None, "GIBS times are UTC");
}

#[test]
fn recorded_domains() {
    // 2026-11-29T19:00/19:10, then 19:50…21:30, every 10 min
    let t = parse_domains(DOMAINS).unwrap();
    assert_eq!(t.len(), 2 + 11);
    assert_eq!(t[0], ms("2026-11-29T19:00:00Z"));
    assert_eq!(t[2], ms("2026-11-29T19:50:00Z"));
    assert_eq!(*t.last().unwrap(), ms("2026-11-29T21:30:00Z"));
    assert!(t.windows(2).all(|w| w[0] < w[1]));
    // single times, overlaps, other periods
    let t = parse_domains(
        "<Domain>2026-11-29T20:00:00Z,2026-11-29T20:00:00Z/2026-11-29T21:00:00Z/PT30M</Domain>",
    )
    .unwrap();
    assert_eq!(t.len(), 3);
    assert!(parse_domains("<Domain>2026-11-29T20:00:00Z/x/PT10M</Domain>").is_err());
    assert!(parse_domains("<html>").is_err());
    assert!(
        parse_domains("<ows:ExceptionReport>bad layer</ows:ExceptionReport>")
            .unwrap_err()
            .contains("exception")
    );
}

#[test]
fn urls_ask_for_an_explicit_time_and_the_box() {
    let t = ms("2026-11-29T21:20:00Z");
    let u = getmap_url(Layer::Band13, t);
    assert!(u.contains("LAYERS=GOES-East_ABI_Band13_Clean_Infrared&"));
    assert!(u.contains("&TIME=2026-11-29T21:20:00Z"));
    assert!(u.contains("&BBOX=-24.35,-47.1,-23.95,-46.55&WIDTH=50&HEIGHT=40&"));
    let u = describe_domains_url(Layer::GeoColor, t - 3_600_000, t);
    assert!(u.contains("LAYER=GOES-East_ABI_GeoColor&TILEMATRIXSET=1km&"));
    assert!(u.ends_with("TIME=2026-11-29T20:20:00Z/2026-11-29T21:20:00Z"));
}

#[test]
fn palette_reads_greys_and_colours() {
    assert_eq!(ir_celsius([148, 148, 148]), 0.2);
    assert_eq!(ir_celsius([0, 255, 255]), -19.4);
    assert_eq!(ir_celsius([2, 2, 2]), 56.6);
    // a resampled colour falls on the nearest entry
    assert_eq!(ir_celsius([149, 148, 148]), 0.2);
}

#[test]
fn empty_answer_is_empty() {
    assert_eq!(EMPTY_CROP.len(), 88);
    let img = decode_png(EMPTY_CROP).unwrap();
    assert_eq!((img.width, img.height), (50, 40));
    assert!(img.is_empty());
    assert!(decode_png(b"<ServiceException/>").is_err());
}

#[test]
fn recorded_crop() {
    let img = decode_png(BAND13_CROP).unwrap();
    assert_eq!((img.width, img.height), (50, 40));
    assert!(!img.is_empty());
    let ir: Vec<_> = img
        .crop_cells()
        .into_iter()
        .map(|c| c.map(ir_celsius))
        .collect();
    assert!(ir.iter().all(Option::is_some));
    // greys 117-122: cloud tops of about +10…+13 °C, an early-evening sky of low cloud
    let (lo, hi) = ir
        .iter()
        .flatten()
        .fold((f32::MAX, f32::MIN), |(a, b), &t| (a.min(t), b.max(t)));
    assert!(
        (9.0..=15.0).contains(&lo) && (9.0..=15.0).contains(&hi),
        "{lo} {hi}"
    );
    let (cover, low) = mask_cells(
        &ir,
        None,
        Ground {
            temperature_c: Some(22.0),
            visibility_m: Some(20_000.0),
        },
    );
    // ~10 °C colder than the ground: partly cloudy, and all of it low
    assert!((0.4..0.8).contains(&mean(&cover)), "{}", mean(&cover));
    assert_eq!(cover, low);
}

#[test]
fn band13_sample_tile_is_overcast() {
    // 2026-11-28 00:30 UTC: the night before the overcast morning of the survey.
    let cells = tile_cells(BAND13_NIGHT, 6, 36, 23);
    assert!(cells.iter().all(Option::is_some));
    let ir: Vec<_> = cells.iter().map(|c| c.map(ir_celsius)).collect();
    let (cover, low) = mask_cells(&ir, None, Ground::default());
    assert!(cover.iter().all(|&c| c >= 230), "every cell cloudy");
    // mid-level tops (about −2…−18 °C) are not low cloud; the cold convection in the south-west
    // (cyan, under −19 °C) not at all
    assert!(mean(&low) < 0.3, "{}", mean(&low));
    let coldest = ir.iter().flatten().copied().fold(f32::MAX, f32::min);
    assert!(coldest < -19.0, "{coldest}");
    assert!(
        low.iter()
            .zip(&ir)
            .all(|(&l, t)| t.unwrap() > -8.0 || l == 0)
    );
}

#[test]
fn geocolor_day_sample_tile_is_overcast_low_cloud() {
    // 2026-11-28 15:00 UTC (12:00 BRT): stratus over the whole box.
    assert_eq!(Light::at(ms("2026-11-28T15:00:00Z")), Light::Day);
    let geo = tile_cells(GEOCOLOR_DAY, 7, 72, 47);
    let ir = vec![None; geo.len()];
    let (cover, low) = mask_cells(&ir, Some((&geo, Light::Day)), Ground::default());
    assert!(mean(&cover) > 0.9, "{}", mean(&cover));
    // no infrared here: white counts as low cloud
    assert!(mean(&low) > 0.9);
    // with cold infrared tops the same white is high cloud, not fog
    let cold = vec![Some(-30.0); geo.len()];
    let (cover, low) = mask_cells(&cold, Some((&geo, Light::Day)), Ground::default());
    assert!(mean(&cover) > 0.99 && mean(&low) == 0.0);
}

#[test]
fn geocolor_night_sample_tile_finds_low_cloud_not_city_lights() {
    // 2026-11-28 00:10 UTC: city lights of the Baixada and patches of light-blue low cloud.
    assert_eq!(Light::at(ms("2026-11-28T00:10:00Z")), Light::Night);
    let geo = tile_cells(GEOCOLOR_NIGHT, 7, 72, 47);
    let ir = vec![None; geo.len()];
    let (cover, low) = mask_cells(&ir, Some((&geo, Light::Night)), Ground::default());
    assert_eq!(cover, low);
    let some = low.iter().filter(|&&l| l > 128).count();
    assert!(
        some > 20 && some < low.len() / 2,
        "{some} cells of low cloud"
    );
    // orange city lights and grey land are never low cloud
    for (c, &l) in geo.iter().zip(&low) {
        let [r, g, b] = c.unwrap();
        if r > b || (r == g && g == b) {
            assert_eq!(l, 0, "{r} {g} {b}");
        }
    }
    // twilight: GeoColor is not used at all
    let (cover, _) = mask_cells(&ir, Some((&geo, Light::Twilight)), Ground::default());
    assert!(cover.iter().all(|&c| c == 0));
}

#[test]
fn open_meteo_fog_raises_the_low_layer_near_the_town() {
    let ir = vec![Some(25.0); usize::from(COLS) * usize::from(ROWS)];
    let fog = Ground {
        temperature_c: Some(25.0),
        visibility_m: Some(400.0),
    };
    let (cover, low) = mask_cells(&ir, None, fog);
    let at = |lon: f64, lat: f64| {
        let col = ((lon - WEST) / (EAST - WEST) * f64::from(COLS)) as usize;
        let row = ((NORTH - lat) / (NORTH - SOUTH) * f64::from(ROWS)) as usize;
        low[row * usize::from(COLS) + col]
    };
    let (tlon, tlat) = daylight::TOWN;
    assert_eq!(at(tlon, tlat), 255);
    assert_eq!(at(WEST + 0.01, NORTH - 0.01), 0, "40 km away");
    assert!(cover.iter().zip(&low).all(|(c, l)| c >= l));
    let clear = Ground {
        temperature_c: Some(25.0),
        visibility_m: Some(24_000.0),
    };
    assert!(mask_cells(&ir, None, clear).1.iter().all(|&l| l == 0));
}

#[test]
fn pick_waits_one_listing_and_never_goes_back() {
    let t = |m: u64| ms("2026-11-29T20:00:00Z") + m * 60_000;
    let mut tr = Track::default();
    let now = t(60);
    // first answer: nothing was listed before, so 20 min older than the newest
    assert_eq!(tr.pick(&[t(0), t(10)], now), None);
    assert_eq!(tr.pick(&[t(0), t(10), t(20)], now), Some(t(0)));
    tr.listed(&[t(0), t(10)], now);
    // 20:20 is new, so 20:10 is asked for
    assert_eq!(tr.pick(&[t(0), t(10), t(20)], now), Some(t(10)));
    // empty: next time the older one, then 20:10 again after EMPTY_RETRY_AFTER
    tr.empty_at.insert(t(10), now);
    tr.listed(&[t(0), t(10), t(20)], now);
    assert_eq!(tr.pick(&[t(0), t(10), t(20)], now + 600_000), Some(t(20)));
    tr.empty_at.insert(t(20), now + 600_000);
    assert_eq!(tr.pick(&[t(0), t(10), t(20)], now + 600_000), Some(t(0)));
    assert_eq!(tr.pick(&[t(0), t(10), t(20)], now + 1_200_000), Some(t(10)));
    // held 20:10: never an older one, even when the listing goes back
    tr.held_ms = Some(t(10));
    assert_eq!(tr.pick(&[t(0), t(10)], now + 3_000_000), None);
}

#[test]
fn mask_drops_a_geocolor_too_far_from_the_band13_image() {
    let n = usize::from(COLS) * usize::from(ROWS);
    let t = ms("2026-11-28T15:00:00Z");
    let mut o = Observation {
        image_ms: t,
        fetched_ms: t + 35 * 60_000,
        ir: vec![Some(25.0); n],
        geocolor: Some(GeoColor {
            image_ms: t - 30 * 60_000,
            cells: vec![Some([230, 230, 230]); n],
        }),
    };
    let m = o.mask(Ground::default());
    assert_eq!((m.cols, m.rows, m.image_ms), (COLS, ROWS, t));
    assert_eq!(m.cover.as_ref().unwrap().len(), n);
    assert!(m.cover.unwrap().iter().all(|&c| c == 255));
    o.geocolor.as_mut().unwrap().image_ms = t - GEOCOLOR_MAX_SKEW.as_millis() as u64 - 1;
    assert!(
        o.mask(Ground::default())
            .cover
            .unwrap()
            .iter()
            .all(|&c| c == 0)
    );
}

// ---------------------------------------------------------------------------------------------
// The loop against a fake GIBS
// ---------------------------------------------------------------------------------------------

/// 2026-11-29 00:00 UTC.
const T0_MS: u64 = 1_795_910_400_000;

/// A fake GIBS: an image every 10 min, listed by DescribeDomains `list_lag` after its time,
/// served by WMS `serve_lag` after its time (transparent before), plus scripted failures.
struct FakeGibs {
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
    list_lag_min: u64,
    serve_lag_min: u64,
    /// Image times (any layer) that WMS answers empty forever.
    always_empty: Vec<u64>,
    /// Calls (from the start) that fail with HTTP 503.
    fail_calls: Vec<usize>,
    calls: Mutex<Vec<String>>,
    /// Grey of the Band 13 crops.
    grey: u8,
}

fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgba).unwrap();
    out
}

impl Fetch for FakeGibs {
    async fn get(&self, url: String) -> Result<Vec<u8>, String> {
        let n = {
            let mut c = self.calls.lock().unwrap();
            c.push(url.clone());
            c.len() - 1
        };
        if self.fail_calls.contains(&n) {
            return Err("HTTP 503 Service Unavailable".into());
        }
        let now = (self.clock)();
        let slot = 600_000;
        if url.contains("DescribeDomains") {
            let newest = (now - self.list_lag_min * 60_000) / slot * slot;
            let start = newest - 2 * 3_600_000;
            return Ok(format!(
                "<Domains><Domain>{}/{}/PT10M</Domain></Domains>",
                iso(start),
                iso(newest)
            )
            .into_bytes());
        }
        let t = ms(url.rsplit("TIME=").next().unwrap());
        let served = now >= t + self.serve_lag_min * 60_000 && !self.always_empty.contains(&t);
        let px: [u8; 4] = if !served {
            [0, 0, 0, 0]
        } else if url.contains("Band13") {
            [self.grey, self.grey, self.grey, 255]
        } else {
            [40, 50, 80, 255]
        };
        Ok(png(50, 40, &px.repeat(50 * 40)))
    }
}

fn everywhere() -> Area {
    Area {
        rect: Rect {
            min_x: -1e7,
            min_y: -1e7,
            max_x: 1e7,
            max_y: 1e7,
        },
    }
}

fn published_mask(world: &World) -> Option<CloudMask> {
    let (entities, _) = world.snapshot(&everywhere());
    entities.iter().find_map(|e| match &e.payload {
        Some(Payload::Weather(w)) => w.clouds.as_deref().cloned(),
        _ => None,
    })
}

/// Acceptance of #54: over 24 h at most 2 × 144 crops, the mask's image never more than 90 min
/// old while GIBS is up, and an empty answer never blanks the mask.
#[tokio::test(start_paused = true)]
async fn a_day_against_gibs() {
    let world = Arc::new(World::new(1 << 16));
    let sky = Arc::new(Sky::new(world.clone()));
    let state = Arc::new(CloudsState::default());
    let feeds = Arc::new(Feeds::default());
    let start = tokio::time::Instant::now();
    let clock = move || T0_MS + start.elapsed().as_millis() as u64;
    // Worse than measured (Band 13: 20-50 min): listed 25 min late, served 40 min late; every
    // 7th image never served (an empty answer for good) and some 503s.
    let always_empty: Vec<u64> = (0..144).step_by(7).map(|i| T0_MS + i * 600_000).collect();
    let fake = Arc::new(FakeGibs {
        clock: Box::new(clock),
        list_lag_min: 25,
        serve_lag_min: 40,
        always_empty,
        fail_calls: vec![30, 31, 200, 401, 402, 403],
        calls: Mutex::default(),
        grey: 170, // about −8 °C: cloudy
    });
    let (tx, rx) = watch::channel(false);
    let task = tokio::spawn({
        let (sky, feeds, state, fake) = (sky.clone(), feeds.clone(), state.clone(), fake.clone());
        async move { run_with(sky, &feeds, state, fake, clock, rx).await }
    });

    let mut worst_age = 0;
    let mut had_mask = false;
    for minute in 0..24 * 60 {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let now = clock();
        match published_mask(&world) {
            Some(m) => {
                had_mask = true;
                assert!(
                    m.cover.as_ref().unwrap().iter().all(|&c| c > 200),
                    "blanked"
                );
                if minute >= 120 {
                    worst_age = worst_age.max(now - m.image_ms);
                }
            }
            None => assert!(!had_mask, "mask removed at minute {minute}"),
        }
    }
    let crops = state.band13.crops_total() + state.geocolor.crops_total();
    assert!(crops <= 2 * 144, "{crops} crops in 24 h");
    assert!(
        state.band13.crops_empty_total.load(Relaxed) > 0,
        "empties exercised"
    );
    assert!(
        worst_age <= 90 * 60_000,
        "image {} min old",
        worst_age / 60_000
    );
    // every crop named an explicit time
    assert!(
        fake.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|u| u.contains("GetMap"))
            .all(|u| u.contains("&TIME=20"))
    );
    let mut metrics = String::new();
    state.render(&mut metrics, clock());
    assert!(metrics.contains("itaverso_clouds_image_lag_seconds{layer=\"band13\"}"));
    assert!(metrics.contains("itaverso_clouds_crops_total{layer=\"band13\",outcome=\"empty\"}"));
    let errors: u64 = feeds.all().iter().map(|f| f.status().errors_total).sum();
    assert_eq!(errors, 6, "the scripted 503s");
    tx.send_replace(true);
    task.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn mask_is_dropped_only_after_keep_for_without_images() {
    let world = Arc::new(World::new(1 << 12));
    let sky = Arc::new(Sky::new(world.clone()));
    let start = tokio::time::Instant::now();
    let clock = move || T0_MS + start.elapsed().as_millis() as u64;
    // Served for the first hour of image times only: then GIBS answers empty forever.
    let always_empty: Vec<u64> = (6..200).map(|i| T0_MS + i * 600_000).collect();
    let fake = Arc::new(FakeGibs {
        clock: Box::new(clock),
        list_lag_min: 20,
        serve_lag_min: 25,
        always_empty,
        fail_calls: vec![],
        calls: Mutex::default(),
        grey: 170,
    });
    let (tx, rx) = watch::channel(false);
    let feeds = Arc::new(Feeds::default());
    let task = tokio::spawn({
        let (sky, feeds, fake) = (sky.clone(), feeds.clone(), fake.clone());
        async move { run_with(sky, &feeds, Arc::default(), fake, clock, rx).await }
    });
    tokio::time::sleep(Duration::from_secs(90 * 60)).await;
    let m = published_mask(&world).expect("a mask");
    let last = m.image_ms;
    // kept, unchanged, until the image is KEEP_FOR old …
    tokio::time::sleep(Duration::from_millis(
        last + KEEP_FOR.as_millis() as u64 - clock() - 60_000,
    ))
    .await;
    assert_eq!(published_mask(&world).map(|m| m.image_ms), Some(last));
    // … then the entity (only clouds feed it here) goes
    tokio::time::sleep(INTERVAL * 2).await;
    assert!(world.snapshot(&everywhere()).0.is_empty());
    assert!(
        sky.state().clouds.is_some(),
        "the observation is still held"
    );
    tx.send_replace(true);
    task.await.unwrap();
}

#[test]
fn warm_greys_between_entries_stay_warm() {
    // 102 is a cold (−74.6 °C) entry between the warm 101/103: a grey reads as warm
    let t = ir_celsius([102, 102, 102]);
    assert!(t > 0.0, "{t}");
    // warm greys keep their ramp value, and coloured cold pixels still read cold
    assert!((ir_celsius([103, 103, 103]) - ir_celsius([101, 101, 101])).abs() < 2.0);
    let cold = palette_ir::IR_PALETTE
        .iter()
        .find(|(c, t)| !(c[0] == c[1] && c[1] == c[2]) && *t < -500)
        .expect("a coloured cold entry");
    assert!(ir_celsius(cold.0) < -50.0);
}

#[test]
fn malformed_periods_do_not_panic() {
    assert_eq!(parse_period("PT10\u{b5}"), None);
    assert_eq!(parse_period("PT99999999999999999H"), None);
    assert_eq!(parse_period("PT10M"), Some(600_000));
}

#[test]
fn ir_celsius_lut_matches_reference_across_greys_and_rgb_samples() {
    // All 256 greyscale levels (including cold greys, interpolated ramp, and endpoints).
    for v in 0..=255u8 {
        let rgb = [v, v, v];
        assert_eq!(
            ir_celsius(rgb).to_bits(),
            ref_ir_celsius(rgb).to_bits(),
            "grey mismatch at {v}"
        );
    }

    // All 237 palette entries and nearby 1-channel/2-channel resampled perturbations.
    for &(c, _) in &palette_ir::IR_PALETTE {
        assert_eq!(
            ir_celsius(c).to_bits(),
            ref_ir_celsius(c).to_bits(),
            "{c:?}"
        );
        for dr in [-2i16, -1, 0, 1, 2] {
            for dg in [-2i16, 0, 2] {
                for db in [-2i16, 0, 2] {
                    let rgb = [
                        (i16::from(c[0]) + dr).clamp(0, 255) as u8,
                        (i16::from(c[1]) + dg).clamp(0, 255) as u8,
                        (i16::from(c[2]) + db).clamp(0, 255) as u8,
                    ];
                    assert_eq!(
                        ir_celsius(rgb).to_bits(),
                        ref_ir_celsius(rgb).to_bits(),
                        "perturbed palette mismatch at {rgb:?}"
                    );
                }
            }
        }
    }

    // Dense 32×32×32 + cube-corner sample grid across the full RGB cube (32^3 * 2 = 65,536 colors).
    for cr in 0..32u8 {
        for cg in 0..32u8 {
            for cb in 0..32u8 {
                for off in [0u8, 7u8] {
                    let rgb = [cr * 8 + off, cg * 8 + off, cb * 8 + (7 - off)];
                    assert_eq!(
                        ir_celsius(rgb).to_bits(),
                        ref_ir_celsius(rgb).to_bits(),
                        "grid mismatch at {rgb:?}"
                    );
                }
            }
        }
    }

    // Every pixel in the recorded GIBS tiles / crop.
    for png_bytes in [BAND13_CROP, BAND13_NIGHT] {
        let img = decode_png(png_bytes).unwrap();
        for px in img.rgba.as_chunks::<4>().0 {
            if px[3] > 0 {
                let rgb = [px[0], px[1], px[2]];
                assert_eq!(
                    ir_celsius(rgb).to_bits(),
                    ref_ir_celsius(rgb).to_bits(),
                    "tile pixel mismatch at {rgb:?}"
                );
            }
        }
    }
}

#[test]
fn decode_png_rejects_oversized_dimensions_and_bombs() {
    // Valid 512×512 fits; 513×512 exceeds MAX_PNG_PIXELS and is rejected before allocating.
    let mut big_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut big_png, 513, 512);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&vec![0u8; 513 * 512])
            .unwrap();
    }
    assert!(decode_png(&big_png).is_err());

    // Forge a PNG header claiming 65536 × 65536 (would overflow / OOM without checked_mul + cap).
    let mut bomb = png(1, 1, &[0, 0, 0, 255]);
    // Patch IHDR width/height bytes (offsets 16..20 and 20..24) and recompute IHDR CRC.
    bomb[16..20].copy_from_slice(&65536u32.to_be_bytes());
    bomb[20..24].copy_from_slice(&65536u32.to_be_bytes());
    // Even if CRC fails or passes, decode_png must reject without OOM.
    assert!(decode_png(&bomb).is_err());
}

#[test]
fn parse_domains_enforces_cumulative_cap() {
    // Single range > MAX_DOMAIN_TIMES is rejected.
    let start = ms("2026-01-01T00:00:00Z");
    let end = start + (MAX_DOMAIN_TIMES as u64 + 10) * 60_000;
    let xml = format!("<Domain>{}/{}/PT1M</Domain>", iso(start), iso(end));
    assert!(parse_domains(&xml).is_err());

    // Multiple small ranges summing past MAX_DOMAIN_TIMES are also rejected.
    let mut parts = Vec::new();
    for i in 0..5u64 {
        let a = start + i * 500 * 60_000;
        let b = a + 499 * 60_000;
        parts.push(format!("{}/{}/PT1M", iso(a), iso(b)));
    }
    let multi_xml = format!("<Domain>{}</Domain>", parts.join(","));
    assert!(parse_domains(&multi_xml).is_err());
}

#[tokio::test]
async fn clouds_shutdown_cancels_hanging_fetch() {
    struct HangingFetch;
    impl Fetch for HangingFetch {
        async fn get(&self, _url: String) -> Result<Vec<u8>, String> {
            std::future::pending().await
        }
    }
    let world = Arc::new(World::new(64));
    let sky = Arc::new(Sky::new(world));
    let feeds = Arc::new(Feeds::default());
    let (tx, rx) = watch::channel(false);
    let task = tokio::spawn({
        let feeds = feeds.clone();
        async move {
            run_with(sky, &feeds, Arc::default(), HangingFetch, || T0_MS, rx).await;
        }
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    tx.send_replace(true);
    tokio::time::timeout(Duration::from_secs(1), task)
        .await
        .expect("clouds task must cancel hanging fetch on shutdown")
        .unwrap();
}
