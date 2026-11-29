//! How the viewer draws a live aircraft (#58): its sprite group from the ICAO type designator,
//! a compressed display altitude, and the size, blur and opacity of its shadow.
//!
//! **Display altitude.** The map's own projection lifts a point `altitude_m / 0.25 × sin 45°`
//! canvas px up the screen (2.83 px/m at the deepest level), so an airliner at 10,000 ft would sit
//! about 8,600 canvas px (some 2,200 CSS px at the home zoom) above its shadow: never in the same
//! view. Planes are therefore lifted by a fixed number of **CSS px on screen**, whatever the
//! zoom, growing with the logarithm of the altitude and capped at [`LIFT_MAX_CSS`]:
//!
//! `lift = LIFT_MAX_CSS × ln(1 + alt / ALT_REF_M) / ln(1 + ALT_TOP_M / ALT_REF_M)`
//!
//! A helicopter at 150 m is lifted about 13 px, a trainer at 450 m about 30, a turboprop at
//! 3,000 m about 78 and an airliner at 11,000 m about 117 (the cap is reached at 12,000 m).
//! So the shadow always marks the ground point and the plane is always a short, readable step
//! above it, low traffic clearly lower than cruising jets.

/// Most a plane is lifted above its shadow, CSS px on screen.
pub const LIFT_MAX_CSS: f32 = 120.0;
/// Altitude where the display curve turns from roughly linear to logarithmic, m.
pub const ALT_REF_M: f32 = 300.0;
/// Altitude that gets the full [`LIFT_MAX_CSS`], m (about FL390).
pub const ALT_TOP_M: f32 = 12_000.0;
/// 3,000 ft: below it sprites are drawn larger (and, from the curve, lower).
pub const LOW_M: f32 = 914.4;
/// Scale of a sprite at and below [`LOW_M`] / 2; it eases back to 1 at 2 × [`LOW_M`].
pub const LOW_SCALE: f32 = 1.35;

/// The sprite groups, in atlas order (`planes.png` cell `i` is `ALL[i]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Narrow-body and regional jets, business jets.
    NarrowBody,
    /// Twin-aisle jets.
    WideBody,
    /// Turboprops (twin and single).
    Turboprop,
    /// Piston light aircraft, gliders, ultralights.
    Light,
    Helicopter,
    /// No or an unknown type designator.
    Unknown,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::NarrowBody,
        Group::WideBody,
        Group::Turboprop,
        Group::Light,
        Group::Helicopter,
        Group::Unknown,
    ];

    /// The cell in the plane atlas.
    pub fn cell(self) -> usize {
        self as usize
    }

    /// The key the shell's panel uses for the group's label (`places.js`).
    pub fn key(self) -> &'static str {
        match self {
            Group::NarrowBody => "narrow",
            Group::WideBody => "wide",
            Group::Turboprop => "turboprop",
            Group::Light => "light",
            Group::Helicopter => "heli",
            Group::Unknown => "unknown",
        }
    }

    /// Relative sprite length (the narrow-body is 1): a wide-body is drawn bigger, a light
    /// aircraft smaller, so the type reads at a glance.
    pub fn size(self) -> f32 {
        match self {
            Group::NarrowBody => 1.0,
            Group::WideBody => 1.25,
            Group::Turboprop => 0.85,
            Group::Light => 0.75,
            Group::Helicopter => 0.8,
            Group::Unknown => 0.8,
        }
    }
}

