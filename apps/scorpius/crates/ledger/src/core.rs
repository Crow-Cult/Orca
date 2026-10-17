use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use scorpius_core::{Money, MoneyError};

#[derive(Debug, Clone)]
pub struct Balance {
    pub available: Money,
    pub locked: Money,
}

/// Maps checked-arithmetic failures to the ledger's string error codes.
pub(crate) fn money_error_code(error: MoneyError) -> &'static str {
    match error {
        MoneyError::ScaleMismatch { .. } => "scale_mismatch",
        MoneyError::Overflow => "amount_out_of_range",
    }
}

/// `true` when `have < need`; amounts with different scales are an error.
pub(crate) fn is_less(have: Money, need: Money) -> Result<bool, &'static str> {
    have.checked_cmp(need)
        .map(|ordering| ordering == Ordering::Less)
        .map_err(money_error_code)
}

impl Balance {
    pub fn new(zero: Money) -> Self {
        Self {
            available: zero,
            locked: zero,
        }
    }

    // Each helper computes every new value before assigning, so a failed
    // operation leaves the balance unchanged.

    pub fn credit_available(&mut self, amount: Money) -> Result<(), MoneyError> {
        self.available = self.available.checked_add(amount)?;
        Ok(())
    }

    pub fn debit_available(&mut self, amount: Money) -> Result<(), MoneyError> {
        self.available = self.available.checked_sub(amount)?;
        Ok(())
    }

    pub fn debit_locked(&mut self, amount: Money) -> Result<(), MoneyError> {
        self.locked = self.locked.checked_sub(amount)?;
        Ok(())
    }

    /// Moves `amount` from available to locked.
    pub fn lock(&mut self, amount: Money) -> Result<(), MoneyError> {
        let available = self.available.checked_sub(amount)?;
        let locked = self.locked.checked_add(amount)?;
        self.available = available;
        self.locked = locked;
        Ok(())
    }

    /// Moves `amount` from locked to available.
    pub fn unlock(&mut self, amount: Money) -> Result<(), MoneyError> {
        let locked = self.locked.checked_sub(amount)?;
        let available = self.available.checked_add(amount)?;
        self.available = available;
        self.locked = locked;
        Ok(())
    }
}

#[derive(Debug)]
pub struct Ledger {
    /// (user_id, asset) -> Balance
    pub(crate) balances: HashMap<(String, String), Balance>,

    /// Idempotency keys (request_id / trade_id)
    pub(crate) processed_requests: HashSet<String>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self::new()
    }
}

impl Ledger {
    pub fn new() -> Self {
        Self {
            balances: HashMap::new(),
            processed_requests: HashSet::new(),
        }
    }

    pub fn balance_mut(&mut self, user: &str, asset: &str, zero: Money) -> &mut Balance {
        self.balances
            .entry((user.to_string(), asset.to_string()))
            .or_insert_with(|| Balance::new(zero))
    }

    /// List all balances (read-only snapshot). Returns (user_id, asset, available, locked).
    pub fn list_balances(&self) -> Vec<((String, String), Balance)> {
        self.balances
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// Deposit funds (idempotent by request_id). Creates balance if needed.
    pub fn deposit(
        &mut self,
        request_id: &str,
        user: &str,
        asset: &str,
        amount: Money,
    ) -> Result<(), &'static str> {
        if self.processed_requests.contains(request_id) {
            return Ok(());
        }
        let balance = self.balance_mut(user, asset, Money::new(0, amount.scale));
        balance.credit_available(amount).map_err(money_error_code)?;
        self.processed_requests.insert(request_id.to_string());
        Ok(())
    }

    pub fn reserve(
        &mut self,
        request_id: &str,
        user: &str,
        asset: &str,
        amount: Money,
    ) -> Result<(), &'static str> {
        if self.processed_requests.contains(request_id) {
            return Ok(()); // idempotent no-op
        }

        let balance = self.balance_mut(user, asset, Money::new(0, amount.scale));

        if is_less(balance.available, amount)? {
            return Err("insufficient_funds");
        }

        balance.lock(amount).map_err(money_error_code)?;

        self.processed_requests.insert(request_id.to_string());
        Ok(())
    }

    pub fn release(
        &mut self,
        request_id: &str,
        user: &str,
        asset: &str,
        amount: Money,
    ) -> Result<(), &'static str> {
        if self.processed_requests.contains(request_id) {
            return Ok(());
        }

        let balance = self.balance_mut(user, asset, Money::new(0, amount.scale));

        if is_less(balance.locked, amount)? {
            return Err("insufficient_locked_funds");
        }

        balance.unlock(amount).map_err(money_error_code)?;

        self.processed_requests.insert(request_id.to_string());
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn settle_trade(
        &mut self,
        trade_id: &str,
        buyer: &str,
        seller: &str,
        base_asset: &str,
        quote_asset: &str,
        base_amount: Money,
        quote_amount: Money,
    ) -> Result<(), &'static str> {
        if self.processed_requests.contains(trade_id) {
            return Ok(());
        }

        // Buyer: locked quote -> base available
        {
            let buyer_quote =
                self.balance_mut(buyer, quote_asset, Money::new(0, quote_amount.scale));
            if is_less(buyer_quote.locked, quote_amount)? {
                return Err("buyer_locked_insufficient");
            }
            buyer_quote
                .debit_locked(quote_amount)
                .map_err(money_error_code)?;
        }

        {
            let buyer_base = self.balance_mut(buyer, base_asset, Money::new(0, base_amount.scale));
            buyer_base
                .credit_available(base_amount)
                .map_err(money_error_code)?;
        }

        // Seller: locked base -> quote available
        {
            let seller_base =
                self.balance_mut(seller, base_asset, Money::new(0, base_amount.scale));
            if is_less(seller_base.locked, base_amount)? {
                return Err("seller_locked_insufficient");
            }
            seller_base
                .debit_locked(base_amount)
                .map_err(money_error_code)?;
        }

        {
            let seller_quote =
                self.balance_mut(seller, quote_asset, Money::new(0, quote_amount.scale));
            seller_quote
                .credit_available(quote_amount)
                .map_err(money_error_code)?;
        }

        self.processed_requests.insert(trade_id.to_string());
        Ok(())
    }
}
