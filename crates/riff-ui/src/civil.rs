//! Pure civil-calendar date math shared by [`crate::date_picker`] and [`crate::date_range_picker`].

/// A calendar date (`year`, 1-based `month`, 1-based `day`) without timezone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl PartialOrd for CivilDate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CivilDate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.year, self.month, self.day).cmp(&(other.year, other.month, other.day))
    }
}

impl std::fmt::Display for CivilDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

const MONTH_FULL: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const WEEKDAY_NARROW: [&str; 7] = ["S", "M", "T", "W", "T", "F", "S"];
const WEEKDAY_SHORT: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
const WEEKDAY_SHORT_3: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const WEEKDAY_FULL: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

impl CivilDate {
    /// Creates a civil date if `(year, month, day)` is valid in the proleptic Gregorian calendar.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1..=12).contains(&month) {
            return None;
        }
        let max_day = days_in_month(year, month);
        if !(1..=max_day).contains(&day) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Parses `"YYYY-MM-DD"`.
    pub fn parse_iso(s: &str) -> Option<Self> {
        let s = s.trim();
        let mut parts = s.split('-');
        let y: i32 = parts.next()?.parse().ok()?;
        let m: u8 = parts.next()?.parse().ok()?;
        let d: u8 = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Self::new(y, m, d)
    }

    /// Formats as `"YYYY-MM-DD"`.
    pub fn to_iso(self) -> String {
        self.to_string()
    }

    /// Returns days since Unix epoch (`1970-01-01`).
    pub fn days_since_epoch(self) -> i64 {
        days_from_civil(self.year as i64, self.month as i64, self.day as i64)
    }

    /// Converts days since Unix epoch back to a [`CivilDate`].
    pub fn from_days_since_epoch(days: i64) -> Self {
        let (y, m, d) = civil_from_days(days);
        Self {
            year: y as i32,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Weekday index (`0` = Sunday … `6` = Saturday).
    pub fn weekday(self) -> u8 {
        (self.days_since_epoch() + 4).rem_euclid(7) as u8
    }

    /// Returns a new date shifted by `days`.
    pub fn add_days(self, days: i32) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch() + days as i64)
    }

    /// Returns the first day of this date's month.
    pub fn start_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    /// Returns the last day of this date's month.
    pub fn end_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: days_in_month(self.year, self.month),
        }
    }

    /// Shifts by `months`, clamping day to the target month's length (matching JS `addMonths`).
    pub fn add_months(self, months: i32) -> Self {
        let total = self.year as i64 * 12 + (self.month as i64 - 1) + months as i64;
        let y = total.div_euclid(12) as i32;
        let m = (total.rem_euclid(12) + 1) as u8;
        let d = self.day.min(days_in_month(y, m));
        Self {
            year: y,
            month: m,
            day: d,
        }
    }

    /// Clamps `self` between optional `min` and `max`.
    pub fn clamp(self, min: Option<Self>, max: Option<Self>) -> Self {
        let mut out = self;
        if let Some(lo) = min
            && out < lo
        {
            out = lo;
        }
        if let Some(hi) = max
            && out > hi
        {
            out = hi;
        }
        out
    }

    /// Inclusive number of calendar days from `self` to `other`.
    pub fn span_days(self, other: Self) -> i64 {
        (other.days_since_epoch() - self.days_since_epoch()).abs() + 1
    }

    /// `"Nov 25, 2026"` (`Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric" })`).
    pub fn format_short_year(self) -> String {
        format!(
            "{} {}, {}",
            MONTH_SHORT[(self.month - 1) as usize],
            self.day,
            self.year
        )
    }

    /// `"Wed, Nov 25, 2026"` (`Intl.DateTimeFormat("en-US", { weekday: "short", month: "short", day: "numeric", year: "numeric" })`).
    pub fn format_weekday_short_year(self) -> String {
        format!(
            "{}, {} {}, {}",
            WEEKDAY_SHORT_3[self.weekday() as usize],
            MONTH_SHORT[(self.month - 1) as usize],
            self.day,
            self.year
        )
    }

    /// `"Nov 25"` (`{ month: "short", day: "numeric" }`).
    pub fn format_short_no_year(self) -> String {
        format!("{} {}", MONTH_SHORT[(self.month - 1) as usize], self.day)
    }

    /// `"November 2026"` (`{ month: "long", year: "numeric" }`).
    pub fn format_month_year(self) -> String {
        format!("{} {}", MONTH_FULL[(self.month - 1) as usize], self.year)
    }

    /// `"Wednesday, November 25, 2026"`.
    pub fn format_long(self) -> String {
        format!(
            "{}, {} {}, {}",
            WEEKDAY_FULL[self.weekday() as usize],
            MONTH_FULL[(self.month - 1) as usize],
            self.day,
            self.year
        )
    }

    /// Quarter start (`Jan 1`, `Apr 1`, `Jul 1`, `Oct 1`).
    pub fn start_of_quarter(self) -> Self {
        let qm = ((self.month - 1) / 3) * 3 + 1;
        Self {
            year: self.year,
            month: qm,
            day: 1,
        }
    }

    /// Year start (`Jan 1`).
    pub fn start_of_year(self) -> Self {
        Self {
            year: self.year,
            month: 1,
            day: 1,
        }
    }
}

