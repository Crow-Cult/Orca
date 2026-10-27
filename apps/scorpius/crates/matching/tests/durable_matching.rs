//! Durable matching log against the isolated test database.
//!
//! `TEST_MUTEX` serializes tests that share streams `matching:9001`. Holding
//! it across awaits is intentional. A new process does not rebuild the book;
//! that is M1-E03-T02.

#![allow(clippy::await_holding_lock)]

use std::sync::Mutex;

use matching::durable::{database_name, DurableError, DurableMatcher};
use matching::engine::CancelOutcome;
use matching::migrate::{apply_migrations, default_migrations_dir};
use matching::router::{MarketRouter, PlaceCommand};
use scorpius_core::{
    AccountId, ClientOrderId, MarketId, MarketRegistry, Order, OrderId, OrderType, PriceTicks,
    QtyLots, RejectCode, Side, TimeInForce,
};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

static TEST_MUTEX: Mutex<()> = Mutex::new(());

const MARKET: MarketId = MarketId(9001);
const MAKER: AccountId = AccountId(8_803_010);
const TAKER: AccountId = AccountId(8_803_011);
const FIRST_ORDER: u64 = 9_003_010_001;
const PRICE: u64 = 6_500_000;
const LOTS: u64 = 150;

struct Counts {
    events: i64,
    keys: i64,
    outbox: i64,
}

fn database_url() -> String {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test".to_string()
    });
    let name = database_name(&url);
    assert!(
        name.ends_with("_test"),
        "refusing to run durable matching tests against '{name}'"
    );
    url
}

fn registry() -> MarketRegistry {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/two_markets.toml"
    );
    MarketRegistry::load(std::path::Path::new(path)).expect("test-only two-market config")
}

fn router_at(next_order_id: u64) -> MarketRouter {
    MarketRouter::with_next_order_id(&registry(), next_order_id)
}

fn command(account: AccountId, client: &str, side: Side, price: u64, lots: u64) -> PlaceCommand {
    PlaceCommand {
        account_id: account,
        client_order_id: ClientOrderId::parse(client).unwrap(),
        market_id: MARKET,
        side,
        order_type: OrderType::Limit,
        time_in_force: TimeInForce::Gtc,
        price: PriceTicks(price),
        quantity: QtyLots(lots),
    }
}

async fn prepare() -> (DurableMatcher, PgPool) {
    let url = database_url();
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .expect("connect test database");
    apply_migrations(&pool, &default_migrations_dir())
        .await
        .expect("apply migrations");
    cleanup(&pool).await;
    let matcher = DurableMatcher::connect(&url, router_at(FIRST_ORDER))
        .await
        .expect("open durable matcher");
    (matcher, pool)
}

async fn cleanup(pool: &PgPool) {
    sqlx::query("DELETE FROM matching.outbox WHERE market_id = $1")
        .bind(MARKET.0 as i32)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "DELETE FROM idempotency_keys
         WHERE category = 'matching'
           AND event_id IN (SELECT event_id FROM events WHERE stream_id = $1)",
    )
    .bind(stream())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM events WHERE stream_id = $1")
        .bind(stream())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM stream_sequences WHERE stream_id = $1")
        .bind(stream())
        .execute(pool)
        .await
        .unwrap();
}

fn stream() -> String {
    format!("matching:{}", MARKET.0)
}

async fn counts(pool: &PgPool) -> Counts {
    let events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE stream_id = $1")
        .bind(stream())
        .fetch_one(pool)
        .await
        .unwrap();
    let keys: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM idempotency_keys
         WHERE category = 'matching'
           AND event_id IN (SELECT event_id FROM events WHERE stream_id = $1)",
    )
    .bind(stream())
    .fetch_one(pool)
    .await
    .unwrap();
    let outbox: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM matching.outbox WHERE market_id = $1")
            .bind(MARKET.0 as i32)
            .fetch_one(pool)
            .await
            .unwrap();
    Counts {
        events,
        keys,
        outbox,
    }
}

async fn resting(matcher: &DurableMatcher) -> Vec<Order> {
    matcher
        .router()
        .lock()
        .await
        .resting_orders(MARKET)
        .expect("market")
}

