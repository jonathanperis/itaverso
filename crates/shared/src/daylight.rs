//! Day, golden hour, dusk and night as a colour grade for the map (#59).
//!
//! The viewer multiplies the drawn map by [`tint`] of the sun's elevation over the Igreja Matriz
//! ([`TOWN`], [`crate::sun::position`]): white (no change) by day, warm at golden hour, blue at
//! dusk, a dark blue at night, and a smooth blend between them. The values are linear-RGB
//! multipliers, because the viewer blends in linear space on an sRGB target. They are kept mild
//! on purpose: even at night the map stays readable, it is only dimmed and cooled.
//!
//! [`parse_time`] reads the viewer's `?time=` override, so any moment can be previewed.

use crate::sun::days_from_civil;

/// The Igreja Matriz, (longitude, latitude) in degrees: where the viewer's sun is computed. The
/// server's `is_day` (#53) uses the same point.
pub const TOWN: (f64, f64) = (-46.789, -24.183);

/// Brasília time, UTC−3 (no daylight saving since 2019): the offset of a `?time=` without one.
pub const BRT_OFFSET_S: i64 = -3 * 3_600;

/// Linear-RGB multiplier at a key sun elevation (degrees).
struct Key {
    elevation_deg: f64,
    tint: [f32; 3],
}

/// The grade, from high sun down to night. Between two keys the tint follows a smoothstep, so it
/// has no kinks; above the first key and below the last it is constant.
const KEYS: [Key; 5] = [
    // day: the map as drawn
    Key {
        elevation_deg: 10.0,
        tint: [1.0, 1.0, 1.0],
    },
    // golden hour: blues held back, the drawing turns warm
    Key {
        elevation_deg: 4.0,
        tint: [1.0, 0.87, 0.67],
    },
    // the sun on the horizon: the warmest, a touch darker
    Key {
        elevation_deg: -0.5,
        tint: [0.95, 0.76, 0.6],
    },
    // dusk (civil twilight): blue
    Key {
        elevation_deg: -5.0,
        tint: [0.56, 0.6, 0.86],
    },
    // night, from about the end of nautical twilight: dark blue, still readable
    Key {
        elevation_deg: -9.0,
        tint: [0.3, 0.36, 0.62],
    },
];

/// The map's colour multiplier (linear RGB, each in 0..=1) for a sun at `elevation_deg`. Pure and
/// smooth; `[1, 1, 1]` means the map is shown as drawn.
pub fn tint(elevation_deg: f64) -> [f32; 3] {
    if elevation_deg.is_nan() {
        return KEYS[0].tint;
    }
    if elevation_deg >= KEYS[0].elevation_deg {
        return KEYS[0].tint;
    }
    for w in KEYS.windows(2) {
        let (hi, lo) = (&w[0], &w[1]);
        if elevation_deg >= lo.elevation_deg {
            let t = (hi.elevation_deg - elevation_deg) / (hi.elevation_deg - lo.elevation_deg);
            let s = (t * t * (3.0 - 2.0 * t)) as f32;
            return std::array::from_fn(|i| hi.tint[i] + (lo.tint[i] - hi.tint[i]) * s);
        }
    }
    KEYS[KEYS.len() - 1].tint
}

/// Whether a tint leaves the map unchanged (the viewer then skips the pass).
pub fn is_neutral(t: [f32; 3]) -> bool {
    t.iter().all(|&c| c >= 0.999)
}

