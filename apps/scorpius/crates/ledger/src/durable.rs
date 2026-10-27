//! Serving ledger: one Postgres transaction posts the journal row, the business
//! idempotency key, and the balance projection, or posts nothing.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::PathBuf;

use scorpius_core::ledger_event::LedgerEvent;
use scorpius_core::{Money, UserId};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use crate::core::money_error_code;
use crate::event_store::{create_metadata, EventStore};
use crate::migrate::{apply_migrations, default_migrations_dir};
use crate::postgres_store::PostgresEventStore;

const CATEGORY: &str = "ledger";
const SOURCE: &str = "ledger-service";

#[derive(Debug, thiserror::Error)]
pub enum DurableError {
    #[error("database error: {0}")]
    Database(String),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("replay mismatch: {0}")]
    Replay(String),
    #[error("{0}")]
    Config(String),
    #[error("{0}")]
    Rejected(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    pub success: bool,
    pub reason: String,
    pub replayed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBalance {
    pub account: String,
    pub asset: String,
    pub available: i64,
    pub locked: i64,
    pub scale: u32,
}

#[derive(Debug, Clone)]
pub struct DurableConfig {
    pub stream_id: String,
    pub source_account: String,
    pub fee_account: String,
    pub migrations_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DepositCommand {
    pub request_id: String,
    pub account: String,
    pub asset: String,
    pub amount: Money,
}

#[derive(Debug, Clone)]
pub struct ReserveCommand {
    pub request_id: String,
    pub order_id: u64,
    pub account: String,
    pub asset: String,
    pub amount: Money,
}

#[derive(Debug, Clone)]
pub struct ReleaseCommand {
    pub request_id: String,
    pub order_id: u64,
    pub account: String,
    pub asset: String,
    pub amount: Money,
}

#[derive(Debug, Clone)]
pub struct SettleCommand {
    pub trade_id: String,
    pub buyer_id: String,
    pub seller_id: String,
    pub buyer_order_id: u64,
    pub seller_order_id: u64,
    pub base_asset: String,
    pub quote_asset: String,
    pub base_amount: i64,
    pub base_scale: u32,
    pub quote_amount: i64,
    pub quote_notional: i64,
    pub quote_scale: u32,
    pub legacy_scale: u32,
    pub buyer_fee: i64,
    pub seller_fee: i64,
}

#[derive(Clone)]
pub struct DurableLedger {
    pool: PgPool,
    stream_id: String,
    source_account: String,
    fee_account: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    available: i64,
    locked: i64,
    scale: u32,
}

struct Reservation {
    account: String,
    scale: i32,
    reserved: i64,
    consumed: i64,
    released: i64,
}

struct PreparedSettle {
    base_scale: u32,
    quote_scale: u32,
    notional: i64,
    buyer_debit: i64,
    seller_credit: i64,
    fee_total: i64,
    buyer_order: String,
    seller_order: String,
}

enum Write {
    Applied,
    Replayed,
}

enum KeyWrite {
    Inserted,
    Replay,
}

type Slots = BTreeMap<(String, String), Slot>;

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

impl DurableLedger {
    pub async fn connect(database_url: &str, config: DurableConfig) -> Result<Self, DurableError> {
        require_test_database(database_url)?;
        if config.stream_id.is_empty()
            || config.source_account.is_empty()
            || config.fee_account.is_empty()
        {
            return Err(DurableError::Config(
                "stream id, source account, and fee account are required".into(),
            ));
        }
        let pool = PgPool::connect(database_url).await.map_err(db)?;
        let dir = config.migrations_dir.unwrap_or_else(default_migrations_dir);
        apply_migrations(&pool, &dir)
            .await
            .map_err(DurableError::Database)?;
        let ledger = Self {
            pool,
            stream_id: config.stream_id,
            source_account: config.source_account,
            fee_account: config.fee_account,
        };
        ledger.reconcile().await?;
        Ok(ledger)
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn balances(&self) -> Result<Vec<StoredBalance>, DurableError> {
        let rows = sqlx::query(
            "SELECT account, asset, available_amount, locked_amount, scale
             FROM ledger.balances
             ORDER BY account, asset",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows
            .into_iter()
            .map(|row| StoredBalance {
                account: row.get("account"),
                asset: row.get("asset"),
                available: row.get("available_amount"),
                locked: row.get("locked_amount"),
                scale: row.get::<i32, _>("scale") as u32,
            })
            .collect())
    }

    pub async fn deposit(&self, command: DepositCommand) -> Result<CommandOutcome, DurableError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let result = self.deposit_tx(&mut tx, &command).await;
        finish(tx, result).await
    }

    pub async fn reserve(&self, command: ReserveCommand) -> Result<CommandOutcome, DurableError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let result = self.reserve_tx(&mut tx, &command).await;
        finish(tx, result).await
    }

    pub async fn release(&self, command: ReleaseCommand) -> Result<CommandOutcome, DurableError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let result = self.release_tx(&mut tx, &command).await;
        finish(tx, result).await
    }

    pub async fn settle(&self, command: SettleCommand) -> Result<CommandOutcome, DurableError> {
        let prepared = prepare_settle(&self.fee_account, &command)?;
        let mut tx = self.pool.begin().await.map_err(db)?;
        let result = self.settle_tx(&mut tx, &command, &prepared).await;
        finish(tx, result).await
    }

    async fn deposit_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        command: &DepositCommand,
    ) -> Result<Write, DurableError> {
        validate_id(&command.request_id)?;
        validate_account(&command.account)?;
        validate_asset(&command.asset)?;
        positive(command.amount.amount)?;
        let canonical = format!(
            "v1|deposit|{}|{}|{}|{}",
            command.account, command.asset, command.amount.amount, command.amount.scale
        );
        let key = format!("deposit:{}", command.request_id);
        let mut slots = lock_many(
            tx,
            &[
                (
                    command.account.clone(),
                    command.asset.clone(),
                    command.amount.scale,
                ),
                (
                    self.source_account.clone(),
                    command.asset.clone(),
                    command.amount.scale,
                ),
            ],
        )
        .await?;
        if let Some(write) = read_idempotency(tx, &key, &canonical).await? {
            return Ok(write);
        }
        {
            let slot = slots
                .get_mut(&(command.account.clone(), command.asset.clone()))
                .expect("locked account");
            apply_delta(slot, command.amount.amount, 0, false).map_err(reject)?;
        }
        {
            let slot = slots
                .get_mut(&(self.source_account.clone(), command.asset.clone()))
                .expect("locked source");
            apply_delta(slot, -command.amount.amount, 0, true).map_err(reject)?;
        }
        let user = parse_account(&command.account)?;
        let event = |metadata| LedgerEvent::FundsDeposited {
            metadata,
            user_id: user,
            asset: command.asset.clone(),
            amount: command.amount,
            external_reference: None,
            request_id: command.request_id.clone(),
            source_account: self.source_account.clone(),
        };
        let posted = post_event(
            tx,
            &self.stream_id,
            "funds_deposited",
            &key,
            &canonical,
            event,
        )
        .await?;
        if let Write::Replayed = posted.write {
            return Ok(Write::Replayed);
        }
        write_slots(tx, &slots).await?;
        write_snapshots(
            tx,
            &self.source_account,
            &self.fee_account,
            &slots,
            posted.event_id,
            posted.sequence,
        )
        .await?;
        Ok(Write::Applied)
    }

    async fn reserve_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        command: &ReserveCommand,
    ) -> Result<Write, DurableError> {
        validate_id(&command.request_id)?;
        validate_account(&command.account)?;
        validate_asset(&command.asset)?;
        positive(command.amount.amount)?;
        let order_key = order_key(command.order_id, &command.request_id, false);
        let canonical = format!(
            "v1|reserve|{}|{}|{}|{}|{}",
            command.account, order_key, command.asset, command.amount.amount, command.amount.scale
        );
        let key = format!("reserve:{}", command.request_id);
        let mut slots = lock_many(
            tx,
            &[(
                command.account.clone(),
                command.asset.clone(),
                command.amount.scale,
            )],
        )
        .await?;
        if let Some(write) = read_idempotency(tx, &key, &canonical).await? {
            return Ok(write);
        }
        {
            let slot = slots
                .get_mut(&(command.account.clone(), command.asset.clone()))
                .expect("locked account");
            let ordering = cmp_amount(
                slot.available,
                slot.scale,
                command.amount.amount,
                command.amount.scale,
            )
            .map_err(reject)?;
            if ordering == Ordering::Less {
                return Err(reject("insufficient_funds"));
            }
            apply_delta(slot, -command.amount.amount, command.amount.amount, false)
                .map_err(reject)?;
        }
        if lock_reservation(tx, &order_key, &command.asset)
            .await?
            .is_some()
        {
            return Err(reject("reservation_exists"));
        }
        let user = parse_account(&command.account)?;
        let asset = command.asset.clone();
        let amount = command.amount;
        let request_id = command.request_id.clone();
        let order_id = order_key.clone();
        let event = move |metadata| LedgerEvent::FundsReserved {
            metadata,
            request_id,
            user_id: user,
            asset,
            amount,
            order_id,
        };
        let posted = post_event(
            tx,
            &self.stream_id,
            "funds_reserved",
            &key,
            &canonical,
            event,
        )
        .await?;
        if let Write::Replayed = posted.write {
            return Ok(Write::Replayed);
        }
        write_slots(tx, &slots).await?;
        insert_reservation(
            tx,
            &order_key,
            &command.asset,
            &command.account,
            command.amount.scale,
            command.amount.amount,
        )
        .await?;
        write_snapshots(
            tx,
            &self.source_account,
            &self.fee_account,
            &slots,
            posted.event_id,
            posted.sequence,
        )
        .await?;
        Ok(Write::Applied)
    }

    async fn release_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        command: &ReleaseCommand,
    ) -> Result<Write, DurableError> {
        validate_id(&command.request_id)?;
        validate_account(&command.account)?;
        validate_asset(&command.asset)?;
        positive(command.amount.amount)?;
        let order_key = order_key(command.order_id, &command.request_id, true);
        let canonical = format!(
            "v1|release|{}|{}|{}|{}|{}",
            command.account, order_key, command.asset, command.amount.amount, command.amount.scale
        );
        let key = format!("release:{}", command.request_id);
        let mut slots = lock_many(
            tx,
            &[(
                command.account.clone(),
                command.asset.clone(),
                command.amount.scale,
            )],
        )
        .await?;
        if let Some(write) = read_idempotency(tx, &key, &canonical).await? {
            return Ok(write);
        }
        let reservation = lock_reservation(tx, &order_key, &command.asset)
            .await?
            .ok_or_else(|| reject("reservation_not_found"))?;
        ensure_reservation(&reservation, &command.account, command.amount.scale)?;
        let left = reservation_remaining(&reservation)?;
        let ordering = cmp_amount(
            left,
            command.amount.scale,
            command.amount.amount,
            command.amount.scale,
        )
        .map_err(reject)?;
        if ordering == Ordering::Less {
            return Err(reject("release_exceeded"));
        }
        if ordering != Ordering::Equal {
            return Err(reject("release_amount_mismatch"));
        }
        {
            let slot = slots
                .get_mut(&(command.account.clone(), command.asset.clone()))
                .expect("locked account");
            let locked = cmp_amount(
                slot.locked,
                slot.scale,
                command.amount.amount,
                command.amount.scale,
            )
            .map_err(reject)?;
            if locked == Ordering::Less {
                return Err(reject("insufficient_locked_funds"));
            }
            apply_delta(slot, command.amount.amount, -command.amount.amount, false)
                .map_err(reject)?;
        }
        let user = parse_account(&command.account)?;
        let asset = command.asset.clone();
        let amount = command.amount;
        let request_id = command.request_id.clone();
        let order_id = order_key.clone();
        let event = move |metadata| LedgerEvent::FundsReleased {
            metadata,
            request_id,
            user_id: user,
            asset,
            amount,
            order_id,
        };
        let posted = post_event(
            tx,
            &self.stream_id,
            "funds_released",
            &key,
            &canonical,
            event,
        )
        .await?;
        if let Write::Replayed = posted.write {
            return Ok(Write::Replayed);
        }
        write_slots(tx, &slots).await?;
        update_reservation(
            tx,
            &order_key,
            &command.asset,
            reservation.consumed,
            reservation
                .released
                .checked_add(command.amount.amount)
                .ok_or_else(|| reject("amount_out_of_range"))?,
        )
        .await?;
        write_snapshots(
            tx,
            &self.source_account,
            &self.fee_account,
            &slots,
            posted.event_id,
            posted.sequence,
        )
        .await?;
        Ok(Write::Applied)
    }

    async fn settle_tx(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        command: &SettleCommand,
        prepared: &PreparedSettle,
    ) -> Result<Write, DurableError> {
        let canonical = format!(
            "v1|settle|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            command.buyer_id,
            command.seller_id,
            prepared.buyer_order,
            prepared.seller_order,
            command.base_asset,
            command.quote_asset,
            command.base_amount,
            prepared.base_scale,
            prepared.notional,
            prepared.quote_scale,
            command.buyer_fee,
            command.seller_fee
        );
        let key = format!("settle:{}", command.trade_id);
        let mut pairs = vec![
            (
                command.buyer_id.clone(),
                command.quote_asset.clone(),
                prepared.quote_scale,
            ),
            (
                command.buyer_id.clone(),
                command.base_asset.clone(),
                prepared.base_scale,
            ),
            (
                command.seller_id.clone(),
                command.base_asset.clone(),
                prepared.base_scale,
            ),
            (
                command.seller_id.clone(),
                command.quote_asset.clone(),
                prepared.quote_scale,
            ),
        ];
        if prepared.fee_total != 0 {
            pairs.push((
                self.fee_account.clone(),
                command.quote_asset.clone(),
                prepared.quote_scale,
            ));
        }
        let mut slots = lock_many(tx, &pairs).await?;
        if let Some(write) = read_idempotency(tx, &key, &canonical).await? {
            return Ok(write);
        }
        let buyer_reservation = lock_reservation(tx, &prepared.buyer_order, &command.quote_asset)
            .await?
            .ok_or_else(|| reject("reservation_not_found"))?;
        let seller_reservation = lock_reservation(tx, &prepared.seller_order, &command.base_asset)
            .await?
            .ok_or_else(|| reject("reservation_not_found"))?;
        ensure_reservation(&buyer_reservation, &command.buyer_id, prepared.quote_scale)?;
        ensure_reservation(&seller_reservation, &command.seller_id, prepared.base_scale)?;
        ensure_consume(
            &buyer_reservation,
            prepared.buyer_debit,
            prepared.quote_scale,
        )?;
        ensure_consume(
            &seller_reservation,
            command.base_amount,
            prepared.base_scale,
        )?;

        debit_locked(
            &mut slots,
            &command.buyer_id,
            &command.quote_asset,
            prepared.buyer_debit,
            prepared.quote_scale,
        )?;
        credit_available(
            &mut slots,
            &command.buyer_id,
            &command.base_asset,
            command.base_amount,
            prepared.base_scale,
        )?;
        debit_locked(
            &mut slots,
            &command.seller_id,
            &command.base_asset,
            command.base_amount,
            prepared.base_scale,
        )?;
        credit_available(
            &mut slots,
            &command.seller_id,
            &command.quote_asset,
            prepared.seller_credit,
            prepared.quote_scale,
        )?;
        if prepared.fee_total != 0 {
            credit_available(
                &mut slots,
                &self.fee_account,
                &command.quote_asset,
                prepared.fee_total,
                prepared.quote_scale,
            )?;
        }

        let buyer = parse_account(&command.buyer_id)?;
        let seller = parse_account(&command.seller_id)?;
        let base_asset = command.base_asset.clone();
        let quote_asset = command.quote_asset.clone();
        let base_amount = Money::new(command.base_amount, prepared.base_scale);
        let quote_amount = Money::new(prepared.notional, prepared.quote_scale);
        let trade_id = command.trade_id.clone();
        let buyer_fee = command.buyer_fee;
        let seller_fee = command.seller_fee;
        let buyer_order = prepared.buyer_order.clone();
        let seller_order = prepared.seller_order.clone();
        let fee_account = self.fee_account.clone();
        let event = move |metadata| LedgerEvent::TradeSettled {
            metadata,
            trade_id,
            buyer_id: buyer,
            seller_id: seller,
            base_asset,
            quote_asset,
            base_amount,
            quote_amount,
            price: 0,
            maker_order_id: None,
            taker_order_id: None,
            buyer_fee,
            seller_fee,
            buyer_order_id: buyer_order,
            seller_order_id: seller_order,
            fee_account,
        };
        let posted = post_event(
            tx,
            &self.stream_id,
            "trade_settled",
            &key,
            &canonical,
            event,
        )
        .await?;
        if let Write::Replayed = posted.write {
            return Ok(Write::Replayed);
        }
        write_slots(tx, &slots).await?;
        update_reservation(
            tx,
            &prepared.buyer_order,
            &command.quote_asset,
            buyer_reservation
                .consumed
                .checked_add(prepared.buyer_debit)
                .ok_or_else(|| reject("amount_out_of_range"))?,
            buyer_reservation.released,
        )
        .await?;
        update_reservation(
            tx,
            &prepared.seller_order,
            &command.base_asset,
            seller_reservation
                .consumed
                .checked_add(command.base_amount)
                .ok_or_else(|| reject("amount_out_of_range"))?,
            seller_reservation.released,
        )
        .await?;
        insert_receipt(tx, command, prepared, &self.fee_account, posted.event_id).await?;
        write_snapshots(
            tx,
            &self.source_account,
            &self.fee_account,
            &slots,
            posted.event_id,
            posted.sequence,
        )
        .await?;
        Ok(Write::Applied)
    }

    async fn reconcile(&self) -> Result<(), DurableError> {
        let store = PostgresEventStore::with_stream_id(
            std::sync::Arc::new(self.pool.clone()),
            self.stream_id.clone(),
        );
        let events = store
            .load_all()
            .await
            .map_err(|e| DurableError::Database(e.to_string()))?;
        let folded = fold_events(&events)?;
        let mut tx = self.pool.begin().await.map_err(db)?;
        for ((account, asset), slot) in folded {
            let existing = sqlx::query(
                "SELECT available_amount, locked_amount, scale
                 FROM ledger.balances
                 WHERE account = $1 AND asset = $2
                 FOR UPDATE",
            )
            .bind(&account)
            .bind(&asset)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            match existing {
                None => {
                    sqlx::query(
                        "INSERT INTO ledger.balances
                         (account, asset, available_amount, locked_amount, scale)
                         VALUES ($1, $2, $3, $4, $5)",
                    )
                    .bind(&account)
                    .bind(&asset)
                    .bind(slot.available)
                    .bind(slot.locked)
                    .bind(slot.scale as i32)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                }
                Some(row) => {
                    let stored = Slot {
                        available: row.get("available_amount"),
                        locked: row.get("locked_amount"),
                        scale: row.get::<i32, _>("scale") as u32,
                    };
                    if stored != slot {
                        return Err(DurableError::Replay(format!(
                            "{account} {asset}: journal {slot:?} projection {stored:?}"
                        )));
                    }
                }
            }
        }
        tx.commit().await.map_err(db)?;
        Ok(())
    }
}

