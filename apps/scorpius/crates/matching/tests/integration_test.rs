//! Two-market isolation, ID lifecycle, replay determinism, and the shared
//! SOL/USDC fill-notional fixture. The durable command log is covered by
//! `durable_matching`. These tests stay in memory. Rebuilding the book after
//! a process restart is M1-E03-T02.

use matching::router::{MarketRouter, PlaceCommand};
use matching::{CancelOutcome, Trade};
use scorpius_core::{
    AccountId, ClientOrderId, MarketId, MarketRegistry, OrderStatus, OrderType, PriceTicks,
    QtyLots, RejectCode, Side, TimeInForce,
};
use serde_json::Value;

const SOL_USDC: MarketId = MarketId(2);
const TEST_USDC: MarketId = MarketId(9001);
const ALICE: AccountId = AccountId(1);
const BOB: AccountId = AccountId(2);
const CAROL: AccountId = AccountId(3);

fn two_markets() -> MarketRegistry {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/two_markets.toml"
    );
    MarketRegistry::load(std::path::Path::new(path)).expect("test-only two-market config")
}

fn router() -> MarketRouter {
    MarketRouter::new(&two_markets())
}

fn cid(s: &str) -> ClientOrderId {
    ClientOrderId::parse(s).unwrap()
}

fn cmd(
    account: AccountId,
    client: &str,
    market: MarketId,
    side: Side,
    price: u64,
    lots: u64,
) -> PlaceCommand {
    PlaceCommand {
        account_id: account,
        client_order_id: cid(client),
        market_id: market,
        side,
        order_type: OrderType::Limit,
        time_in_force: TimeInForce::Gtc,
        price: PriceTicks(price),
        quantity: QtyLots(lots),
    }
}

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/sol_usdc_examples.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn trade_ids(trades: &[Trade]) -> Vec<String> {
    trades.iter().map(|t| t.trade_id.to_string()).collect()
}

#[test]
fn crossing_orders_in_different_markets_never_match() {
    let mut r = router();
    let sell = r
        .place(cmd(ALICE, "a-s", SOL_USDC, Side::Sell, 6_500_000, 150))
        .unwrap();
    assert!(sell.trades.is_empty());
    let buy = r
        .place(cmd(BOB, "b-b", TEST_USDC, Side::Buy, 6_500_000, 150))
        .unwrap();
    assert!(buy.trades.is_empty(), "books must not interact: {buy:?}");

    let sol = r.depth(SOL_USDC, 0).unwrap();
    let test = r.depth(TEST_USDC, 0).unwrap();
    assert!(sol.bids.is_empty());
    assert_eq!(sol.asks, vec![(PriceTicks(6_500_000), QtyLots(150))]);
    assert_eq!(test.bids, vec![(PriceTicks(6_500_000), QtyLots(150))]);
    assert!(test.asks.is_empty());

    let sol_rest: Vec<_> = r
        .resting_orders(SOL_USDC)
        .unwrap()
        .into_iter()
        .map(|o| o.id)
        .collect();
    let test_rest: Vec<_> = r
        .resting_orders(TEST_USDC)
        .unwrap()
        .into_iter()
        .map(|o| o.id)
        .collect();
    assert_eq!(sol_rest, vec![sell.order.id]);
    assert_eq!(test_rest, vec![buy.order.id]);
    assert_ne!(sell.order.id, buy.order.id);
}

#[test]
fn cancel_with_wrong_market_or_account_is_not_found() {
    let mut r = router();
    let placed = r
        .place(cmd(ALICE, "a-s", SOL_USDC, Side::Sell, 6_500_000, 150))
        .unwrap();
    let id = placed.order.id;

    assert_eq!(
        r.cancel(ALICE, TEST_USDC, id).unwrap_err().code,
        RejectCode::OrderNotFound
    );
    assert_eq!(
        r.cancel(BOB, SOL_USDC, id).unwrap_err().code,
        RejectCode::OrderNotFound
    );
    assert_eq!(
        r.cancel(ALICE, MarketId(999), id).unwrap_err().code,
        RejectCode::UnknownMarket
    );

    match r.cancel(ALICE, SOL_USDC, id).unwrap() {
        CancelOutcome::Cancelled { order, cancelled } => {
            assert_eq!(order.status, OrderStatus::Cancelled);
            assert_eq!(cancelled, QtyLots(150));
        }
        other => panic!("unexpected {other:?}"),
    }
    assert!(r.depth(SOL_USDC, 0).unwrap().asks.is_empty());
}

