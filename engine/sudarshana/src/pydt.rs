//! Python's datetime and timedelta, where a route's answer carries one (to_jsonable writes it with isoformat()): the
//! same rounding to the microsecond as timedelta's constructor (CPython's delta_new), the same range errors, and the
//! same text.

use crate::error::{Error, Result};
use crate::time::civil_from_days;

const US_PER_SECOND: i128 = 1_000_000;
const US_PER_DAY: i128 = 86_400 * US_PER_SECOND;
/// datetime(1970, 1, 1).toordinal()
const EPOCH_ORDINAL: i64 = 719_163;
/// date.max.toordinal()
const MAX_ORDINAL: i64 = 3_652_059;

/// A timedelta's argument as Python has it: an int or a float.
#[derive(Debug, Clone, Copy)]
pub enum Num {
    Int(i64),
    Float(f64),
}

/// The keyword arguments of timedelta(); the constructor takes them in this order whatever order they are written in.
#[derive(Debug, Default, Clone, Copy)]
pub struct Delta {
    pub microseconds: Option<Num>,
    pub milliseconds: Option<Num>,
    pub seconds: Option<Num>,
    pub minutes: Option<Num>,
    pub hours: Option<Num>,
    pub days: Option<Num>,
    pub weeks: Option<Num>,
}

fn overflow(m: &str) -> Error {
    Error::Internal(format!("OverflowError: {m}"))
}

/// PyLong_FromDouble of a float's whole part.
fn whole(x: f64) -> Result<i128> {
    if x.is_nan() {
        return Err(Error::Value("cannot convert float NaN to integer".into()));
    }
    if x.is_infinite() || x.abs() >= 1.0e38 {
        return Err(overflow("cannot convert float infinity to integer"));
    }
    Ok(x as i128)
}

/// CPython's accum(): an int's product exactly; a float's whole part exactly, then its fraction times the factor as a
/// float, whose whole part is added and whose fraction is left over.
fn accum(sofar: i128, num: Num, factor: i128, leftover: &mut f64) -> Result<i128> {
    let big = || overflow("Python int too large to convert to C int");
    match num {
        Num::Int(n) => sofar.checked_add(i128::from(n).checked_mul(factor).ok_or_else(big)?).ok_or_else(big),
        Num::Float(d) => {
            let int = d.trunc();
            let frac = d - int;
            let sum = sofar.checked_add(whole(int)?.checked_mul(factor).ok_or_else(big)?).ok_or_else(big)?;
            if frac == 0.0 {
                return Ok(sum);
            }
            let d2 = factor as f64 * frac;
            let int2 = d2.trunc();
            *leftover += d2 - int2;
            sum.checked_add(whole(int2)?).ok_or_else(big)
        }
    }
}

impl Delta {
    /// The timedelta in microseconds, or Python's error (days beyond 999999999 overflow).
    pub fn micros(&self) -> Result<i128> {
        let mut x: i128 = 0;
        let mut left = 0.0f64;
        let parts = [
            (self.microseconds, 1i128),
            (self.milliseconds, 1_000),
            (self.seconds, US_PER_SECOND),
            (self.minutes, 60 * US_PER_SECOND),
            (self.hours, 3_600 * US_PER_SECOND),
            (self.days, US_PER_DAY),
            (self.weeks, 7 * US_PER_DAY),
        ];
        for (v, factor) in parts {
            if let Some(n) = v {
                x = accum(x, n, factor, &mut left)?;
            }
        }
        if left != 0.0 {
            let mut w = left.round(); // C round(): half away from zero
            if (w - left).abs() == 0.5 {
                let odd = (x & 1) as f64;
                w = 2.0 * ((left + odd) * 0.5).round() - odd;
            }
            x += w as i128;
        }
        let days = x.div_euclid(US_PER_DAY);
        if days.abs() > 999_999_999 {
            return Err(overflow(&format!("days={days}; must have magnitude <= 999999999")));
        }
        Ok(x)
    }
}

/// timedelta(hours=h)
pub fn hours(h: f64) -> Result<i128> {
    Delta { hours: Some(Num::Float(h)), ..Delta::default() }.micros()
}

/// timedelta(days=d)
pub fn days(d: f64) -> Result<i128> {
    Delta { days: Some(Num::Float(d)), ..Delta::default() }.micros()
}

/// timedelta(seconds=s)
pub fn seconds(s: f64) -> Result<i128> {
    Delta { seconds: Some(Num::Float(s)), ..Delta::default() }.micros()
}

