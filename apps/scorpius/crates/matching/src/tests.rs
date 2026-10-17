//! `MarketEngine` unit tests on the served SOL/USDC configuration. Prices are
//! ticks (0.01 USDC) and quantities lots (0.0001 SOL); 65000.00 = 6_500_000.

#[cfg(test)]
mod engine_tests {
    use scorpius_core::{
        AccountId, ClientOrderId, MarketId, MarketRegistry, Order, OrderId, OrderStatus, OrderType,
        PriceTicks, QtyLots, RejectCode, Side, TimeInForce,
    };

    use crate::engine::{CancelOutcome, MarketEngine};

    const SOL_USDC: MarketId = MarketId(2);
    const ALICE: AccountId = AccountId(1);
    const BOB: AccountId = AccountId(2);
    const CAROL: AccountId = AccountId(3);

    fn engine() -> MarketEngine {
        let registry = MarketRegistry::load(std::path::Path::new(
            scorpius_core::market_config::DEFAULT_MARKETS_CONFIG,
        ))
        .expect("served config is valid");
        MarketEngine::new(registry.get(SOL_USDC).unwrap().clone())
    }

    fn order(id: u64, account: AccountId, side: Side, price: u64, lots: u64) -> Order {
        Order {
            id: OrderId(id),
            account_id: account,
            client_order_id: ClientOrderId::parse(&format!("c-{id}")).unwrap(),
            market_id: SOL_USDC,
            config_version: 1,
            side,
            time_in_force: TimeInForce::Gtc,
            price: PriceTicks(price),
            quantity: QtyLots(lots),
            filled: QtyLots(0),
            status: OrderStatus::New,
        }
    }

    fn status(engine: &MarketEngine, account: AccountId, id: u64) -> (OrderStatus, u64) {
        let (order, _) = engine.order_for(account, OrderId(id)).unwrap();
        (order.status, order.filled.0)
    }

    #[test]
    fn same_price_full_match() {
        let mut e = engine();
        assert!(e
            .place(order(1, ALICE, Side::Sell, 6_500_000, 150))
            .unwrap()
            .is_empty());
        let trades = e.place(order(2, BOB, Side::Buy, 6_500_000, 150)).unwrap();
        assert_eq!(trades.len(), 1);
        let t = &trades[0];
        assert_eq!(t.trade_id.to_string(), "2-1");
        assert_eq!(t.market_id(), SOL_USDC);
        assert_eq!(
            (t.maker_order_id, t.taker_order_id),
            (OrderId(1), OrderId(2))
        );
        assert_eq!((t.buyer_account_id, t.seller_account_id), (BOB, ALICE));
        assert_eq!(t.taker_side, Side::Buy);
        assert_eq!(
            (t.price.0, t.quantity.0, t.notional.0),
            (6_500_000, 150, 975_000_000)
        );
        assert_eq!(status(&e, ALICE, 1), (OrderStatus::Filled, 150));
        assert_eq!(status(&e, BOB, 2), (OrderStatus::Filled, 150));
        assert!(e.depth(0).bids.is_empty() && e.depth(0).asks.is_empty());
    }