struct Posted {
    write: Write,
    event_id: Uuid,
    sequence: i64,
}

fn prepare_settle(
    fee_account: &str,
    command: &SettleCommand,
) -> Result<PreparedSettle, DurableError> {
    validate_id(&command.trade_id)?;
    validate_account(&command.buyer_id)?;
    validate_account(&command.seller_id)?;
    validate_asset(&command.base_asset)?;
    validate_asset(&command.quote_asset)?;
    if command.buyer_order_id == 0 || command.seller_order_id == 0 || fee_account.is_empty() {
        return Err(reject("invalid_request"));
    }
    if command.buyer_fee < 0 || command.seller_fee < 0 {
        return Err(reject("invalid_request"));
    }
    positive(command.base_amount)?;
    let base_scale = if command.base_scale != 0 {
        command.base_scale
    } else {
        command.legacy_scale
    };
    let quote_scale = if command.quote_scale != 0 {
        command.quote_scale
    } else {
        command.legacy_scale
    };
    let notional = if command.quote_notional != 0
        && command.quote_amount != 0
        && command.quote_notional != command.quote_amount
    {
        return Err(reject("invalid_request"));
    } else if command.quote_notional != 0 {
        command.quote_notional
    } else {
        command.quote_amount
    };
    positive(notional)?;
    let ordering =
        cmp_amount(notional, quote_scale, command.seller_fee, quote_scale).map_err(reject)?;
    if ordering == Ordering::Less {
        return Err(reject("invalid_request"));
    }
    let buyer_debit = notional
        .checked_add(command.buyer_fee)
        .ok_or_else(|| reject("amount_out_of_range"))?;
    let seller_credit = notional
        .checked_sub(command.seller_fee)
        .ok_or_else(|| reject("amount_out_of_range"))?;
    let fee_total = command
        .buyer_fee
        .checked_add(command.seller_fee)
        .ok_or_else(|| reject("amount_out_of_range"))?;
    Ok(PreparedSettle {
        base_scale,
        quote_scale,
        notional,
        buyer_debit,
        seller_credit,
        fee_total,
        buyer_order: command.buyer_order_id.to_string(),
        seller_order: command.seller_order_id.to_string(),
    })
}

