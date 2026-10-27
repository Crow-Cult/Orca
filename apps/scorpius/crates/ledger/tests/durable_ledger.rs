//! Durable ledger invariants against the isolated test database.
//!
//! `TEST_MUTEX` serializes tests that share `ledger_durable_test`. Holding it
//! across awaits is intentional.

#![allow(clippy::await_holding_lock)]

use std::sync::Mutex;

use ledger::durable::{
    database_name, DepositCommand, DurableConfig, DurableLedger, ReleaseCommand, ReserveCommand,
    SettleCommand, StoredBalance,
};
use ledger::migrate::{apply_migrations, default_migrations_dir};
use scorpius_core::fees::fee_ceil;
use scorpius_core::{AtomicAmount, FeeRates, LiquidityRole, Money, OrderFees};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

static TEST_MUTEX: Mutex<()> = Mutex::new(());

const STREAM: &str = "ledger_durable_test";
const SOURCE: &str = "m1e02-source";
const FEE: &str = "m1e02-fees";
const RATES: FeeRates = FeeRates {
    maker_ppm: 400,
    taker_ppm: 700,
};

fn database_url() -> String {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
        "postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test".to_string()
    });
    let name = database_name(&url);
    assert!(
        name.ends_with("_test"),
        "refusing to run durable ledger tests against '{name}'"
    );
    url
}

fn config() -> DurableConfig {
    DurableConfig {
        stream_id: STREAM.to_string(),
        source_account: SOURCE.to_string(),
        fee_account: FEE.to_string(),
        migrations_dir: None,
    }
}

async fn prepare() -> DurableLedger {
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
    DurableLedger::connect(&url, config())
        .await
        .expect("open durable ledger")
}

async fn cleanup(pool: &PgPool) {
    sqlx::query(
        "DELETE FROM ledger.settlement_receipts
         WHERE trade_id LIKE 'm1e02-%'
            OR event_id IN (SELECT event_id FROM events WHERE stream_id = $1)",
    )
    .bind(STREAM)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM idempotency_keys
         WHERE idempotency_key LIKE '%m1e02-%'
            OR event_id IN (SELECT event_id FROM events WHERE stream_id = $1)",
    )
    .bind(STREAM)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM events WHERE stream_id = $1")
        .bind(STREAM)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM stream_sequences WHERE stream_id = $1")
        .bind(STREAM)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "DELETE FROM ledger.reservations
         WHERE account LIKE '880%' OR order_id LIKE '880%' OR order_id LIKE 'm1e02-%'",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM ledger.balances
         WHERE account LIKE '880%' OR account = $1 OR account = $2",
    )
    .bind(SOURCE)
    .bind(FEE)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM balance_snapshots WHERE user_id BETWEEN 880000 AND 889999")
        .execute(pool)
        .await
        .unwrap();
}

async fn event_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE stream_id = $1")
        .bind(STREAM)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn table_count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

fn find<'a>(rows: &'a [StoredBalance], account: &str, asset: &str) -> &'a StoredBalance {
    rows.iter()
        .find(|row| row.account == account && row.asset == asset)
        .unwrap_or_else(|| panic!("missing balance {account} {asset}"))
}

async fn deposit(
    ledger: &DurableLedger,
    request: &str,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) {
    let outcome = ledger
        .deposit(DepositCommand {
            request_id: request.to_string(),
            account: account.to_string(),
            asset: asset.to_string(),
            amount: Money::new(amount, scale),
        })
        .await
        .unwrap();
    assert!(outcome.success, "{}", outcome.reason);
}

async fn reserve(
    ledger: &DurableLedger,
    request: &str,
    order_id: u64,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) -> ledger::durable::CommandOutcome {
    ledger
        .reserve(ReserveCommand {
            request_id: request.to_string(),
            order_id,
            account: account.to_string(),
            asset: asset.to_string(),
            amount: Money::new(amount, scale),
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn migrations_apply_twice_without_changing_rows() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    let pool = ledger.pool().clone();
    let before = (
        table_count(&pool, "SELECT COUNT(*) FROM schema_migrations").await,
        table_count(&pool, "SELECT COUNT(*) FROM events").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.reservations").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.balances").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.settlement_receipts").await,
    );
    apply_migrations(&pool, &default_migrations_dir())
        .await
        .unwrap();
    apply_migrations(&pool, &default_migrations_dir())
        .await
        .unwrap();
    let after = (
        table_count(&pool, "SELECT COUNT(*) FROM schema_migrations").await,
        table_count(&pool, "SELECT COUNT(*) FROM events").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.reservations").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.balances").await,
        table_count(&pool, "SELECT COUNT(*) FROM ledger.settlement_receipts").await,
    );
    assert_eq!(before, after);
    let recorded: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = 'V002_ledger_reservations')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(recorded);
}

