//! Server-owned market configuration and order validation
//! (docs/specs/markets-money-identity.md, sections 3 and 6).

use crate::fees::{buy_reserve, sell_reserve, FeeRates};
use crate::ids::{AssetId, MarketId};
use crate::numeric::{
    format_decimal, notional, parse_decimal, pow10, written_decimals, AmountOutOfRange,
    AtomicAmount, DecimalError, PriceTicks, QtyLots, MAX_DECIMALS,
};
use crate::order::{OrderType, Side, TimeInForce};
use crate::reject::RejectCode;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

/// Environment variable naming the market configuration file.
pub const MARKETS_CONFIG_ENV: &str = "SCORPIUS_MARKETS_CONFIG";

/// The checked-in configuration, resolved from this crate's source location.
pub const DEFAULT_MARKETS_CONFIG: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/markets.toml");

/// IDs of the retired BTC/USDT assets and market; never reused.
pub const RESERVED_ASSET_IDS: [u32; 2] = [1, 2];
pub const RESERVED_MARKET_IDS: [u32; 1] = [1];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketStatus {
    Active,
    Halted,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetConfig {
    pub asset_id: AssetId,
    pub symbol: String,
    pub decimals: u32,
}

impl AssetConfig {
    pub fn format_atomic(&self, amount: AtomicAmount) -> String {
        let sign = if amount.0 < 0 { "-" } else { "" };
        format!(
            "{sign}{}",
            format_decimal(amount.0.unsigned_abs() as u128, self.decimals)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketConfig {
    pub market_id: MarketId,
    /// Display only; never used as identity.
    pub symbol: String,
    pub config_version: u32,
    pub status: MarketStatus,
    pub base: AssetConfig,
    pub quote: AssetConfig,
    /// Quote atomic units per whole base unit for one tick.
    pub tick_quote_atomic: u64,
    /// Base atomic units in one lot.
    pub lot_base_atomic: u64,
    /// Quote atomic units per (1 tick × 1 lot); derived, always a positive integer.
    pub notional_unit: u64,
    /// Fractional digits allowed in a price string (from `tick_size`).
    pub price_decimals: u32,
    /// Fractional digits allowed in a quantity string (from `lot_size`).
    pub quantity_decimals: u32,
    pub min_price: PriceTicks,
    pub max_price: PriceTicks,
    pub max_quantity: QtyLots,
    pub min_notional: AtomicAmount,
    pub fee_schedule_id: u32,
    pub fees: FeeRates,
}

/// A limit order that passed every check up to (not including) reservation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatedOrder {
    pub market_id: MarketId,
    pub config_version: u32,
    pub side: Side,
    pub price: PriceTicks,
    pub quantity: QtyLots,
    /// Notional at the limit price, in quote atomic units.
    pub notional: AtomicAmount,
    pub reserve_asset_id: AssetId,
    pub reserve_amount: AtomicAmount,
}

/// Order fields as received from a client, before parsing.
#[derive(Clone, Copy, Debug)]
pub struct LimitOrderInput<'a> {
    pub side: Side,
    pub order_type: OrderType,
    pub time_in_force: TimeInForce,
    pub price: Option<&'a str>,
    pub quantity: &'a str,
}

/// Only limit GTC orders are accepted until IOC is implemented (M2-E02-T01);
/// market orders without a price cap and FOK are never accepted (DR-0017).
pub fn check_supported(
    order_type: OrderType,
    time_in_force: TimeInForce,
) -> Result<(), RejectCode> {
    match (order_type, time_in_force) {
        (OrderType::Limit, TimeInForce::Gtc) => Ok(()),
        _ => Err(RejectCode::UnsupportedOrderType),
    }
}

impl MarketConfig {
    pub fn ensure_accepting(&self) -> Result<(), RejectCode> {
        match self.status {
            MarketStatus::Active => Ok(()),
            MarketStatus::Halted | MarketStatus::Closed => Err(RejectCode::MarketHalted),
        }
    }

    pub fn parse_price(&self, s: &str) -> Result<PriceTicks, RejectCode> {
        let value = parse_decimal(s, self.price_decimals).map_err(|e| match e {
            DecimalError::InvalidFormat => RejectCode::InvalidRequest,
            DecimalError::TooManyDecimals => RejectCode::InvalidPriceTick,
            DecimalError::Overflow => RejectCode::PriceOutOfBand,
        })?;
        let atomic = rescale(value, self.price_decimals, self.quote.decimals)
            .ok_or(RejectCode::PriceOutOfBand)?;
        let tick = self.tick_quote_atomic as u128;
        if atomic % tick != 0 {
            return Err(RejectCode::InvalidPriceTick);
        }
        u64::try_from(atomic / tick)
            .map(PriceTicks)
            .map_err(|_| RejectCode::PriceOutOfBand)
    }

    pub fn parse_quantity(&self, s: &str) -> Result<QtyLots, RejectCode> {
        let value = parse_decimal(s, self.quantity_decimals).map_err(|e| match e {
            DecimalError::InvalidFormat => RejectCode::InvalidRequest,
            DecimalError::TooManyDecimals => RejectCode::InvalidQuantityLot,
            DecimalError::Overflow => RejectCode::QuantityOutOfRange,
        })?;
        let atomic = rescale(value, self.quantity_decimals, self.base.decimals)
            .ok_or(RejectCode::QuantityOutOfRange)?;
        let lot = self.lot_base_atomic as u128;
        if atomic % lot != 0 {
            return Err(RejectCode::InvalidQuantityLot);
        }
        u64::try_from(atomic / lot)
            .map(QtyLots)
            .map_err(|_| RejectCode::QuantityOutOfRange)
    }

    pub fn format_price(&self, price: PriceTicks) -> String {
        let atomic = price.0 as u128 * self.tick_quote_atomic as u128;
        let shift = pow10(self.quote.decimals - self.price_decimals).unwrap_or(1);
        format_decimal(atomic / shift, self.price_decimals)
    }

    pub fn format_quantity(&self, quantity: QtyLots) -> String {
        let atomic = quantity.0 as u128 * self.lot_base_atomic as u128;
        let shift = pow10(self.base.decimals - self.quantity_decimals).unwrap_or(1);
        format_decimal(atomic / shift, self.quantity_decimals)
    }

    pub fn notional(
        &self,
        price: PriceTicks,
        quantity: QtyLots,
    ) -> Result<AtomicAmount, AmountOutOfRange> {
        notional(price, quantity, self.notional_unit)
    }

    /// Steps 2-4 of the validation order: bounds, checked arithmetic and
    /// minimum notional; also computes the reservation for step 5.
    pub fn validate_ticks(
        &self,
        side: Side,
        price: PriceTicks,
        quantity: QtyLots,
    ) -> Result<ValidatedOrder, RejectCode> {
        if price < self.min_price || price > self.max_price {
            return Err(RejectCode::PriceOutOfBand);
        }
        if quantity.0 < 1 || quantity > self.max_quantity {
            return Err(RejectCode::QuantityOutOfRange);
        }
        let amount_err = |_: AmountOutOfRange| RejectCode::AmountOutOfRange;
        let notional = self.notional(price, quantity).map_err(amount_err)?;
        let (reserve_asset_id, reserve_amount) = match side {
            Side::Buy => (
                self.quote.asset_id,
                buy_reserve(notional, self.fees).map_err(amount_err)?,
            ),
            Side::Sell => (
                self.base.asset_id,
                sell_reserve(quantity, self.lot_base_atomic).map_err(amount_err)?,
            ),
        };
        if notional < self.min_notional {
            return Err(RejectCode::BelowMinNotional);
        }
        Ok(ValidatedOrder {
            market_id: self.market_id,
            config_version: self.config_version,
            side,
            price,
            quantity,
            notional,
            reserve_asset_id,
            reserve_amount,
        })
    }

    /// Full validation of a client order before any mutation.
    pub fn validate_limit_order(
        &self,
        input: LimitOrderInput<'_>,
    ) -> Result<ValidatedOrder, RejectCode> {
        self.ensure_accepting()?;
        check_supported(input.order_type, input.time_in_force)?;
        let price = input.price.ok_or(RejectCode::InvalidRequest)?;
        let price = self.parse_price(price)?;
        let quantity = self.parse_quantity(input.quantity)?;
        self.validate_ticks(input.side, price, quantity)
    }
}

fn rescale(value: u128, from_decimals: u32, to_decimals: u32) -> Option<u128> {
    let factor = pow10(to_decimals.checked_sub(from_decimals)?)?;
    value.checked_mul(factor)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid market configuration: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

fn invalid<T>(msg: impl Into<String>) -> Result<T, ConfigError> {
    Err(ConfigError(msg.into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    assets: Vec<RawAsset>,
    fee_schedules: Vec<RawFeeSchedule>,
    markets: Vec<RawMarket>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAsset {
    asset_id: u32,
    symbol: String,
    decimals: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFeeSchedule {
    fee_schedule_id: u32,
    fee_asset_id: u32,
    maker_fee_ppm: u32,
    taker_fee_ppm: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMarket {
    market_id: u32,
    symbol: String,
    config_version: u32,
    status: MarketStatus,
    base_asset_id: u32,
    quote_asset_id: u32,
    tick_size: String,
    lot_size: String,
    min_price: String,
    max_price: String,
    max_quantity: String,
    min_notional: String,
    fee_schedule_id: u32,
}

/// All configured markets, validated at load. Services refuse to start with an
/// invalid configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketRegistry {
    markets: BTreeMap<MarketId, MarketConfig>,
}

impl MarketRegistry {
    pub fn from_toml_str(source: &str) -> Result<Self, ConfigError> {
        let raw: RawConfig = toml::from_str(source).map_err(|e| ConfigError(e.to_string()))?;
        build_registry(raw)
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| ConfigError(format!("cannot read {}: {e}", path.display())))?;
        Self::from_toml_str(&source)
    }

    /// Loads from `SCORPIUS_MARKETS_CONFIG`, or from the checked-in
    /// [`DEFAULT_MARKETS_CONFIG`] when unset.
    pub fn load_from_env() -> Result<(Self, PathBuf), ConfigError> {
        let path = std::env::var_os(MARKETS_CONFIG_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_MARKETS_CONFIG));
        Self::load(&path).map(|registry| (registry, path))
    }

    pub fn from_markets(
        markets: impl IntoIterator<Item = MarketConfig>,
    ) -> Result<Self, ConfigError> {
        let mut map = BTreeMap::new();
        for market in markets {
            if map.insert(market.market_id, market).is_some() {
                return invalid("duplicate market_id");
            }
        }
        if map.is_empty() {
            return invalid("no markets configured");
        }
        Ok(Self { markets: map })
    }

    pub fn get(&self, market_id: MarketId) -> Result<&MarketConfig, RejectCode> {
        self.markets
            .get(&market_id)
            .ok_or(RejectCode::UnknownMarket)
    }

    pub fn markets(&self) -> impl Iterator<Item = &MarketConfig> {
        self.markets.values()
    }

    /// An asset traded in at least one configured market.
    pub fn asset(&self, asset_id: AssetId) -> Option<&AssetConfig> {
        self.markets
            .values()
            .flat_map(|m| [&m.base, &m.quote])
            .find(|asset| asset.asset_id == asset_id)
    }
}

fn build_registry(raw: RawConfig) -> Result<MarketRegistry, ConfigError> {
    let mut assets = BTreeMap::new();
    for asset in raw.assets {
        if RESERVED_ASSET_IDS.contains(&asset.asset_id) || asset.asset_id == 0 {
            return invalid(format!("asset_id {} is reserved", asset.asset_id));
        }
        if asset.symbol.trim().is_empty() {
            return invalid(format!("asset {} has an empty symbol", asset.asset_id));
        }
        if asset.decimals > MAX_DECIMALS {
            return invalid(format!("asset {} has too many decimals", asset.asset_id));
        }
        let config = AssetConfig {
            asset_id: AssetId(asset.asset_id),
            symbol: asset.symbol,
            decimals: asset.decimals,
        };
        if assets.insert(asset.asset_id, config).is_some() {
            return invalid(format!("duplicate asset_id {}", asset.asset_id));
        }
    }

    let mut schedules = BTreeMap::new();
    for schedule in raw.fee_schedules {
        if schedule.maker_fee_ppm >= 1_000_000 || schedule.taker_fee_ppm >= 1_000_000 {
            return invalid(format!(
                "fee schedule {} rate must be below 100%",
                schedule.fee_schedule_id
            ));
        }
        if schedules
            .insert(schedule.fee_schedule_id, schedule)
            .is_some()
        {
            return invalid("duplicate fee_schedule_id");
        }
    }

    let mut markets = Vec::new();
    let mut seen = BTreeSet::new();
    for market in raw.markets {
        let id = market.market_id;
        if RESERVED_MARKET_IDS.contains(&id) || id == 0 {
            return invalid(format!("market_id {id} is reserved"));
        }
        if !seen.insert(id) {
            return invalid(format!("duplicate market_id {id}"));
        }
        let base = assets
            .get(&market.base_asset_id)
            .cloned()
            .ok_or_else(|| ConfigError(format!("market {id}: unknown base asset")))?;
        let quote = assets
            .get(&market.quote_asset_id)
            .cloned()
            .ok_or_else(|| ConfigError(format!("market {id}: unknown quote asset")))?;
        let schedule = schedules
            .get(&market.fee_schedule_id)
            .ok_or_else(|| ConfigError(format!("market {id}: unknown fee schedule")))?;
        markets.push(build_market(market, base, quote, schedule)?);
    }
    MarketRegistry::from_markets(markets)
}

fn build_market(
    raw: RawMarket,
    base: AssetConfig,
    quote: AssetConfig,
    schedule: &RawFeeSchedule,
) -> Result<MarketConfig, ConfigError> {
    let id = raw.market_id;
    let err = |what: &str| ConfigError(format!("market {id}: {what}"));
    if base.asset_id == quote.asset_id {
        return Err(err("base and quote must differ"));
    }
    if raw.symbol.trim().is_empty() {
        return Err(err("empty symbol"));
    }
    if raw.config_version == 0 {
        return Err(err("config_version must be at least 1"));
    }
    if schedule.fee_asset_id != quote.asset_id.0 {
        return Err(err("fees must be charged in the quote asset"));
    }

    let tick_quote_atomic = parse_positive_atomic(&raw.tick_size, quote.decimals)
        .ok_or_else(|| err("tick_size must be a positive amount within quote decimals"))?;
    let lot_base_atomic = parse_positive_atomic(&raw.lot_size, base.decimals)
        .ok_or_else(|| err("lot_size must be a positive amount within base decimals"))?;

    let product = tick_quote_atomic as u128 * lot_base_atomic as u128;
    let base_scale = pow10(base.decimals).ok_or_else(|| err("base decimals out of range"))?;
    if product % base_scale != 0 || product / base_scale == 0 {
        return Err(err(
            "notional_unit (tick x lot / 10^base_decimals) must be a positive integer",
        ));
    }
    let notional_unit =
        u64::try_from(product / base_scale).map_err(|_| err("notional_unit out of range"))?;

    let mut config = MarketConfig {
        market_id: MarketId(id),
        symbol: raw.symbol,
        config_version: raw.config_version,
        status: raw.status,
        price_decimals: written_decimals(&raw.tick_size),
        quantity_decimals: written_decimals(&raw.lot_size),
        base,
        quote,
        tick_quote_atomic,
        lot_base_atomic,
        notional_unit,
        min_price: PriceTicks(0),
        max_price: PriceTicks(0),
        max_quantity: QtyLots(0),
        min_notional: AtomicAmount(0),
        fee_schedule_id: schedule.fee_schedule_id,
        fees: FeeRates {
            maker_ppm: schedule.maker_fee_ppm,
            taker_ppm: schedule.taker_fee_ppm,
        },
    };
    config.min_price = config
        .parse_price(&raw.min_price)
        .map_err(|_| err("min_price must be a whole number of ticks"))?;
    config.max_price = config
        .parse_price(&raw.max_price)
        .map_err(|_| err("max_price must be a whole number of ticks"))?;
    config.max_quantity = config
        .parse_quantity(&raw.max_quantity)
        .map_err(|_| err("max_quantity must be a whole number of lots"))?;
    let min_notional = parse_decimal(&raw.min_notional, config.quote.decimals)
        .ok()
        .and_then(|v| i64::try_from(v).ok())
        .ok_or_else(|| err("min_notional must be an amount within quote decimals"))?;
    config.min_notional = AtomicAmount(min_notional);

    if config.min_price.0 < 1 || config.min_price > config.max_price {
        return Err(err(
            "price bounds must satisfy 1 tick <= min_price <= max_price",
        ));
    }
    if config.max_quantity.0 < 1 {
        return Err(err("max_quantity must be at least one lot"));
    }
    if config.min_notional.0 < 1 {
        return Err(err("min_notional must be positive"));
    }
    let max_notional = config
        .notional(config.max_price, config.max_quantity)
        .map_err(|_| err("max_price x max_quantity does not fit i64"))?;
    buy_reserve(max_notional, config.fees)
        .map_err(|_| err("maximum buy reservation does not fit i64"))?;
    sell_reserve(config.max_quantity, config.lot_base_atomic)
        .map_err(|_| err("maximum sell reservation does not fit i64"))?;
    Ok(config)
}

fn parse_positive_atomic(s: &str, decimals: u32) -> Option<u64> {
    let value = parse_decimal(s, decimals).ok()?;
    let value = u64::try_from(value).ok()?;
    (value > 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOL_USDC: &str = r#"
[[assets]]
asset_id = 3
symbol = "SOL"
decimals = 9

[[assets]]
asset_id = 4
symbol = "USDC"
decimals = 6

[[fee_schedules]]
fee_schedule_id = 1
fee_asset_id = 4
maker_fee_ppm = 400
taker_fee_ppm = 700

[[markets]]
market_id = 2
symbol = "SOL/USDC"
config_version = 1
status = "active"
base_asset_id = 3
quote_asset_id = 4
tick_size = "0.01"
lot_size = "0.0001"
min_price = "1.00"
max_price = "10000000.00"
max_quantity = "1000.0000"
min_notional = "10.000000"
fee_schedule_id = 1
"#;

    fn market() -> MarketConfig {
        MarketRegistry::from_toml_str(SOL_USDC)
            .unwrap()
            .get(MarketId(2))
            .unwrap()
            .clone()
    }

    #[test]
    fn derives_contract_parameters() {
        let m = market();
        assert_eq!(m.tick_quote_atomic, 10_000);
        assert_eq!(m.lot_base_atomic, 100_000);
        assert_eq!(m.notional_unit, 1);
        assert_eq!(m.price_decimals, 2);
        assert_eq!(m.quantity_decimals, 4);
        assert_eq!(m.min_price, PriceTicks(100));
        assert_eq!(m.max_price, PriceTicks(1_000_000_000));
        assert_eq!(m.max_quantity, QtyLots(10_000_000));
        assert_eq!(m.min_notional, AtomicAmount(10_000_000));
    }

    fn with(replace: &str, by: &str) -> Result<MarketRegistry, ConfigError> {
        assert!(SOL_USDC.contains(replace), "{replace}");
        MarketRegistry::from_toml_str(&SOL_USDC.replace(replace, by))
    }

    #[test]
    fn rejects_invalid_configurations() {
        let cases = [
            ("lot_size = \"0.0001\"", "lot_size = \"0.000000001\""),
            ("tick_size = \"0.01\"", "tick_size = \"0\""),
            ("tick_size = \"0.01\"", "tick_size = \"0.0000001\""),
            ("market_id = 2", "market_id = 1"),
            ("asset_id = 3", "asset_id = 2"),
            ("min_price = \"1.00\"", "min_price = \"20000000.00\""),
            ("min_price = \"1.00\"", "min_price = \"0.00\""),
            (
                "max_price = \"10000000.00\"",
                "max_price = \"100000000000000000.00\"",
            ),
            ("max_quantity = \"1000.0000\"", "max_quantity = \"0.0000\""),
            ("min_notional = \"10.000000\"", "min_notional = \"0\""),
            ("quote_asset_id = 4", "quote_asset_id = 9"),
            ("quote_asset_id = 4", "quote_asset_id = 3"),
            ("fee_asset_id = 4", "fee_asset_id = 3"),
            ("taker_fee_ppm = 700", "taker_fee_ppm = 1000000"),
            ("config_version = 1", "config_version = 0"),
            ("status = \"active\"", "status = \"paused\""),
        ];
        for (from, to) in cases {
            assert!(with(from, to).is_err(), "{from} -> {to} should be rejected");
        }
    }

    #[test]
    fn rejects_unknown_fields() {
        let source = SOL_USDC.replace(
            "symbol = \"SOL/USDC\"",
            "symbol = \"SOL/USDC\"\nunknown = 1",
        );
        assert!(MarketRegistry::from_toml_str(&source).is_err());
    }

    #[test]
    fn checked_in_config_matches_contract() {
        let registry = MarketRegistry::load(Path::new(DEFAULT_MARKETS_CONFIG)).unwrap();
        assert_eq!(registry.markets().count(), 1);
        assert_eq!(registry.get(MarketId(2)).unwrap(), &market());
    }

    #[test]
    fn unknown_market_is_rejected() {
        let registry = MarketRegistry::from_toml_str(SOL_USDC).unwrap();
        assert_eq!(
            registry.get(MarketId(999)).unwrap_err(),
            RejectCode::UnknownMarket
        );
    }

    #[test]
    fn formats_round_trip() {
        let m = market();
        assert_eq!(m.format_price(PriceTicks(6_500_000)), "65000.00");
        assert_eq!(m.format_quantity(QtyLots(150)), "0.0150");
        assert_eq!(
            m.quote.format_atomic(AtomicAmount(975_682_501)),
            "975.682501"
        );
        assert_eq!(
            m.base.format_atomic(AtomicAmount(15_000_000)),
            "0.015000000"
        );
        assert_eq!(m.parse_price("65000.00"), Ok(PriceTicks(6_500_000)));
    }

    #[test]
    fn halted_and_closed_markets_reject() {
        for status in [MarketStatus::Halted, MarketStatus::Closed] {
            let mut m = market();
            m.status = status;
            let input = LimitOrderInput {
                side: Side::Buy,
                order_type: OrderType::Limit,
                time_in_force: TimeInForce::Gtc,
                price: Some("65000.00"),
                quantity: "0.0150",
            };
            assert_eq!(m.validate_limit_order(input), Err(RejectCode::MarketHalted));
        }
    }
}
