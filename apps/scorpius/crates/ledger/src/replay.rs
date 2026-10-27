use crate::core::Ledger;
use crate::event_store::{EventStore, EventStoreError, EventStoreResult};
use scorpius_core::{ledger_event::LedgerEvent, Money, MoneyError};

fn money_event_error(error: MoneyError) -> EventStoreError {
    EventStoreError::InvalidEvent(error.to_string())
}

fn is_less_event(have: Money, need: Money) -> Result<bool, EventStoreError> {
    have.checked_cmp(need)
        .map(|ordering| ordering == std::cmp::Ordering::Less)
        .map_err(money_event_error)
}

/// Replay events to rebuild ledger state
///
/// This function deterministically rebuilds the entire ledger state
/// by replaying all events in sequence order.
pub async fn replay_events<E: EventStore>(event_store: &E) -> EventStoreResult<Ledger> {
    let mut ledger = Ledger::new();

    // Load all events in sequence order
    let events = event_store.load_all().await?;

    // Replay each event
    for event in events {
        replay_event(&mut ledger, &event)?;
    }

    Ok(ledger)
}

/// Replay events from a specific sequence number
///
/// Useful for incremental updates or checkpoint-based recovery.
pub async fn replay_from<E: EventStore>(
    event_store: &E,
    from_sequence: u64,
    initial_state: Ledger,
) -> EventStoreResult<Ledger> {
    let mut ledger = initial_state;

    // Load events from checkpoint
    let events = event_store.load_from(from_sequence).await?;

    // Replay remaining events
    for event in events {
        replay_event(&mut ledger, &event)?;
    }

    Ok(ledger)
}

