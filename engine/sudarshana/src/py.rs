//! Python's float arithmetic, where it differs from Rust's: `%` and `//` (CPython's float_rem and float_divmod), so a
//! port gives the same sign, the same sign index and the same edge cases as core_logic.

/// `a % b` as Python computes it: the result has the sign of `b` (0.0 carries it too).
pub fn rem(a: f64, b: f64) -> f64 {
    let m = a % b; // fmod
    if m != 0.0 {
        if (b < 0.0) != (m < 0.0) {
            m + b
        } else {
            m
        }
    } else {
        0.0f64.copysign(b)
    }
}

/// `a // b` as Python computes it (floor division, snapped to the nearest integer as CPython does).
pub fn floordiv(a: f64, b: f64) -> f64 {
    let m = a % b;
    let mut div = (a - m) / b;
    if m != 0.0 && ((b < 0.0) != (m < 0.0)) {
        div -= 1.0;
    }
    if div != 0.0 {
        let mut f = div.floor();
        if div - f > 0.5 {
            f += 1.0;
        }
        f
    } else {
        0.0f64.copysign(a / b)
    }
}

/// core_logic.utils.norm360: `deg % 360.0`, then never negative.
pub fn norm360(deg: f64) -> f64 {
    let d = rem(deg, 360.0);
    if d < 0.0 {
        d + 360.0
    } else {
        d
    }
}

/// Python's `sum()` of floats (CPython 3.12+, bltinmodule.c): the first item as is, then Neumaier's compensated sum,
/// the compensation added once at the end when it is non-zero and finite. A plain `+=` loop can differ in the last bit.
pub fn sum<I: IntoIterator<Item = f64>>(items: I) -> f64 {
    let mut it = items.into_iter();
    let Some(first) = it.next() else { return 0.0 };
    let mut f = 0.0 + first; // the int start 0 plus the first float
    let mut c = 0.0;
    for x in it {
        let t = f + x;
        if f.abs() >= x.abs() {
            c += (f - t) + x;
        } else {
            c += (x - t) + f;
        }
        f = t;
    }
    if c != 0.0 && c.is_finite() {
        f += c;
    }
    f
}

/// Python's `round(x, ndigits)`: the exact value rounded half to even, back to the nearest float (Rust's formatting rounds
/// the exact value the same way: checked against CPython on 26,612 values, ties included).
pub fn round(x: f64, ndigits: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.ndigits$}").parse().unwrap_or(x)
}

/// Python's repr() of a str, as its error messages quote one: single quotes unless the text has one and no double.
pub fn repr_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => {
                let n = c as u32;
                out.push_str(&if n < 0x100 { format!("\\x{n:02x}") } else { format!("\\u{n:04x}") });
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Python's `str.isspace()` of one character: Unicode's whitespace, and the four separators \x1c-\x1f.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python's `str.strip()`: whitespace as Python counts it.
pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// Python's `str.split()`: the words between runs of whitespace as Python counts it.
pub fn split(s: &str) -> impl Iterator<Item = &str> {
    s.split(is_space).filter(|w| !w.is_empty())
}

/// Python's `float(text)`: surrounding whitespace, underscores between digits, inf and nan allowed.
pub fn parse_float(text: &str) -> Option<f64> {
    let t = strip(text);
    let b = t.as_bytes();
    let clean: String = if t.contains('_') {
        let ok = b.iter().enumerate().all(|(i, &c)| c != b'_' || (i > 0 && i + 1 < b.len() && b[i - 1].is_ascii_digit() && b[i + 1].is_ascii_digit()));
        if !ok {
            return None;
        }
        t.replace('_', "")
    } else {
        t.to_string()
    };
    let lower = clean.to_ascii_lowercase();
    let digits = lower.trim_start_matches(['+', '-']);
    if !(digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') || ["inf", "infinity", "nan"].contains(&digits)) {
        return None;
    }
    clean.parse().ok()
}

/// Python's `str.splitlines()`: lines split at \n, \r, \r\n, \v, \f, \x1c-\x1e, \x85, \u2028 and \u2029, the
/// breaks dropped, no empty last line for a final break.
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let brk = matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}');
        if !brk {
            continue;
        }
        out.push(&s[start..i]);
        let mut next = i + c.len_utf8();
        if c == '\r' {
            if let Some(&(j, '\n')) = chars.peek() {
                chars.next();
                next = j + 1;
            }
        }
        start = next;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// Python's `int(text)` of ASCII text, in base 10: surrounding whitespace, a sign, digits with single underscores between