#[tokio::test]
async fn rejected_reserve_leaves_no_event() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    let before = event_count(ledger.pool()).await;
    let outcome = reserve(&ledger, "m1e02-reject", 880_011, "880011", "USDC", 1, 6).await;
    assert!(!outcome.success);
    assert_eq!(outcome.reason, "insufficient_funds");
    assert_eq!(event_count(ledger.pool()).await, before);
    let keys: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM idempotency_keys WHERE idempotency_key = 'reserve:m1e02-reject'",
    )
    .fetch_one(ledger.pool())
    .await
    .unwrap();
    assert_eq!(keys, 0);
}

#[tokio::test]
async fn duplicate_request_replays_and_conflict_posts_nothing() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    deposit(&ledger, "m1e02-dep-dup", "880012", "USDC", 1_000, 6).await;
    let first = reserve(&ledger, "m1e02-dup", 880_012, "880012", "USDC", 400, 6).await;
    assert!(first.success);
    assert!(!first.replayed);
    let events = event_count(ledger.pool()).await;
    let again = reserve(&ledger, "m1e02-dup", 880_012, "880012", "USDC", 400, 6).await;
    assert!(again.success);
    assert!(again.replayed);
    assert_eq!(event_count(ledger.pool()).await, events);
    let conflict = reserve(&ledger, "m1e02-dup", 880_012, "880012", "USDC", 401, 6).await;
    assert!(!conflict.success);
    assert_eq!(conflict.reason, "idempotency_conflict");
    assert_eq!(event_count(ledger.pool()).await, events);
}

#[tokio::test]
async fn scale_mismatch_is_rejected() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    deposit(&ledger, "m1e02-dep-scale", "880013", "USDC", 1_000, 6).await;
    let events = event_count(ledger.pool()).await;
    let outcome = reserve(&ledger, "m1e02-scale", 880_013, "880013", "USDC", 1, 9).await;
    assert!(!outcome.success);
    assert_eq!(outcome.reason, "scale_mismatch");
    assert_eq!(event_count(ledger.pool()).await, events);
}

#[tokio::test]
async fn concurrent_reserves_cannot_overspend() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    deposit(&ledger, "m1e02-dep-race", "880014", "USDC", 1_000, 6).await;
    let left = ledger.clone();
    let right = ledger.clone();
    let (first, second) = tokio::join!(
        left.reserve(ReserveCommand {
            request_id: "m1e02-race-a".to_string(),
            order_id: 880_141,
            account: "880014".to_string(),
            asset: "USDC".to_string(),
            amount: Money::new(1_000, 6),
        }),
        right.reserve(ReserveCommand {
            request_id: "m1e02-race-b".to_string(),
            order_id: 880_142,
            account: "880014".to_string(),
            asset: "USDC".to_string(),
            amount: Money::new(1_000, 6),
        }),
    );
    let first = first.unwrap();
    let second = second.unwrap();
    let wins = [first.success, second.success]
        .into_iter()
        .filter(|won| *won)
        .count();
    assert_eq!(wins, 1);
    let loser = if first.success { second } else { first };
    assert_eq!(loser.reason, "insufficient_funds");
    assert_eq!(event_count(ledger.pool()).await, 2);
    let rows = ledger.balances().await.unwrap();
    let user = find(&rows, "880014", "USDC");
    assert_eq!(user.available, 0);
    assert_eq!(user.locked, 1_000);
}

