use std::collections::{BTreeMap, HashMap};

use scorpius_core::{
    AccountId, ClientOrderId, MarketId, MarketRegistry, Order, OrderId, OrderStatus, OrderType,
    PriceTicks, QtyLots, RejectCode, Side, TimeInForce,
};
use serde::{Deserialize, Serialize};

use crate::engine::{BookDepth, CancelError, CancelOutcome, MarketEngine, Trade};

/// A place-order command as received by matching (ticks and lots, resolved
/// account). Two commands are the same request only if every field is equal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceCommand {
    pub account_id: AccountId,
    pub client_order_id: ClientOrderId,
    pub market_id: MarketId,
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: TimeInForce,
    pub price: PriceTicks,
    pub quantity: QtyLots,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceOutcome {
    /// Order state right after placement.
    pub order: Order,
    pub trades: Vec<Trade>,
    /// `true` when this is a retry of an identical earlier request.
    pub replayed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceReject {
    pub code: RejectCode,
    /// The original order for `idempotency_conflict`.
    pub order_id: Option<OrderId>,
}

impl From<RejectCode> for PlaceReject {
    fn from(code: RejectCode) -> Self {
        Self {
            code,
            order_id: None,
        }
    }
}

/// First outcome for a client order key. A key that reached matching stays
/// bound to it, including a rejection, so a retry can never admit an order whose
/// reservation the gateway already released.
#[derive(Debug, Clone)]
struct ClientOrderRecord {
    command: PlaceCommand,
    result: Result<PlaceOutcome, PlaceReject>,
}

/// Routes every command to its market's engine and owns public ID allocation.
///
/// `order_id` values come from one monotonic counter shared by all markets, and
/// `trade_id` is `<market_id>-<trade_seq>`, so neither can collide across
/// markets. Allocation depends only on the sequence of accepted commands, so
/// replaying the same commands into a fresh router yields the same IDs. This
/// struct stays in memory. The serving writer records each outcome before
/// acknowledging it (M1-E03-T01). A new process does not rebuild the book
/// from that log until M1-E03-T02.
#[derive(Debug, Clone)]
pub struct MarketRouter {
    markets: BTreeMap<MarketId, MarketEngine>,
    next_order_id: u64,
    order_markets: HashMap<OrderId, MarketId>,
    client_orders: HashMap<(AccountId, ClientOrderId), ClientOrderRecord>,
}

impl MarketRouter {
    pub fn new(registry: &MarketRegistry) -> Self {
        Self::with_next_order_id(registry, 1)
    }

    /// `new` starts at 1. Tests that share a database pass a high first id so
    /// `cancel:{order_id}` keys stay off the low ids a dev server may already
    /// have stored.
    pub fn with_next_order_id(registry: &MarketRegistry, next_order_id: u64) -> Self {
        Self {
            markets: registry
                .markets()
                .map(|config| (config.market_id, MarketEngine::new(config.clone())))
                .collect(),
            next_order_id,
            order_markets: HashMap::new(),
            client_orders: HashMap::new(),
        }
    }

    pub fn market(&self, market_id: MarketId) -> Result<&MarketEngine, RejectCode> {
        self.markets
            .get(&market_id)
            .ok_or(RejectCode::UnknownMarket)
    }

    pub fn place(&mut self, command: PlaceCommand) -> Result<PlaceOutcome, PlaceReject> {
        let key = (command.account_id, command.client_order_id.clone());
        if let Some(record) = self.client_orders.get(&key) {
            if record.command != command {
                return Err(PlaceReject {
                    code: RejectCode::IdempotencyConflict,
                    order_id: record.result.as_ref().ok().map(|outcome| outcome.order.id),
                });
            }
            return record.result.clone().map(|outcome| PlaceOutcome {
                replayed: true,
                ..outcome
            });
        }

        let result = self.admit(&command);
        self.client_orders.insert(
            key,
            ClientOrderRecord {
                command,
                result: result.clone(),
            },
        );
        result
    }

    fn admit(&mut self, command: &PlaceCommand) -> Result<PlaceOutcome, PlaceReject> {
        let engine = self
            .markets
            .get_mut(&command.market_id)
            .ok_or(RejectCode::UnknownMarket)?;
        let candidate = Order {
            id: OrderId(self.next_order_id),
            account_id: command.account_id,
            client_order_id: command.client_order_id.clone(),
            market_id: command.market_id,
            config_version: engine.config().config_version,
            side: command.side,
            time_in_force: command.time_in_force,
            price: command.price,
            quantity: command.quantity,
            filled: QtyLots(0),
            status: OrderStatus::New,
        };
        // Rejections are decided before an ID is allocated, so they consume none.
        engine.validate(command.order_type, &candidate)?;
        let next = self
            .next_order_id
            .checked_add(1)
            .ok_or(RejectCode::AmountOutOfRange)?;

        let order_id = candidate.id;
        let trades = engine.place(candidate)?;
        self.next_order_id = next;
        let order = engine
            .order_for(command.account_id, order_id)
            .map(|(order, _)| order)
            .ok_or(RejectCode::InvalidRequest)?;
        self.order_markets.insert(order_id, command.market_id);
        Ok(PlaceOutcome {
            order,
            trades,
            replayed: false,
        })
    }

    /// Cancels an order in the named market. An order in another market, or
    /// owned by another account, is reported as `order_not_found`.
    pub fn cancel(
        &mut self,
        account_id: AccountId,
        market_id: MarketId,
        order_id: OrderId,
    ) -> Result<CancelOutcome, CancelError> {
        let engine = self.markets.get_mut(&market_id).ok_or(CancelError {
            code: RejectCode::UnknownMarket,
            order: None,
        })?;
        if self.order_markets.get(&order_id) != Some(&market_id) {
            return Err(CancelError {
                code: RejectCode::OrderNotFound,
                order: None,
            });
        }
        engine.cancel(account_id, order_id)
    }

    /// The order and its fills, if it exists and belongs to `account_id`.
    pub fn order(&self, account_id: AccountId, order_id: OrderId) -> Option<(Order, Vec<Trade>)> {
        let market_id = self.order_markets.get(&order_id)?;
        self.markets.get(market_id)?.order_for(account_id, order_id)
    }

    pub fn depth(&self, market_id: MarketId, levels: usize) -> Result<BookDepth, RejectCode> {
        Ok(self.market(market_id)?.depth(levels))
    }

    pub fn resting_orders(&self, market_id: MarketId) -> Result<Vec<Order>, RejectCode> {
        Ok(self.market(market_id)?.resting_orders())
    }
}