/// timedelta(minutes=m)
pub fn minutes(m: f64) -> Result<i128> {
    Delta { minutes: Some(Num::Float(m)), ..Delta::default() }.micros()
}

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

/// calendar.monthrange's day count.
pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// date(y, m, d).toordinal(): day 1 is 1 January of year 1.
pub fn ordinal(y: i64, m: i64, d: i64) -> i64 {
    const BEFORE: [i64; 13] = [0, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let p = y - 1;
    p * 365 + p.div_euclid(4) - p.div_euclid(100) + p.div_euclid(400) + BEFORE[m as usize] + i64::from(m > 2 && leap(y)) + d
}

/// A naive datetime (no zone), as the routes make them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
}

impl DateTime {
    /// datetime(year, month, day, hour, minute, second, microsecond), refused as Python refuses it (a ValueError).
    pub fn new(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, microsecond: i64) -> Result<Self> {
        if !(1..=9999).contains(&year) {
            return Err(Error::Value(format!("year {year} is out of range")));
        }
        if !(1..=12).contains(&month) {
            return Err(Error::Value("month must be in 1..12".into()));
        }
        if day < 1 || day > days_in_month(year, month) {
            return Err(Error::Value("day is out of range for month".into()));
        }
        if !(0..=23).contains(&hour) {
            return Err(Error::Value("hour must be in 0..23".into()));
        }
        if !(0..=59).contains(&minute) {
            return Err(Error::Value("minute must be in 0..59".into()));
        }
        if !(0..=59).contains(&second) {
            return Err(Error::Value("second must be in 0..59".into()));
        }
        if !(0..=999_999).contains(&microsecond) {
            return Err(Error::Value("microsecond must be in 0..999999".into()));
        }
        Ok(DateTime { year, month, day, hour, minute, second, microsecond })
    }

    /// datetime(year, month, day)
    pub fn date(year: i64, month: i64, day: i64) -> Result<Self> {
        Self::new(year, month, day, 0, 0, 0, 0)
    }

    pub fn toordinal(&self) -> i64 {
        ordinal(self.year, self.month, self.day)
    }

    /// Microseconds since 1 January of year 1, 00:00.
    fn micros(&self) -> i128 {
        i128::from(self.toordinal() - 1) * US_PER_DAY
            + i128::from(self.hour * 3_600 + self.minute * 60 + self.second) * US_PER_SECOND
            + i128::from(self.microsecond)
    }

    fn from_micros(us: i128) -> Result<Self> {
        let ord = us.div_euclid(US_PER_DAY) + 1;
        if !(1..=i128::from(MAX_ORDINAL)).contains(&ord) {
            return Err(overflow("date value out of range"));
        }
        let rest = us.rem_euclid(US_PER_DAY) as i64;
        let (y, m, d) = civil_from_days(ord as i64 - EPOCH_ORDINAL);
        let secs = rest / 1_000_000;
        Ok(DateTime {
            year: i64::from(y),
            month: i64::from(m),
            day: i64::from(d),
            hour: secs / 3_600,
            minute: secs % 3_600 / 60,
            second: secs % 60,
            microsecond: rest % 1_000_000,
        })
    }

    /// self + timedelta (in microseconds); a year outside 1-9999 is Python's OverflowError.
    pub fn plus(&self, delta_us: i128) -> Result<Self> {
        Self::from_micros(self.micros() + delta_us)
    }

    /// self - other, in microseconds (a timedelta).
    pub fn minus(&self, other: &DateTime) -> i128 {
        self.micros() - other.micros()
    }

    /// isoformat(): the microseconds only when there are some.
    pub fn isoformat(&self) -> String {
        let mut s = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", self.year, self.month, self.day, self.hour, self.minute, self.second);
        if self.microsecond != 0 {
            s.push_str(&format!(".{:06}", self.microsecond));
        }
        s
    }
}