fn debit_locked(
    slots: &mut Slots,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) -> Result<(), DurableError> {
    let slot = slots
        .get_mut(&(account.to_string(), asset.to_string()))
        .expect("locked balance");
    let ordering = cmp_amount(slot.locked, slot.scale, amount, scale).map_err(reject)?;
    if ordering == Ordering::Less {
        return Err(reject("insufficient_locked_funds"));
    }
    apply_delta(slot, 0, -amount, false).map_err(reject)
}

fn credit_available(
    slots: &mut Slots,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) -> Result<(), DurableError> {
    let slot = slots
        .get_mut(&(account.to_string(), asset.to_string()))
        .expect("locked balance");
    cmp_amount(0, slot.scale, 0, scale).map_err(reject)?;
    let allow_negative = false;
    apply_delta(slot, amount, 0, allow_negative).map_err(reject)
}

async fn finish(
    tx: Transaction<'_, Postgres>,
    result: Result<Write, DurableError>,
) -> Result<CommandOutcome, DurableError> {
    match result {
        Ok(Write::Applied) => {
            tx.commit().await.map_err(db)?;
            Ok(CommandOutcome {
                success: true,
                reason: String::new(),
                replayed: false,
            })
        }
        Ok(Write::Replayed) => {
            tx.rollback().await.map_err(db)?;
            Ok(CommandOutcome {
                success: true,
                reason: String::new(),
                replayed: true,
            })
        }
        Err(DurableError::Rejected(reason)) => {
            tx.rollback().await.map_err(db)?;
            Ok(CommandOutcome {
                success: false,
                reason,
                replayed: false,
            })
        }
        Err(error) => {
            let _ = tx.rollback().await;
            Err(error)
        }
    }
}