    #[test]
    fn partial_fill_rests_remainder() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        let trades = e.place(order(2, BOB, Side::Buy, 6_500_000, 150)).unwrap();
        assert_eq!(trades[0].quantity, QtyLots(100));
        assert_eq!(status(&e, BOB, 2), (OrderStatus::PartiallyFilled, 100));
        let depth = e.depth(0);
        assert_eq!(depth.bids, vec![(PriceTicks(6_500_000), QtyLots(50))]);
        assert!(depth.asks.is_empty());
    }

    #[test]
    fn executes_at_maker_price() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_499_000, 100))
            .unwrap();
        let buy = e.place(order(2, BOB, Side::Buy, 6_500_000, 100)).unwrap();
        assert_eq!(buy[0].price, PriceTicks(6_499_000));
        assert_eq!(buy[0].notional.0, 649_900_000);

        e.place(order(3, ALICE, Side::Buy, 6_501_000, 100)).unwrap();
        let sell = e
            .place(order(4, CAROL, Side::Sell, 6_400_000, 100))
            .unwrap();
        assert_eq!(sell[0].price, PriceTicks(6_501_000));
        assert_eq!(sell[0].taker_side, Side::Sell);
        assert_eq!(
            (sell[0].buyer_account_id, sell[0].seller_account_id),
            (ALICE, CAROL)
        );
    }

    #[test]
    fn non_crossing_orders_rest() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_100, 100))
            .unwrap();
        assert!(e
            .place(order(2, BOB, Side::Buy, 6_500_000, 100))
            .unwrap()
            .is_empty());
        let depth = e.depth(0);
        assert_eq!(depth.bids, vec![(PriceTicks(6_500_000), QtyLots(100))]);
        assert_eq!(depth.asks, vec![(PriceTicks(6_500_100), QtyLots(100))]);
    }

    #[test]
    fn time_priority_within_level() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        e.place(order(2, CAROL, Side::Sell, 6_500_000, 100))
            .unwrap();
        let trades = e.place(order(3, BOB, Side::Buy, 6_500_000, 150)).unwrap();
        let makers: Vec<_> = trades
            .iter()
            .map(|t| (t.maker_order_id.0, t.quantity.0))
            .collect();
        assert_eq!(makers, vec![(1, 100), (2, 50)]);
        assert_eq!(status(&e, CAROL, 2), (OrderStatus::PartiallyFilled, 50));
    }

    #[test]
    fn price_priority_and_multi_level_sweep() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_200, 100))
            .unwrap();
        e.place(order(2, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        e.place(order(3, CAROL, Side::Sell, 6_500_100, 100))
            .unwrap();
        let trades = e.place(order(4, BOB, Side::Buy, 6_500_150, 250)).unwrap();
        let fills: Vec<_> = trades
            .iter()
            .map(|t| (t.maker_order_id.0, t.price.0))
            .collect();
        assert_eq!(fills, vec![(2, 6_500_000), (3, 6_500_100)]);
        let seqs: Vec<_> = trades.iter().map(|t| t.trade_id.to_string()).collect();
        assert_eq!(seqs, vec!["2-1", "2-2"]);
        let depth = e.depth(0);
        assert_eq!(depth.bids, vec![(PriceTicks(6_500_150), QtyLots(50))]);
        assert_eq!(depth.asks, vec![(PriceTicks(6_500_200), QtyLots(100))]);
        assert_eq!(e.depth(1).asks.len(), 1);
    }

    #[test]
    fn depth_aggregates_and_orders_levels_best_first() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Buy, 6_400_000, 100)).unwrap();
        e.place(order(2, BOB, Side::Buy, 6_400_000, 200)).unwrap();
        e.place(order(3, BOB, Side::Buy, 6_450_000, 100)).unwrap();
        let depth = e.depth(0);
        assert_eq!(
            depth.bids,
            vec![
                (PriceTicks(6_450_000), QtyLots(100)),
                (PriceTicks(6_400_000), QtyLots(300))
            ]
        );
        let resting: Vec<_> = e.resting_orders().iter().map(|o| o.id.0).collect();
        assert_eq!(resting, vec![3, 1, 2]);
    }

    #[test]
    fn cancel_lifecycle() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        e.place(order(2, BOB, Side::Buy, 6_500_000, 40)).unwrap();

        let other = e.cancel(BOB, OrderId(1)).unwrap_err();
        assert_eq!((other.code, other.order), (RejectCode::OrderNotFound, None));
        assert_eq!(
            e.cancel(ALICE, OrderId(99)).unwrap_err().code,
            RejectCode::OrderNotFound
        );

        match e.cancel(ALICE, OrderId(1)).unwrap() {
            CancelOutcome::Cancelled { order, cancelled } => {
                assert_eq!(cancelled, QtyLots(60));
                assert_eq!(
                    (order.status, order.filled),
                    (OrderStatus::Cancelled, QtyLots(40))
                );
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            e.cancel(ALICE, OrderId(1)).unwrap(),
            CancelOutcome::AlreadyCancelled { .. }
        ));
        assert!(e.depth(0).asks.is_empty());

        let filled = e.cancel(BOB, OrderId(2)).unwrap_err();
        assert_eq!(filled.code, RejectCode::OrderNotOpen);
        assert_eq!(filled.order.unwrap().status, OrderStatus::Filled);

        // A cancelled maker is never matched.
        assert!(e
            .place(order(3, CAROL, Side::Buy, 6_500_000, 60))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn fills_are_reported_per_order() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        e.place(order(2, BOB, Side::Buy, 6_500_000, 30)).unwrap();
        e.place(order(3, CAROL, Side::Buy, 6_500_000, 30)).unwrap();
        let (_, maker_fills) = e.order_for(ALICE, OrderId(1)).unwrap();
        assert_eq!(maker_fills.len(), 2);
        let (_, bob_fills) = e.order_for(BOB, OrderId(2)).unwrap();
        assert_eq!(bob_fills.len(), 1);
        assert_eq!(bob_fills[0].trade_id.to_string(), "2-1");
        assert!(e.order_for(BOB, OrderId(1)).is_none());
        assert_eq!(e.trades().len(), 2);
    }

    #[test]
    fn boundary_rejections_leave_state_unchanged() {
        let mut e = engine();
        let cases = [
            (
                order(1, ALICE, Side::Buy, 99, 100_000),
                RejectCode::PriceOutOfBand,
            ),
            (
                order(1, ALICE, Side::Buy, 1_000_000_001, 1),
                RejectCode::PriceOutOfBand,
            ),
            (
                order(1, ALICE, Side::Buy, 6_500_000, 10_000_001),
                RejectCode::QuantityOutOfRange,
            ),
            (
                order(1, ALICE, Side::Buy, 6_500_000, 0),
                RejectCode::QuantityOutOfRange,
            ),
            (
                order(1, ALICE, Side::Buy, 100, 99_999),
                RejectCode::BelowMinNotional,
            ),
        ];
        for (o, code) in cases {
            assert_eq!(e.place(o), Err(code));
        }
        let mut wrong_market = order(1, ALICE, Side::Buy, 6_500_000, 150);
        wrong_market.market_id = MarketId(9001);
        assert_eq!(e.place(wrong_market), Err(RejectCode::UnknownMarket));
        let mut ioc = order(1, ALICE, Side::Buy, 6_500_000, 150);
        ioc.time_in_force = TimeInForce::Ioc;
        assert_eq!(e.place(ioc), Err(RejectCode::UnsupportedOrderType));
        assert_eq!(
            e.validate(
                OrderType::Market,
                &order(1, ALICE, Side::Buy, 6_500_000, 150)
            ),
            Err(RejectCode::UnsupportedOrderType)
        );
        let mut stale = order(1, ALICE, Side::Buy, 6_500_000, 150);
        stale.config_version = 2;
        assert_eq!(e.place(stale), Err(RejectCode::InvalidRequest));

        assert!(e.trades().is_empty() && e.resting_orders().is_empty());

        // Exact bounds are accepted.
        e.place(order(1, ALICE, Side::Buy, 100, 100_000)).unwrap();
        e.place(order(2, ALICE, Side::Sell, 1_000_000_000, 10_000_000))
            .unwrap();
        assert_eq!(
            e.place(order(2, BOB, Side::Buy, 6_500_000, 150)),
            Err(RejectCode::InvalidRequest),
            "duplicate order id"
        );
    }

    #[test]
    fn max_size_fill_notional_fits() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 1_000_000_000, 10_000_000))
            .unwrap();
        let trades = e
            .place(order(2, BOB, Side::Buy, 1_000_000_000, 10_000_000))
            .unwrap();
        assert_eq!(trades[0].notional.0, 10_000_000_000_000_000);
    }

    #[test]
    fn halted_market_rejects_place_and_cancel() {
        let mut e = engine();
        e.place(order(1, ALICE, Side::Sell, 6_500_000, 100))
            .unwrap();
        let mut halted = e.config().clone();
        halted.status = scorpius_core::MarketStatus::Halted;
        let mut h = MarketEngine::new(halted);
        assert_eq!(
            h.place(order(1, ALICE, Side::Sell, 6_500_000, 100)),
            Err(RejectCode::MarketHalted)
        );
        assert_eq!(
            h.cancel(ALICE, OrderId(1)).unwrap_err().code,
            RejectCode::MarketHalted
        );
    }
}
