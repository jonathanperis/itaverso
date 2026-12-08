//! Seasonal, holiday, weekend and Centro Sant'Ana crowd multipliers (#65).
//!
//! Server simulations (#64 cars) and the viewer (#67 beach life) share [`crowd_factor`] and
//! [`crowd_factor_at`] so every client sees the same seasonal surge, and [`crate::daylight::parse_time`]
//! (`?time=`) previews any calendar date.
//!
//! All timestamps are Unix seconds (UTC), resolved to Itanhaém local calendar dates in Brasília
//! time (UTC−3, [`crate::daylight::BRT_OFFSET_S`], no daylight saving since 2019). Factors are
//! relative dimensionless simulation multipliers normalized to `1.0` on an ordinary off-season
//! weekday — never census or population estimates. See `docs/seasonality.md` for official holiday
//! sources and the full calendar table.

use crate::daylight::BRT_OFFSET_S;
use crate::grid::{self, Cell, LonLat};
use crate::sun::days_from_civil;

const SECONDS_PER_DAY: i64 = 86_400;
// Clamp finite Unix timestamps to civil years 0000..=9999 so integer arithmetic never overflows.
const MIN_UNIX_S: f64 = -62_135_596_800.0;
const MAX_UNIX_S: f64 = 253_402_300_799.0;

/// Ordinary off-season weekday (Mon–Fri outside summer, July holidays, and holidays).
pub const FACTOR_WEEKDAY: f32 = 1.0;
/// Ordinary off-season weekend (Sat–Sun).
pub const FACTOR_WEEKEND: f32 = 1.35;
/// Summer weekday, July school-holiday weekday, or single-day holiday outside a long weekend.
pub const FACTOR_HIGH: f32 = 1.75;
/// Summer / July school-holiday weekend, or any day of a national/state *feriado prolongado*.
pub const FACTOR_LONG_WEEKEND: f32 = 2.0;
/// Festa de Sant'Ana (26 July) in Centro, around the Igreja Matriz de Sant'Ana.
pub const FACTOR_SANT_ANA: f32 = 2.2;
/// Peak surge: Réveillon (31 Dec – 1 Jan) and Carnaval (Saturday through Tuesday).
pub const FACTOR_PEAK: f32 = 2.6;

/// Start month/day of the coastal summer high season (15 December through Ash Wednesday).
pub const SUMMER_START_MONTH: u8 = 12;
pub const SUMMER_START_DAY: u8 = 15;
/// Month of the winter school break (*férias escolares de julho*).
pub const JULY_HOLIDAYS_MONTH: u8 = 7;

/// Relative seasonal demand tier returned by [`season_tier`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeasonTier {
    /// Ordinary off-season weekday (`1.0`).
    Weekday,
    /// Ordinary off-season weekend (`1.35`).
    Weekend,
    /// Summer weekday, July school-holiday weekday, or isolated single-day holiday (`1.75`).
    High,
    /// Summer/July weekend or national/São Paulo state *feriado prolongado* (`2.0`).
    LongWeekend,
    /// Festa de Sant'Ana on 26 July inside Centro (`2.2`).
    SantAnaCentro,
    /// Réveillon (31 Dec – 1 Jan) or Carnaval (`2.6`).
    Peak,
}

impl SeasonTier {
    /// Numeric multiplier for this tier.
    pub const fn factor(self) -> f32 {
        match self {
            Self::Weekday => FACTOR_WEEKDAY,
            Self::Weekend => FACTOR_WEEKEND,
            Self::High => FACTOR_HIGH,
            Self::LongWeekend => FACTOR_LONG_WEEKEND,
            Self::SantAnaCentro => FACTOR_SANT_ANA,
            Self::Peak => FACTOR_PEAK,
        }
    }
}

/// Day of the week (ISO order, Monday = 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weekday {
    Mon = 0,
    Tue = 1,
    Wed = 2,
    Thu = 3,
    Fri = 4,
    Sat = 5,
    Sun = 6,
}

impl Weekday {
    /// Whether this weekday is Saturday or Sunday.
    pub const fn is_weekend(self) -> bool {
        matches!(self, Self::Sat | Self::Sun)
    }
}