/// Unix seconds (UTC) for a `?time=` value: `YYYY-MM-DDTHH:MM[:SS][Z|±HH:MM|±HHMM]`, with a space
/// allowed for the `T`. Without an offset the time is Itanhaém's (UTC−3). A `+` that the URL
/// turned into a space, and `%20` / `%2B` / `%3A`, are read back. `None` if it does not parse.
pub fn parse_time(s: &str) -> Option<f64> {
    let owned: std::borrow::Cow<'_, str> = if s.as_bytes().contains(&b'%') {
        std::borrow::Cow::Owned(
            s.replace("%20", " ")
                .replace("%2B", "+")
                .replace("%2b", "+")
                .replace("%3A", ":")
                .replace("%3a", ":"),
        )
    } else {
        std::borrow::Cow::Borrowed(s)
    };
    let s = owned.trim_start();
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = s.get(r)?;
        t.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| t.parse().ok())?
    };
    if b.len() < 16
        || b[4] != b'-'
        || b[7] != b'-'
        || !matches!(b[10], b'T' | b't' | b' ')
        || b[13] != b':'
    {
        return None;
    }
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, minute) = (num(11..13)?, num(14..16)?);
    let mut i = 16;
    let mut second = 0;
    if b.get(i) == Some(&b':') {
        second = num(17..19)?;
        i = 19;
    }
    let rest = &s[i..];
    let offset_s = match rest.as_bytes() {
        [] => BRT_OFFSET_S,
        [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-' | b' '), ..] => {
            let r = rest.get(1..)?;
            let (h, m) = match r.len() {
                5 if r.as_bytes()[2] == b':' => (r.get(0..2)?, r.get(3..5)?),
                4 => (r.get(0..2)?, r.get(2..4)?),
                2 => (r, "00"),
                _ => return None,
            };
            if !(h.bytes().chain(m.bytes())).all(|c| c.is_ascii_digit()) {
                return None;
            }
            let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
            if h > 14 || m > 59 {
                return None;
            }
            let o = h * 3_600 + m * 60;
            if *sign == b'-' { -o } else { o }
        }
        _ => return None,
    };
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in_month).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(i32::try_from(year).ok()?, month as u32, day as u32);
    let local = days * 86_400 + hour * 3_600 + minute * 60 + second;
    Some((local - offset_s) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sun::{position, sun_times};

    /// Unix seconds of a BRT wall-clock time.
    fn brt(y: i32, mo: u32, d: u32, h: i64, mi: i64) -> f64 {
        (days_from_civil(y, mo, d) * 86_400 + h * 3_600 + mi * 60 - BRT_OFFSET_S) as f64
    }

    /// Elevation and azimuth from NOAA's Solar Calculator (gml.noaa.gov/grad/solcalc, its
    /// `main.js` `calcAzEl` run for the Matriz, time zone −3, fetched 2026-11-29).
    #[test]
    fn elevation_matches_the_noaa_calculator_within_half_a_degree() {
        let cases = [
            ((2026, 3, 20, 9, 0), 37.108, 70.219),
            ((2026, 6, 21, 15, 30), 21.902, 310.539),
            ((2026, 9, 22, 7, 15), 17.025, 81.861),
            ((2026, 11, 27, 17, 45), 10.748, 251.365),
            ((2026, 12, 24, 19, 30), -7.666, 239.992),
        ];
        for ((y, mo, d, h, mi), el, az) in cases {
            let p = position(brt(y, mo, d, h, mi), TOWN.0, TOWN.1);
            assert!(
                (p.elevation_deg - el).abs() < 0.5 && (p.azimuth_deg - az).abs() < 0.5,
                "{y}-{mo}-{d} {h}:{mi}: {p:?}, NOAA {el} / {az}"
            );
        }
    }

    /// NOAA's calculator for 27 Nov 2026: sunrise 05:10.7, sunset 18:39.1 BRT.
    #[test]
    fn sunrise_and_sunset_match_the_noaa_calculator_within_2_min() {
        let t = sun_times(2026, 11, 27, TOWN.0, TOWN.1).unwrap();
        let min = |s: f64| (s - brt(2026, 11, 27, 0, 0)) / 60.0;
        assert!(
            (min(t.sunrise_s) - 310.72).abs() < 2.0,
            "{}",
            min(t.sunrise_s)
        );
        assert!(
            (min(t.sunset_s) - 1119.11).abs() < 2.0,
            "{}",
            min(t.sunset_s)
        );
    }

    #[test]
    fn day_is_neutral_and_night_is_dark_blue() {
        assert!(is_neutral(tint(60.0)));
        assert!(is_neutral(tint(10.0)));
        assert!(!is_neutral(tint(9.0)));
        let night = tint(-30.0);
        assert_eq!(night, tint(-9.0));
        assert!(
            night[2] > night[0] && night.iter().all(|&c| (0.3..0.8).contains(&c)),
            "{night:?}"
        );
        assert_eq!(tint(f64::NAN), [1.0; 3]);
    }

    #[test]
    fn golden_hour_is_warm_and_dusk_is_blue() {
        for el in [5.0, 2.0, 0.0] {
            let [r, g, b] = tint(el);
            assert!(r > g && g > b, "{el}: {r} {g} {b}");
        }
        let [r, _, b] = tint(-5.0);
        assert!(b > r, "dusk {r} {b}");
    }

    /// No visible jump: around sunset the sun drops about 0.25° a minute here, and the viewer
    /// refreshes the grade every 20 s, so a tenth of a degree must move each channel by under 1.5%.
    #[test]
    fn the_grade_is_smooth() {
        let mut prev = tint(20.0);
        let mut e = 20.0;
        while e > -20.0 {
            e -= 0.1;
            let t = tint(e);
            for i in 0..3 {
                assert!((t[i] - prev[i]).abs() < 0.015, "{e}: {prev:?} -> {t:?}");
                assert!((0.0..=1.0).contains(&t[i]));
            }
            prev = t;
        }
    }

    #[test]
    fn a_whole_day_goes_day_golden_dusk_night() {
        // 27 Nov 2026 in Itanhaém: noon is neutral, 18:15 golden, 18:55 dusk, 21:00 night
        let at = |h, mi| tint(position(brt(2026, 11, 27, h, mi), TOWN.0, TOWN.1).elevation_deg);
        assert!(is_neutral(at(12, 0)));
        let [r, g, b] = at(18, 15);
        assert!(r > g && g > b, "{r} {g} {b}");
        let [r, _, b] = at(18, 55);
        assert!(b > r, "{r} {b}");
        assert_eq!(at(21, 0), tint(-90.0));
    }

    #[test]
    fn parses_the_time_override() {
        let want = brt(2026, 12, 24, 19, 30);
        for s in [
            "2026-12-24T19:30-03:00",
            "2026-12-24T19:30",
            "2026-12-24 19:30",
            "2026-12-24T19:30:00-0300",
            "2026-12-24T22:30Z",
            "2026-12-24T22:30:00+00:00",
            "2026-12-24T23:30 01:00",
            "2026-12-24T23:30%2B01:00",
            "2026-12-24T19%3A30-03",
        ] {
            assert_eq!(parse_time(s), Some(want), "{s}");
        }
        assert_eq!(parse_time("2026-12-24T19:30:15-03:00"), Some(want + 15.0));
        assert_eq!(parse_time("1970-01-01T00:00Z"), Some(0.0));
        assert!(parse_time("2028-02-29T12:00Z").is_some());
        for bad in [
            "",
            "now",
            "2026-12-24",
            "2026-13-01T00:00",
            "2027-02-29T12:00",
            "2026-12-24T24:00",
            "2026-12-24T19:60",
            "2026-12-24T19:30-3",
            "2026-12-24T19:30+15:00",
            "2026-12-24T19:30junk",
            "2026-12-+4T19:30",
        ] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
    }

    #[test]
    fn parse_time_reads_a_percent_encoded_space() {
        // a space typed in the address bar arrives as %20 in location.search
        assert_eq!(
            parse_time("2026-12-24%2019:30"),
            parse_time("2026-12-24T19:30")
        );
        assert!(parse_time("2026-12-24%2019:30").is_some());
    }
}