fn order_key(order_id: u64, request_id: &str, is_release: bool) -> String {
    if order_id != 0 {
        return order_id.to_string();
    }
    if is_release {
        if let Some(prefix) = request_id.strip_suffix(":release") {
            if !prefix.is_empty() {
                return prefix.to_string();
            }
        }
    }
    request_id.to_string()
}

fn validate_id(id: &str) -> Result<(), DurableError> {
    if id.is_empty() || id.len() > 200 {
        Err(reject("invalid_request"))
    } else {
        Ok(())
    }
}

fn validate_account(account: &str) -> Result<(), DurableError> {
    if account.is_empty() || account.len() > 200 || account.parse::<u64>().is_err() {
        Err(reject("invalid_request"))
    } else {
        Ok(())
    }
}

fn validate_asset(asset: &str) -> Result<(), DurableError> {
    if asset.is_empty() || asset.len() > 32 {
        Err(reject("invalid_request"))
    } else {
        Ok(())
    }
}

fn positive(amount: i64) -> Result<(), DurableError> {
    if amount > 0 {
        Ok(())
    } else {
        Err(reject("invalid_request"))
    }
}

fn parse_account(account: &str) -> Result<UserId, DurableError> {
    account
        .parse::<u64>()
        .map(UserId)
        .map_err(|_| reject("invalid_request"))
}

