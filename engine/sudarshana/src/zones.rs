//! IANA time zones as Python's zoneinfo reads them (CPython 3.12, zoneinfo/_zoneinfo.py and _common.py, whose C module
//! the server runs): the TZif files of the app's data/zoneinfo (the server's zoneinfo reads the same copy), a local
//! time's offset with fold=0 (the first of a repeated hour, the offset before a skipped one), and the file's TZ string
//! for the years after its last transition.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::error::{Error, Result};

/// A local time type: its offset from UTC and its DST part, in seconds (zoneinfo's _ttinfo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tti {
    pub utcoff: i64,
    pub dstoff: i64,
}

#[derive(Debug, Clone, Copy)]
enum Day {
    /// Jn (julian: 1-365, 29 February never counted) or n (0-365)
    Ordinal { d: i64, julian: bool },
    /// Mm.w.d: the w-th (5 = last) weekday d (0 = Sunday) of month m
    Calendar { m: i64, w: i64, d: i64 },
}

#[derive(Debug, Clone, Copy)]
struct Rule {
    day: Day,
    /// the time of day of the change, local, in seconds (may be negative or past 24 hours)
    time: i64,
}

#[derive(Debug, Clone, Copy)]
struct TzStr {
    std: Tti,
    dst: Tti,
    dst_diff: i64,
    start: Rule,
    end: Rule,
}

#[derive(Debug, Clone, Copy)]
enum After {
    Fixed(Tti),
    Rules(TzStr),
}

/// A zone loaded from its TZif file.
#[derive(Debug)]
pub struct Zone {
    /// the transitions in local time, for fold 0 and fold 1
    trans_local: [Vec<i64>; 2],
    /// the type in effect after each transition
    ttinfos: Vec<Tti>,
    tti_before: Option<Tti>,
    after: After,
}

/// days from 1970-01-01 to 1 January of `year`, less one (zoneinfo's _post_epoch_days_before_year)
fn days_before_year(year: i64) -> i64 {
    let y = year - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) - 719_163
}

fn leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

impl Rule {
    fn year_to_epoch(&self, year: i64) -> i64 {
        match self.day {
            Day::Ordinal { d, julian } => {
                let d = if julian && d >= 59 && leap(year) { d + 1 } else { d };
                (days_before_year(year) + d) * 86_400 + self.time
            }
            Day::Calendar { m, w, d } => {
                const BEFORE: [i64; 13] = [-1, 0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
                let ymd2ord = |day: i64| days_before_year(year) + BEFORE[m as usize] + i64::from(m > 2 && leap(year)) + day;
                // calendar.monthrange: the weekday of the 1st (0 = Monday) and the month's days
                let first = (crate::pydt::ordinal(year, m, 1) + 6).rem_euclid(7);
                let dim = crate::pydt::days_in_month(year, m);
                let mut day = (d - (first + 1)).rem_euclid(7) + 1 + (w - 1) * 7;
                if day > dim {
                    day -= 7;
                }
                ymd2ord(day) * 86_400 + self.time
            }
        }
    }
}

impl TzStr {
    /// _TZStr._get_trans_info
    fn trans_info(&self, ts: i64, year: i64, fold: bool) -> Tti {
        let (mut start, mut end) = (self.start.year_to_epoch(year), self.end.year_to_epoch(year));
        if fold == (self.dst_diff >= 0) {
            end -= self.dst_diff;
        } else {
            start += self.dst_diff;
        }
        let isdst = if start < end { start <= ts && ts < end } else { !(end <= ts && ts < start) };
        if isdst {
            self.dst
        } else {
            self.std
        }
    }
}

fn bad(m: impl Into<String>) -> Error {
    Error::Value(m.into())
}

/// A reader over the file's bytes; reading past the end is struct.error in the Python (500).
struct Bytes<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self.b.get(self.at..self.at + n).ok_or_else(|| Error::Internal("struct.error: unpack requires more bytes".into()))?;
        self.at += n;
        Ok(s)
    }
    fn i32(&mut self) -> Result<i64> {
        let s = self.take(4)?;
        Ok(i64::from(i32::from_be_bytes([s[0], s[1], s[2], s[3]])))
    }
    fn i64(&mut self) -> Result<i64> {
        let s = self.take(8)?;
        Ok(i64::from_be_bytes(s.try_into().unwrap_or([0; 8])))
    }
}

