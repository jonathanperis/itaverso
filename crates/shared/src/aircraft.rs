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

/// ICAO Doc 8643 designators, strictly sorted by ASCII bytes for zero-alloc binary search.
const SORTED_TABLE: &[(&[u8], Group)] = &[
    (b"A109", Group::Helicopter),
    (b"A119", Group::Helicopter),
    (b"A129", Group::Helicopter),
    (b"A139", Group::Helicopter),
    (b"A149", Group::Helicopter),
    (b"A169", Group::Helicopter),
    (b"A189", Group::Helicopter),
    (b"A19N", Group::NarrowBody),
    (b"A20N", Group::NarrowBody),
    (b"A21N", Group::NarrowBody),
    (b"A306", Group::WideBody),
    (b"A30B", Group::WideBody),
    (b"A310", Group::WideBody),
    (b"A318", Group::NarrowBody),
    (b"A319", Group::NarrowBody),
    (b"A320", Group::NarrowBody),
    (b"A321", Group::NarrowBody),
    (b"A332", Group::WideBody),
    (b"A333", Group::WideBody),
    (b"A337", Group::WideBody),
    (b"A338", Group::WideBody),
    (b"A339", Group::WideBody),
    (b"A342", Group::WideBody),
    (b"A343", Group::WideBody),
    (b"A345", Group::WideBody),
    (b"A346", Group::WideBody),
    (b"A359", Group::WideBody),
    (b"A35K", Group::WideBody),
    (b"A388", Group::WideBody),
    (b"A400", Group::Turboprop),
    (b"AA5", Group::Light),
    (b"AN26", Group::Turboprop),
    (b"AN28", Group::Turboprop),
    (b"AS32", Group::Helicopter),
    (b"AS3B", Group::Helicopter),
    (b"AS50", Group::Helicopter),
    (b"AS55", Group::Helicopter),
    (b"AS65", Group::Helicopter),
    (b"AT43", Group::Turboprop),
    (b"AT45", Group::Turboprop),
    (b"AT46", Group::Turboprop),
    (b"AT72", Group::Turboprop),
    (b"AT73", Group::Turboprop),
    (b"AT75", Group::Turboprop),
    (b"AT76", Group::Turboprop),
    (b"AW09", Group::Helicopter),
    (b"B06", Group::Helicopter),
    (b"B06T", Group::Helicopter),
    (b"B190", Group::Turboprop),
    (b"B37M", Group::NarrowBody),
    (b"B38M", Group::NarrowBody),
    (b"B39M", Group::NarrowBody),
    (b"B3XM", Group::NarrowBody),
    (b"B407", Group::Helicopter),
    (b"B412", Group::Helicopter),
    (b"B429", Group::Helicopter),
    (b"B505", Group::Helicopter),
    (b"B712", Group::NarrowBody),
    (b"B717", Group::NarrowBody),
    (b"B732", Group::NarrowBody),
    (b"B733", Group::NarrowBody),
    (b"B734", Group::NarrowBody),
    (b"B735", Group::NarrowBody),
    (b"B736", Group::NarrowBody),
    (b"B737", Group::NarrowBody),
    (b"B738", Group::NarrowBody),
    (b"B739", Group::NarrowBody),
    (b"B742", Group::WideBody),
    (b"B744", Group::WideBody),
    (b"B748", Group::WideBody),
    (b"B752", Group::NarrowBody),
    (b"B753", Group::NarrowBody),
    (b"B762", Group::WideBody),
    (b"B763", Group::WideBody),
    (b"B764", Group::WideBody),
    (b"B772", Group::WideBody),
    (b"B773", Group::WideBody),
    (b"B778", Group::WideBody),
    (b"B779", Group::WideBody),
    (b"B77L", Group::WideBody),
    (b"B77W", Group::WideBody),
    (b"B788", Group::WideBody),
    (b"B789", Group::WideBody),
    (b"B78X", Group::WideBody),
    (b"BALL", Group::Light),
    (b"BCS1", Group::NarrowBody),
    (b"BCS3", Group::NarrowBody),
    (b"BE10", Group::Turboprop),
    (b"BE20", Group::Turboprop),
    (b"BE30", Group::Turboprop),
    (b"BE33", Group::Light),
    (b"BE35", Group::Light),
    (b"BE36", Group::Light),
    (b"BE55", Group::Light),
    (b"BE58", Group::Light),
    (b"BE76", Group::Light),
    (b"BE99", Group::Turboprop),
    (b"BE9L", Group::Turboprop),
    (b"BE9T", Group::Turboprop),
    (b"BK17", Group::Helicopter),
    (b"C130", Group::Turboprop),
    (b"C135", Group::WideBody),
    (b"C141", Group::WideBody),
    (b"C150", Group::Light),
    (b"C152", Group::Light),
    (b"C160", Group::Turboprop),
    (b"C162", Group::Light),
    (b"C17", Group::WideBody),
    (b"C170", Group::Light),
    (b"C172", Group::Light),
    (b"C175", Group::Light),
    (b"C177", Group::Light),
    (b"C180", Group::Light),
    (b"C182", Group::Light),
    (b"C185", Group::Light),
    (b"C195", Group::Light),
    (b"C205", Group::Light),
    (b"C206", Group::Light),
    (b"C207", Group::Light),
    (b"C208", Group::Turboprop),
    (b"C210", Group::Light),
    (b"C212", Group::Turboprop),
    (b"C25A", Group::NarrowBody),
    (b"C25B", Group::NarrowBody),
    (b"C25C", Group::NarrowBody),
    (b"C295", Group::Turboprop),
    (b"C303", Group::Light),
    (b"C30J", Group::Turboprop),
    (b"C310", Group::Light),
    (b"C337", Group::Light),
    (b"C340", Group::Light),
    (b"C390", Group::NarrowBody),
    (b"C402", Group::Light),
    (b"C414", Group::Light),
    (b"C421", Group::Light),
    (b"C510", Group::NarrowBody),
    (b"C525", Group::NarrowBody),
    (b"C550", Group::NarrowBody),
    (b"C560", Group::NarrowBody),
    (b"C56X", Group::NarrowBody),
    (b"C5M", Group::WideBody),
    (b"C680", Group::NarrowBody),
    (b"C68A", Group::NarrowBody),
    (b"C700", Group::NarrowBody),
    (b"C750", Group::NarrowBody),
    (b"CH60", Group::Light),
    (b"CL30", Group::NarrowBody),
    (b"CL35", Group::NarrowBody),
    (b"CL60", Group::NarrowBody),
    (b"CN35", Group::Turboprop),
    (b"CRJ1", Group::NarrowBody),
    (b"CRJ2", Group::NarrowBody),
    (b"CRJ7", Group::NarrowBody),
    (b"CRJ9", Group::NarrowBody),
    (b"CRJX", Group::NarrowBody),
    (b"D228", Group::Turboprop),
    (b"D328", Group::Turboprop),
    (b"DA20", Group::Light),
    (b"DA40", Group::Light),
    (b"DA42", Group::Light),
    (b"DA62", Group::Light),
    (b"DC10", Group::WideBody),
    (b"DH8A", Group::Turboprop),
    (b"DH8B", Group::Turboprop),
    (b"DH8C", Group::Turboprop),
    (b"DH8D", Group::Turboprop),
    (b"DHC6", Group::Turboprop),
    (b"E110", Group::Turboprop),
    (b"E120", Group::Turboprop),
    (b"E121", Group::Turboprop),
    (b"E135", Group::NarrowBody),
    (b"E145", Group::NarrowBody),
    (b"E170", Group::NarrowBody),
    (b"E175", Group::NarrowBody),
    (b"E190", Group::NarrowBody),
    (b"E195", Group::NarrowBody),
    (b"E201", Group::Light),
    (b"E202", Group::Light),
    (b"E290", Group::NarrowBody),
    (b"E295", Group::NarrowBody),
    (b"E312", Group::Turboprop),
    (b"E314", Group::Turboprop),
    (b"E390", Group::NarrowBody),
    (b"E50P", Group::NarrowBody),
    (b"E545", Group::NarrowBody),
    (b"E550", Group::NarrowBody),
    (b"E55P", Group::NarrowBody),
    (b"E720", Group::Light),
    (b"E721", Group::Light),
    (b"E810", Group::Light),
    (b"E820", Group::Light),
    (b"EC20", Group::Helicopter),
    (b"EC25", Group::Helicopter),
    (b"EC30", Group::Helicopter),
    (b"EC35", Group::Helicopter),
    (b"EC45", Group::Helicopter),
    (b"EC55", Group::Helicopter),
    (b"EC75", Group::Helicopter),
    (b"EH10", Group::Helicopter),
    (b"F100", Group::NarrowBody),
    (b"F2TH", Group::NarrowBody),
    (b"F70", Group::NarrowBody),
    (b"F900", Group::NarrowBody),
    (b"FA7X", Group::NarrowBody),
    (b"FA8X", Group::NarrowBody),
    (b"G280", Group::NarrowBody),
    (b"GL5T", Group::NarrowBody),
    (b"GL7T", Group::NarrowBody),
    (b"GLEX", Group::NarrowBody),
    (b"GLF4", Group::NarrowBody),
    (b"GLF5", Group::NarrowBody),
    (b"GLF6", Group::NarrowBody),
    (b"GLID", Group::Light),
    (b"GYRO", Group::Light),
    (b"H160", Group::Helicopter),
    (b"H175", Group::Helicopter),
    (b"H25B", Group::NarrowBody),
    (b"H269", Group::Helicopter),
    (b"H500", Group::Helicopter),
    (b"H60", Group::Helicopter),
    (b"HDJT", Group::NarrowBody),
    (b"IL76", Group::WideBody),
    (b"IL96", Group::WideBody),
    (b"IPAN", Group::Light),
    (b"J3", Group::Light),
    (b"JS31", Group::Turboprop),
    (b"JS32", Group::Turboprop),
    (b"JS41", Group::Turboprop),
    (b"L410", Group::Turboprop),
    (b"LJ35", Group::NarrowBody),
    (b"LJ45", Group::NarrowBody),
    (b"LJ60", Group::NarrowBody),
    (b"LJ75", Group::NarrowBody),
    (b"M20P", Group::Light),
    (b"M20T", Group::Light),
    (b"M28", Group::Turboprop),
    (b"MD11", Group::WideBody),
    (b"MD82", Group::NarrowBody),
    (b"MD83", Group::NarrowBody),
    (b"MD88", Group::NarrowBody),
    (b"MI17", Group::Helicopter),
    (b"MI8", Group::Helicopter),
    (b"MU2", Group::Turboprop),
    (b"NEIV", Group::Light),
    (b"P28A", Group::Light),
    (b"P28B", Group::Light),
    (b"P28R", Group::Light),
    (b"P28T", Group::Light),
    (b"P32R", Group::Light),
    (b"P32T", Group::Light),
    (b"P46T", Group::Turboprop),
    (b"PA11", Group::Light),
    (b"PA12", Group::Light),
    (b"PA18", Group::Light),
    (b"PA22", Group::Light),
    (b"PA23", Group::Light),
    (b"PA24", Group::Light),
    (b"PA25", Group::Light),
    (b"PA27", Group::Light),
    (b"PA30", Group::Light),
    (b"PA31", Group::Light),
    (b"PA32", Group::Light),
    (b"PA34", Group::Light),
    (b"PA44", Group::Light),
    (b"PA46", Group::Light),
    (b"PA60", Group::Light),
    (b"PAUL", Group::Light),
    (b"PAY1", Group::Turboprop),
    (b"PAY2", Group::Turboprop),
    (b"PAY3", Group::Turboprop),
    (b"PC12", Group::Turboprop),
    (b"PC24", Group::NarrowBody),
    (b"PC6T", Group::Turboprop),
    (b"PC7", Group::Turboprop),
    (b"PC9", Group::Turboprop),
    (b"R22", Group::Helicopter),
    (b"R44", Group::Helicopter),
    (b"R66", Group::Helicopter),
    (b"RV10", Group::Light),
    (b"RV7", Group::Light),
    (b"S22T", Group::Light),
    (b"S61", Group::Helicopter),
    (b"S76", Group::Helicopter),
    (b"S92", Group::Helicopter),
    (b"SF34", Group::Turboprop),
    (b"SF50", Group::NarrowBody),
    (b"SR20", Group::Light),
    (b"SR22", Group::Light),
    (b"SU95", Group::NarrowBody),
    (b"SW4", Group::Helicopter),
    (b"T6", Group::Turboprop),
    (b"TB20", Group::Light),
    (b"TBM7", Group::Turboprop),
    (b"TBM8", Group::Turboprop),
    (b"TBM9", Group::Turboprop),
    (b"TOBA", Group::Light),
    (b"UH1", Group::Helicopter),
    (b"ULAC", Group::Light),
];