#[tokio::test]
async fn restart_reproduces_available_and_locked() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    deposit(&ledger, "m1e02-dep-restart", "880015", "USDC", 800, 6).await;
    let reserved = reserve(&ledger, "m1e02-restart", 880_015, "880015", "USDC", 300, 6).await;
    assert!(reserved.success, "{}", reserved.reason);
    let before = ledger.balances().await.unwrap();
    let url = database_url();
    drop(ledger);
    let restarted = DurableLedger::connect(&url, config()).await.unwrap();
    let after = restarted.balances().await.unwrap();
    assert_eq!(before, after);
    let user = find(&after, "880015", "USDC");
    assert_eq!(user.available, 500);
    assert_eq!(user.locked, 300);
    let source = find(&after, SOURCE, "USDC");
    assert_eq!(source.available, -800);
    assert_eq!(source.locked, 0);
}

#[tokio::test]
async fn partial_fills_settle_once_and_release_only_the_remainder() {
    let _guard = TEST_MUTEX.lock().unwrap_or_else(|error| error.into_inner());
    let ledger = prepare().await;
    let mut buyer_fees = OrderFees::default();
    let buyer_fee_1 = buyer_fees
        .charge_fill(LiquidityRole::Taker, AtomicAmount(649_900_000), RATES)
        .unwrap();
    let buyer_fee_2 = buyer_fees
        .charge_fill(LiquidityRole::Maker, AtomicAmount(325_000_000), RATES)
        .unwrap();
    assert_eq!((buyer_fee_1.0, buyer_fee_2.0), (454_930, 130_000));
    let mut seller_fees = OrderFees::default();
    let seller_fee_1 = seller_fees
        .charge_fill(LiquidityRole::Maker, AtomicAmount(649_900_000), RATES)
        .unwrap();
    let seller_fee_2 = fee_ceil(AtomicAmount(325_000_000), RATES.taker_ppm).unwrap();
    assert_eq!((seller_fee_1.0, seller_fee_2.0), (259_960, 227_500));

    deposit(&ledger, "m1e02-dep-buyer", "880101", "USDC", 975_682_501, 6).await;
    deposit(&ledger, "m1e02-dep-s1", "880102", "SOL", 10_000_000, 9).await;
    deposit(&ledger, "m1e02-dep-s2", "880103", "SOL", 5_000_000, 9).await;
    assert!(
        reserve(
            &ledger,
            "m1e02-buy",
            880_201,
            "880101",
            "USDC",
            975_682_501,
            6
        )
        .await
        .success
    );
    assert!(
        reserve(
            &ledger,
            "m1e02-sell-1",
            880_202,
            "880102",
            "SOL",
            10_000_000,
            9
        )
        .await
        .success
    );
    assert!(
        reserve(
            &ledger,
            "m1e02-sell-2",
            880_203,
            "880103",
            "SOL",
            5_000_000,
            9
        )
        .await
        .success
    );

    let fill_1 = settle(
        &ledger,
        Fill {
            trade_id: "m1e02-fill-1",
            buyer: "880101",
            seller: "880102",
            buyer_order: 880_201,
            seller_order: 880_202,
            base_amount: 10_000_000,
            notional: 649_900_000,
            buyer_fee: buyer_fee_1.0,
            seller_fee: seller_fee_1.0,
        },
    )
    .await;
    assert!(fill_1.success, "{}", fill_1.reason);
    let after_fill_1 = ledger.balances().await.unwrap();
    assert_eq!(find(&after_fill_1, "880101", "USDC").locked, 325_327_571);

    let duplicate = settle(
        &ledger,
        Fill {
            trade_id: "m1e02-fill-1",
            buyer: "880101",
            seller: "880102",
            buyer_order: 880_201,
            seller_order: 880_202,
            base_amount: 10_000_000,
            notional: 649_900_000,
            buyer_fee: buyer_fee_1.0,
            seller_fee: seller_fee_1.0,
        },
    )
    .await;
    assert!(duplicate.success && duplicate.replayed);
    assert_eq!(ledger.balances().await.unwrap(), after_fill_1);
    let events = event_count(ledger.pool()).await;

    let too_much = settle(
        &ledger,
        Fill {
            trade_id: "m1e02-fill-too-much",
            buyer: "880101",
            seller: "880102",
            buyer_order: 880_201,
            seller_order: 880_202,
            base_amount: 1,
            notional: 1,
            buyer_fee: 0,
            seller_fee: 0,
        },
    )
    .await;
    assert!(!too_much.success);
    assert_eq!(too_much.reason, "reservation_exceeded");
    assert_eq!(ledger.balances().await.unwrap(), after_fill_1);
    assert_eq!(event_count(ledger.pool()).await, events);
    let receipts: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ledger.settlement_receipts WHERE trade_id = 'm1e02-fill-too-much'",
    )
    .fetch_one(ledger.pool())
    .await
    .unwrap();
    assert_eq!(receipts, 0);

    let fill_2 = settle(
        &ledger,
        Fill {
            trade_id: "m1e02-fill-2",
            buyer: "880101",
            seller: "880103",
            buyer_order: 880_201,
            seller_order: 880_203,
            base_amount: 5_000_000,
            notional: 325_000_000,
            buyer_fee: buyer_fee_2.0,
            seller_fee: seller_fee_2.0,
        },
    )
    .await;
    assert!(fill_2.success, "{}", fill_2.reason);

    let excess = ledger
        .release(ReleaseCommand {
            request_id: "m1e02-release-excess".to_string(),
            order_id: 880_201,
            account: "880101".to_string(),
            asset: "USDC".to_string(),
            amount: Money::new(197_572, 6),
        })
        .await
        .unwrap();
    assert!(!excess.success);
    assert_eq!(excess.reason, "release_exceeded");

    let released = ledger
        .release(ReleaseCommand {
            request_id: "m1e02-release".to_string(),
            order_id: 880_201,
            account: "880101".to_string(),
            asset: "USDC".to_string(),
            amount: Money::new(197_571, 6),
        })
        .await
        .unwrap();
    assert!(released.success, "{}", released.reason);
    let replayed = ledger
        .release(ReleaseCommand {
            request_id: "m1e02-release".to_string(),
            order_id: 880_201,
            account: "880101".to_string(),
            asset: "USDC".to_string(),
            amount: Money::new(197_571, 6),
        })
        .await
        .unwrap();
    assert!(replayed.replayed);

    let rows = ledger.balances().await.unwrap();
    let buyer_quote = find(&rows, "880101", "USDC");
    assert_eq!((buyer_quote.available, buyer_quote.locked), (197_571, 0));
    assert_eq!(find(&rows, "880101", "SOL").available, 15_000_000);
    assert_eq!(find(&rows, "880102", "USDC").available, 649_640_040);
    assert_eq!(find(&rows, "880102", "SOL").locked, 0);
    assert_eq!(find(&rows, "880103", "USDC").available, 324_772_500);
    assert_eq!(find(&rows, FEE, "USDC").available, 1_072_390);
    let quote_accounts = ["880101", "880102", "880103", SOURCE, FEE];
    let quote_net: i64 = rows
        .iter()
        .filter(|row| row.asset == "USDC" && quote_accounts.contains(&row.account.as_str()))
        .map(|row| row.available + row.locked)
        .sum();
    assert_eq!(quote_net, 0);

    let (reserved, consumed, released_amount): (i64, i64, i64) = sqlx::query_as(
        "SELECT reserved, consumed, released FROM ledger.reservations WHERE order_id = '880201' AND asset = 'USDC'",
    )
    .fetch_one(ledger.pool())
    .await
    .unwrap();
    assert_eq!(reserved, 975_682_501);
    assert_eq!(consumed, 975_484_930);
    assert_eq!(released_amount, 197_571);
    assert_eq!(reserved, consumed + released_amount);
}

struct Fill<'a> {
    trade_id: &'a str,
    buyer: &'a str,
    seller: &'a str,
    buyer_order: u64,
    seller_order: u64,
    base_amount: i64,
    notional: i64,
    buyer_fee: i64,
    seller_fee: i64,
}

async fn settle(ledger: &DurableLedger, fill: Fill<'_>) -> ledger::durable::CommandOutcome {
    ledger
        .settle(SettleCommand {
            trade_id: fill.trade_id.to_string(),
            buyer_id: fill.buyer.to_string(),
            seller_id: fill.seller.to_string(),
            buyer_order_id: fill.buyer_order,
            seller_order_id: fill.seller_order,
            base_asset: "SOL".to_string(),
            quote_asset: "USDC".to_string(),
            base_amount: fill.base_amount,
            base_scale: 9,
            quote_amount: fill.notional,
            quote_notional: fill.notional,
            quote_scale: 6,
            legacy_scale: 0,
            buyer_fee: fill.buyer_fee,
            seller_fee: fill.seller_fee,
        })
        .await
        .unwrap()
}
