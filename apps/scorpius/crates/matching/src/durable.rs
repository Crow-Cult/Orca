//! Serving matching writer. Each place or cancel is applied to a clone of the
//! in-memory book, then the outcome, its idempotency key, and one outbox row
//! per fill are committed together. The live book is replaced only after that
//! commit. A failed commit drops the clone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use tokio::sync::Mutex;
use uuid::Uuid;

use scorpius_core::{
    AccountId, AtomicAmount, MarketId, MarketTradeId, Order, OrderId, OrderType, PriceTicks,
    QtyLots, RejectCode, Side, TimeInForce, TradeId,
};

use crate::engine::{CancelError, CancelOutcome, Trade};
use crate::migrate::{apply_migrations, default_migrations_dir};
use crate::router::{MarketRouter, PlaceCommand, PlaceOutcome, PlaceReject};

const SOURCE: &str = "matching-service";
const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum DurableError {
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Database(String),
    #[error("{0}")]
    Serialization(String),
    #[error("commit failed")]
    CommitFailed,
    /// Another writer inserted the same business key in this transaction.
    #[error("matching log contended")]
    Contended,
}

/// Result of one place command. `replayed` is set when the outcome was loaded
/// from the log, including a stored rejection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceReceipt {
    pub result: Result<PlaceOutcome, PlaceReject>,
    pub replayed: bool,
}