/// ICAO Doc 8643 designators, by group. Sorted only for reading; matching is exact.
const TABLE: &[(Group, &[&str])] = &[
    (
        Group::NarrowBody,
        &[
            // Airbus
            "A318", "A319", "A320", "A321", "A19N", "A20N", "A21N", "BCS1", "BCS3",
            // Boeing
            "B712", "B717", "B732", "B733", "B734", "B735", "B736", "B737", "B738", "B739", "B37M",
            "B38M", "B39M", "B3XM", "B752", "B753", // Embraer and other regional jets
            "E135", "E145", "E170", "E175", "E190", "E195", "E290", "E295", "E390", "CRJ1", "CRJ2",
            "CRJ7", "CRJ9", "CRJX", "F70", "F100", "MD82", "MD83", "MD88", "SU95",
            // business jets
            "C25A", "C25B", "C25C", "C510", "C525", "C550", "C560", "C56X", "C680", "C68A", "C700",
            "C750", "E50P", "E55P", "E545", "E550", "LJ35", "LJ45", "LJ60", "LJ75", "CL30", "CL35",
            "CL60", "GL5T", "GL7T", "GLEX", "GLF4", "GLF5", "GLF6", "G280", "F2TH", "F900", "FA7X",
            "FA8X", "H25B", "PC24", "HDJT", "SF50",
            // military jet transports (checked before the Cessna C1xx–C4xx fallback)
            "C390",
        ],
    ),
    (
        Group::WideBody,
        &[
            "A306", "A30B", "A310", "A332", "A333", "A337", "A338", "A339", "A342", "A343", "A345",
            "A346", "A359", "A35K", "A388", "B742", "B744", "B748", "B762", "B763", "B764", "B772",
            "B773", "B77L", "B77W", "B778", "B779", "B788", "B789", "B78X", "MD11", "DC10", "IL96",
            "IL76", "C17", "C135", "C141", "C5M",
        ],
    ),
    (
        Group::Turboprop,
        &[
            "AT43", "AT45", "AT46", "AT72", "AT73", "AT75", "AT76", "DH8A", "DH8B", "DH8C", "DH8D",
            "E110", "E120", "E121", "SF34", "JS31", "JS32", "JS41", "D228", "D328", "L410", "B190",
            "BE20", "BE30", "BE9L", "BE9T", "BE10", "BE99", "C208", "C212", "C295", "CN35", "C130",
            "C30J", "PC6T", "PC12", "TBM7", "TBM8", "TBM9", "P46T", "PAY1", "PAY2", "PAY3", "M28",
            "AN26", "AN28", "DHC6", "MU2", "T6", "PC7", "PC9", "E314", "E312", "A400", "C160",
        ],
    ),
    (
        Group::Light,
        &[
            "C150", "C152", "C162", "C170", "C172", "C175", "C177", "C180", "C182", "C185", "C195",
            "C205", "C206", "C207", "C210", "C303", "C310", "C337", "C340", "C402", "C414", "C421",
            "P28A", "P28B", "P28R", "P28T", "P32R", "P32T", "PA11", "PA12", "PA18", "PA22", "PA23",
            "PA24", "PA25", "PA27", "PA30", "PA31", "PA32", "PA34", "PA44", "PA46", "PA60", "SR20",
            "SR22", "S22T", "BE33", "BE35", "BE36", "BE55", "BE58", "BE76", "M20P", "M20T", "DA20",
            "DA40", "DA42", "DA62", "AA5", "RV7", "RV10", "IPAN", "E201", "E202", "E720", "E721",
            "E810", "E820", "NEIV", "PAUL", "ULAC", "GLID", "BALL", "GYRO", "J3", "CH60", "TOBA",
            "TB20",
        ],
    ),
    (
        Group::Helicopter,
        &[
            "R22", "R44", "R66", "AS50", "AS55", "AS65", "AS32", "AS3B", "EC20", "EC25", "EC30",
            "EC35", "EC45", "EC55", "EC75", "H160", "H175", "B06", "B06T", "B407", "B412", "B429",
            "B505", "S76", "S92", "S61", "A109", "A119", "A129", "A139", "A149", "A169", "A189",
            "AW09", "BK17", "H500", "H269", "UH1", "H60", "EH10", "MI8", "MI17", "SW4",
        ],
    ),
];