/// Leap year check in the proleptic Gregorian calendar.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Number of days in `(year, month)` (`month` 1..=12).
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Narrow weekday single-letter header (`S M T W T F S`) starting at `week_start` (`0..=6`).
pub fn weekday_narrow_headers(week_start: u8) -> [&'static str; 7] {
    std::array::from_fn(|i| WEEKDAY_NARROW[((week_start as usize) + i) % 7])
}

/// Short weekday header (`Su Mo Tu We Th Fr Sa`) starting at `week_start` (`0..=6`).
pub fn weekday_short_headers(week_start: u8) -> [&'static str; 7] {
    std::array::from_fn(|i| WEEKDAY_SHORT[((week_start as usize) + i) % 7])
}

/// Fixed 6x7 day grid (`42` cells) starting from `week_start` (`0` = Sunday … `6` = Saturday).
pub fn month_grid_6x7(month: CivilDate, week_start: u8) -> [[CivilDate; 7]; 6] {
    let first = month.start_of_month();
    let offset = (first.weekday() as i32 - week_start as i32).rem_euclid(7);
    let start = first.add_days(-offset);
    std::array::from_fn(|w| std::array::from_fn(|d| start.add_days((w * 7 + d) as i32)))
}

/// Sparse 6x7 day grid (padded with `None` outside the month) matching `date-range-picker`.
pub fn month_weeks_sparse(month: CivilDate, week_start: u8) -> [[Option<CivilDate>; 7]; 6] {
    let first = month.start_of_month();
    let lead = (first.weekday() as i32 - week_start as i32).rem_euclid(7) as usize;
    let total = days_in_month(month.year, month.month) as usize;
    let mut out = [[None; 7]; 6];
    for day in 0..total {
        let slot = lead + day;
        let w = slot / 7;
        let c = slot % 7;
        if w < 6 {
            out[w][c] = Some(CivilDate {
                year: month.year,
                month: month.month,
                day: (day + 1) as u8,
            });
        }
    }
    out
}

/// Today's local civil date from Unix timestamp (UTC-based if local offset unavailable).
pub fn approximate_today() -> CivilDate {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    CivilDate::from_days_since_epoch(secs.div_euclid(86_400))
}

// Howard Hinnant's O(1) civil calendar algorithms.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_weekdays_match_calendar() {
        let ep = CivilDate::new(1970, 1, 1).unwrap();
        assert_eq!(ep.days_since_epoch(), 0);
        assert_eq!(ep.weekday(), 4); // Thursday

        let nov = CivilDate::new(2026, 11, 25).unwrap();
        assert_eq!(nov.weekday(), 3); // Wednesday
        assert_eq!(nov.format_long(), "Wednesday, November 25, 2026");
        assert_eq!(
            CivilDate::from_days_since_epoch(nov.days_since_epoch()),
            nov
        );
    }

    #[test]
    fn add_months_clamps_end_of_month() {
        let jan31 = CivilDate::new(2026, 1, 31).unwrap();
        assert_eq!(jan31.add_months(1), CivilDate::new(2026, 2, 28).unwrap());
        let leap = CivilDate::new(2024, 1, 31).unwrap();
        assert_eq!(leap.add_months(1), CivilDate::new(2024, 2, 29).unwrap());
    }
}