/// _TZifHeader.from_file: (version, isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt)
fn header(r: &mut Bytes) -> Result<[i64; 7]> {
    if r.b.get(r.at..r.at + 4) != Some(b"TZif".as_slice()) {
        return Err(bad("Invalid TZif file: magic not found"));
    }
    r.at += 4;
    let v = r.take(1)?[0];
    let version = match v {
        0 => 1,
        b'0'..=b'9' => i64::from(v - b'0'),
        _ => return Err(bad(format!("invalid literal for int() with base 10: {:?}", v as char))),
    };
    r.take(15)?;
    let mut h = [version, 0, 0, 0, 0, 0, 0];
    for x in h.iter_mut().skip(1) {
        *x = r.i32()?;
    }
    Ok(h)
}

/// The parts of a TZ string's offset: [+-]hh[:mm[:ss]], hours 1-3 digits (the Python's _parse_tz_delta: "+5" is 5 hours
/// west, an offset of -5 hours).
fn tz_delta(s: &str, max_hours: i64) -> Option<(i64, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    let neg = match b.first() {
        Some(b'-') => {
            i = 1;
            true
        }
        Some(b'+') => {
            i = 1;
            false
        }
        _ => false,
    };
    let start = i;
    while i < b.len() && i - start < 3 && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let h: i64 = s[start..i].parse().ok()?;
    let (mut m, mut sec) = (0, 0);
    for k in 0..2 {
        if b.get(i) == Some(&b':') && b.get(i + 1).is_some_and(u8::is_ascii_digit) && b.get(i + 2).is_some_and(u8::is_ascii_digit) {
            let v: i64 = s[i + 1..i + 3].parse().ok()?;
            if k == 0 {
                m = v;
            } else {
                sec = v;
            }
            i += 3;
        } else {
            break;
        }
    }
    if h > max_hours {
        return None;
    }
    let total = h * 3_600 + m * 60 + sec;
    Some((if neg { -total } else { total }, i))
}

/// An abbreviation: <...> of letters, digits, + and -, or a run of letters.
fn abbr(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() == Some(&b'<') {
        let end = b.iter().position(|&c| c == b'>')?;
        if end < 2 || !b[1..end].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'-') {
            return None;
        }
        Some(end + 1)
    } else {
        let n = b.iter().take_while(|c| !(c.is_ascii_digit() || matches!(c, b'<' | b':' | b'.' | b'+' | b'-' | b','))).count();
        (n > 0).then_some(n)
    }
}

/// A transition rule: Jn, n or Mm.w.d, then an optional /time (2:00 when none).
fn rule(s: &str) -> Option<Rule> {
    let (date, time) = match s.split_once('/') {
        Some((d, t)) => (d, Some(t)),
        None => (s, None),
    };
    let day = if let Some(rest) = date.strip_prefix('M') {
        let parts: Vec<&str> = rest.splitn(3, '.').collect();
        if parts.len() != 3 || parts[0].is_empty() || parts[0].len() > 2 || parts[1].len() != 1 || parts[2].len() != 1 {
            return None;
        }
        let (m, w, d): (i64, i64, i64) = (parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?);
        if !(1..=12).contains(&m) || !(1..=5).contains(&w) || !(0..=6).contains(&d) {
            return None;
        }
        Day::Calendar { m, w, d }
    } else {
        let (julian, n) = match date.strip_prefix('J') {
            Some(n) => (true, n),
            None => (false, date),
        };
        let d: i64 = n.trim().parse().ok()?;
        if !(i64::from(julian)..=365).contains(&d) {
            return None;
        }
        Day::Ordinal { d, julian }
    };
    let time = match time {
        None => 7_200,
        Some(t) => {
            let (secs, used) = tz_delta(t, 167)?;
            if used != t.len() {
                return None;
            }
            // a transition time's sign is as written (not an offset's west-positive)
            secs
        }
    };
    Some(Rule { day, time })
}

