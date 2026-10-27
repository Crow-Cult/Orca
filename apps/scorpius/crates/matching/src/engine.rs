use std::collections::HashMap;

use scorpius_core::market_config::check_supported;
use scorpius_core::{
    AccountId, AtomicAmount, MarketConfig, MarketId, MarketTradeId, Order, OrderId, OrderStatus,
    OrderType, PriceTicks, QtyLots, RejectCode, Side, TradeId,
};

use crate::orderbook::OrderBook;

/// One match between a resting (maker) order and an incoming (taker) order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub trade_id: MarketTradeId,
    pub maker_order_id: OrderId,
    pub taker_order_id: OrderId,
    pub buyer_account_id: AccountId,
    pub seller_account_id: AccountId,
    pub taker_side: Side,
    /// Maker's price.
    pub price: PriceTicks,
    pub quantity: QtyLots,
    /// Quote atomic units, from the market's `notional_unit`.
    pub notional: AtomicAmount,
}

impl Trade {
    pub fn market_id(&self) -> MarketId {
        self.trade_id.market_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelOutcome {
    Cancelled {
        order: Order,
        cancelled: QtyLots,
    },
    /// Repeat of an earlier cancel: same final state, nothing released twice.
    AlreadyCancelled {
        order: Order,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelError {
    pub code: RejectCode,
    /// Present for `order_not_open`, so callers can report the final status.
    pub order: Option<Order>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookDepth {
    pub bids: Vec<(PriceTicks, QtyLots)>,
    pub asks: Vec<(PriceTicks, QtyLots)>,
}

/// The single matching writer for one market. Orders from other markets are
/// rejected, so books never interact.
#[derive(Debug, Clone)]
pub struct MarketEngine {
    config: MarketConfig,
    book: OrderBook,
    orders: HashMap<OrderId, Order>,
    trades: Vec<Trade>,
    fills_by_order: HashMap<OrderId, Vec<usize>>,
    next_trade_seq: u64,
}

impl MarketEngine {
    pub fn new(config: MarketConfig) -> Self {
        Self {
            config,
            book: OrderBook::new(),
            orders: HashMap::new(),
            trades: Vec::new(),
            fills_by_order: HashMap::new(),
            next_trade_seq: 1,
        }
    }

    pub fn config(&self) -> &MarketConfig {
        &self.config
    }

    pub fn market_id(&self) -> MarketId {
        self.config.market_id
    }

    /// Checks a command against this market's rules without mutating anything.
    pub fn validate(&self, order_type: OrderType, order: &Order) -> Result<(), RejectCode> {
        if order.market_id != self.config.market_id {
            return Err(RejectCode::UnknownMarket);
        }
        self.config.ensure_accepting()?;
        check_supported(order_type, order.time_in_force)?;
        self.config
            .validate_ticks(order.side, order.price, order.quantity)?;
        Ok(())
    }

    /// Admits a validated limit GTC order, matches it with price-time priority
    /// and rests any remainder.
    pub fn place(&mut self, mut taker: Order) -> Result<Vec<Trade>, RejectCode> {
        self.validate(OrderType::Limit, &taker)?;
        if taker.config_version != self.config.config_version
            || taker.filled.0 != 0
            || taker.status != OrderStatus::New
            || self.orders.contains_key(&taker.id)
        {
            return Err(RejectCode::InvalidRequest);
        }
        // Every fill price is within [min_price, max_price] and every fill
        // quantity is at most the taker's, so this bounds every fill notional.
        self.config
            .notional(self.config.max_price, taker.quantity)
            .map_err(|_| RejectCode::AmountOutOfRange)?;

        let maker_side = match taker.side {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        };
        let mut trades = Vec::new();

        while taker.remaining().0 > 0 {
            let Some((level_price, maker_id)) = self.book.best(maker_side) else {
                break;
            };
            let crosses = match taker.side {
                Side::Buy => level_price <= taker.price,
                Side::Sell => level_price >= taker.price,
            };
            if !crosses {
                break;
            }
            let Some(maker) = self.orders.get_mut(&maker_id) else {
                self.book.remove(maker_side, level_price, maker_id);
                continue;
            };

            let quantity = QtyLots(taker.remaining().0.min(maker.remaining().0));
            let notional = self
                .config
                .notional(level_price, quantity)
                .map_err(|_| RejectCode::AmountOutOfRange)?;
            let trade_seq = self.next_trade_seq;
            self.next_trade_seq = trade_seq
                .checked_add(1)
                .ok_or(RejectCode::AmountOutOfRange)?;

            maker.filled = QtyLots(maker.filled.0 + quantity.0);
            maker.status = fill_status(maker);
            if maker.status == OrderStatus::Filled {
                self.book.remove(maker_side, level_price, maker_id);
            }
            taker.filled = QtyLots(taker.filled.0 + quantity.0);
            taker.status = fill_status(&taker);

            let (buyer_account_id, seller_account_id) = match taker.side {
                Side::Buy => (taker.account_id, maker.account_id),
                Side::Sell => (maker.account_id, taker.account_id),
            };
            let trade = Trade {
                trade_id: MarketTradeId {
                    market_id: self.config.market_id,
                    trade_seq: TradeId(trade_seq),
                },
                maker_order_id: maker_id,
                taker_order_id: taker.id,
                buyer_account_id,
                seller_account_id,
                taker_side: taker.side,
                price: level_price,
                quantity,
                notional,
            };
            let index = self.trades.len();
            self.trades.push(trade.clone());
            self.fills_by_order.entry(maker_id).or_default().push(index);
            self.fills_by_order.entry(taker.id).or_default().push(index);
            trades.push(trade);
        }

        if taker.remaining().0 > 0 {
            self.book.push(taker.side, taker.price, taker.id);
        }
        self.orders.insert(taker.id, taker);
        Ok(trades)
    }

    /// Cancels an open order owned by `account_id`. Another account's order is
    /// indistinguishable from an unknown one.
    pub fn cancel(
        &mut self,
        account_id: AccountId,
        order_id: OrderId,
    ) -> Result<CancelOutcome, CancelError> {
        let not_found = CancelError {
            code: RejectCode::OrderNotFound,
            order: None,
        };
        self.config
            .ensure_accepting()
            .map_err(|code| CancelError { code, order: None })?;
        let Some(order) = self.orders.get_mut(&order_id) else {
            return Err(not_found);
        };
        if order.account_id != account_id {
            return Err(not_found);
        }
        match order.status {
            OrderStatus::Cancelled => Ok(CancelOutcome::AlreadyCancelled {
                order: order.clone(),
            }),
            OrderStatus::Filled => Err(CancelError {
                code: RejectCode::OrderNotOpen,
                order: Some(order.clone()),
            }),
            OrderStatus::New | OrderStatus::PartiallyFilled => {
                let cancelled = order.remaining();
                self.book.remove(order.side, order.price, order_id);
                order.status = OrderStatus::Cancelled;
                Ok(CancelOutcome::Cancelled {
                    order: order.clone(),
                    cancelled,
                })
            }
        }
    }

    /// The order and its fills, if it exists and belongs to `account_id`.
    pub fn order_for(
        &self,
        account_id: AccountId,
        order_id: OrderId,
    ) -> Option<(Order, Vec<Trade>)> {
        let order = self.orders.get(&order_id)?;
        if order.account_id != account_id {
            return None;
        }
        let fills = self
            .fills_by_order
            .get(&order_id)
            .map(|indexes| indexes.iter().map(|i| self.trades[*i].clone()).collect())
            .unwrap_or_default();
        Some((order.clone(), fills))
    }

    /// Aggregated resting lots per price level, best first; `levels == 0`
    /// returns every level.
    pub fn depth(&self, levels: usize) -> BookDepth {
        let aggregate = |side: Side| {
            let all = self.book.levels(side).into_iter().map(|(price, ids)| {
                let lots = ids
                    .iter()
                    .filter_map(|id| self.orders.get(id))
                    .fold(0u64, |sum, o| sum.saturating_add(o.remaining().0));
                (price, QtyLots(lots))
            });
            if levels == 0 {
                all.collect()
            } else {
                all.take(levels).collect()
            }
        };
        BookDepth {
            bids: aggregate(Side::Buy),
            asks: aggregate(Side::Sell),
        }
    }

    /// Resting orders in book priority order: bids best first, then asks.
    pub fn resting_orders(&self) -> Vec<Order> {
        [Side::Buy, Side::Sell]
            .into_iter()
            .flat_map(|side| self.book.levels(side))
            .flat_map(|(_, ids)| ids)
            .filter_map(|id| self.orders.get(&id).cloned())
            .collect()
    }

    pub fn trades(&self) -> &[Trade] {
        &self.trades
    }
}

fn fill_status(order: &Order) -> OrderStatus {
    if order.remaining().0 == 0 {
        OrderStatus::Filled
    } else {
        OrderStatus::PartiallyFilled
    }
}
