//! Sun position, sunrise and sunset from the NOAA solar-position formula (#53, used by the viewer's
//! day/night for #59).
//!
//! This is the algorithm of NOAA's Solar Calculator spreadsheet (after Meeus, *Astronomical
//! Algorithms*): good to about a minute for sunrise and sunset and a small fraction of a degree
//! for the position between ±72° latitude, which is far more than a stylised map needs. No time
//! library: times are Unix seconds (UTC), dates are proleptic Gregorian.
//!
//! Angles are degrees. Longitude is positive east, latitude positive north, so Itanhaém is
//! about (−46.789, −24.183).

/// Zenith angle of the sun's centre at sunrise and sunset: 90° plus 34′ of refraction and 16′ for
/// the solar radius (the NOAA and Open-Meteo convention).
pub const SUNRISE_ZENITH_DEG: f64 = 90.833;

/// The true (unrefracted) elevation of the sun's centre at sunrise and sunset,
/// `90 − SUNRISE_ZENITH_DEG`.
pub const HORIZON_ELEVATION_DEG: f64 = 90.0 - SUNRISE_ZENITH_DEG;

const SECONDS_PER_DAY: f64 = 86_400.0;

/// Where the sun is in the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunPosition {
    /// Angle above the horizon, corrected for atmospheric refraction (negative below it).
    pub elevation_deg: f64,
    /// Compass direction, degrees clockwise from true north.
    pub azimuth_deg: f64,
}

/// One day's sun events, Unix seconds (UTC).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunTimes {
    pub sunrise_s: f64,
    pub solar_noon_s: f64,
    pub sunset_s: f64,
}

/// Days from 1970-01-01 to the given Gregorian date (negative before it). Howard Hinnant's
/// `days_from_civil`.
pub const fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The parts of the solar ephemeris both the position and the day's events need.
struct Ephemeris {
    /// Declination, radians.
    decl: f64,
    /// Equation of time, minutes (apparent minus mean solar time).
    eqtime_min: f64,
}

fn ephemeris(unix_s: f64) -> Ephemeris {
    let jd = unix_s / SECONDS_PER_DAY + 2_440_587.5;
    // Julian centuries since J2000.0.
    let t = (jd - 2_451_545.0) / 36_525.0;
    let l0 = (280.466_46 + t * (36_000.769_83 + t * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.529_11 + t * (35_999.050_29 - 0.000_153_7 * t);
    let e = 0.016_708_634 - t * (0.000_042_037 + 0.000_000_126_7 * t);
    let mr = m.to_radians();
    let center = mr.sin() * (1.914_602 - t * (0.004_817 + 0.000_014 * t))
        + (2.0 * mr).sin() * (0.019_993 - 0.000_101 * t)
        + (3.0 * mr).sin() * 0.000_289;
    let true_long = l0 + center;
    let omega = (125.04 - 1_934.136 * t).to_radians();
    let apparent_long = (true_long - 0.005_69 - 0.004_78 * omega.sin()).to_radians();
    let eps0 =
        23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.000_59 - t * 0.001_813))) / 60.0) / 60.0;
    let eps = (eps0 + 0.002_56 * omega.cos()).to_radians();
    let decl = (eps.sin() * apparent_long.sin()).asin();
    let y = (eps / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eqtime = y * (2.0 * l0r).sin() - 2.0 * e * mr.sin()
        + 4.0 * e * y * mr.sin() * (2.0 * l0r).cos()
        - 0.5 * y * y * (4.0 * l0r).sin()
        - 1.25 * e * e * (2.0 * mr).sin();
    Ephemeris {
        decl,
        eqtime_min: 4.0 * eqtime.to_degrees(),
    }
}

/// The sun's position seen from (`lon_deg`, `lat_deg`) at `unix_s`.
pub fn position(unix_s: f64, lon_deg: f64, lat_deg: f64) -> SunPosition {
    let (elevation, azimuth_deg) = true_position(unix_s, lon_deg, lat_deg);
    SunPosition {
        elevation_deg: elevation + refraction_deg(elevation),
        azimuth_deg,
    }
}