/// The sprite group for an ICAO type designator (`A20N`, `AT76`, …), case and surrounding
/// spaces ignored. Designators not in the table fall back to a few family prefixes (Cessna
/// singles and twins `C1xx`–`C4xx`, Pipers `PAxx` / `P28x`), else [`Group::Unknown`].
pub fn group_of(designator: Option<&str>) -> Group {
    let Some(raw) = designator else {
        return Group::Unknown;
    };
    let d = raw.trim().to_ascii_uppercase();
    if d.is_empty() {
        return Group::Unknown;
    }
    for (g, list) in TABLE {
        if list.contains(&d.as_str()) {
            return *g;
        }
    }
    let b = d.as_bytes();
    let digits =
        |r: std::ops::Range<usize>| b.get(r).is_some_and(|s| s.iter().all(u8::is_ascii_digit));
    if b.len() == 4 && b[0] == b'C' && matches!(b[1], b'1'..=b'4') && digits(1..4) {
        return Group::Light;
    }
    if b.len() == 4 && (d.starts_with("PA") && digits(2..4) || d.starts_with("P28")) {
        return Group::Light;
    }
    Group::Unknown
}

/// 0 at the ground, 1 at [`ALT_TOP_M`] and above, logarithmic in between (the display curve).
pub fn altitude_frac(altitude_m: f32) -> f32 {
    if !altitude_m.is_finite() || altitude_m <= 0.0 {
        return 0.0;
    }
    ((1.0 + altitude_m / ALT_REF_M).ln() / (1.0 + ALT_TOP_M / ALT_REF_M).ln()).min(1.0)
}

/// How far a plane is drawn above its shadow, CSS px on screen (see the module docs).
pub fn lift_css(altitude_m: f32) -> f32 {
    LIFT_MAX_CSS * altitude_frac(altitude_m)
}

/// Sprite size multiplier: [`LOW_SCALE`] for aircraft below 3,000 ft, easing to 1 by 6,000 ft.
pub fn sprite_scale(altitude_m: f32) -> f32 {
    let a = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    };
    let t = ((a - LOW_M * 0.5) / (LOW_M * 1.5)).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    LOW_SCALE + (1.0 - LOW_SCALE) * s
}

/// How the shadow of an aircraft at some altitude is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Size relative to the plane sprite (the blur spreads it a little as it climbs).
    pub scale: f32,
    /// Blur radius as a fraction of the sprite's size.
    pub blur: f32,
    /// Peak opacity.
    pub opacity: f32,
}