/// A proleptic Gregorian calendar date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    /// Constructs a calendar date without validating month/day bounds.
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Constructs a validated calendar date, returning `None` if month/day is invalid.
    pub const fn validated(year: i32, month: u8, day: u8) -> Option<Self> {
        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
            2 => 28,
            _ => return None,
        };
        if day >= 1 && day <= max_day {
            Some(Self { year, month, day })
        } else {
            None
        }
    }

    /// Days from 1970-01-01 to this date (negative before 1970).
    pub const fn days_since_epoch(self) -> i64 {
        days_from_civil(self.year, self.month as u32, self.day as u32)
    }

    /// Converts days since 1970-01-01 back to a civil Gregorian date (H. Hinnant's `civil_from_days`).
    pub const fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u8,
            day,
        }
    }

    /// Local Itanhaém calendar date (BRT, UTC−3) for Unix seconds (UTC).
    ///
    /// Returns `None` if `unix_s` is non-finite or outside years `0000..=9999`.
    pub fn from_unix_s(unix_s: f64) -> Option<Self> {
        if !unix_s.is_finite() || !(MIN_UNIX_S..=MAX_UNIX_S).contains(&unix_s) {
            return None;
        }
        let local_s = unix_s.floor() as i64 + BRT_OFFSET_S;
        Some(Self::from_days(local_s.div_euclid(SECONDS_PER_DAY)))
    }

    /// Returns the date `delta` days after (or before, if negative) `self`.
    pub const fn add_days(self, delta: i64) -> Self {
        Self::from_days(self.days_since_epoch() + delta)
    }

    /// Day of the week for this date (1970-01-01 was a Thursday).
    pub const fn weekday(self) -> Weekday {
        match (self.days_since_epoch() + 3).rem_euclid(7) {
            0 => Weekday::Mon,
            1 => Weekday::Tue,
            2 => Weekday::Wed,
            3 => Weekday::Thu,
            4 => Weekday::Fri,
            5 => Weekday::Sat,
            _ => Weekday::Sun,
        }
    }

    /// Whether this date falls on Saturday or Sunday.
    pub const fn is_weekend(self) -> bool {
        self.weekday().is_weekend()
    }
}

/// Classification of a fixed annual entry in [`FIXED_DATES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedDateKind {
    /// National statutory holiday (triggers *feriado prolongado* on Mon/Tue/Thu/Fri).
    NationalHoliday,
    /// São Paulo state holiday (triggers *feriado prolongado* on Mon/Tue/Thu/Fri).
    StateHoliday,
    /// Itanhaém municipal holiday (local elevated demand, no statewide bridge day).
    MunicipalHoliday,
    /// Réveillon peak window (31 Dec and 1 Jan).
    Reveillon,
    /// Festa de Sant'Ana (26 July), elevated in Centro only.
    SantAnaCentro,
}

/// An entry in the fixed annual calendar table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedDate {
    pub month: u8,
    pub day: u8,
    pub kind: FixedDateKind,
    pub label: &'static str,
}