/// _parse_tz_str: the TZ string at the end of a TZif file.
fn tz_str(s: &str) -> Result<After> {
    let invalid = || bad(format!("{s} is not a valid TZ string"));
    let (offset_str, rules) = match s.split_once(',') {
        Some((o, r)) => (o, Some(r)),
        None => (s, None),
    };
    let n = abbr(offset_str).ok_or_else(invalid)?;
    let mut rest = &offset_str[n..];
    let std_offset = if rest.is_empty() {
        0
    } else {
        let (v, used) = tz_delta(rest, 24).ok_or_else(|| bad(format!("Invalid STD offset in {s}")))?;
        rest = &rest[used..];
        -v
    };
    if rest.is_empty() {
        if rules.is_some() {
            return Err(bad(format!("Transition rule present without DST: {s}")));
        }
        return Ok(After::Fixed(Tti { utcoff: std_offset, dstoff: 0 }));
    }
    let n = abbr(rest).ok_or_else(invalid)?;
    rest = &rest[n..];
    let dst_offset = if rest.is_empty() {
        std_offset + 3_600
    } else {
        let (v, used) = tz_delta(rest, 24).ok_or_else(|| bad(format!("Invalid DST offset in {s}")))?;
        if used != rest.len() {
            return Err(invalid());
        }
        -v
    };
    let rules = rules.ok_or_else(|| bad(format!("Missing transition rules: {s}")))?;
    let (a, b) = rules.split_once(',').ok_or_else(|| bad(format!("Invalid TZ string: {s}")))?;
    let (start, end) = match (rule(a), rule(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(bad(format!("Invalid TZ string: {s}"))),
    };
    let dst_diff = dst_offset - std_offset;
    Ok(After::Rules(TzStr {
        std: Tti { utcoff: std_offset, dstoff: 0 },
        dst: Tti { utcoff: dst_offset, dstoff: dst_diff },
        dst_diff,
        start,
        end,
    }))
}

/// ZoneInfo._utcoff_to_dstoff: a DST type's DST part from the standard offset next to it (an hour when none is found).
fn dstoffs(trans_idx: &[usize], utcoff: &[i64], isdst: &[bool]) -> Vec<i64> {
    let typecnt = isdst.len();
    let mut out = vec![0i64; typecnt];
    let dst_cnt = isdst.iter().filter(|&&d| d).count();
    let mut found = 0;
    let mut broke = false;
    for i in 1..trans_idx.len() {
        if dst_cnt == found {
            broke = true;
            break;
        }
        let idx = trans_idx[i];
        if !isdst[idx] || out[idx] != 0 {
            continue;
        }
        let mut dstoff = 0;
        let u = utcoff[idx];
        let comp = trans_idx[i - 1];
        if !isdst[comp] {
            dstoff = u - utcoff[comp];
        }
        if dstoff == 0 && idx < typecnt - 1 {
            let Some(&comp) = trans_idx.get(i + 1) else { continue };
            if isdst[comp] {
                continue;
            }
            dstoff = u - utcoff[comp];
        }
        if dstoff != 0 {
            found += 1;
            out[idx] = dstoff;
        }
    }
    if !broke {
        for idx in 0..typecnt {
            if out[idx] == 0 && isdst[idx] {
                out[idx] = 3_600;
            }
        }
    }
    out
}

impl Zone {
    /// ZoneInfo._load_file over a TZif file's bytes.
    pub fn from_tzif(bytes: &[u8]) -> Result<Zone> {
        let mut r = Bytes { b: bytes, at: 0 };
        let mut h = header(&mut r)?;
        let v2 = h[0] >= 2;
        if v2 {
            let [_, isut, isstd, leap, time, typ, chars] = h;
            let skip = time * 5 + typ * 6 + chars + leap * 8 + isstd + isut;
            r.take(usize::try_from(skip).map_err(|_| Error::Internal("struct.error".into()))?)?;
            h = header(&mut r)?;
        }
        let [_, isut, isstd, leapcnt, timecnt, typecnt, charcnt] = h.map(|x| x.max(0) as usize);
        let mut trans_utc = Vec::with_capacity(timecnt);
        for _ in 0..timecnt {
            trans_utc.push(if v2 { r.i64()? } else { r.i32()? });
        }
        let trans_idx: Vec<usize> = r.take(timecnt)?.iter().map(|&i| usize::from(i)).collect();
        let (mut utcoff, mut isdst) = (Vec::with_capacity(typecnt), Vec::with_capacity(typecnt));
        for _ in 0..typecnt {
            utcoff.push(r.i32()?);
            let rest = r.take(2)?;
            isdst.push(rest[0] as i8 != 0);
        }
        r.take(charcnt)?;
        if trans_idx.iter().any(|&i| i >= typecnt) {
            return Err(Error::Internal("IndexError: list index out of range".into()));
        }
        let tz_bytes = if v2 {
            r.take(isut + isstd + leapcnt * 12)?;
            if r.take(1)? != b"\n" {
                return Err(Error::Internal("AssertionError".into()));
            }
            let rest = &bytes[r.at..];
            let end = rest.iter().position(|&c| c == b'\n').ok_or_else(|| Error::Internal("no TZ string's end".into()))?;
            Some(&rest[..end])
        } else {
            None
        };
        let dst = dstoffs(&trans_idx, &utcoff, &isdst);
        let list: Vec<Tti> = utcoff.iter().zip(dst.iter()).map(|(&u, &d)| Tti { utcoff: u, dstoff: d }).collect();
        // _ts_to_local
        let mut local = [trans_utc.clone(), trans_utc.clone()];
        if !trans_utc.is_empty() {
            let (mut o0, mut o1) = if utcoff.len() > 1 { (utcoff[0], utcoff[trans_idx[0]]) } else { (utcoff[0], utcoff[0]) };
            if o1 > o0 {
                std::mem::swap(&mut o0, &mut o1);
            }
            local[0][0] += o0;
            local[1][0] += o1;
            for i in 1..trans_idx.len() {
                let (mut o0, mut o1) = (utcoff[trans_idx[i - 1]], utcoff[trans_idx[i]]);
                if o1 > o0 {
                    std::mem::swap(&mut o0, &mut o1);
                }
                local[0][i] += o0;
                local[1][i] += o1;
            }
        }
        let ttinfos: Vec<Tti> = trans_idx.iter().map(|&i| list[i]).collect();
        let tti_before = isdst.iter().position(|&d| !d).map(|i| list[i]).or_else(|| ttinfos.first().copied());
        let after = match tz_bytes {
            Some(b) if !b.is_empty() => tz_str(&String::from_utf8_lossy(b))?,
            _ => {
                if ttinfos.is_empty() && list.is_empty() {
                    return Err(bad("No time zone information found."));
                }
                After::Fixed(*ttinfos.last().or(list.last()).unwrap_or(&Tti { utcoff: 0, dstoff: 0 }))
            }
        };
        Ok(Zone { trans_local: local, ttinfos, tti_before, after })
    }

    /// ZoneInfo._find_trans for a naive local time (fold 0 or 1): the type in effect.
    pub fn find(&self, year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, fold: bool) -> Result<Tti> {
        let ts = (crate::pydt::ordinal(year, month, day) - 719_163) * 86_400 + hour * 3_600 + minute * 60 + second;
        let lt = &self.trans_local[usize::from(fold)];
        if !lt.is_empty() && ts < lt[0] {
            return self.tti_before.ok_or_else(|| Error::Internal("AttributeError: 'NoneType' object has no attribute 'utcoff'".into()));
        }
        if lt.is_empty() || ts > lt[lt.len() - 1] {
            return Ok(match self.after {
                After::Fixed(t) => t,
                After::Rules(r) => r.trans_info(ts, year, fold),
            });
        }
        let idx = lt.partition_point(|&t| t <= ts) - 1; // bisect_right - 1
        Ok(self.ttinfos[idx])
    }
}

static DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
type Cache = Mutex<HashMap<String, Option<Arc<Zone>>>>; // only Some: see get
static CACHE: OnceLock<Cache> = OnceLock::new();

/// Where the TZif files are, in the order zoneinfo searches them (the app's data/zoneinfo; on the web, then the tzdata
/// package the Python falls back on). Set once, by paths::init.
pub fn set_dirs(dirs: &[String]) {
    let _ = DIRS.set(dirs.iter().map(PathBuf::from).collect());
}

/// posixpath.normpath
fn normpath(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let initial = if p.starts_with("//") && !p.starts_with("///") { "//" } else if p.starts_with('/') { "/" } else { "" };
    let mut comps: Vec<&str> = Vec::new();
    for c in p.split('/') {
        if c.is_empty() || c == "." {
            continue;
        }
        if c != ".." || (initial.is_empty() && comps.is_empty()) || comps.last() == Some(&"..") {
            comps.push(c);
        } else if !comps.is_empty() {
            comps.pop();
        }
    }
    let s = format!("{initial}{}", comps.join("/"));
    if s.is_empty() {
        ".".into()
    } else {
        s
    }
}

/// _tzpath._validate_tzfile_path
fn validate(key: &str) -> Result<()> {
    if key.starts_with('/') {
        return Err(bad(format!("ZoneInfo keys may not be absolute paths, got: {key}")));
    }
    let new = normpath(key);
    if new.chars().count() != key.chars().count() {
        return Err(bad(format!("ZoneInfo keys must be normalized relative paths, got: {key}")));
    }
    if !normpath(&format!("_/{new}")).starts_with("_/") {
        return Err(bad(format!("ZoneInfo keys must refer to subdirectories of TZPATH, got: {key}")));
    }
    Ok(())
}

fn load(key: &str) -> Result<Option<Zone>> {
    validate(key)?;
    if let Some(at) = key.find('\0') {
        // zoneinfo imports the folders as packages (a NUL there is no package) and opens the last part (open refuses it)
        return if key[at..].contains('/') { Ok(None) } else { Err(bad("embedded null byte")) };
    }
    let dirs = DIRS.get().map(Vec::as_slice).unwrap_or(&[]);
    for d in dirs {
        let f = d.join(key);
        if f.is_file() {
            let bytes = std::fs::read(&f).map_err(|e| Error::Internal(e.to_string()))?;
            return Zone::from_tzif(&bytes).map(Some);
        }
    }
    // the last folder stands for the tzdata package, which zoneinfo opens as a resource: a folder there is an error
    if let Some(last) = dirs.last() {
        if dirs.len() > 1 && last.join(key).is_dir() && !Path::new(key).components().any(|c| c.as_os_str() == "..") {
            return Err(Error::Internal(format!("IsADirectoryError: {key}")));
        }
    }
    Ok(None)
}

/// ZoneInfo(key): the zone, `None` when no file has that name (ZoneInfoNotFoundError), or the ValueError a bad key or
/// file gives.
pub fn get(key: &str) -> Result<Option<Arc<Zone>>> {
    let cache = CACHE.get_or_init(Default::default);
    if let Some(z) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(key) {
        return Ok(z.clone());
    }
    let z = load(key)?.map(Arc::new);
    if z.is_some() {
        // only the zones there are: a key that names none isn't kept, so requests can't grow the cache
        cache.lock().unwrap_or_else(|e| e.into_inner()).insert(key.to_string(), z.clone());
    }
    Ok(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tz_strings() {
        let After::Rules(r) = tz_str("EST5EDT,M3.2.0,M11.1.0").unwrap() else { panic!() };
        assert_eq!((r.std.utcoff, r.dst.utcoff, r.dst_diff), (-18_000, -14_400, 3_600));
        let After::Fixed(t) = tz_str("<+0530>-5:30").unwrap() else { panic!() };
        assert_eq!(t.utcoff, 19_800);
        let After::Rules(r) = tz_str("IST-1GMT0,M10.5.0,M3.5.0/1").unwrap() else { panic!() };
        assert_eq!((r.std.utcoff, r.dst.utcoff, r.dst_diff), (3_600, 0, -3_600));
        let After::Rules(r) = tz_str("<-02>2<-01>,M3.5.0/-1,M10.5.0/0").unwrap() else { panic!() };
        assert_eq!((r.start.time, r.end.time), (-3_600, 0));
        assert!(tz_str("IST-2IDT,M3.4.4/26,M10.5.0").is_ok());
        assert!(validate("../x").is_err() && validate("/etc/x").is_err() && validate("a//b").is_err() && validate("Asia/Kolkata").is_ok());
    }
}
