//! Fee and reservation rules (docs/specs/markets-money-identity.md, section 5;
//! DR-0015).

use crate::numeric::{to_atomic, AmountOutOfRange, AtomicAmount, QtyLots};
use serde::{Deserialize, Serialize};

pub const PPM_DENOMINATOR: i128 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiquidityRole {
    Maker,
    Taker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeeRates {
    pub maker_ppm: u32,
    pub taker_ppm: u32,
}

impl FeeRates {
    pub fn rate(self, role: LiquidityRole) -> u32 {
        match role {
            LiquidityRole::Maker => self.maker_ppm,
            LiquidityRole::Taker => self.taker_ppm,
        }
    }

    pub fn max_ppm(self) -> u32 {
        self.maker_ppm.max(self.taker_ppm)
    }
}

/// `ceil(notional × rate_ppm / 10^6)`; the notional must be non-negative.
pub fn fee_ceil(notional: AtomicAmount, rate_ppm: u32) -> Result<AtomicAmount, AmountOutOfRange> {
    if notional.0 < 0 {
        return Err(AmountOutOfRange);
    }
    let product = (notional.0 as i128)
        .checked_mul(rate_ppm as i128)
        .ok_or(AmountOutOfRange)?;
    let fee = product
        .checked_add(PPM_DENOMINATOR - 1)
        .ok_or(AmountOutOfRange)?
        / PPM_DENOMINATOR;
    to_atomic(fee)
}

/// Quote reserved for a buy at its limit price:
/// `N + ceil(N × max(maker, taker) / 10^6) + 1`.
pub fn buy_reserve(
    notional: AtomicAmount,
    rates: FeeRates,
) -> Result<AtomicAmount, AmountOutOfRange> {
    let fee = fee_ceil(notional, rates.max_ppm())?;
    let total = (notional.0 as i128) + (fee.0 as i128) + 1;
    to_atomic(total)
}

/// Base reserved for a sell: `qty_lots × lot_base_atomic`.
pub fn sell_reserve(
    quantity: QtyLots,
    lot_base_atomic: u64,
) -> Result<AtomicAmount, AmountOutOfRange> {
    let total = (quantity.0 as i128)
        .checked_mul(lot_base_atomic as i128)
        .ok_or(AmountOutOfRange)?;
    to_atomic(total)
}

/// Cumulative per-order, per-role fee state. Each fill charges only the
/// increase of `ceil(notional_to_date(role) × rate(role) / 10^6)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderFees {
    pub maker_notional: i64,
    pub taker_notional: i64,
    pub maker_charged: i64,
    pub taker_charged: i64,
}

impl OrderFees {
    /// Records a fill and returns the fee increment to charge for it. State is
    /// unchanged on error.
    pub fn charge_fill(
        &mut self,
        role: LiquidityRole,
        fill_notional: AtomicAmount,
        rates: FeeRates,
    ) -> Result<AtomicAmount, AmountOutOfRange> {
        if fill_notional.0 < 0 {
            return Err(AmountOutOfRange);
        }
        let (notional_to_date, charged) = match role {
            LiquidityRole::Maker => (self.maker_notional, self.maker_charged),
            LiquidityRole::Taker => (self.taker_notional, self.taker_charged),
        };
        let notional_to_date = notional_to_date
            .checked_add(fill_notional.0)
            .ok_or(AmountOutOfRange)?;
        let fee_to_date = fee_ceil(AtomicAmount(notional_to_date), rates.rate(role))?;
        let increment = fee_to_date.0.checked_sub(charged).ok_or(AmountOutOfRange)?;
        match role {
            LiquidityRole::Maker => {
                self.maker_notional = notional_to_date;
                self.maker_charged = fee_to_date.0;
            }
            LiquidityRole::Taker => {
                self.taker_notional = notional_to_date;
                self.taker_charged = fee_to_date.0;
            }
        }
        Ok(AtomicAmount(increment))
    }

    pub fn total_charged(&self) -> i64 {
        self.maker_charged.saturating_add(self.taker_charged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPOT: FeeRates = FeeRates {
        maker_ppm: 400,
        taker_ppm: 700,
    };

    #[test]
    fn fee_rounds_up() {
        assert_eq!(
            fee_ceil(AtomicAmount(6_500_001), 700),
            Ok(AtomicAmount(4_551))
        );
        assert_eq!(fee_ceil(AtomicAmount(0), 700), Ok(AtomicAmount(0)));
        assert_eq!(fee_ceil(AtomicAmount(1), 1), Ok(AtomicAmount(1)));
        assert_eq!(fee_ceil(AtomicAmount(1_000_000), 1), Ok(AtomicAmount(1)));
        assert_eq!(fee_ceil(AtomicAmount(-1), 700), Err(AmountOutOfRange));
    }

    #[test]
    fn reserves_match_section_7_1() {
        assert_eq!(
            buy_reserve(AtomicAmount(975_000_000), SPOT),
            Ok(AtomicAmount(975_682_501))
        );
        assert_eq!(
            sell_reserve(QtyLots(150), 100_000),
            Ok(AtomicAmount(15_000_000))
        );
        assert_eq!(
            buy_reserve(AtomicAmount(i64::MAX), SPOT),
            Err(AmountOutOfRange)
        );
        assert_eq!(
            sell_reserve(QtyLots(u64::MAX), 100_000),
            Err(AmountOutOfRange)
        );
    }

    #[test]
    fn cumulative_fee_charges_increments() {
        let mut fees = OrderFees::default();
        let first = fees.charge_fill(LiquidityRole::Taker, AtomicAmount(649_900_000), SPOT);
        assert_eq!(first, Ok(AtomicAmount(454_930)));
        let second = fees.charge_fill(LiquidityRole::Maker, AtomicAmount(325_000_000), SPOT);
        assert_eq!(second, Ok(AtomicAmount(130_000)));
        assert_eq!(fees.total_charged(), 584_930);
    }

    #[test]
    fn cumulative_rounding_charges_once_per_role() {
        let mut fees = OrderFees::default();
        let mut total = 0;
        for _ in 0..10 {
            total += fees
                .charge_fill(LiquidityRole::Taker, AtomicAmount(1), SPOT)
                .unwrap()
                .0;
        }
        assert_eq!(total, 1);
    }

    #[test]
    fn failed_charge_leaves_state_unchanged() {
        let mut fees = OrderFees {
            taker_notional: i64::MAX,
            ..OrderFees::default()
        };
        let before = fees;
        assert!(fees
            .charge_fill(LiquidityRole::Taker, AtomicAmount(1), SPOT)
            .is_err());
        assert_eq!(fees, before);
    }
}