/// Geometric (unrefracted) elevation and azimuth, degrees.
fn true_position(unix_s: f64, lon_deg: f64, lat_deg: f64) -> (f64, f64) {
    let eph = ephemeris(unix_s);
    let minutes_utc = unix_s.rem_euclid(SECONDS_PER_DAY) / 60.0;
    let true_solar_min = (minutes_utc + eph.eqtime_min + 4.0 * lon_deg).rem_euclid(1_440.0);
    let hour_angle = (true_solar_min / 4.0 - 180.0).to_radians();
    let lat = lat_deg.to_radians();
    let cos_zenith = (lat.sin() * eph.decl.sin() + lat.cos() * eph.decl.cos() * hour_angle.cos())
        .clamp(-1.0, 1.0);
    // Azimuth measured from south towards west, then turned to from north, clockwise.
    let from_south = hour_angle
        .sin()
        .atan2(hour_angle.cos() * lat.sin() - eph.decl.tan() * lat.cos());
    (
        90.0 - cos_zenith.acos().to_degrees(),
        (from_south.to_degrees() + 180.0).rem_euclid(360.0),
    )
}

/// NOAA's approximation of atmospheric refraction for a true elevation, degrees.
fn refraction_deg(elevation: f64) -> f64 {
    let arcsec = if elevation > 85.0 {
        0.0
    } else if elevation > 5.0 {
        let te = elevation.to_radians().tan();
        58.1 / te - 0.07 / te.powi(3) + 0.000_086 / te.powi(5)
    } else if elevation > -0.575 {
        1_735.0
            + elevation * (-518.2 + elevation * (103.4 + elevation * (-12.79 + elevation * 0.711)))
    } else {
        -20.772 / elevation.to_radians().tan()
    };
    arcsec / 3_600.0
}

/// Whether it is day: the sun's true zenith angle is below [`SUNRISE_ZENITH_DEG`], so the
/// instants where this flips are exactly [`sun_times`]' sunrise and sunset (the same test as
/// Open-Meteo's `is_day`).
pub fn is_day(unix_s: f64, lon_deg: f64, lat_deg: f64) -> bool {
    true_position(unix_s, lon_deg, lat_deg).0 > HORIZON_ELEVATION_DEG
}

/// Sunrise, solar noon and sunset of the given date at (`lon_deg`, `lat_deg`): the solar day whose
/// noon falls nearest 12:00 local mean time of that date. `None` in polar day or night.
pub fn sun_times(year: i32, month: u32, day: u32, lon_deg: f64, lat_deg: f64) -> Option<SunTimes> {
    let midnight_s = days_from_civil(year, month, day) as f64 * SECONDS_PER_DAY;
    // Each event is solved twice: first with the ephemeris at mean noon, then at the event's own
    // time, which brings it within a few seconds of the exact solution.
    let mut noon = midnight_s + (720.0 - 4.0 * lon_deg) * 60.0;
    for _ in 0..2 {
        noon = midnight_s + (720.0 - 4.0 * lon_deg - ephemeris(noon).eqtime_min) * 60.0;
    }
    let event = |sign: f64| -> Option<f64> {
        let mut t = noon;
        for _ in 0..3 {
            let eph = ephemeris(t);
            let ha = hour_angle_at_horizon_deg(lat_deg, eph.decl)?;
            t = midnight_s + (720.0 - 4.0 * (lon_deg - sign * ha) - eph.eqtime_min) * 60.0;
        }
        Some(t)
    };
    Some(SunTimes {
        sunrise_s: event(-1.0)?,
        solar_noon_s: noon,
        sunset_s: event(1.0)?,
    })
}