/// Official fixed annual dates for Itanhaém (Brazil + São Paulo state + municipal + Sant'Ana).
///
/// Legal sources are documented in `docs/seasonality.md`. Note that 1 January appears once as
/// [`FixedDateKind::Reveillon`] (peak surge) and also counts as a national holiday for
/// *feriado prolongado* bridge detection.
pub const FIXED_DATES: &[FixedDate] = &[
    FixedDate {
        month: 1,
        day: 1,
        kind: FixedDateKind::Reveillon,
        label: "Confraternização Universal / Réveillon",
    },
    FixedDate {
        month: 4,
        day: 21,
        kind: FixedDateKind::NationalHoliday,
        label: "Tiradentes",
    },
    FixedDate {
        month: 4,
        day: 22,
        kind: FixedDateKind::MunicipalHoliday,
        label: "Aniversário de Itanhaém",
    },
    FixedDate {
        month: 5,
        day: 1,
        kind: FixedDateKind::NationalHoliday,
        label: "Dia Mundial do Trabalho",
    },
    FixedDate {
        month: 6,
        day: 9,
        kind: FixedDateKind::MunicipalHoliday,
        label: "Dia de São José de Anchieta",
    },
    FixedDate {
        month: 7,
        day: 9,
        kind: FixedDateKind::StateHoliday,
        label: "Revolução Constitucionalista de 1932 (SP)",
    },
    FixedDate {
        month: 7,
        day: 26,
        kind: FixedDateKind::SantAnaCentro,
        label: "Festa de Sant'Ana (Centro)",
    },
    FixedDate {
        month: 9,
        day: 7,
        kind: FixedDateKind::NationalHoliday,
        label: "Independência do Brasil",
    },
    FixedDate {
        month: 10,
        day: 12,
        kind: FixedDateKind::NationalHoliday,
        label: "Nossa Senhora Aparecida",
    },
    FixedDate {
        month: 11,
        day: 2,
        kind: FixedDateKind::NationalHoliday,
        label: "Finados",
    },
    FixedDate {
        month: 11,
        day: 15,
        kind: FixedDateKind::NationalHoliday,
        label: "Proclamação da República",
    },
    FixedDate {
        month: 11,
        day: 20,
        kind: FixedDateKind::NationalHoliday,
        label: "Dia Nacional de Zumbi e da Consciência Negra",
    },
    FixedDate {
        month: 12,
        day: 8,
        kind: FixedDateKind::MunicipalHoliday,
        label: "Nossa Senhora da Conceição (Padroeira)",
    },
    FixedDate {
        month: 12,
        day: 25,
        kind: FixedDateKind::NationalHoliday,
        label: "Natal",
    },
    FixedDate {
        month: 12,
        day: 31,
        kind: FixedDateKind::Reveillon,
        label: "Véspera de Ano Novo / Réveillon",
    },
];

/// Generation cells belonging to Centro (`pipeline/cells.json`, `area: "centro"`), sorted by `(i, j)`.
///
/// Includes seed cell `(0, 0)` (Igreja Matriz de Sant'Ana), Convento de N.S. da Conceição,
/// Praça Narciso de Andrade, and the east bank of the Rio Itanhaém.
pub const CENTRO_CELLS: &[(i32, i32)] = &[
    (-4, 0),
    (-3, -1),
    (-3, 0),
    (-2, -2),
    (-2, -1),
    (-2, 0),
    (-2, 1),
    (-1, -2),
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (-1, 2),
    (0, -2),
    (0, -1),
    (0, 0),
    (0, 1),
    (0, 2),
    (1, -2),
    (1, -1),
    (1, 0),
    (1, 1),
    (1, 2),
    (2, -2),
    (2, -1),
    (2, 0),
    (2, 1),
    (2, 2),
    (3, -2),
    (3, -1),
    (3, 0),
    (3, 1),
    (3, 2),
    (4, -2),
    (4, -1),
    (4, 0),
    (4, 1),
    (4, 2),
];

/// Gregorian Easter Sunday via the Meeus/Jones/Butcher algorithm (valid for `year >= 1583`).
pub const fn easter_sunday(year: i32) -> Date {
    let a = year.rem_euclid(19);
    let b = year.div_euclid(100);
    let c = year.rem_euclid(100);
    let d = b.div_euclid(4);
    let e = b.rem_euclid(4);
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let i = c.div_euclid(4);
    let k = c.rem_euclid(4);
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let n = h + l - 7 * m + 114;
    let month = n.div_euclid(31) as u8;
    let day = (n.rem_euclid(31) + 1) as u8;
    Date::new(year, month, day)
}

/// Carnaval Tuesday (*Terça-feira de Carnaval*, 47 days before Easter Sunday).
pub const fn carnaval_tuesday(year: i32) -> Date {
    easter_sunday(year).add_days(-47)
}

/// Ash Wednesday (*Quarta-feira de Cinzas*, 46 days before Easter Sunday).
pub const fn ash_wednesday(year: i32) -> Date {
    easter_sunday(year).add_days(-46)
}

/// Good Friday (*Sexta-feira Santa / Paixão de Cristo*, 2 days before Easter Sunday).
pub const fn good_friday(year: i32) -> Date {
    easter_sunday(year).add_days(-2)
}

/// Corpus Christi (Thursday, 60 days after Easter Sunday).
pub const fn corpus_christi(year: i32) -> Date {
    easter_sunday(year).add_days(60)
}

