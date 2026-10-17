use crate::ids::{AccountId, ClientOrderId, MarketId, OrderId};
use crate::numeric::{PriceTicks, QtyLots};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderType {
    Limit,
    Market,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeInForce {
    Gtc,
    Ioc,
    Fok,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    /// Admitted and resting with nothing filled (`open` on the API).
    New,
    PartiallyFilled,
    Filled,
    Cancelled,
}

impl OrderStatus {
    pub fn as_api_str(self) -> &'static str {
        match self {
            OrderStatus::New => "open",
            OrderStatus::PartiallyFilled => "partially_filled",
            OrderStatus::Filled => "filled",
            OrderStatus::Cancelled => "cancelled",
        }
    }

    pub fn is_final(self) -> bool {
        matches!(self, OrderStatus::Filled | OrderStatus::Cancelled)
    }
}

/// An admitted limit order. Only limit GTC orders reach the book until IOC is
/// implemented (M2-E02-T01); validation rejects everything else first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub id: OrderId,
    pub account_id: AccountId,
    pub client_order_id: ClientOrderId,
    pub market_id: MarketId,
    pub config_version: u32,
    pub side: Side,
    pub time_in_force: TimeInForce,
    pub price: PriceTicks,
    pub quantity: QtyLots,
    pub filled: QtyLots,
    pub status: OrderStatus,
}

impl Order {
    /// Unfilled lots. `filled <= quantity` is maintained by the engine.
    pub fn remaining(&self) -> QtyLots {
        QtyLots(self.quantity.0.saturating_sub(self.filled.0))
    }
}
