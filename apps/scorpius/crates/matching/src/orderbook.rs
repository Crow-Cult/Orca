use std::collections::{BTreeMap, VecDeque};

use scorpius_core::{OrderId, PriceTicks, Side};

/// Price-time priority queues of resting order IDs for one market. Order state
/// lives in the market engine; the book only orders the IDs.
#[derive(Debug, Clone, Default)]
pub struct OrderBook {
    bids: BTreeMap<PriceTicks, VecDeque<OrderId>>,
    asks: BTreeMap<PriceTicks, VecDeque<OrderId>>,
}

impl OrderBook {
    pub fn new() -> Self {
        Self::default()
    }

    fn side_mut(&mut self, side: Side) -> &mut BTreeMap<PriceTicks, VecDeque<OrderId>> {
        match side {
            Side::Buy => &mut self.bids,
            Side::Sell => &mut self.asks,
        }
    }

    pub fn push(&mut self, side: Side, price: PriceTicks, order_id: OrderId) {
        self.side_mut(side)
            .entry(price)
            .or_default()
            .push_back(order_id);
    }

    /// Removes an order from its level; returns whether it was present.
    pub fn remove(&mut self, side: Side, price: PriceTicks, order_id: OrderId) -> bool {
        let levels = self.side_mut(side);
        let Some(queue) = levels.get_mut(&price) else {
            return false;
        };
        let before = queue.len();
        queue.retain(|id| *id != order_id);
        let removed = queue.len() != before;
        if queue.is_empty() {
            levels.remove(&price);
        }
        removed
    }

    /// Best resting order on `side` (highest bid or lowest ask) with its price.
    pub fn best(&self, side: Side) -> Option<(PriceTicks, OrderId)> {
        let level = match side {
            Side::Buy => self.bids.iter().next_back(),
            Side::Sell => self.asks.iter().next(),
        };
        level.and_then(|(price, queue)| queue.front().map(|id| (*price, *id)))
    }

    /// Price levels, best first: bids descending, asks ascending.
    pub fn levels(&self, side: Side) -> Vec<(PriceTicks, Vec<OrderId>)> {
        let collect = |(price, queue): (&PriceTicks, &VecDeque<OrderId>)| {
            (*price, queue.iter().copied().collect())
        };
        match side {
            Side::Buy => self.bids.iter().rev().map(collect).collect(),
            Side::Sell => self.asks.iter().map(collect).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bids.is_empty() && self.asks.is_empty()
    }
}