fn reject(code: &str) -> DurableError {
    DurableError::Rejected(code.to_string())
}

fn db(error: sqlx::Error) -> DurableError {
    DurableError::Database(error.to_string())
}

fn cmp_amount(
    have: i64,
    have_scale: u32,
    need: i64,
    need_scale: u32,
) -> Result<Ordering, &'static str> {
    Money::new(have, have_scale)
        .checked_cmp(Money::new(need, need_scale))
        .map_err(money_error_code)
}

fn apply_delta(
    slot: &mut Slot,
    available_delta: i64,
    locked_delta: i64,
    allow_negative_available: bool,
) -> Result<(), &'static str> {
    let available = slot
        .available
        .checked_add(available_delta)
        .ok_or("amount_out_of_range")?;
    let locked = slot
        .locked
        .checked_add(locked_delta)
        .ok_or("amount_out_of_range")?;
    if locked < 0 {
        return Err("insufficient_locked_funds");
    }
    if available < 0 && !allow_negative_available {
        return Err("insufficient_funds");
    }
    slot.available = available;
    slot.locked = locked;
    Ok(())
}

fn reservation_remaining(reservation: &Reservation) -> Result<i64, DurableError> {
    reservation
        .reserved
        .checked_sub(reservation.consumed)
        .and_then(|left| left.checked_sub(reservation.released))
        .ok_or_else(|| reject("amount_out_of_range"))
}

fn ensure_reservation(
    reservation: &Reservation,
    account: &str,
    scale: u32,
) -> Result<(), DurableError> {
    if reservation.account != account {
        return Err(reject("invalid_request"));
    }
    cmp_amount(0, reservation.scale as u32, 0, scale).map_err(reject)?;
    Ok(())
}

fn ensure_consume(reservation: &Reservation, amount: i64, scale: u32) -> Result<(), DurableError> {
    let left = reservation_remaining(reservation)?;
    let ordering = cmp_amount(left, reservation.scale as u32, amount, scale).map_err(reject)?;
    if ordering == Ordering::Less {
        Err(reject("reservation_exceeded"))
    } else {
        Ok(())
    }
}