/// The hour angle (degrees, positive) at which the sun's centre reaches [`SUNRISE_ZENITH_DEG`].
fn hour_angle_at_horizon_deg(lat_deg: f64, decl: f64) -> Option<f64> {
    let lat = lat_deg.to_radians();
    let c =
        SUNRISE_ZENITH_DEG.to_radians().cos() / (lat.cos() * decl.cos()) - lat.tan() * decl.tan();
    (-1.0..=1.0).contains(&c).then(|| c.acos().to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Itanhaém centre (the Open-Meteo forecast point of #53).
    const LON: f64 = -46.789;
    const LAT: f64 = -24.183;
    /// Brasília time, UTC−3 (no daylight saving since 2019).
    const BRT_S: f64 = -3.0 * 3_600.0;

    fn hhmm_brt(unix_s: f64) -> f64 {
        ((unix_s + BRT_S).rem_euclid(SECONDS_PER_DAY)) / 60.0
    }

    #[test]
    fn civil_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 11, 27), 20_784);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
    }

    /// Open-Meteo's `daily=sunrise,sunset` for Itanhaém (archive API, `timezone=America/Sao_Paulo`,
    /// fetched 2026-11-29), in BRT minutes after midnight. Open-Meteo prints whole minutes.
    #[test]
    fn sunrise_and_sunset_match_open_meteo_within_2_min() {
        let cases = [
            ((2026, 3, 20), (6 * 60 + 10, 18 * 60 + 17)),
            ((2026, 6, 21), (6 * 60 + 49, 17 * 60 + 28)),
            ((2026, 9, 22), (5 * 60 + 56, 18 * 60 + 3)),
            ((2026, 11, 27), (5 * 60 + 10, 18 * 60 + 39)),
        ];
        for ((y, m, d), (rise, set)) in cases {
            let t = sun_times(y, m, d, LON, LAT).unwrap();
            let (r, s) = (hhmm_brt(t.sunrise_s), hhmm_brt(t.sunset_s));
            // Open-Meteo's HH:MM is a truncation or a rounding: compare with the middle of that minute.
            let (er, es) = (f64::from(rise) + 0.5, f64::from(set) + 0.5);
            assert!(
                (r - er).abs() <= 2.0 && (s - es).abs() <= 2.0,
                "{y}-{m}-{d}: got {r:.1} / {s:.1} min, Open-Meteo {rise} / {set}"
            );
            // And the events are on the requested local day.
            assert_eq!(
                ((t.sunrise_s + BRT_S) / SECONDS_PER_DAY).floor() as i64,
                days_from_civil(y, m, d)
            );
        }
    }

    #[test]
    fn noon_is_north_and_high_in_summer() {
        let t = sun_times(2026, 12, 21, LON, LAT).unwrap();
        let p = position(t.solar_noon_s, LON, LAT);
        // Near the December solstice the sun at noon is almost overhead at the tropic (−23.44°),
        // just north of Itanhaém.
        assert!(p.elevation_deg > 89.0, "{p:?}");
        let winter = sun_times(2026, 6, 21, LON, LAT).unwrap();
        let p = position(winter.solar_noon_s, LON, LAT);
        assert!((p.elevation_deg - 42.6).abs() < 0.3, "{p:?}");
        assert!(p.azimuth_deg < 1.0 || p.azimuth_deg > 359.0, "{p:?}");
        // Solar noon in Itanhaém is about 12:09 BRT in June: 46.8° W is 7 min west of the UTC−3
        // meridian, and the equation of time adds about 2 min.
        let n = hhmm_brt(winter.solar_noon_s);
        assert!((n - (12.0 * 60.0 + 9.0)).abs() < 3.0, "{n}");
    }

    #[test]
    fn rises_in_the_east_and_sets_in_the_west() {
        let t = sun_times(2026, 3, 20, LON, LAT).unwrap();
        let rise = position(t.sunrise_s, LON, LAT);
        let set = position(t.sunset_s, LON, LAT);
        assert!((rise.azimuth_deg - 90.0).abs() < 2.0, "{rise:?}");
        assert!((set.azimuth_deg - 270.0).abs() < 2.0, "{set:?}");
        // At the event the true centre is 0.833° down; refraction lifts it about 0.4°.
        for p in [rise, set] {
            assert!((-0.6..-0.3).contains(&p.elevation_deg), "{p:?}");
        }
    }

    /// Open-Meteo's hourly `is_day` for 27 Nov 2026 (archive API, UTC hours 00–23).
    #[test]
    fn is_day_matches_open_meteo_hourly() {
        const OPEN_METEO: [u8; 24] = [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0,
        ];
        let day = days_from_civil(2026, 11, 27) as f64 * SECONDS_PER_DAY;
        for (h, &want) in OPEN_METEO.iter().enumerate() {
            let t = day + h as f64 * 3_600.0;
            assert_eq!(is_day(t, LON, LAT), want == 1, "{h:02}:00 UTC");
        }
    }

    #[test]
    fn is_day_flips_at_sunrise_and_sunset() {
        let t = sun_times(2026, 11, 27, LON, LAT).unwrap();
        assert!(!is_day(t.sunrise_s - 60.0, LON, LAT));
        assert!(is_day(t.sunrise_s + 60.0, LON, LAT));
        assert!(is_day(t.sunset_s - 60.0, LON, LAT));
        assert!(!is_day(t.sunset_s + 60.0, LON, LAT));
    }

    #[test]
    fn polar_night_has_no_sunrise() {
        assert!(sun_times(2026, 6, 21, 15.0, 78.0).is_none());
        assert!(sun_times(2026, 6, 21, 15.0, -78.0).is_none());
    }
}