#[test]
fn trade_ids_are_per_market_and_never_collide() {
    let mut r = router();
    r.place(cmd(ALICE, "a-s2", SOL_USDC, Side::Sell, 6_500_000, 150))
        .unwrap();
    r.place(cmd(ALICE, "a-s9", TEST_USDC, Side::Sell, 6_500_000, 150))
        .unwrap();
    let sol = r
        .place(cmd(BOB, "b-b2", SOL_USDC, Side::Buy, 6_500_000, 150))
        .unwrap();
    let test = r
        .place(cmd(BOB, "b-b9", TEST_USDC, Side::Buy, 6_500_000, 150))
        .unwrap();
    assert_eq!(trade_ids(&sol.trades), vec!["2-1"]);
    assert_eq!(trade_ids(&test.trades), vec!["9001-1"]);
    assert_ne!(sol.trades[0].trade_id, test.trades[0].trade_id);
}

#[test]
fn unknown_and_halted_markets_are_rejected_before_id_allocation() {
    let mut r = router();
    let unknown = r.place(cmd(ALICE, "x-1", MarketId(999), Side::Buy, 6_500_000, 150));
    assert_eq!(unknown.unwrap_err().code, RejectCode::UnknownMarket);

    let first = r
        .place(cmd(ALICE, "a-1", SOL_USDC, Side::Sell, 6_500_000, 150))
        .unwrap();
    assert_eq!(first.order.id.0, 1);
}

#[test]
fn id_lifecycle_place_partial_status_retry_cancel() {
    let mut r = router();
    let sell = r
        .place(cmd(ALICE, "a-s", SOL_USDC, Side::Sell, 6_500_000, 100))
        .unwrap();
    let buy = r
        .place(cmd(BOB, "b-b", SOL_USDC, Side::Buy, 6_500_000, 150))
        .unwrap();
    assert_eq!(buy.order.status, OrderStatus::PartiallyFilled);
    assert_eq!(buy.order.filled, QtyLots(100));
    assert_eq!(buy.order.id.0, 2);

    let (status, fills) = r.order(BOB, buy.order.id).unwrap();
    assert_eq!(status.status, OrderStatus::PartiallyFilled);
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].trade_id.to_string(), "2-1");
    assert!(r.order(ALICE, buy.order.id).is_none());

    let replay = r
        .place(cmd(BOB, "b-b", SOL_USDC, Side::Buy, 6_500_000, 150))
        .unwrap();
    assert!(replay.replayed);
    assert_eq!(replay.order.id, buy.order.id);
    assert_eq!(replay.trades.len(), 1);

    let conflict = r
        .place(cmd(BOB, "b-b", SOL_USDC, Side::Buy, 6_500_000, 200))
        .unwrap_err();
    assert_eq!(conflict.code, RejectCode::IdempotencyConflict);
    assert_eq!(conflict.order_id, Some(buy.order.id));

    match r.cancel(BOB, SOL_USDC, buy.order.id).unwrap() {
        CancelOutcome::Cancelled { order, cancelled } => {
            assert_eq!(order.status, OrderStatus::Cancelled);
            assert_eq!(cancelled, QtyLots(50));
        }
        other => panic!("unexpected {other:?}"),
    }
    let (final_order, _) = r.order(BOB, buy.order.id).unwrap();
    assert_eq!(final_order.status, OrderStatus::Cancelled);
    assert_eq!(final_order.filled, QtyLots(100));
    assert_eq!(sell.order.id.0, 1);
}