/// Shadow size, blur and opacity by altitude: crisp, dark and the plane's size on the ground;
/// softer, wider and fainter as it climbs (the sun's disc blurs a high shadow), still clearly
/// visible at cruise.
pub fn shadow(altitude_m: f32) -> Shadow {
    let f = altitude_frac(altitude_m);
    Shadow {
        scale: 0.95 + 0.2 * f,
        blur: 0.02 + 0.1 * f,
        opacity: 0.7 - 0.25 * f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_designators_map_to_their_sprite_group() {
        let cases = [
            // the examples in #58
            ("A20N", Group::NarrowBody),
            ("A320", Group::NarrowBody),
            ("B738", Group::NarrowBody),
            ("E195", Group::NarrowBody),
            ("AT76", Group::Turboprop),
            // what flies over Itanhaém (#21) and the demo feed
            ("A321", Group::NarrowBody),
            ("B38M", Group::NarrowBody),
            ("E295", Group::NarrowBody),
            ("E55P", Group::NarrowBody),
            ("B77W", Group::WideBody),
            ("B789", Group::WideBody),
            ("A359", Group::WideBody),
            ("A332", Group::WideBody),
            ("AT72", Group::Turboprop),
            ("C208", Group::Turboprop),
            ("PC12", Group::Turboprop),
            ("BE20", Group::Turboprop),
            ("C152", Group::Light),
            ("C172", Group::Light),
            ("P28A", Group::Light),
            ("SR22", Group::Light),
            ("IPAN", Group::Light),
            ("R44", Group::Helicopter),
            ("AS50", Group::Helicopter),
            ("EC35", Group::Helicopter),
            ("A139", Group::Helicopter),
            ("B06", Group::Helicopter),
            // prefix fallbacks
            ("C188", Group::Light),
            ("PA28", Group::Light),
            ("P28U", Group::Light),
        ];
        for (d, g) in cases {
            assert_eq!(group_of(Some(d)), g, "{d}");
        }
    }

    #[test]
    fn unknown_or_messy_designators() {
        assert_eq!(group_of(None), Group::Unknown);
        assert_eq!(group_of(Some("")), Group::Unknown);
        assert_eq!(group_of(Some("   ")), Group::Unknown);
        assert_eq!(group_of(Some("ZZZZ")), Group::Unknown);
        assert_eq!(group_of(Some("C5")), Group::Unknown);
        assert_eq!(group_of(Some("CXYZ")), Group::Unknown);
        assert_eq!(
            group_of(Some("C750")),
            Group::NarrowBody,
            "a jet (Citation X), from the table"
        );
        // case and spaces from the feed don't matter
        assert_eq!(group_of(Some(" a20n ")), Group::NarrowBody);
        assert_eq!(group_of(Some("at76")), Group::Turboprop);
    }

    #[test]
    fn each_designator_is_in_one_group_only() {
        let mut seen = std::collections::HashMap::new();
        for (g, list) in TABLE {
            for d in *list {
                assert_eq!(d.trim(), *d);
                assert_eq!(d.to_ascii_uppercase(), *d);
                if let Some(other) = seen.insert(*d, *g) {
                    panic!("{d} is in {other:?} and {g:?}");
                }
            }
        }
        for (i, g) in Group::ALL.iter().enumerate() {
            assert_eq!(g.cell(), i);
        }
    }

    #[test]
    fn display_altitude_keeps_plane_and_shadow_close() {
        assert_eq!(lift_css(0.0), 0.0);
        assert_eq!(lift_css(-30.0), 0.0);
        assert_eq!(lift_css(f32::NAN), 0.0);
        assert!((lift_css(ALT_TOP_M) - LIFT_MAX_CSS).abs() < 1e-3);
        assert_eq!(lift_css(20_000.0), LIFT_MAX_CSS);
        // rising, and low traffic is clearly lower than cruising jets
        let mut prev = 0.0;
        for a in (0..13_000).step_by(250) {
            let l = lift_css(a as f32);
            assert!(l >= prev);
            prev = l;
        }
        assert!(
            (10.0..20.0).contains(&lift_css(150.0)),
            "{}",
            lift_css(150.0)
        );
        assert!(
            (25.0..35.0).contains(&lift_css(450.0)),
            "{}",
            lift_css(450.0)
        );
        assert!(lift_css(11_000.0) > 110.0);
        assert!(lift_css(LOW_M) < 0.5 * lift_css(11_000.0));
    }

    #[test]
    fn low_aircraft_are_bigger() {
        assert_eq!(sprite_scale(0.0), LOW_SCALE);
        assert_eq!(sprite_scale(300.0), LOW_SCALE);
        assert!(sprite_scale(LOW_M) > 1.1);
        assert_eq!(sprite_scale(2.0 * LOW_M), 1.0);
        assert_eq!(sprite_scale(11_000.0), 1.0);
        assert_eq!(sprite_scale(f32::NAN), LOW_SCALE);
    }

    #[test]
    fn shadow_softens_and_fades_with_altitude() {
        let ground = shadow(0.0);
        let cruise = shadow(11_000.0);
        assert!(cruise.blur > 4.0 * ground.blur);
        assert!(cruise.scale > ground.scale);
        assert!(cruise.opacity < ground.opacity);
        // still visible at cruise
        assert!(cruise.opacity >= 0.4);
        let mut prev = shadow(0.0);
        for a in (100..13_000).step_by(100) {
            let s = shadow(a as f32);
            assert!(s.blur >= prev.blur && s.scale >= prev.scale && s.opacity <= prev.opacity);
            prev = s;
        }
    }

    #[test]
    fn military_and_mislabelled_types_are_not_light_aircraft() {
        assert_eq!(group_of(Some("C390")), Group::NarrowBody);
        assert_eq!(group_of(Some("C135")), Group::WideBody);
        assert_eq!(group_of(Some("C141")), Group::WideBody);
        assert_eq!(group_of(Some("C160")), Group::Turboprop);
        assert_eq!(group_of(Some("A400")), Group::Turboprop);
        assert_eq!(group_of(Some("SF50")), Group::NarrowBody);
        // the Cessna fallback still covers unlisted piston types
        assert_eq!(group_of(Some("C188")), Group::Light);
    }
}