#[derive(Clone)]
pub struct DurableMatcher {
    pool: PgPool,
    router: Arc<Mutex<MarketRouter>>,
    fail_next_commit: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LoggedFill {
    trade_id: String,
    maker_order_id: u64,
    taker_order_id: u64,
    buyer_account_id: u64,
    seller_account_id: u64,
    taker_side: Side,
    price_ticks: u64,
    quantity_lots: u64,
    notional: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PlaceRecord {
    schema_version: u32,
    command: PlaceCommand,
    accepted: bool,
    reject_code: String,
    order_id: u64,
    order: Option<Order>,
    status: String,
    fills: Vec<LoggedFill>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CancelRecord {
    schema_version: u32,
    account_id: u64,
    market_id: u32,
    order_id: u64,
    accepted: bool,
    reject_code: String,
    already_final: bool,
    cancelled_lots: u64,
    order: Option<Order>,
}

struct LogWrite {
    stream_id: String,
    event_type: &'static str,
    key: String,
    canonical: String,
    payload: serde_json::Value,
    market_id: i32,
    fills: Vec<LoggedFill>,
}

pub fn database_name(url: &str) -> &str {
    let without_query = url.split('?').next().unwrap_or(url);
    without_query.rsplit('/').next().unwrap_or(without_query)
}

pub fn require_test_database(url: &str) -> Result<(), DurableError> {
    let name = database_name(url);
    if name.ends_with("_test") {
        Ok(())
    } else {
        Err(DurableError::Config(format!(
            "database '{name}' must end in _test"
        )))
    }
}

impl DurableMatcher {
    pub async fn connect(database_url: &str, router: MarketRouter) -> Result<Self, DurableError> {
        require_test_database(database_url)?;
        let pool = PgPool::connect(database_url).await.map_err(db)?;
        apply_migrations(&pool, &default_migrations_dir())
            .await
            .map_err(DurableError::Database)?;
        Ok(Self {
            pool,
            router: Arc::new(Mutex::new(router)),
            fail_next_commit: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn router(&self) -> &Mutex<MarketRouter> {
        &self.router
    }

    /// The next commit inserts its rows and then rolls them back. The live
    /// book is left unchanged, so the same command can match later.
    pub fn fail_next_commit(&self) {
        self.fail_next_commit.store(true, Ordering::SeqCst);
    }

    pub async fn place(&self, command: PlaceCommand) -> Result<PlaceReceipt, DurableError> {
        let mut guard = self.router.lock().await;
        let key = place_key(&command);
        let canonical = canonical_place(&command);
        if let Some(receipt) = self.read_place(&key, &canonical).await? {
            return Ok(receipt);
        }
        let mut draft = guard.clone();
        let result = draft.place(command.clone());
        let record = place_record(&command, &result);
        let payload = serde_json::to_value(&record).map_err(ser)?;
        match self
            .commit(LogWrite {
                stream_id: stream_id(command.market_id),
                event_type: "place_outcome",
                key,
                canonical,
                payload,
                market_id: command.market_id.0 as i32,
                fills: record.fills,
            })
            .await
        {
            Ok(()) => {
                *guard = draft;
                Ok(PlaceReceipt {
                    result,
                    replayed: false,
                })
            }
            Err(DurableError::Contended) => {
                drop(draft);
                self.read_place(&place_key(&command), &canonical_place(&command))
                    .await?
                    .ok_or_else(|| DurableError::Database("contended place left no row".into()))
            }
            Err(error) => Err(error),
        }
    }

    pub async fn cancel(
        &self,
        account_id: AccountId,
        market_id: MarketId,
        order_id: OrderId,
    ) -> Result<Result<CancelOutcome, CancelError>, DurableError> {
        let mut guard = self.router.lock().await;
        let key = cancel_key(order_id);
        let canonical = canonical_cancel(account_id, market_id, order_id);
        if let Some(outcome) = self.read_cancel(&key, &canonical).await? {
            return Ok(outcome);
        }
        let mut draft = guard.clone();
        let result = draft.cancel(account_id, market_id, order_id);
        let record = cancel_record(account_id, market_id, order_id, &result);
        let payload = serde_json::to_value(&record).map_err(ser)?;
        match self
            .commit(LogWrite {
                stream_id: stream_id(market_id),
                event_type: "cancel_outcome",
                key,
                canonical,
                payload,
                market_id: market_id.0 as i32,
                fills: Vec::new(),
            })
            .await
        {
            Ok(()) => {
                *guard = draft;
                Ok(result)
            }
            Err(DurableError::Contended) => {
                drop(draft);
                self.read_cancel(
                    &cancel_key(order_id),
                    &canonical_cancel(account_id, market_id, order_id),
                )
                .await?
                .ok_or_else(|| DurableError::Database("contended cancel left no row".into()))
            }
            Err(error) => Err(error),
        }
    }

    async fn read_place(
        &self,
        key: &str,
        canonical: &str,
    ) -> Result<Option<PlaceReceipt>, DurableError> {
        let record: PlaceRecord = match load_row(&self.pool, key, canonical).await? {
            StoredRow::Absent => return Ok(None),
            StoredRow::Different(payload) => {
                let record: PlaceRecord = serde_json::from_value(payload).map_err(ser)?;
                return Ok(Some(PlaceReceipt {
                    result: Err(PlaceReject {
                        code: RejectCode::IdempotencyConflict,
                        order_id: nonzero_order(record.order_id),
                    }),
                    replayed: false,
                }));
            }
            StoredRow::Same(payload) => serde_json::from_value(payload).map_err(ser)?,
        };
        if record.schema_version != SCHEMA_VERSION {
            return Err(DurableError::Serialization(
                "unsupported matching outcome schema".into(),
            ));
        }
        if record.accepted {
            let order = record
                .order
                .ok_or_else(|| DurableError::Serialization("accepted place has no order".into()))?;
            let mut trades = Vec::with_capacity(record.fills.len());
            for fill in &record.fills {
                trades.push(trade_from_fill(fill)?);
            }
            Ok(Some(PlaceReceipt {
                result: Ok(PlaceOutcome {
                    order,
                    trades,
                    replayed: true,
                }),
                replayed: true,
            }))
        } else {
            let code = record
                .reject_code
                .parse()
                .map_err(|_| DurableError::Serialization("unknown reject code".into()))?;
            Ok(Some(PlaceReceipt {
                result: Err(PlaceReject {
                    code,
                    order_id: nonzero_order(record.order_id),
                }),
                replayed: true,
            }))
        }
    }

    async fn read_cancel(
        &self,
        key: &str,
        canonical: &str,
    ) -> Result<Option<Result<CancelOutcome, CancelError>>, DurableError> {
        let record: CancelRecord = match load_row(&self.pool, key, canonical).await? {
            StoredRow::Absent => return Ok(None),
            StoredRow::Different(payload) => {
                let record: CancelRecord = serde_json::from_value(payload).map_err(ser)?;
                return Ok(Some(Err(CancelError {
                    code: RejectCode::IdempotencyConflict,
                    order: record.order,
                })));
            }
            StoredRow::Same(payload) => serde_json::from_value(payload).map_err(ser)?,
        };
        if record.schema_version != SCHEMA_VERSION {
            return Err(DurableError::Serialization(
                "unsupported matching outcome schema".into(),
            ));
        }
        if record.accepted {
            let order = record.order.ok_or_else(|| {
                DurableError::Serialization("accepted cancel has no order".into())
            })?;
            let outcome = if record.already_final {
                CancelOutcome::AlreadyCancelled { order }
            } else {
                CancelOutcome::Cancelled {
                    order,
                    cancelled: QtyLots(record.cancelled_lots),
                }
            };
            Ok(Some(Ok(outcome)))
        } else {
            let code = record
                .reject_code
                .parse()
                .map_err(|_| DurableError::Serialization("unknown reject code".into()))?;
            Ok(Some(Err(CancelError {
                code,
                order: record.order,
            })))
        }
    }

    async fn commit(&self, write: LogWrite) -> Result<(), DurableError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let sequence: i64 = sqlx::query_scalar("SELECT get_next_sequence($1)")
            .bind(&write.stream_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if sequence <= 0 {
            return Err(DurableError::Database("sequence must be positive".into()));
        }
        let event_id = Uuid::new_v4();
        let timestamp_ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as i64)
            .unwrap_or(0);
        sqlx::query(
            "INSERT INTO events (
                stream_id, sequence, event_type, category, event_id,
                schema_version, timestamp_ns, causation_id, correlation_id,
                source, payload
            )
            VALUES ($1, $2, $3, 'matching', $4, $5, $6, NULL, NULL, $7, $8)",
        )
        .bind(&write.stream_id)
        .bind(sequence)
        .bind(write.event_type)
        .bind(event_id)
        .bind(SCHEMA_VERSION as i32)
        .bind(timestamp_ns)
        .bind(SOURCE)
        .bind(sqlx::types::Json(&write.payload))
        .execute(&mut *tx)
        .await
        .map_err(db)?;

        let inserted = sqlx::query(
            "INSERT INTO idempotency_keys (idempotency_key, category, event_id, payload_canonical)
             VALUES ($1, 'matching', $2, $3)",
        )
        .bind(&write.key)
        .bind(event_id)
        .bind(&write.canonical)
        .execute(&mut *tx)
        .await;
        if let Err(error) = inserted {
            tx.rollback().await.map_err(db)?;
            if unique_violation(&error) {
                return Err(DurableError::Contended);
            }
            return Err(db(error));
        }

        for fill in &write.fills {
            sqlx::query(
                "INSERT INTO matching.outbox (market_id, sequence, trade_id, payload)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(write.market_id)
            .bind(sequence)
            .bind(&fill.trade_id)
            .bind(sqlx::types::Json(fill))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }

        if self.fail_next_commit.swap(false, Ordering::SeqCst) {
            tx.rollback().await.map_err(db)?;
            return Err(DurableError::CommitFailed);
        }
        tx.commit().await.map_err(db)?;
        Ok(())
    }
}

fn place_record(command: &PlaceCommand, result: &Result<PlaceOutcome, PlaceReject>) -> PlaceRecord {
    match result {
        Ok(outcome) => PlaceRecord {
            schema_version: SCHEMA_VERSION,
            command: command.clone(),
            accepted: true,
            reject_code: String::new(),
            order_id: outcome.order.id.0,
            status: outcome.order.status.as_api_str().to_string(),
            fills: outcome.trades.iter().map(logged_fill).collect(),
            order: Some(outcome.order.clone()),
        },
        Err(reject) => PlaceRecord {
            schema_version: SCHEMA_VERSION,
            command: command.clone(),
            accepted: false,
            reject_code: reject.code.as_str().to_string(),
            order_id: reject.order_id.map(|id| id.0).unwrap_or(0),
            order: None,
            status: String::new(),
            fills: Vec::new(),
        },
    }
}

fn cancel_record(
    account_id: AccountId,
    market_id: MarketId,
    order_id: OrderId,
    result: &Result<CancelOutcome, CancelError>,
) -> CancelRecord {
    let base = CancelRecord {
        schema_version: SCHEMA_VERSION,
        account_id: account_id.0,
        market_id: market_id.0,
        order_id: order_id.0,
        accepted: false,
        reject_code: String::new(),
        already_final: false,
        cancelled_lots: 0,
        order: None,
    };
    match result {
        Ok(CancelOutcome::Cancelled { order, cancelled }) => CancelRecord {
            accepted: true,
            cancelled_lots: cancelled.0,
            order: Some(order.clone()),
            ..base
        },
        Ok(CancelOutcome::AlreadyCancelled { order }) => CancelRecord {
            accepted: true,
            already_final: true,
            order: Some(order.clone()),
            ..base
        },
        Err(error) => CancelRecord {
            reject_code: error.code.as_str().to_string(),
            order: error.order.clone(),
            ..base
        },
    }
}

fn logged_fill(trade: &Trade) -> LoggedFill {
    LoggedFill {
        trade_id: trade.trade_id.to_string(),
        maker_order_id: trade.maker_order_id.0,
        taker_order_id: trade.taker_order_id.0,
        buyer_account_id: trade.buyer_account_id.0,
        seller_account_id: trade.seller_account_id.0,
        taker_side: trade.taker_side,
        price_ticks: trade.price.0,
        quantity_lots: trade.quantity.0,
        notional: trade.notional.0,
    }
}

fn trade_from_fill(fill: &LoggedFill) -> Result<Trade, DurableError> {
    let (market, seq) = fill
        .trade_id
        .split_once('-')
        .ok_or_else(|| DurableError::Serialization(format!("trade id '{}'", fill.trade_id)))?;
    let market_id = market
        .parse()
        .map(MarketId)
        .map_err(|_| DurableError::Serialization(format!("trade id '{}'", fill.trade_id)))?;
    let trade_seq = seq
        .parse()
        .map(TradeId)
        .map_err(|_| DurableError::Serialization(format!("trade id '{}'", fill.trade_id)))?;
    Ok(Trade {
        trade_id: MarketTradeId {
            market_id,
            trade_seq,
        },
        maker_order_id: OrderId(fill.maker_order_id),
        taker_order_id: OrderId(fill.taker_order_id),
        buyer_account_id: AccountId(fill.buyer_account_id),
        seller_account_id: AccountId(fill.seller_account_id),
        taker_side: fill.taker_side,
        price: PriceTicks(fill.price_ticks),
        quantity: QtyLots(fill.quantity_lots),
        notional: AtomicAmount(fill.notional),
    })
}

enum StoredRow {
    Absent,
    Same(serde_json::Value),
    Different(serde_json::Value),
}

async fn load_row(pool: &PgPool, key: &str, canonical: &str) -> Result<StoredRow, DurableError> {
    let row = sqlx::query(
        "SELECT k.payload_canonical, e.payload
         FROM idempotency_keys k
         JOIN events e ON e.event_id = k.event_id
         WHERE k.idempotency_key = $1 AND k.category = 'matching'",
    )
    .bind(key)
    .fetch_optional(pool)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(StoredRow::Absent);
    };
    let stored: String = row.try_get("payload_canonical").map_err(db)?;
    let payload = row
        .try_get::<sqlx::types::Json<serde_json::Value>, _>("payload")
        .map(|json| json.0)
        .map_err(db)?;
    if stored == canonical {
        Ok(StoredRow::Same(payload))
    } else {
        Ok(StoredRow::Different(payload))
    }
}

fn place_key(command: &PlaceCommand) -> String {
    format!("place:{}:{}", command.account_id.0, command.client_order_id)
}

fn cancel_key(order_id: OrderId) -> String {
    format!("cancel:{}", order_id.0)
}

fn canonical_place(command: &PlaceCommand) -> String {
    format!(
        "v1|place|{}|{}|{}|{}|{}|{}|{}|{}",
        command.account_id.0,
        command.client_order_id,
        command.market_id.0,
        name_side(command.side),
        name_type(command.order_type),
        name_tif(command.time_in_force),
        command.price.0,
        command.quantity.0
    )
}

fn canonical_cancel(account_id: AccountId, market_id: MarketId, order_id: OrderId) -> String {
    format!("v1|cancel|{}|{}|{}", account_id.0, market_id.0, order_id.0)
}

fn stream_id(market_id: MarketId) -> String {
    format!("matching:{}", market_id.0)
}

fn name_side(side: Side) -> &'static str {
    match side {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

fn name_type(order_type: OrderType) -> &'static str {
    match order_type {
        OrderType::Limit => "limit",
        OrderType::Market => "market",
    }
}

fn name_tif(tif: TimeInForce) -> &'static str {
    match tif {
        TimeInForce::Gtc => "gtc",
        TimeInForce::Ioc => "ioc",
        TimeInForce::Fok => "fok",
    }
}

fn nonzero_order(id: u64) -> Option<OrderId> {
    if id == 0 {
        None
    } else {
        Some(OrderId(id))
    }
}

fn db(error: sqlx::Error) -> DurableError {
    DurableError::Database(error.to_string())
}

fn ser(error: serde_json::Error) -> DurableError {
    DurableError::Serialization(error.to_string())
}

fn unique_violation(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(db_error) => db_error.code().as_deref() == Some("23505"),
        _ => false,
    }
}
