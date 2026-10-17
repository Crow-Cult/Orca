use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Stable rejection codes from the money contract
/// (docs/specs/markets-money-identity.md, sections 6 and 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectCode {
    InvalidRequest,
    InvalidPriceTick,
    InvalidQuantityLot,
    PriceOutOfBand,
    QuantityOutOfRange,
    AmountOutOfRange,
    BelowMinNotional,
    InsufficientBalance,
    UnsupportedOrderType,
    UnknownMarket,
    /// Also returned for a closed market: neither accepts new commands.
    MarketHalted,
    IdempotencyConflict,
    OrderNotFound,
    OrderNotOpen,
}

impl RejectCode {
    pub const ALL: [RejectCode; 14] = [
        RejectCode::InvalidRequest,
        RejectCode::InvalidPriceTick,
        RejectCode::InvalidQuantityLot,
        RejectCode::PriceOutOfBand,
        RejectCode::QuantityOutOfRange,
        RejectCode::AmountOutOfRange,
        RejectCode::BelowMinNotional,
        RejectCode::InsufficientBalance,
        RejectCode::UnsupportedOrderType,
        RejectCode::UnknownMarket,
        RejectCode::MarketHalted,
        RejectCode::IdempotencyConflict,
        RejectCode::OrderNotFound,
        RejectCode::OrderNotOpen,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            RejectCode::InvalidRequest => "invalid_request",
            RejectCode::InvalidPriceTick => "invalid_price_tick",
            RejectCode::InvalidQuantityLot => "invalid_quantity_lot",
            RejectCode::PriceOutOfBand => "price_out_of_band",
            RejectCode::QuantityOutOfRange => "quantity_out_of_range",
            RejectCode::AmountOutOfRange => "amount_out_of_range",
            RejectCode::BelowMinNotional => "below_min_notional",
            RejectCode::InsufficientBalance => "insufficient_balance",
            RejectCode::UnsupportedOrderType => "unsupported_order_type",
            RejectCode::UnknownMarket => "unknown_market",
            RejectCode::MarketHalted => "market_halted",
            RejectCode::IdempotencyConflict => "idempotency_conflict",
            RejectCode::OrderNotFound => "order_not_found",
            RejectCode::OrderNotOpen => "order_not_open",
        }
    }
}

impl fmt::Display for RejectCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for RejectCode {}

impl FromStr for RejectCode {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        RejectCode::ALL
            .into_iter()
            .find(|code| code.as_str() == s)
            .ok_or(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_through_strings() {
        for code in RejectCode::ALL {
            assert_eq!(code.as_str().parse::<RejectCode>(), Ok(code));
            assert_eq!(code.to_string(), code.as_str());
        }
        assert!("nope".parse::<RejectCode>().is_err());
    }
}