/// The sprite group for an ICAO type designator (`A20N`, `AT76`, …), case and surrounding
/// spaces ignored. Designators not in the table fall back to a few family prefixes (Cessna
/// singles and twins `C1xx`–`C4xx`, Pipers `PAxx` / `P28x`), else [`Group::Unknown`].
pub fn group_of(designator: Option<&str>) -> Group {
    let Some(raw) = designator else {
        return Group::Unknown;
    };
    let bytes = raw.trim().as_bytes();
    if bytes.is_empty() || bytes.len() > 4 {
        return Group::Unknown;
    }
    let mut buf = [0u8; 4];
    for (dst, &src) in buf.iter_mut().zip(bytes) {
        *dst = src.to_ascii_uppercase();
    }
    let key = &buf[..bytes.len()];
    if let Ok(idx) = SORTED_TABLE.binary_search_by_key(&key, |&(k, _)| k) {
        return SORTED_TABLE[idx].1;
    }
    if key.len() == 4 {
        if key[0] == b'C'
            && matches!(key[1], b'1'..=b'4')
            && key[1..4].iter().all(u8::is_ascii_digit)
        {
            return Group::Light;
        }
        if (key[0] == b'P' && key[1] == b'A' && key[2].is_ascii_digit() && key[3].is_ascii_digit())
            || (key[0] == b'P' && key[1] == b'2' && key[2] == b'8')
        {
            return Group::Light;
        }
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
        assert_eq!(SORTED_TABLE.len(), 298);
        assert!(
            SORTED_TABLE.windows(2).all(|w| w[0].0 < w[1].0),
            "SORTED_TABLE must be strictly sorted with no duplicates"
        );
        for &(k, g) in SORTED_TABLE {
            assert!(!k.is_empty() && k.len() <= 4);
            let s = std::str::from_utf8(k).unwrap();
            assert_eq!(s.trim(), s);
            assert_eq!(s.to_ascii_uppercase(), s);
            assert_eq!(group_of(Some(s)), g, "{s}");
            assert_eq!(
                group_of(Some(&format!("  {}  ", s.to_ascii_lowercase()))),
                g,
                "lowercase+spaces {s}"
            );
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