fn trade_ids(trades: &[matching::Trade]) -> Vec<String> {
    trades
        .iter()
        .map(|trade| trade.trade_id.to_string())
        .collect()
}

#[tokio::test]
async fn commit_failure_leaves_no_rows_and_then_matches() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, pool) = prepare().await;
    let sell = command(MAKER, "m1e03-fail-sell", Side::Sell, PRICE, LOTS);
    matcher.place(sell).await.unwrap().result.unwrap();

    let before = counts(&pool).await;
    let buy = command(TAKER, "m1e03-fail-buy", Side::Buy, PRICE, LOTS);
    matcher.fail_next_commit();
    let failed = matcher.place(buy.clone()).await;
    assert!(matches!(failed, Err(DurableError::CommitFailed)));
    let after_fail = counts(&pool).await;
    assert_eq!(after_fail.events, before.events);
    assert_eq!(after_fail.keys, before.keys);
    assert_eq!(after_fail.outbox, before.outbox);
    let resting_after_fail = resting(&matcher).await;
    assert_eq!(resting_after_fail.len(), 1);
    assert!(resting_after_fail[0].id != OrderId(0));

    let matched = matcher.place(buy).await.unwrap().result.unwrap();
    assert!(!matched.replayed);
    assert_eq!(matched.trades.len(), 1);
    assert!(resting(&matcher).await.is_empty());
    let after = counts(&pool).await;
    assert_eq!(after.events, before.events + 1);
    assert_eq!(after.keys, before.keys + 1);
    assert_eq!(after.outbox, before.outbox + 1);
    let pending: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM matching.outbox WHERE market_id = $1 AND delivered_at IS NULL",
    )
    .bind(MARKET.0 as i32)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(pending, after.outbox);
}

#[tokio::test]
async fn discarded_place_returns_the_original_order_and_fills() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, pool) = prepare().await;
    let sell = command(MAKER, "m1e03-discard-sell", Side::Sell, PRICE, LOTS);
    matcher.place(sell).await.unwrap().result.unwrap();
    let buy = command(TAKER, "m1e03-discard-buy", Side::Buy, PRICE, LOTS);
    let first = matcher.place(buy.clone()).await.unwrap().result.unwrap();
    let order_id = first.order.id;
    let fills = trade_ids(&first.trades);
    assert_eq!(fills.len(), 1);
    drop(first);

    let before = counts(&pool).await;
    let url = database_url();
    let restarted = DurableMatcher::connect(&url, router_at(FIRST_ORDER + 100))
        .await
        .unwrap();
    assert!(resting(&restarted).await.is_empty());
    let again = restarted.place(buy).await.unwrap();
    assert!(again.replayed);
    let outcome = again.result.unwrap();
    assert_eq!(outcome.order.id, order_id);
    assert_eq!(trade_ids(&outcome.trades), fills);
    assert!(resting(&restarted).await.is_empty());
    let after = counts(&pool).await;
    assert_eq!(after.events, before.events);
    assert_eq!(after.outbox, before.outbox);
}

#[tokio::test]
async fn different_price_conflicts_and_does_not_rematch() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, pool) = prepare().await;
    let original = command(MAKER, "m1e03-conflict", Side::Sell, PRICE, LOTS);
    let placed = matcher.place(original).await.unwrap().result.unwrap();
    let before = counts(&pool).await;
    let changed = command(MAKER, "m1e03-conflict", Side::Sell, PRICE + 1, LOTS);
    let conflict = matcher.place(changed).await.unwrap();
    assert!(!conflict.replayed);
    let reject = conflict.result.unwrap_err();
    assert_eq!(reject.code, RejectCode::IdempotencyConflict);
    assert_eq!(reject.order_id, Some(placed.order.id));
    let after = counts(&pool).await;
    assert_eq!(after.events, before.events);
    assert_eq!(after.keys, before.keys);
    assert_eq!(after.outbox, before.outbox);
    let book = resting(&matcher).await;
    assert_eq!(book.len(), 1);
    assert_eq!(book[0].price, PriceTicks(PRICE));
    assert_eq!(book[0].quantity, QtyLots(LOTS));
}

