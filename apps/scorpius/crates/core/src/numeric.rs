//! Integer units and strict decimal parsing for the money contract
//! (docs/specs/markets-money-identity.md, sections 2 and 6).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Price as an integer number of the market's ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PriceTicks(pub u64);

/// Quantity as an integer number of the market's lots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct QtyLots(pub u64);

/// Amount in atomic units of one asset. Stored and sent as `i64` / `BIGINT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AtomicAmount(pub i64);

impl fmt::Display for PriceTicks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Display for QtyLots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Display for AtomicAmount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A checked computation left the representable range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmountOutOfRange;

impl fmt::Display for AmountOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "amount out of range")
    }
}

impl std::error::Error for AmountOutOfRange {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalError {
    /// Not plain digits with an optional single `.` between digits.
    InvalidFormat,
    /// More fractional digits than the unit allows. Input is never rounded.
    TooManyDecimals,
    /// Well formed but too large to represent.
    Overflow,
}

/// Longest decimal string accepted before parsing is attempted.
pub const MAX_DECIMAL_LEN: usize = 40;

/// Largest supported number of decimals for an asset or market unit.
pub const MAX_DECIMALS: u32 = 18;

pub fn pow10(exp: u32) -> Option<u128> {
    10u128.checked_pow(exp)
}

/// Parses a strict decimal string into an integer count of `10^-decimals` units.
///
/// Accepted: digits with an optional single `.` that has digits on both sides.
/// Rejected: signs, exponents, whitespace, separators, empty parts.
pub fn parse_decimal(s: &str, decimals: u32) -> Result<u128, DecimalError> {
    if s.is_empty() || s.len() > MAX_DECIMAL_LEN {
        return Err(DecimalError::InvalidFormat);
    }
    let (int_part, frac_part) = match s.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (s, ""),
    };
    let all_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if int_part.is_empty()
        || !all_digits(int_part)
        || !all_digits(frac_part)
        || (s.contains('.') && frac_part.is_empty())
    {
        return Err(DecimalError::InvalidFormat);
    }
    if frac_part.len() > decimals as usize {
        return Err(DecimalError::TooManyDecimals);
    }

    let scale = pow10(decimals).ok_or(DecimalError::Overflow)?;
    let int_value: u128 = int_part.parse().map_err(|_| DecimalError::Overflow)?;
    let frac_value: u128 = if frac_part.is_empty() {
        0
    } else {
        let digits: u128 = frac_part.parse().map_err(|_| DecimalError::Overflow)?;
        let pad = pow10(decimals - frac_part.len() as u32).ok_or(DecimalError::Overflow)?;
        digits.checked_mul(pad).ok_or(DecimalError::Overflow)?
    };
    int_value
        .checked_mul(scale)
        .and_then(|v| v.checked_add(frac_value))
        .ok_or(DecimalError::Overflow)
}

/// Formats an integer count of `10^-decimals` units with exactly `decimals`
/// fractional digits.
pub fn format_decimal(value: u128, decimals: u32) -> String {
    match pow10(decimals) {
        Some(scale) if decimals > 0 => {
            let int_part = value / scale;
            let frac_part = value % scale;
            format!("{int_part}.{frac_part:0width$}", width = decimals as usize)
        }
        _ => value.to_string(),
    }
}

/// Number of fractional digits written in a decimal string (`"0.0100"` is 4).
pub fn written_decimals(s: &str) -> u32 {
    s.split_once('.')
        .map(|(_, frac)| frac.len() as u32)
        .unwrap_or(0)
}

/// `N = price_ticks × qty_lots × notional_unit`, computed in `i128` and
/// converted to `i64`.
pub fn notional(
    price: PriceTicks,
    quantity: QtyLots,
    notional_unit: u64,
) -> Result<AtomicAmount, AmountOutOfRange> {
    let value = (price.0 as i128)
        .checked_mul(quantity.0 as i128)
        .and_then(|v| v.checked_mul(notional_unit as i128))
        .ok_or(AmountOutOfRange)?;
    to_atomic(value)
}

pub fn to_atomic(value: i128) -> Result<AtomicAmount, AmountOutOfRange> {
    i64::try_from(value)
        .map(AtomicAmount)
        .map_err(|_| AmountOutOfRange)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_decimals() {
        assert_eq!(parse_decimal("65000.00", 2), Ok(6_500_000));
        assert_eq!(parse_decimal("65000", 2), Ok(6_500_000));
        assert_eq!(parse_decimal("0.0150", 4), Ok(150));
        assert_eq!(parse_decimal("0.015", 4), Ok(150));
        assert_eq!(parse_decimal("007", 0), Ok(7));
        assert_eq!(parse_decimal("0", 6), Ok(0));
    }

    #[test]
    fn rejects_malformed_strings() {
        for bad in [
            "",
            "-65000.00",
            "+1",
            "6.5e4",
            "1,000",
            " 1",
            "1 ",
            "1.",
            ".5",
            "1..0",
            "1.2.3",
            "0x10",
            "١",
            "NaN",
        ] {
            assert_eq!(
                parse_decimal(bad, 6),
                Err(DecimalError::InvalidFormat),
                "{bad:?}"
            );
        }
        assert_eq!(
            parse_decimal(&"1".repeat(MAX_DECIMAL_LEN + 1), 0),
            Err(DecimalError::InvalidFormat)
        );
    }

    #[test]
    fn never_rounds_extra_decimals() {
        assert_eq!(
            parse_decimal("65000.005", 2),
            Err(DecimalError::TooManyDecimals)
        );
        assert_eq!(
            parse_decimal("0.00015", 4),
            Err(DecimalError::TooManyDecimals)
        );
        assert_eq!(parse_decimal("1.0", 0), Err(DecimalError::TooManyDecimals));
    }

    #[test]
    fn reports_overflow_for_huge_values() {
        assert_eq!(
            parse_decimal(&"9".repeat(39), 0),
            Err(DecimalError::Overflow)
        );
        assert_eq!(
            parse_decimal(&"9".repeat(30), 18),
            Err(DecimalError::Overflow)
        );
    }

    #[test]
    fn formats_with_fixed_decimals() {
        assert_eq!(format_decimal(975_682_501, 6), "975.682501");
        assert_eq!(format_decimal(197_571, 6), "0.197571");
        assert_eq!(format_decimal(150, 4), "0.0150");
        assert_eq!(format_decimal(42, 0), "42");
    }

    #[test]
    fn notional_is_checked() {
        assert_eq!(
            notional(PriceTicks(6_500_000), QtyLots(150), 1),
            Ok(AtomicAmount(975_000_000))
        );
        assert_eq!(
            notional(PriceTicks(u64::MAX), QtyLots(u64::MAX), 1),
            Err(AmountOutOfRange)
        );
        assert_eq!(
            notional(PriceTicks(1 << 32), QtyLots(1 << 31), 1),
            Err(AmountOutOfRange)
        );
    }
}