/// Whether `date` falls in the peak Carnaval window (Saturday through Tuesday before Ash Wednesday).
pub fn is_carnaval_peak(date: Date) -> bool {
    let easter = easter_sunday(date.year);
    let sat = easter.add_days(-50);
    let tue = easter.add_days(-47);
    date >= sat && date <= tue
}

/// Whether `date` is Réveillon (31 December or 1 January).
pub const fn is_reveillon(date: Date) -> bool {
    (date.month == 12 && date.day == 31) || (date.month == 1 && date.day == 1)
}

/// Whether `date` is Festa de Sant'Ana (26 July).
pub const fn is_sant_ana(date: Date) -> bool {
    date.month == 7 && date.day == 26
}

fn fixed_entry(date: Date) -> Option<&'static FixedDate> {
    FIXED_DATES
        .iter()
        .find(|entry| entry.month == date.month && entry.day == date.day)
}

/// Whether `date` is a national or São Paulo state holiday (including Good Friday and Corpus Christi)
/// that triggers coastal *feriado prolongado* travel when adjacent to a weekend.
pub fn is_statewide_holiday(date: Date) -> bool {
    if date == good_friday(date.year) || date == corpus_christi(date.year) {
        return true;
    }
    match fixed_entry(date).map(|e| e.kind) {
        Some(FixedDateKind::NationalHoliday | FixedDateKind::StateHoliday) => true,
        // 1 Jan (Confraternização Universal) is both Réveillon and a national statutory holiday.
        Some(FixedDateKind::Reveillon) => date.month == 1 && date.day == 1,
        _ => false,
    }
}

/// Whether `date` is any statutory holiday observed in Itanhaém (national, São Paulo state, or
/// municipal).
pub fn is_holiday(date: Date) -> bool {
    is_statewide_holiday(date)
        || matches!(
            fixed_entry(date).map(|e| e.kind),
            Some(FixedDateKind::MunicipalHoliday)
        )
}

/// Whether `date` belongs to a *feriado prolongado* (a national/state holiday on Mon, Tue, Thu,
/// or Fri plus its weekend and optional Mon/Fri bridge day).
pub fn is_long_weekend(date: Date) -> bool {
    match date.weekday() {
        Weekday::Mon => is_statewide_holiday(date) || is_statewide_holiday(date.add_days(1)),
        Weekday::Tue => is_statewide_holiday(date),
        Weekday::Wed => false,
        Weekday::Thu => is_statewide_holiday(date),
        Weekday::Fri => is_statewide_holiday(date) || is_statewide_holiday(date.add_days(-1)),
        Weekday::Sat => {
            is_statewide_holiday(date.add_days(2))
                || is_statewide_holiday(date.add_days(3))
                || is_statewide_holiday(date.add_days(-2))
                || is_statewide_holiday(date.add_days(-1))
        }
        Weekday::Sun => {
            is_statewide_holiday(date.add_days(1))
                || is_statewide_holiday(date.add_days(2))
                || is_statewide_holiday(date.add_days(-3))
                || is_statewide_holiday(date.add_days(-2))
        }
    }
}

/// Whether `date` lies inside the summer high season (15 December through Ash Wednesday).
pub fn is_summer_season(date: Date) -> bool {
    (date.month == SUMMER_START_MONTH && date.day >= SUMMER_START_DAY)
        || date <= ash_wednesday(date.year)
}

/// Whether `date` lies inside the July school holiday month (*férias escolares de julho*).
pub const fn is_july_holidays(date: Date) -> bool {
    date.month == JULY_HOLIDAYS_MONTH
}

/// Whether `cell` belongs to Centro (`pipeline/cells.json`, `area: "centro"`).
pub fn is_centro_cell(cell: Cell) -> bool {
    CENTRO_CELLS.binary_search(&(cell.i, cell.j)).is_ok()
}

/// Whether canvas pixel `(canvas_x, canvas_y)` at the deepest pyramid level lies inside Centro.
pub fn is_centro_px(canvas_x: f64, canvas_y: f64) -> bool {
    canvas_x.is_finite()
        && canvas_y.is_finite()
        && is_centro_cell(grid::px_to_cell(canvas_x, canvas_y))
}

