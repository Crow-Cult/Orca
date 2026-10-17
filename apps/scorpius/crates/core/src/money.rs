use serde::{Deserialize, Serialize};
use std::fmt;

/// Scaled integer amount used by the ledger and the legacy event schema.
///
/// Arithmetic is checked: a scale mismatch or an `i64` overflow is an error,
/// never a panic or a silent wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Money {
    pub amount: i64,
    pub scale: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    ScaleMismatch { left: u32, right: u32 },
    Overflow,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::ScaleMismatch { left, right } => {
                write!(f, "money scale mismatch: {left} vs {right}")
            }
            MoneyError::Overflow => write!(f, "money amount out of range"),
        }
    }
}

impl std::error::Error for MoneyError {}

impl Money {
    pub fn new(amount: i64, scale: u32) -> Self {
        Self { amount, scale }
    }

    pub fn zero(scale: u32) -> Self {
        Self { amount: 0, scale }
    }

    fn same_scale(self, rhs: Self) -> Result<(), MoneyError> {
        if self.scale == rhs.scale {
            Ok(())
        } else {
            Err(MoneyError::ScaleMismatch {
                left: self.scale,
                right: rhs.scale,
            })
        }
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.same_scale(rhs)?;
        let amount = self
            .amount
            .checked_add(rhs.amount)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self::new(amount, self.scale))
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.same_scale(rhs)?;
        let amount = self
            .amount
            .checked_sub(rhs.amount)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self::new(amount, self.scale))
    }

    pub fn checked_mul(self, rhs: i64) -> Result<Self, MoneyError> {
        let amount = self.amount.checked_mul(rhs).ok_or(MoneyError::Overflow)?;
        Ok(Self::new(amount, self.scale))
    }

    /// Compares two amounts; amounts with different scales are not comparable.
    pub fn checked_cmp(self, rhs: Self) -> Result<std::cmp::Ordering, MoneyError> {
        self.same_scale(rhs)?;
        Ok(self.amount.cmp(&rhs.amount))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_sub_are_checked() {
        let a = Money::new(i64::MAX, 6);
        assert_eq!(a.checked_add(Money::new(1, 6)), Err(MoneyError::Overflow));
        assert_eq!(
            Money::new(i64::MIN, 6).checked_sub(Money::new(1, 6)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Money::new(5, 6).checked_add(Money::new(7, 6)),
            Ok(Money::new(12, 6))
        );
    }

    #[test]
    fn scale_mismatch_is_an_error_not_a_panic() {
        assert_eq!(
            Money::new(1, 6).checked_add(Money::new(1, 9)),
            Err(MoneyError::ScaleMismatch { left: 6, right: 9 })
        );
        assert!(Money::new(1, 6).checked_cmp(Money::new(1, 9)).is_err());
    }

    #[test]
    fn mul_is_checked() {
        assert_eq!(
            Money::new(i64::MAX / 2 + 1, 2).checked_mul(2),
            Err(MoneyError::Overflow)
        );
        assert_eq!(Money::new(3, 2).checked_mul(4), Ok(Money::new(12, 2)));
    }
}