/// Replay a single event to update ledger state
///
/// This is idempotent: replaying the same event multiple times
/// results in the same final state.
fn replay_event(ledger: &mut Ledger, event: &LedgerEvent) -> Result<(), EventStoreError> {
    match event {
        LedgerEvent::FundsDeposited {
            metadata,
            user_id,
            asset,
            amount,
            source_account,
            ..
        } => {
            // Idempotency check: skip if already processed
            if ledger.processed_requests.contains(&metadata.event_id) {
                return Ok(());
            }

            // Update balance
            let balance =
                ledger.balance_mut(&user_id.to_string(), asset, Money::new(0, amount.scale));
            balance
                .credit_available(*amount)
                .map_err(money_event_error)?;
            if !source_account.is_empty() {
                let source = ledger.balance_mut(source_account, asset, Money::new(0, amount.scale));
                source.debit_available(*amount).map_err(money_event_error)?;
            }

            // Mark as processed
            ledger.processed_requests.insert(metadata.event_id.clone());
        }

        LedgerEvent::FundsWithdrawn {
            metadata,
            user_id,
            asset,
            amount,
            ..
        } => {
            if ledger.processed_requests.contains(&metadata.event_id) {
                return Ok(());
            }

            let balance =
                ledger.balance_mut(&user_id.to_string(), asset, Money::new(0, amount.scale));

            // Validate sufficient balance
            if is_less_event(balance.available, *amount)? {
                return Err(EventStoreError::InvalidEvent(format!(
                    "Insufficient funds for withdrawal: user={}, asset={}, available={:?}, requested={:?}",
                    user_id, asset, balance.available, amount
                )));
            }

            balance
                .debit_available(*amount)
                .map_err(money_event_error)?;
            ledger.processed_requests.insert(metadata.event_id.clone());
        }

        LedgerEvent::FundsReserved {
            metadata: _,
            request_id,
            user_id,
            asset,
            amount,
            ..
        } => {
            // Use request_id as idempotency key
            if ledger.processed_requests.contains(request_id) {
                return Ok(());
            }

            let balance =
                ledger.balance_mut(&user_id.to_string(), asset, Money::new(0, amount.scale));

            if is_less_event(balance.available, *amount)? {
                return Err(EventStoreError::InvalidEvent(format!(
                    "Insufficient funds for reservation: user={}, asset={}, available={:?}, requested={:?}",
                    user_id, asset, balance.available, amount
                )));
            }

            balance.lock(*amount).map_err(money_event_error)?;
            ledger.processed_requests.insert(request_id.clone());
        }

        LedgerEvent::FundsReleased {
            metadata: _,
            request_id,
            user_id,
            asset,
            amount,
            ..
        } => {
            if ledger.processed_requests.contains(request_id) {
                return Ok(());
            }

            let balance =
                ledger.balance_mut(&user_id.to_string(), asset, Money::new(0, amount.scale));

            if is_less_event(balance.locked, *amount)? {
                return Err(EventStoreError::InvalidEvent(format!(
                    "Insufficient locked funds for release: user={}, asset={}, locked={:?}, requested={:?}",
                    user_id, asset, balance.locked, amount
                )));
            }

            balance.unlock(*amount).map_err(money_event_error)?;
            ledger.processed_requests.insert(request_id.clone());
        }

        LedgerEvent::TradeSettled {
            metadata: _,
            trade_id,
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
            if ledger.processed_requests.contains(trade_id) {
                return Ok(());
            }

            let buyer_debit = quote_amount
                .checked_add(Money::new(*buyer_fee, quote_amount.scale))
                .map_err(money_event_error)?;
            let seller_credit = quote_amount
                .checked_sub(Money::new(*seller_fee, quote_amount.scale))
                .map_err(money_event_error)?;
            let fee_total = Money::new(*buyer_fee, quote_amount.scale)
                .checked_add(Money::new(*seller_fee, quote_amount.scale))
                .map_err(money_event_error)?;

            // Buyer: locked quote -> available base
            {
                let buyer_quote = ledger.balance_mut(
                    &buyer_id.to_string(),
                    quote_asset,
                    Money::new(0, quote_amount.scale),
                );

                if is_less_event(buyer_quote.locked, buyer_debit)? {
                    return Err(EventStoreError::InvalidEvent(format!(
                        "Buyer locked insufficient for trade: buyer={}, asset={}, locked={:?}, required={:?}",
                        buyer_id, quote_asset, buyer_quote.locked, buyer_debit
                    )));
                }

                buyer_quote
                    .debit_locked(buyer_debit)
                    .map_err(money_event_error)?;
            }

            {
                let buyer_base = ledger.balance_mut(
                    &buyer_id.to_string(),
                    base_asset,
                    Money::new(0, base_amount.scale),
                );
                buyer_base
                    .credit_available(*base_amount)
                    .map_err(money_event_error)?;
            }

            // Seller: locked base -> available quote
            {
                let seller_base = ledger.balance_mut(
                    &seller_id.to_string(),
                    base_asset,
                    Money::new(0, base_amount.scale),
                );

                if is_less_event(seller_base.locked, *base_amount)? {
                    return Err(EventStoreError::InvalidEvent(format!(
                        "Seller locked insufficient for trade: seller={}, asset={}, locked={:?}, required={:?}",
                        seller_id, base_asset, seller_base.locked, base_amount
                    )));
                }

                seller_base
                    .debit_locked(*base_amount)
                    .map_err(money_event_error)?;
            }

            {
                let seller_quote = ledger.balance_mut(
                    &seller_id.to_string(),
                    quote_asset,
                    Money::new(0, quote_amount.scale),
                );
                seller_quote
                    .credit_available(seller_credit)
                    .map_err(money_event_error)?;
            }

            if !fee_account.is_empty() && fee_total.amount != 0 {
                let fees =
                    ledger.balance_mut(fee_account, quote_asset, Money::new(0, quote_amount.scale));
                fees.credit_available(fee_total)
                    .map_err(money_event_error)?;
            }

            ledger.processed_requests.insert(trade_id.clone());
        }
    }

    Ok(())
}