/// Whether geodetic coordinate `pos` lies inside Centro.
pub fn is_centro_lonlat(pos: LonLat) -> bool {
    pos.lon.is_finite()
        && pos.lat.is_finite()
        && pos.h.is_finite()
        && is_centro_cell(grid::lonlat_to_cell(pos))
}

/// Classifies a local Itanhaém calendar `date` into a [`SeasonTier`].
pub fn season_tier_on(date: Date, in_centro: bool) -> SeasonTier {
    if is_reveillon(date) || is_carnaval_peak(date) {
        return SeasonTier::Peak;
    }
    if in_centro && is_sant_ana(date) {
        return SeasonTier::SantAnaCentro;
    }
    if is_long_weekend(date) {
        return SeasonTier::LongWeekend;
    }
    let high_season = is_summer_season(date) || is_july_holidays(date);
    if high_season && date.is_weekend() {
        return SeasonTier::LongWeekend;
    }
    if high_season || is_holiday(date) {
        return SeasonTier::High;
    }
    if date.is_weekend() {
        return SeasonTier::Weekend;
    }
    SeasonTier::Weekday
}

/// Classifies `unix_s` (Unix seconds UTC, evaluated in BRT UTC−3) into a [`SeasonTier`].
pub fn season_tier(unix_s: f64, in_centro: bool) -> SeasonTier {
    Date::from_unix_s(unix_s).map_or(SeasonTier::Weekday, |d| season_tier_on(d, in_centro))
}

/// Town-wide seasonal multiplier at `unix_s` (Unix seconds UTC, evaluated in BRT UTC−3).
///
/// Ordinary off-season weekdays return `1.0`. Non-finite or out-of-range timestamps fall back to
/// `1.0`. For Centro-specific surges (Festa de Sant'Ana on 26 July), use [`crowd_factor_at`],
/// [`crowd_factor_centro`], [`crowd_factor_px`], or [`crowd_factor_lonlat`].
pub fn crowd_factor(unix_s: f64) -> f32 {
    crowd_factor_at(unix_s, false)
}

/// Centro seasonal multiplier at `unix_s`, including Festa de Sant'Ana on 26 July.
pub fn crowd_factor_centro(unix_s: f64) -> f32 {
    crowd_factor_at(unix_s, true)
}

/// Seasonal multiplier at `unix_s` (Unix seconds UTC), optionally inside Centro.
pub fn crowd_factor_at(unix_s: f64, in_centro: bool) -> f32 {
    season_tier(unix_s, in_centro).factor()
}

/// Seasonal multiplier at `unix_s` (Unix seconds UTC) and canvas pixel `(canvas_x, canvas_y)`.
pub fn crowd_factor_px(unix_s: f64, canvas_x: f64, canvas_y: f64) -> f32 {
    crowd_factor_at(unix_s, is_centro_px(canvas_x, canvas_y))
}

/// Seasonal multiplier at `unix_s` (Unix seconds UTC) and geodetic coordinate `pos`.
pub fn crowd_factor_lonlat(unix_s: f64, pos: LonLat) -> f32 {
    crowd_factor_at(unix_s, is_centro_lonlat(pos))
}

