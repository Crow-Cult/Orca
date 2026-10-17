use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $inner:ty) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub $inner);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

id_type!(UserId, u64);
id_type!(OrderId, u64);
id_type!(
    /// Per-market trade sequence number (`trade_seq`). It is unique only within
    /// one market; use [`MarketTradeId`] wherever trades from several markets can meet.
    TradeId,
    u64
);
id_type!(AccountId, u64);
id_type!(MarketId, u32);
id_type!(AssetId, u32);

/// Public trade identifier `"<market_id>-<trade_seq>"`, allocated by the
/// market's single matching writer. Globally unique by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MarketTradeId {
    pub market_id: MarketId,
    pub trade_seq: TradeId,
}

impl fmt::Display for MarketTradeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.market_id, self.trade_seq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidId;

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid identifier")
    }
}

impl std::error::Error for InvalidId {}

fn parse_decimal_u64(s: &str) -> Result<u64, InvalidId> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(InvalidId);
    }
    s.parse().map_err(|_| InvalidId)
}

impl FromStr for MarketTradeId {
    type Err = InvalidId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (market, seq) = s.split_once('-').ok_or(InvalidId)?;
        let market = parse_decimal_u64(market)?;
        let market = u32::try_from(market).map_err(|_| InvalidId)?;
        Ok(Self {
            market_id: MarketId(market),
            trade_seq: TradeId(parse_decimal_u64(seq)?),
        })
    }
}

impl FromStr for OrderId {
    type Err = InvalidId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_decimal_u64(s).map(OrderId)
    }
}

/// Client-chosen order key: 1-64 characters of `[A-Za-z0-9_-]`, unique per
/// account. It is the idempotency key for placing an order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ClientOrderId(String);

impl ClientOrderId {
    pub const MAX_LEN: usize = 64;

    pub fn parse(s: &str) -> Result<Self, InvalidId> {
        let valid_len = !s.is_empty() && s.len() <= Self::MAX_LEN;
        let valid_chars = s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if valid_len && valid_chars {
            Ok(Self(s.to_owned()))
        } else {
            Err(InvalidId)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ClientOrderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ClientOrderId {
    type Error = InvalidId;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<ClientOrderId> for String {
    fn from(value: ClientOrderId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_order_id_rules() {
        assert!(ClientOrderId::parse("a-0001").is_ok());
        assert!(ClientOrderId::parse("A_b-9").is_ok());
        assert!(ClientOrderId::parse(&"x".repeat(64)).is_ok());
        assert!(ClientOrderId::parse(&"x".repeat(65)).is_err());
        assert!(ClientOrderId::parse("").is_err());
        assert!(ClientOrderId::parse("a 1").is_err());
        assert!(ClientOrderId::parse("a.1").is_err());
        assert!(ClientOrderId::parse("ä").is_err());
    }

    #[test]
    fn market_trade_id_round_trips() {
        let id = MarketTradeId {
            market_id: MarketId(2),
            trade_seq: TradeId(17),
        };
        assert_eq!(id.to_string(), "2-17");
        assert_eq!("2-17".parse::<MarketTradeId>(), Ok(id));
        assert!("2-".parse::<MarketTradeId>().is_err());
        assert!("-1".parse::<MarketTradeId>().is_err());
        assert!("2-+1".parse::<MarketTradeId>().is_err());
        assert!("4294967296-1".parse::<MarketTradeId>().is_err());
    }

    #[test]
    fn order_id_parse_is_strict() {
        assert_eq!("418".parse::<OrderId>(), Ok(OrderId(418)));
        assert!("+418".parse::<OrderId>().is_err());
        assert!(" 418".parse::<OrderId>().is_err());
        assert!("".parse::<OrderId>().is_err());
    }
}