async fn lock_many(
    tx: &mut Transaction<'_, Postgres>,
    pairs: &[(String, String, u32)],
) -> Result<Slots, DurableError> {
    let mut pairs = pairs.to_vec();
    pairs.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    let mut unique = Vec::new();
    for pair in pairs {
        if let Some((account, asset, scale)) = unique.last() {
            if account == &pair.0 && asset == &pair.1 {
                cmp_amount(0, *scale, 0, pair.2).map_err(reject)?;
                continue;
            }
        }
        unique.push(pair);
    }
    let mut slots = BTreeMap::new();
    for (account, asset, scale) in unique {
        let slot = lock_slot(tx, &account, &asset, scale).await?;
        slots.insert((account, asset), slot);
    }
    Ok(slots)
}

async fn lock_slot(
    tx: &mut Transaction<'_, Postgres>,
    account: &str,
    asset: &str,
    scale: u32,
) -> Result<Slot, DurableError> {
    sqlx::query(
        "INSERT INTO ledger.balances (account, asset, available_amount, locked_amount, scale)
         VALUES ($1, $2, 0, 0, $3)
         ON CONFLICT (account, asset) DO NOTHING",
    )
    .bind(account)
    .bind(asset)
    .bind(i32::try_from(scale).map_err(|_| reject("invalid_request"))?)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    let row = sqlx::query(
        "SELECT available_amount, locked_amount, scale
         FROM ledger.balances
         WHERE account = $1 AND asset = $2
         FOR UPDATE",
    )
    .bind(account)
    .bind(asset)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let slot = Slot {
        available: row.get("available_amount"),
        locked: row.get("locked_amount"),
        scale: row.get::<i32, _>("scale") as u32,
    };
    cmp_amount(0, slot.scale, 0, scale).map_err(reject)?;
    Ok(slot)
}

async fn read_idempotency(
    tx: &mut Transaction<'_, Postgres>,
    key: &str,
    canonical: &str,
) -> Result<Option<Write>, DurableError> {
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT payload_canonical FROM idempotency_keys
         WHERE idempotency_key = $1 AND category = 'ledger'",
    )
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    match existing {
        Some(payload) if payload == canonical => Ok(Some(Write::Replayed)),
        Some(_) => Err(reject("idempotency_conflict")),
        None => Ok(None),
    }
}

async fn post_event<F>(
    tx: &mut Transaction<'_, Postgres>,
    stream_id: &str,
    event_type: &str,
    key: &str,
    canonical: &str,
    build: F,
) -> Result<Posted, DurableError>
where
    F: FnOnce(scorpius_core::EventMetadata) -> LedgerEvent,
{
    let sequence: i64 = sqlx::query_scalar("SELECT get_next_sequence($1)")
        .bind(stream_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    if sequence <= 0 {
        return Err(DurableError::Database("sequence must be positive".into()));
    }
    let event_id = Uuid::new_v4();
    let metadata = create_metadata(
        sequence as u64,
        event_id.to_string(),
        None,
        None,
        SOURCE.to_string(),
    );
    let event = build(metadata);
    let payload =
        serde_json::to_value(&event).map_err(|e| DurableError::Serialization(e.to_string()))?;
    sqlx::query(
        "INSERT INTO events (
            stream_id, sequence, event_type, category, event_id,
            schema_version, timestamp_ns, causation_id, correlation_id,
            source, payload
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, NULL, $8, $9)",
    )
    .bind(stream_id)
    .bind(sequence)
    .bind(event_type)
    .bind(CATEGORY)
    .bind(event_id)
    .bind(event.metadata().schema_version as i32)
    .bind(event.metadata().timestamp)
    .bind(SOURCE)
    .bind(sqlx::types::Json(payload))
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    match insert_key(tx, key, canonical, event_id).await? {
        KeyWrite::Replay => Ok(Posted {
            write: Write::Replayed,
            event_id,
            sequence,
        }),
        KeyWrite::Inserted => Ok(Posted {
            write: Write::Applied,
            event_id,
            sequence,
        }),
    }
}

async fn insert_key(
    tx: &mut Transaction<'_, Postgres>,
    key: &str,
    canonical: &str,
    event_id: Uuid,
) -> Result<KeyWrite, DurableError> {
    let inserted = sqlx::query(
        "INSERT INTO idempotency_keys (idempotency_key, category, event_id, payload_canonical)
         VALUES ($1, 'ledger', $2, $3)",
    )
    .bind(key)
    .bind(event_id)
    .bind(canonical)
    .execute(&mut **tx)
    .await;
    match inserted {
        Ok(_) => Ok(KeyWrite::Inserted),
        Err(error) if unique_violation(&error) => {
            let existing: Option<String> = sqlx::query_scalar(
                "SELECT payload_canonical FROM idempotency_keys
                 WHERE idempotency_key = $1 AND category = 'ledger'",
            )
            .bind(key)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db)?;
            if existing.as_deref() == Some(canonical) {
                Ok(KeyWrite::Replay)
            } else {
                Err(reject("idempotency_conflict"))
            }
        }
        Err(error) => Err(db(error)),
    }
}

async fn write_slots(
    tx: &mut Transaction<'_, Postgres>,
    slots: &Slots,
) -> Result<(), DurableError> {
    for ((account, asset), slot) in slots {
        let updated = sqlx::query(
            "UPDATE ledger.balances
             SET available_amount = $3, locked_amount = $4, scale = $5
             WHERE account = $1 AND asset = $2",
        )
        .bind(account)
        .bind(asset)
        .bind(slot.available)
        .bind(slot.locked)
        .bind(slot.scale as i32)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
        if updated.rows_affected() != 1 {
            return Err(DurableError::Database(format!(
                "balance row missing for {account} {asset}"
            )));
        }
    }
    Ok(())
}