/// them. `Some(None)` for a number past an i64 (an int Python has, which no option takes); None where Python raises.
pub fn parse_int(text: &str) -> Option<Option<i64>> {
    let t = strip(text);
    let (neg, body) = match t.as_bytes().first() {
        Some(b'+') => (false, &t[1..]),
        Some(b'-') => (true, &t[1..]),
        _ => (false, t),
    };
    let b = body.as_bytes();
    if b.is_empty() || !b[0].is_ascii_digit() || !b[b.len() - 1].is_ascii_digit() {
        return None;
    }
    let mut digits = String::new();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'0'..=b'9' => digits.push(c as char),
            b'_' if b[i - 1] != b'_' => {}
            _ => return None,
        }
    }
    let n: i128 = match digits.parse::<i128>() {
        Ok(n) => n,
        Err(_) => return Some(None),
    };
    let n = if neg { -n } else { n };
    Some(i64::try_from(n).ok())
}

/// Python's `bool()` of a JSON value: null, false, 0, "" and empty lists and objects are false.
pub fn truthy(v: &serde_json::Value) -> bool {
    use serde_json::Value;
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python's `int(x)` of a float: towards zero; None where Python raises (nan, infinity).
pub fn trunc(x: f64) -> Option<i64> {
    (x.is_finite() && x.abs() < 9.2e18).then(|| x.trunc() as i64)
}

/// Text read as Python's open(..., encoding="utf-8", errors="ignore").read(): bytes that aren't UTF-8 dropped, and
/// every line end, \r\n or \r, read as \n.
pub fn read_text(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                break;
            }
            Err(e) => {
                let good = e.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..good]).unwrap_or(""));
                let skip = e.error_len().unwrap_or(rest.len() - good);
                rest = &rest[good + skip..];
            }
        }
    }
    out.replace("\r\n", "\n").replace('\r', "\n")
}

/// Python's `math.sin`: the C library's, on its own. Optimized Rust on Apple's platforms turns a sine and a cosine of the
/// same angle into one `__sincos_stret`, which differs from the separate calls in the last bit about 1 time in 100; the
/// argument passed through `black_box` keeps the calls apart.
pub fn sin(x: f64) -> f64 {
    std::hint::black_box(x).sin()
}

/// Python's `math.cos`, kept apart from a sine of the same angle (see [`sin`]).
pub fn cos(x: f64) -> f64 {
    std::hint::black_box(x).cos()
}

/// `int(x // b)` for the sign and nakshatra indices.
pub fn index(x: f64, b: f64) -> i64 {
    floordiv(x, b) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_python() {
        assert_eq!(rem(-1.0, 360.0), 359.0);
        assert_eq!(rem(-1e-20, 360.0), 360.0); // Python: -1e-20 % 360.0 == 360.0
        assert_eq!(rem(370.0, 360.0), 10.0);
        assert_eq!(floordiv(-1.0, 30.0), -1.0);
        assert_eq!(floordiv(59.99999999999999, 30.0), 1.0);
        assert_eq!(floordiv(359.99999999999994, 30.0), 11.0);
        assert_eq!(norm360(-30.0), 330.0);
        assert_eq!(index(29.999999999999996, 30.0), 0);
        assert_eq!(round(0.0078125, 6), 0.007812); // a tie in binary: half to even
        assert_eq!(round(2.5, 0), 2.0);
        assert_eq!(parse_float(" 1_000.5 "), Some(1000.5));
        assert_eq!(parse_float("1__0"), None);
        assert_eq!(parse_float("abc"), None);
        assert_eq!(parse_float("-inf"), Some(f64::NEG_INFINITY));
        assert_eq!(trunc(-7.9), Some(-7));
        assert_eq!(read_text(b"a\r\nb\rc\xffd"), "a\nb\ncd");
        assert_eq!(strip("\x1c 5.30\t"), "5.30");
    }
}