/// modes._when: datetime(year, month, day) + timedelta(hours=hour), the moment a chart's form shows.
pub fn when(year: i64, month: i64, day: i64, hour: f64) -> Result<DateTime> {
    DateTime::date(year, month, day)?.plus(hours(hour)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_python() {
        // timedelta(hours=14.5) and the half-microsecond ties CPython breaks to even
        assert_eq!(hours(14.5).unwrap(), 52_200_000_000);
        assert_eq!(seconds(0.5e-6).unwrap(), 0);
        assert_eq!(seconds(1.5e-6).unwrap(), 2);
        assert_eq!(when(1990, 5, 17, 14.5).unwrap().isoformat(), "1990-05-17T14:30:00");
        assert_eq!(when(1990, 5, 17, -1.0).unwrap().isoformat(), "1990-05-16T23:00:00");
        assert_eq!(when(2000, 1, 1, 1.0 / 3.0).unwrap().isoformat(), "2000-01-01T00:20:00");
        assert!(when(9999, 12, 31, 24.0).is_err());
        assert!(DateTime::date(2023, 2, 29).is_err());
        assert_eq!(ordinal(1970, 1, 1), EPOCH_ORDINAL);
        assert_eq!(ordinal(9999, 12, 31), MAX_ORDINAL);
    }
}

#[cfg(unix)]
mod local {
    use std::os::raw::{c_char, c_int, c_long};

    /// struct tm as macOS's and glibc's localtime_r fill it.
    #[repr(C)]
    pub struct Tm {
        pub tm_sec: c_int,
        pub tm_min: c_int,
        pub tm_hour: c_int,
        pub tm_mday: c_int,
        pub tm_mon: c_int,
        pub tm_year: c_int,
        pub tm_wday: c_int,
        pub tm_yday: c_int,
        pub tm_isdst: c_int,
        pub tm_gmtoff: c_long,
        pub tm_zone: *const c_char,
    }

    extern "C" {
        fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    }

    /// (year, month, day, hour, minute, second) of the Unix time `secs` on this computer's clock.
    pub fn fields(secs: i64) -> Option<[i64; 6]> {
        let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
        let p = unsafe { localtime_r(&secs, tm.as_mut_ptr()) };
        if p.is_null() {
            return None;
        }
        let tm = unsafe { tm.assume_init() };
        Some([i64::from(tm.tm_year) + 1900, i64::from(tm.tm_mon) + 1, i64::from(tm.tm_mday), i64::from(tm.tm_hour), i64::from(tm.tm_min),
              i64::from(tm.tm_sec)])
    }
}

#[cfg(windows)]
mod local {
    use std::os::raw::c_int;

    /// struct tm as the C runtime's _localtime64_s fills it.
    #[repr(C)]
    pub struct Tm {
        pub tm_sec: c_int,
        pub tm_min: c_int,
        pub tm_hour: c_int,
        pub tm_mday: c_int,
        pub tm_mon: c_int,
        pub tm_year: c_int,
        pub tm_wday: c_int,
        pub tm_yday: c_int,
        pub tm_isdst: c_int,
    }

    extern "C" {
        fn _localtime64_s(out: *mut Tm, t: *const i64) -> c_int;
    }

    pub fn fields(secs: i64) -> Option<[i64; 6]> {
        let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
        if unsafe { _localtime64_s(tm.as_mut_ptr(), &secs) } != 0 {
            return None;
        }
        let tm = unsafe { tm.assume_init() };
        Some([i64::from(tm.tm_year) + 1900, i64::from(tm.tm_mon) + 1, i64::from(tm.tm_mday), i64::from(tm.tm_hour), i64::from(tm.tm_min),
              i64::from(tm.tm_sec)])
    }
}

/// The clock pinned to a moment (unix seconds), or None to read the computer's: the parity checks pin the engine's and
/// the Python's to one moment, so that answers that depend on "now" can be compared.
static PINNED: std::sync::Mutex<Option<i64>> = std::sync::Mutex::new(None);

pub fn pin_clock(at: Option<i64>) {
    *PINNED.lock().unwrap_or_else(|e| e.into_inner()) = at;
}

/// Now as unix seconds and the microseconds past them.
fn unix_now() -> Result<(i64, i64)> {
    if let Some(at) = *PINNED.lock().unwrap_or_else(|e| e.into_inner()) {
        return Ok((at, 0));
    }
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| Error::Internal(e.to_string()))?;
    Ok((d.as_secs() as i64, i64::from(d.subsec_micros())))
}

/// datetime.now(): this computer's wall clock, naive, to the microsecond (floored, as CPython takes it).
pub fn now_local() -> Result<DateTime> {
    let (secs, micros) = unix_now()?;
    let [y, m, day, h, mi, s] = local::fields(secs).ok_or_else(|| Error::Internal("localtime failed".into()))?;
    // a leap second (60) is clamped as CPython clamps it
    DateTime::new(y, m, day, h, mi, s.min(59), micros)
}

/// datetime.now(timezone.utc)'s fields: the clock in UT, to the microsecond.
pub fn now_utc() -> Result<DateTime> {
    let (secs, micros) = unix_now()?;
    DateTime::date(1970, 1, 1)?.plus(i128::from(secs) * 1_000_000 + i128::from(micros))
}
