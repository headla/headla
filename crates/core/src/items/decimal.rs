//! Exact decimals (issue #253): the text a person types, the text PostgreSQL keeps (`numeric`) and the text the API answers are the
//! same digits, and nothing between them is a binary float, so 19.99 stays 19.99 and 1234.50 stays 1234.50. A decimal is a sign, the
//! digits before the point and the digits after it, as typed; this module reads and checks them, adds and subtracts them, puts them
//! on a number of places, orders them and writes them back. At most [`MAX_DIGITS`] digits. Pure code, shared with the admin.

use serde_json::Value;
use std::cmp::Ordering;

/// The most digits a decimal has, before and after the point together.
pub const MAX_DIGITS: usize = 30;

/// An exact decimal number: `-12.50` is `negative`, `12` and `50`.
#[derive(Clone, Debug)]
pub struct Decimal {
    negative: bool,
    whole: Vec<u8>,
    frac: Vec<u8>,
}

fn digits_of(text: &str) -> Option<Vec<u8>> {
    text.bytes()
        .map(|b| b.is_ascii_digit().then(|| b - b'0'))
        .collect()
}

/// The digits without the zeros in front (one zero when there is nothing else).
fn trimmed(mut digits: Vec<u8>) -> Vec<u8> {
    let zeros = digits.iter().take_while(|d| **d == 0).count();
    digits.drain(..zeros.min(digits.len().saturating_sub(1)));
    if digits.is_empty() {
        digits.push(0);
    }
    digits
}

fn text_of(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}

/// `a + b` for digits of the same length (a carry past the front adds a digit).
fn add_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = vec![0; a.len()];
    let mut carry = 0;
    for i in (0..a.len()).rev() {
        let sum = a[i] + b[i] + carry;
        out[i] = sum % 10;
        carry = sum / 10;
    }
    if carry > 0 {
        out.insert(0, carry);
    }
    out
}

/// `a - b` for digits of the same length where `a >= b`.
fn sub_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = vec![0; a.len()];
    let mut borrow = 0;
    for i in (0..a.len()).rev() {
        let (x, y) = (i16::from(a[i]), i16::from(b[i]) + borrow);
        borrow = i16::from(x < y);
        out[i] = u8::try_from(x + 10 * borrow - y).unwrap_or(0);
    }
    out
}

impl Decimal {
    /// Read a plain decimal: an optional sign, digits, and a point with digits after it (`.5` and `5.` are read too). No exponent,
    /// no spaces inside, no grouping marks; at most [`MAX_DIGITS`] digits. Spaces at the ends are dropped.
    pub fn parse(text: &str) -> Option<Decimal> {
        Decimal::read(text, MAX_DIGITS)
    }

    /// [`Decimal::parse`] with at most `most` digits.
    fn read(text: &str, most: usize) -> Option<Decimal> {
        let t = text.trim();
        let (negative, rest) = match t.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        let (whole, frac) = rest.split_once('.').unwrap_or((rest, ""));
        if whole.is_empty() && frac.is_empty() {
            return None;
        }
        let (whole, frac) = (digits_of(whole)?, digits_of(frac)?);
        if whole.len() + frac.len() > most {
            return None;
        }
        Some(Decimal::made(negative, whole, frac))
    }

    fn made(negative: bool, whole: Vec<u8>, frac: Vec<u8>) -> Decimal {
        let whole = trimmed(whole);
        let zero = whole == [0] && frac.iter().all(|d| *d == 0);
        Decimal {
            negative: negative && !zero,
            whole,
            frac,
        }
    }

    /// A JSON number is read by the text it prints as (19.99 is `19.99`), written out when that has an exponent (`2e-6` is `0.000002`),
    /// and a JSON string as it is written, where an exponent is refused; anything else is not a decimal.
    pub fn of_value(v: &Value) -> Option<Decimal> {
        Decimal::of_value_within(v, MAX_DIGITS)
    }

    /// [`Decimal::of_value`] without a limit on the digits, to compare two values (issue #1910). A decimal to store has the limit.
    pub fn of_value_to_compare(v: &Value) -> Option<Decimal> {
        Decimal::of_value_within(v, usize::MAX)
    }

    fn of_value_within(v: &Value, most: usize) -> Option<Decimal> {
        match v {
            Value::Number(n) => Decimal::of_number(&n.to_string(), most),
            Value::String(s) => Decimal::read(s, most),
            _ => None,
        }
    }

    /// The text of a JSON number, with an exponent or without: JSON prints one below 0.00001 and above about 10^16 (issue #1880).
    fn of_number(text: &str, most: usize) -> Option<Decimal> {
        let Some((digits, exponent)) = text.split_once('e') else {
            return Decimal::read(text, most);
        };
        let Decimal {
            negative,
            whole,
            mut frac,
        } = Decimal::read(digits, most)?;
        // The exponent says how many places the point moves: to the left (the digits it passes join the fraction), or to the right.
        let (whole, frac) = match exponent.strip_prefix('-') {
            Some(places) => {
                let mut front = vec![0; usize::from(places.parse::<u16>().ok()?)];
                front.extend(&whole);
                let passed = front.split_off(whole.len());
                (front, [passed, frac].concat())
            }
            None => {
                let places = usize::from(exponent.parse::<u16>().ok()?);
                frac.resize(frac.len().max(places), 0);
                let rest = frac.split_off(places);
                ([whole, frac].concat(), rest)
            }
        };
        Decimal::made(negative, whole, frac).within(most)
    }

