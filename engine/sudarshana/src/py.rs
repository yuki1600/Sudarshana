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
    }
}