/// Seasonal multiplier for a specific local Itanhaém calendar `date`.
pub fn crowd_factor_on(date: Date, in_centro: bool) -> f32 {
    season_tier_on(date, in_centro).factor()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daylight::parse_time;

    fn brt_unix(y: i32, m: u8, d: u8, hh: i64, mm: i64) -> f64 {
        let days = days_from_civil(y, m as u32, d as u32);
        (days * SECONDS_PER_DAY + hh * 3_600 + mm * 60 - BRT_OFFSET_S) as f64
    }

    #[test]
    fn date_round_trips_and_validates_leap_years() {
        let start = days_from_civil(1960, 1, 1);
        let end = days_from_civil(2105, 12, 31);
        for d in start..=end {
            let date = Date::from_days(d);
            assert_eq!(date.days_since_epoch(), d, "day {d} -> {date:?}");
            assert!(
                Date::validated(date.year, date.month, date.day).is_some(),
                "invalid round-trip date {date:?}"
            );
        }
        assert!(Date::validated(2028, 2, 29).is_some());
        assert!(Date::validated(2027, 2, 29).is_none());
        assert!(Date::validated(2100, 2, 29).is_none());
        assert!(Date::validated(2000, 2, 29).is_some());
        assert!(Date::validated(2027, 13, 1).is_none());
        assert!(Date::validated(2027, 4, 31).is_none());
    }

    #[test]
    fn weekday_matches_known_dates() {
        assert_eq!(Date::new(1970, 1, 1).weekday(), Weekday::Thu);
        assert_eq!(Date::new(2026, 5, 12).weekday(), Weekday::Tue);
        assert_eq!(Date::new(2027, 2, 9).weekday(), Weekday::Tue);
        assert_eq!(Date::new(2027, 5, 11).weekday(), Weekday::Tue);
        assert_eq!(Date::new(2028, 2, 29).weekday(), Weekday::Tue);
        assert!(Date::new(2027, 5, 15).is_weekend());
        assert!(Date::new(2027, 5, 16).is_weekend());
        assert!(!Date::new(2027, 5, 11).is_weekend());
    }

    #[test]
    fn easter_carnaval_and_corpus_christi_match_official_calendars() {
        // Verified against official Brazilian / MGI calendars (2025–2031).
        let cases = [
            (2025, (3, 4), (4, 18), (4, 20), (6, 19)),
            (2026, (2, 17), (4, 3), (4, 5), (6, 4)),
            (2027, (2, 9), (3, 26), (3, 28), (5, 27)),
            (2028, (2, 29), (4, 14), (4, 16), (6, 15)),
            (2029, (2, 13), (3, 30), (4, 1), (5, 31)),
            (2030, (3, 5), (4, 19), (4, 21), (6, 20)),
            (2031, (2, 25), (4, 11), (4, 13), (6, 12)),
        ];
        for (year, (cm, cd), (gm, gd), (em, ed), (xm, xd)) in cases {
            assert_eq!(
                carnaval_tuesday(year),
                Date::new(year, cm, cd),
                "Carnaval {year}"
            );
            assert_eq!(
                good_friday(year),
                Date::new(year, gm, gd),
                "Good Friday {year}"
            );
            assert_eq!(
                easter_sunday(year),
                Date::new(year, em, ed),
                "Easter {year}"
            );
            assert_eq!(
                corpus_christi(year),
                Date::new(year, xm, xd),
                "Corpus Christi {year}"
            );
        }
    }

    #[test]
    fn acceptance_carnaval_2027_and_reveillon_are_peak() {
        // Carnaval 2027: Sat 6 Feb – Tue 9 Feb 2027
        for day in 6..=9 {
            let t = brt_unix(2027, 2, day, 14, 0);
            assert_eq!(crowd_factor(t), FACTOR_PEAK, "2027-02-{day:02}");
        }
        // Ash Wednesday 2027 (10 Feb) drops from peak to summer high; Thursday (11 Feb) is off-season
        assert_eq!(crowd_factor(brt_unix(2027, 2, 10, 12, 0)), FACTOR_HIGH);
        assert_eq!(crowd_factor(brt_unix(2027, 2, 11, 12, 0)), FACTOR_WEEKDAY);

        // Réveillon 2026->2027 and 2027->2028
        assert_eq!(crowd_factor(brt_unix(2026, 12, 31, 23, 55)), FACTOR_PEAK);
        assert_eq!(crowd_factor(brt_unix(2027, 1, 1, 0, 5)), FACTOR_PEAK);
        assert_eq!(crowd_factor(brt_unix(2027, 12, 31, 20, 0)), FACTOR_PEAK);
        assert_eq!(crowd_factor(brt_unix(2028, 1, 1, 10, 0)), FACTOR_PEAK);
    }

    #[test]
    fn acceptance_tuesday_in_may_is_one() {
        for (year, days) in [
            (2026, &[5, 12, 19, 26][..]),
            (2027, &[4, 11, 18, 25][..]),
            (2028, &[2, 9, 16, 23, 30][..]),
        ] {
            for &d in days {
                let t = brt_unix(year, 5, d, 11, 30);
                assert_eq!(crowd_factor(t), 1.0, "{year}-05-{d:02} should be 1.0");
            }
        }
    }

    #[test]
    fn acceptance_july_26_sant_ana_in_centro() {
        for year in [2026, 2027, 2028] {
            let t = brt_unix(year, 7, 26, 16, 0);
            assert_eq!(crowd_factor_centro(t), FACTOR_SANT_ANA, "Centro {year}");
            assert_eq!(
                crowd_factor_at(t, true),
                FACTOR_SANT_ANA,
                "Centro flag {year}"
            );
            // Matriz (canvas 0, 0) and Praia dos Pescadores/Centro (0, 800) are in Centro
            assert_eq!(crowd_factor_px(t, 0.0, 0.0), FACTOR_SANT_ANA);
            assert_eq!(crowd_factor_lonlat(t, grid::ORIGIN), FACTOR_SANT_ANA);

            // Outside Centro (e.g. Cama de Anchieta and Suarão), July 26 gets July school-holiday tier
            let cama = LonLat::new(-46.8024, -24.19757, 0.0);
            let suarao = LonLat::new(-46.75329, -24.16198, 0.0);
            assert!(crowd_factor_lonlat(t, cama) < FACTOR_SANT_ANA);
            assert!(crowd_factor_lonlat(t, suarao) < FACTOR_SANT_ANA);
            assert_eq!(crowd_factor(t), crowd_factor_lonlat(t, cama));
        }
    }

    #[test]
    fn timezone_uses_brt_so_utc_midnight_does_not_shift_early() {
        // 2027-01-01 23:30-03:00 == 2027-01-02 02:30Z -> still Réveillon in Itanhaém
        let t = parse_time("2027-01-02T02:30:00Z").unwrap();
        assert_eq!(crowd_factor(t), FACTOR_PEAK);

        // 2027-02-09 23:30-03:00 == 2027-02-10 02:30Z -> still Carnaval Tuesday in Itanhaém
        let t = parse_time("2027-02-10T02:30:00Z").unwrap();
        assert_eq!(crowd_factor(t), FACTOR_PEAK);

        // 2027-05-11 22:00-03:00 == 2027-05-12 01:00Z -> Tuesday in May
        let t = parse_time("2027-05-11T22:00").unwrap();
        assert_eq!(crowd_factor(t), 1.0);
    }

    #[test]
    fn covers_next_two_plus_years_of_holidays_and_long_weekends() {
        // 2026: SP 9 July (Thu) -> Thu..Sun feriado prolongado
        for d in 9..=12 {
            assert_eq!(
                crowd_factor(brt_unix(2026, 7, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2026-07-{d:02}"
            );
        }
        // 2026: Labor Day 1 May (Fri) -> Fri..Sun feriado prolongado
        for d in 1..=3 {
            assert_eq!(
                crowd_factor(brt_unix(2026, 5, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2026-05-{d:02}"
            );
        }
        // 2026: Corpus Christi 4 Jun (Thu) -> Thu 4..Sun 7
        for d in 4..=7 {
            assert_eq!(
                crowd_factor(brt_unix(2026, 6, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2026-06-{d:02}"
            );
        }
        // 2026: Municipal Anchieta 9 Jun (Tue) -> municipal high without statewide Mon bridge
        assert_eq!(crowd_factor(brt_unix(2026, 6, 8, 12, 0)), FACTOR_WEEKDAY);
        assert_eq!(crowd_factor(brt_unix(2026, 6, 9, 12, 0)), FACTOR_HIGH);

        // 2027: Good Friday 26 Mar – Easter 28 Mar -> 3-day long weekend
        for d in 26..=28 {
            assert_eq!(
                crowd_factor(brt_unix(2027, 3, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2027-03-{d:02}"
            );
        }
        // 2027: Tiradentes 21 Apr (Wed) + Aniversário de Itanhaém 22 Apr (Thu)
        assert_eq!(crowd_factor(brt_unix(2027, 4, 21, 12, 0)), FACTOR_HIGH);
        assert_eq!(crowd_factor(brt_unix(2027, 4, 22, 12, 0)), FACTOR_HIGH);
        // 2027: Corpus Christi 27 May (Thu) -> Thu 27..Sun 30 May
        for d in 27..=30 {
            assert_eq!(
                crowd_factor(brt_unix(2027, 5, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2027-05-{d:02}"
            );
        }
        // 2027: Independência 7 Sep (Tue) -> Sat 4..Tue 7 Sep
        for d in 4..=7 {
            assert_eq!(
                crowd_factor(brt_unix(2027, 9, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2027-09-{d:02}"
            );
        }
        // 2027: Consciência Negra 20 Nov (Sat) -> high (>= weekend)
        assert_eq!(crowd_factor(brt_unix(2027, 11, 20, 12, 0)), FACTOR_HIGH);

        // 2028 (leap year): Carnaval falls on leap day 29 Feb 2028!
        assert_eq!(crowd_factor(brt_unix(2028, 2, 29, 15, 0)), FACTOR_PEAK);
        // 2028: Tiradentes 21 Apr (Fri) -> Fri 21..Sun 23 Apr
        for d in 21..=23 {
            assert_eq!(
                crowd_factor(brt_unix(2028, 4, d, 12, 0)),
                FACTOR_LONG_WEEKEND,
                "2028-04-{d:02}"
            );
        }
        // 2028: Nossa Senhora da Conceição 8 Dec (municipal)
        assert_eq!(crowd_factor(brt_unix(2028, 12, 8, 12, 0)), FACTOR_HIGH);
    }

    #[test]
    fn summer_july_and_weekend_ordering() {
        // Off-season weekday < off-season weekend < summer/July weekday < summer/July weekend < Sant'Ana < Peak
        let off_weekday = crowd_factor(brt_unix(2027, 5, 11, 12, 0));
        let off_weekend = crowd_factor(brt_unix(2027, 5, 15, 12, 0));
        let summer_weekday = crowd_factor(brt_unix(2027, 1, 13, 12, 0));
        let summer_weekend = crowd_factor(brt_unix(2027, 1, 16, 12, 0));
        let july_weekday = crowd_factor(brt_unix(2027, 7, 14, 12, 0));
        let july_weekend = crowd_factor(brt_unix(2027, 7, 17, 12, 0));
        let sant_ana = crowd_factor_centro(brt_unix(2027, 7, 26, 12, 0));
        let peak = crowd_factor(brt_unix(2027, 2, 9, 12, 0));

        assert_eq!(off_weekday, 1.0);
        assert!(off_weekday < off_weekend);
        assert!(off_weekend < summer_weekday);
        assert_eq!(summer_weekday, july_weekday);
        assert!(summer_weekday < summer_weekend);
        assert_eq!(summer_weekend, july_weekend);
        assert!(july_weekend < sant_ana);
        assert!(sant_ana < peak);

        // Dec 14 is off-season; Dec 15 begins summer high season
        assert_eq!(crowd_factor(brt_unix(2026, 12, 14, 12, 0)), FACTOR_WEEKDAY);
        assert_eq!(crowd_factor(brt_unix(2026, 12, 15, 12, 0)), FACTOR_HIGH);
    }

    #[test]
    fn handles_non_finite_and_out_of_range_safely() {
        assert_eq!(crowd_factor(f64::NAN), 1.0);
        assert_eq!(crowd_factor(f64::INFINITY), 1.0);
        assert_eq!(crowd_factor(f64::NEG_INFINITY), 1.0);
        assert_eq!(crowd_factor(-1e20), 1.0);
        assert_eq!(crowd_factor(1e20), 1.0);
        assert_eq!(
            crowd_factor_px(brt_unix(2027, 7, 26, 12, 0), f64::NAN, 0.0),
            FACTOR_HIGH
        );
        assert_eq!(
            crowd_factor_lonlat(
                brt_unix(2027, 7, 26, 12, 0),
                LonLat::new(f64::NAN, -24.18, 0.0)
            ),
            FACTOR_HIGH
        );
    }

    #[test]
    fn centro_cells_are_sorted_and_cover_landmarks() {
        assert!(CENTRO_CELLS.windows(2).all(|w| w[0] < w[1]));
        assert!(is_centro_cell(Cell::new(0, 0)));
        assert!(is_centro_lonlat(grid::ORIGIN));
        assert!(is_centro_lonlat(LonLat::new(-46.78925, -24.18845, 0.0))); // Boca da Barra east edge (-2, 1)
        assert!(!is_centro_lonlat(LonLat::new(-46.8024, -24.19757, 0.0))); // Cama de Anchieta
        assert!(!is_centro_lonlat(LonLat::new(-46.75329, -24.16198, 0.0))); // Suarão
    }
}