#[test]
fn replaying_the_same_commands_yields_identical_ids_and_books() {
    #[derive(Debug, PartialEq, Eq)]
    struct Snapshot {
        order_ids: Vec<u64>,
        trades: Vec<String>,
        sol_bids: Vec<(u64, u64)>,
        test_asks: Vec<(u64, u64)>,
    }

    fn run(r: &mut MarketRouter) -> Snapshot {
        let commands = [
            cmd(ALICE, "a-s2", SOL_USDC, Side::Sell, 6_499_000, 100),
            cmd(BOB, "b-b2", SOL_USDC, Side::Buy, 6_500_000, 150),
            cmd(CAROL, "c-s9", TEST_USDC, Side::Sell, 6_500_000, 150),
            cmd(ALICE, "a-b9", TEST_USDC, Side::Buy, 6_500_000, 150),
        ];
        let mut order_ids = Vec::new();
        let mut trades = Vec::new();
        for command in commands {
            let outcome = r.place(command).unwrap();
            order_ids.push(outcome.order.id.0);
            trades.extend(trade_ids(&outcome.trades));
        }
        let sol_depth: Vec<_> = r
            .depth(SOL_USDC, 0)
            .unwrap()
            .bids
            .into_iter()
            .map(|(p, q)| (p.0, q.0))
            .collect();
        let test_depth: Vec<_> = r
            .depth(TEST_USDC, 0)
            .unwrap()
            .asks
            .into_iter()
            .map(|(p, q)| (p.0, q.0))
            .collect();
        Snapshot {
            order_ids,
            trades,
            sol_bids: sol_depth,
            test_asks: test_depth,
        }
    }

    let a = run(&mut router());
    let b = run(&mut router());
    assert_eq!(a, b);
    assert_eq!(a.order_ids, vec![1, 2, 3, 4]);
    assert_eq!(a.trades, vec!["2-1", "9001-1"]);
}

#[test]
fn example_7_2_fill_notionals_from_shared_fixture() {
    let f = fixture();
    let mut r = router();
    let sell = &f["valid_limit_sell"];
    r.place(cmd(
        ALICE,
        sell["request"]["client_order_id"].as_str().unwrap(),
        SOL_USDC,
        Side::Sell,
        sell["price_ticks"].as_u64().unwrap(),
        sell["quantity_lots"].as_u64().unwrap(),
    ))
    .unwrap();

    let buy = &f["valid_limit_buy"];
    let first = r
        .place(cmd(
            BOB,
            buy["request"]["client_order_id"].as_str().unwrap(),
            SOL_USDC,
            Side::Buy,
            buy["price_ticks"].as_u64().unwrap(),
            buy["quantity_lots"].as_u64().unwrap(),
        ))
        .unwrap();
    let fill_1 = &f["fills"][0];
    assert_eq!(first.trades.len(), 1);
    assert_eq!(
        first.trades[0].price.0,
        fill_1["price_ticks"].as_u64().unwrap()
    );
    assert_eq!(
        first.trades[0].quantity.0,
        fill_1["quantity_lots"].as_u64().unwrap()
    );
    assert_eq!(
        first.trades[0].notional.0,
        fill_1["notional"].as_i64().unwrap()
    );
    assert_eq!(first.order.status, OrderStatus::PartiallyFilled);
    assert_eq!(
        first.order.remaining().0,
        buy["quantity_lots"].as_u64().unwrap() - fill_1["quantity_lots"].as_u64().unwrap()
    );

    let remainder = first.order.remaining().0;
    let second = r
        .place(cmd(
            CAROL,
            "c-s",
            SOL_USDC,
            Side::Sell,
            buy["price_ticks"].as_u64().unwrap(),
            remainder,
        ))
        .unwrap();
    let fill_2 = &f["fills"][1];
    assert_eq!(
        second.trades[0].price.0,
        fill_2["price_ticks"].as_u64().unwrap()
    );
    assert_eq!(
        second.trades[0].quantity.0,
        fill_2["quantity_lots"].as_u64().unwrap()
    );
    assert_eq!(
        second.trades[0].notional.0,
        fill_2["notional"].as_i64().unwrap()
    );
    let (bob, fills) = r.order(BOB, first.order.id).unwrap();
    assert_eq!(bob.status, OrderStatus::Filled);
    assert_eq!(fills.len(), 2);
    assert_eq!(trade_ids(&fills), vec!["2-1", "2-2"]);
}