async fn write_snapshots(
    tx: &mut Transaction<'_, Postgres>,
    source_account: &str,
    fee_account: &str,
    slots: &Slots,
    event_id: Uuid,
    sequence: i64,
) -> Result<(), DurableError> {
    for ((account, asset), slot) in slots {
        if account == source_account || account == fee_account {
            continue;
        }
        let Some(user_id) = account.parse::<i64>().ok().filter(|id| *id >= 0) else {
            continue;
        };
        if slot.available < 0 || slot.locked < 0 {
            return Err(reject("insufficient_funds"));
        }
        sqlx::query(
            "INSERT INTO balance_snapshots (
                user_id, asset, available_amount, available_scale,
                locked_amount, locked_scale, last_processed_event_id, last_processed_sequence
             )
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (user_id, asset) DO UPDATE
             SET available_amount = $3,
                 available_scale = $4,
                 locked_amount = $5,
                 locked_scale = $6,
                 last_processed_event_id = $7,
                 last_processed_sequence = $8,
                 last_updated_at = NOW()",
        )
        .bind(user_id)
        .bind(asset)
        .bind(slot.available)
        .bind(slot.scale as i32)
        .bind(slot.locked)
        .bind(slot.scale as i32)
        .bind(event_id)
        .bind(sequence)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    Ok(())
}

async fn lock_reservation(
    tx: &mut Transaction<'_, Postgres>,
    order_id: &str,
    asset: &str,
) -> Result<Option<Reservation>, DurableError> {
    let row = sqlx::query(
        "SELECT account, scale, reserved, consumed, released
         FROM ledger.reservations
         WHERE order_id = $1 AND asset = $2
         FOR UPDATE",
    )
    .bind(order_id)
    .bind(asset)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(row.map(|row| Reservation {
        account: row.get("account"),
        scale: row.get("scale"),
        reserved: row.get("reserved"),
        consumed: row.get("consumed"),
        released: row.get("released"),
    }))
}

async fn insert_reservation(
    tx: &mut Transaction<'_, Postgres>,
    order_id: &str,
    asset: &str,
    account: &str,
    scale: u32,
    reserved: i64,
) -> Result<(), DurableError> {
    let inserted = sqlx::query(
        "INSERT INTO ledger.reservations
         (order_id, asset, account, scale, reserved, consumed, released)
         VALUES ($1, $2, $3, $4, $5, 0, 0)",
    )
    .bind(order_id)
    .bind(asset)
    .bind(account)
    .bind(i32::try_from(scale).map_err(|_| reject("invalid_request"))?)
    .bind(reserved)
    .execute(&mut **tx)
    .await;
    match inserted {
        Ok(_) => Ok(()),
        Err(error) if unique_violation(&error) => Err(reject("reservation_exists")),
        Err(error) => Err(db(error)),
    }
}

async fn update_reservation(
    tx: &mut Transaction<'_, Postgres>,
    order_id: &str,
    asset: &str,
    consumed: i64,
    released: i64,
) -> Result<(), DurableError> {
    let updated = sqlx::query(
        "UPDATE ledger.reservations
         SET consumed = $3, released = $4
         WHERE order_id = $1 AND asset = $2",
    )
    .bind(order_id)
    .bind(asset)
    .bind(consumed)
    .bind(released)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if updated.rows_affected() != 1 {
        return Err(DurableError::Database("reservation row missing".into()));
    }
    Ok(())
}

async fn insert_receipt(
    tx: &mut Transaction<'_, Postgres>,
    command: &SettleCommand,
    prepared: &PreparedSettle,
    fee_account: &str,
    event_id: Uuid,
) -> Result<(), DurableError> {
    let inserted = sqlx::query(
        "INSERT INTO ledger.settlement_receipts (
            trade_id, buyer_account, seller_account, buyer_order_id, seller_order_id,
            base_asset, quote_asset, base_amount, base_scale, quote_notional, quote_scale,
            buyer_fee, seller_fee, fee_account, event_id
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
    )
    .bind(&command.trade_id)
    .bind(&command.buyer_id)
    .bind(&command.seller_id)
    .bind(&prepared.buyer_order)
    .bind(&prepared.seller_order)
    .bind(&command.base_asset)
    .bind(&command.quote_asset)
    .bind(command.base_amount)
    .bind(prepared.base_scale as i32)
    .bind(prepared.notional)
    .bind(prepared.quote_scale as i32)
    .bind(command.buyer_fee)
    .bind(command.seller_fee)
    .bind(fee_account)
    .bind(event_id)
    .execute(&mut **tx)
    .await;
    match inserted {
        Ok(_) => Ok(()),
        Err(error) if unique_violation(&error) => Err(reject("idempotency_conflict")),
        Err(error) => Err(db(error)),
    }
}

fn unique_violation(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|db| db.code())
        .is_some_and(|code| code == "23505")
}

fn fold_events(events: &[LedgerEvent]) -> Result<Slots, DurableError> {
    let mut slots = BTreeMap::new();
    for event in events {
        apply_folded(&mut slots, event)?;
    }
    Ok(slots)
}