    /// The decimal, unless it has more than `most` digits.
    fn within(self, most: usize) -> Option<Decimal> {
        (self.whole.len() + self.frac.len() <= most).then_some(self)
    }

    /// How many digits follow the point.
    pub fn scale(&self) -> u32 {
        u32::try_from(self.frac.len()).unwrap_or(u32::MAX)
    }

    /// The decimal written out: `-12.50`. The places are the ones it has.
    pub fn text(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        if self.frac.is_empty() {
            format!("{sign}{}", text_of(&self.whole))
        } else {
            format!("{sign}{}.{}", text_of(&self.whole), text_of(&self.frac))
        }
    }

    /// The same value on `scale` places: zeros are added, or the digits that do not fit are rounded away (half away from zero).
    pub fn with_scale(&self, scale: u32) -> Decimal {
        let scale = scale as usize;
        let mut frac = self.frac.clone();
        if frac.len() <= scale {
            frac.resize(scale, 0);
            return Decimal::made(self.negative, self.whole.clone(), frac);
        }
        let round_up = frac[scale] >= 5;
        frac.truncate(scale);
        let mut all = self.whole.clone();
        all.extend(&frac);
        if round_up {
            let mut one = vec![0; all.len()];
            if let Some(last) = one.last_mut() {
                *last = 1;
            }
            all = add_digits(&all, &one);
        }
        let split = all.len() - scale;
        Decimal::made(self.negative, all[..split].to_vec(), all[split..].to_vec())
    }

    /// The whole and fraction digits on the same number of places as `other`'s, as one string of digits each.
    fn aligned(&self, other: &Decimal) -> (Vec<u8>, Vec<u8>, usize) {
        let scale = self.frac.len().max(other.frac.len());
        let width = self.whole.len().max(other.whole.len());
        let pad = |d: &Decimal| {
            let mut v = vec![0; width - d.whole.len()];
            v.extend(&d.whole);
            v.extend(&d.frac);
            v.resize(width + scale, 0);
            v
        };
        (pad(self), pad(other), scale)
    }

    fn signed(&self, other: &Decimal, other_negative: bool) -> Option<Decimal> {
        let (a, b, scale) = self.aligned(other);
        let (negative, digits) = if self.negative == other_negative {
            (self.negative, add_digits(&a, &b))
        } else if a >= b {
            (self.negative, sub_digits(&a, &b))
        } else {
            (other_negative, sub_digits(&b, &a))
        };
        let split = digits.len() - scale;
        Decimal::made(negative, digits[..split].to_vec(), digits[split..].to_vec())
            .within(MAX_DIGITS)
    }

    /// `self + other`, exact, on as many places as the longer of the two; None when it has too many digits.
    pub fn plus(&self, other: &Decimal) -> Option<Decimal> {
        self.signed(other, other.negative)
    }

    /// `self - other`, exact, on as many places as the longer of the two; None when it has too many digits.
    pub fn minus(&self, other: &Decimal) -> Option<Decimal> {
        self.signed(other, !other.negative)
    }

    /// What is left of the size of the value after as many whole steps of `step` as fit (7.5 in steps of 2 leaves 1.5, and so does -7.5):
    /// nothing is left when the value is on the steps that start at zero. A step of zero has no steps, so nothing is left either.
    pub fn left_over(&self, step: &Decimal) -> Decimal {
        let (digits, step, scale) = self.aligned(step);
        let mut left = vec![0; step.len() + 1];
        let step: Vec<u8> = std::iter::once(0).chain(step).collect();
        if step == left {
            return Decimal::made(false, vec![0], vec![]);
        }
        for digit in digits {
            left.remove(0);
            left.push(digit);
            // The digits left are fewer than ten steps, so nine at most come off.
            for _ in 0..9 {
                if left >= step {
                    left = sub_digits(&left, &step);
                }
            }
        }
        let split = left.len() - scale;
        Decimal::made(false, left[..split].to_vec(), left[split..].to_vec())
    }

    /// The value kept inside `min` and `max` (either may be missing).
    pub fn clamped(&self, min: Option<&Decimal>, max: Option<&Decimal>) -> Decimal {
        match (min, max) {
            (Some(lo), _) if self < lo => lo.clone(),
            (_, Some(hi)) if self > hi => hi.clone(),
            _ => self.clone(),
        }
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Decimal) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        let (a, b, _) = self.aligned(other);
        let by_size = a.cmp(&b);
        if self.negative {
            by_size.reverse()
        } else {
            by_size
        }
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Decimal) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Decimal {}

#[cfg(test)]
#[path = "decimal_tests.rs"]
mod tests;