#[tokio::test]
async fn filled_order_is_returned_after_it_leaves_the_book() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, _pool) = prepare().await;
    matcher
        .place(command(MAKER, "m1e03-full-sell", Side::Sell, PRICE, LOTS))
        .await
        .unwrap()
        .result
        .unwrap();
    let buy = command(TAKER, "m1e03-full-buy", Side::Buy, PRICE, LOTS);
    let filled = matcher.place(buy.clone()).await.unwrap().result.unwrap();
    assert_eq!(filled.order.status, scorpius_core::OrderStatus::Filled);
    assert!(resting(&matcher).await.is_empty());

    let again = matcher.place(buy).await.unwrap();
    assert!(again.replayed);
    let outcome = again.result.unwrap();
    assert_eq!(outcome.order.id, filled.order.id);
    assert_eq!(trade_ids(&outcome.trades), trade_ids(&filled.trades));
    assert!(resting(&matcher).await.is_empty());
}

#[tokio::test]
async fn repeated_cancel_returns_the_original_result() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, pool) = prepare().await;
    let placed = matcher
        .place(command(MAKER, "m1e03-cancel", Side::Sell, PRICE, LOTS))
        .await
        .unwrap()
        .result
        .unwrap();
    let first = matcher
        .cancel(MAKER, MARKET, placed.order.id)
        .await
        .unwrap()
        .unwrap();
    let CancelOutcome::Cancelled { cancelled, .. } = first else {
        panic!("first cancel should release the resting quantity");
    };
    assert_eq!(cancelled, QtyLots(LOTS));
    let before = counts(&pool).await;

    let second = matcher
        .cancel(MAKER, MARKET, placed.order.id)
        .await
        .unwrap()
        .unwrap();
    let CancelOutcome::Cancelled {
        cancelled: again, ..
    } = second
    else {
        panic!("replay must return the original cancel, not a second release");
    };
    assert_eq!(again, QtyLots(LOTS));
    let after = counts(&pool).await;
    assert_eq!(after.events, before.events);
    assert_eq!(after.keys, before.keys);

    let other = command(TAKER, "m1e03-cancel-other", Side::Buy, PRICE, LOTS);
    let buyer = matcher.place(other).await.unwrap().result.unwrap();
    assert!(
        buyer.trades.is_empty(),
        "cancelled liquidity must not rematch"
    );
}

#[tokio::test]
async fn rejection_before_id_allocation_is_stored() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (matcher, pool) = prepare().await;
    let bad = command(MAKER, "m1e03-reject", Side::Sell, 0, LOTS);
    let rejected = matcher.place(bad.clone()).await.unwrap();
    assert!(!rejected.replayed);
    assert!(rejected.result.is_err());
    let before = counts(&pool).await;
    assert_eq!(before.events, 1);
    assert_eq!(before.outbox, 0);

    let again = matcher.place(bad).await.unwrap();
    assert!(again.replayed);
    assert_eq!(
        again.result.unwrap_err().code,
        rejected.result.unwrap_err().code
    );
    let after_replay = counts(&pool).await;
    assert_eq!(after_replay.events, before.events);

    let accepted = matcher
        .place(command(
            MAKER,
            "m1e03-after-reject",
            Side::Sell,
            PRICE,
            LOTS,
        ))
        .await
        .unwrap()
        .result
        .unwrap();
    assert_eq!(accepted.order.id, OrderId(FIRST_ORDER));
}

#[tokio::test]
async fn applying_migrations_twice_does_not_change_row_counts() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let (_matcher, pool) = prepare().await;
    let versions_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM schema_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    let outbox_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM matching.outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    let events_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    apply_migrations(&pool, &default_migrations_dir())
        .await
        .unwrap();
    let versions_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM schema_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    let outbox_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM matching.outbox")
        .fetch_one(&pool)
        .await
        .unwrap();
    let events_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(versions_after, versions_before);
    assert_eq!(outbox_after, outbox_before);
    assert_eq!(events_after, events_before);
    let v003: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM schema_migrations WHERE version = 'V003_matching_outbox'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(v003, 1);
}