fn apply_folded(slots: &mut Slots, event: &LedgerEvent) -> Result<(), DurableError> {
    match event {
        LedgerEvent::FundsDeposited {
            user_id,
            asset,
            amount,
            source_account,
            ..
        } => {
            credit_folded(
                slots,
                &user_id.to_string(),
                asset,
                amount.amount,
                amount.scale,
                false,
            )?;
            if !source_account.is_empty() {
                credit_folded(
                    slots,
                    source_account,
                    asset,
                    -amount.amount,
                    amount.scale,
                    true,
                )?;
            }
        }
        LedgerEvent::FundsWithdrawn {
            user_id,
            asset,
            amount,
            ..
        } => {
            let slot = touch(slots, &user_id.to_string(), asset, amount.scale)?;
            let ordering = cmp_amount(slot.available, slot.scale, amount.amount, amount.scale)
                .map_err(|code| DurableError::Replay(code.into()))?;
            if ordering == Ordering::Less {
                return Err(DurableError::Replay("insufficient_funds".into()));
            }
            apply_delta(slot, -amount.amount, 0, false)
                .map_err(|code| DurableError::Replay(code.into()))?;
        }
        LedgerEvent::FundsReserved {
            user_id,
            asset,
            amount,
            ..
        } => {
            let slot = touch(slots, &user_id.to_string(), asset, amount.scale)?;
            let ordering = cmp_amount(slot.available, slot.scale, amount.amount, amount.scale)
                .map_err(|code| DurableError::Replay(code.into()))?;
            if ordering == Ordering::Less {
                return Err(DurableError::Replay("insufficient_funds".into()));
            }
            apply_delta(slot, -amount.amount, amount.amount, false)
                .map_err(|code| DurableError::Replay(code.into()))?;
        }
        LedgerEvent::FundsReleased {
            user_id,
            asset,
            amount,
            ..
        } => {
            let slot = touch(slots, &user_id.to_string(), asset, amount.scale)?;
            let ordering = cmp_amount(slot.locked, slot.scale, amount.amount, amount.scale)
                .map_err(|code| DurableError::Replay(code.into()))?;
            if ordering == Ordering::Less {
                return Err(DurableError::Replay("insufficient_locked_funds".into()));
            }
            apply_delta(slot, amount.amount, -amount.amount, false)
                .map_err(|code| DurableError::Replay(code.into()))?;
        }
        LedgerEvent::TradeSettled {
            buyer_id,
            seller_id,
            base_asset,
            quote_asset,
            base_amount,
            quote_amount,
            buyer_fee,
            seller_fee,
            fee_account,
            ..
        } => {
            let buyer_debit = quote_amount
                .amount
                .checked_add(*buyer_fee)
                .ok_or_else(|| DurableError::Replay("amount_out_of_range".into()))?;
            let seller_credit = quote_amount
                .amount
                .checked_sub(*seller_fee)
                .ok_or_else(|| DurableError::Replay("amount_out_of_range".into()))?;
            let fee_total = buyer_fee
                .checked_add(*seller_fee)
                .ok_or_else(|| DurableError::Replay("amount_out_of_range".into()))?;
            debit_folded(
                slots,
                &buyer_id.to_string(),
                quote_asset,
                buyer_debit,
                quote_amount.scale,
            )?;
            credit_folded(
                slots,
                &buyer_id.to_string(),
                base_asset,
                base_amount.amount,
                base_amount.scale,
                false,
            )?;
            debit_folded(
                slots,
                &seller_id.to_string(),
                base_asset,
                base_amount.amount,
                base_amount.scale,
            )?;
            credit_folded(
                slots,
                &seller_id.to_string(),
                quote_asset,
                seller_credit,
                quote_amount.scale,
                false,
            )?;
            if fee_total != 0 && !fee_account.is_empty() {
                credit_folded(
                    slots,
                    fee_account,
                    quote_asset,
                    fee_total,
                    quote_amount.scale,
                    false,
                )?;
            }
        }
    }
    Ok(())
}

fn credit_folded(
    slots: &mut Slots,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
    allow_negative: bool,
) -> Result<(), DurableError> {
    let slot = touch(slots, account, asset, scale)?;
    apply_delta(slot, amount, 0, allow_negative).map_err(|code| DurableError::Replay(code.into()))
}

fn debit_folded(
    slots: &mut Slots,
    account: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) -> Result<(), DurableError> {
    let slot = touch(slots, account, asset, scale)?;
    let ordering = cmp_amount(slot.locked, slot.scale, amount, scale)
        .map_err(|code| DurableError::Replay(code.into()))?;
    if ordering == Ordering::Less {
        return Err(DurableError::Replay("insufficient_locked_funds".into()));
    }
    apply_delta(slot, 0, -amount, false).map_err(|code| DurableError::Replay(code.into()))
}

fn touch<'a>(
    slots: &'a mut Slots,
    account: &str,
    asset: &str,
    scale: u32,
) -> Result<&'a mut Slot, DurableError> {
    let key = (account.to_string(), asset.to_string());
    if let Some(existing) = slots.get(&key) {
        cmp_amount(0, existing.scale, 0, scale)
            .map_err(|code| DurableError::Replay(code.into()))?;
    } else {
        slots.insert(
            key.clone(),
            Slot {
                available: 0,
                locked: 0,
                scale,
            },
        );
    }
    Ok(slots.get_mut(&key).expect("slot inserted"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_non_test_database_names() {
        assert!(require_test_database("postgresql://localhost/scorpius").is_err());
        assert!(require_test_database("postgresql://localhost/scorpius_test").is_ok());
        assert!(
            require_test_database("postgresql://localhost/scorpius_test?sslmode=disable").is_ok()
        );
    }
}
