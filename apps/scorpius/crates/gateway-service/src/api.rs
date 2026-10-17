//! HTTP request validation, error mapping and response views. Every amount is
//! computed by `scorpius_core`, so the gateway and matching agree on ticks,
//! lots, notional and reservations.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use proto::generated::{self as pb, OrderState, TradeExecuted};
use serde::{Deserialize, Serialize};

use scorpius_core::{
    AssetConfig, AtomicAmount, ClientOrderId, LimitOrderInput, MarketConfig, MarketId,
    MarketRegistry, OrderType, PriceTicks, QtyLots, RejectCode, Side, TimeInForce, ValidatedOrder,
};

use crate::idempotency::OrderFingerprint;
use crate::identity::IdentityError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorBody {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: StatusCode,
    pub body: ErrorBody,
}

impl ApiError {
    fn new(status: StatusCode, code: &str) -> Self {
        Self {
            status,
            body: ErrorBody {
                error: code.to_string(),
                message: None,
                order_id: None,
            },
        }
    }

    pub fn reject(code: RejectCode) -> Self {
        Self::new(reject_status(code), code.as_str())
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::reject(RejectCode::InvalidRequest).with_message(message)
    }

    pub fn unauthenticated() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthenticated")
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_GATEWAY, "upstream_unavailable").with_message(message)
    }

    /// The outcome is unknown; nothing was released. Retry with the same key.
    pub fn outcome_pending() -> Self {
        Self::new(StatusCode::ACCEPTED, "outcome_pending")
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.body.message = Some(message.into());
        self
    }

    pub fn with_order_id(mut self, order_id: u64) -> Self {
        self.body.order_id = Some(order_id.to_string());
        self
    }
}

impl From<IdentityError> for ApiError {
    fn from(error: IdentityError) -> Self {
        match error {
            IdentityError::Unauthenticated => ApiError::unauthenticated(),
            IdentityError::Unavailable => {
                ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "identity_unavailable")
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

/// HTTP status for each contract code (docs/specs/markets-money-identity.md 7.4-7.6).
pub fn reject_status(code: RejectCode) -> StatusCode {
    match code {
        RejectCode::InvalidRequest
        | RejectCode::InvalidPriceTick
        | RejectCode::InvalidQuantityLot
        | RejectCode::PriceOutOfBand
        | RejectCode::QuantityOutOfRange
        | RejectCode::AmountOutOfRange
        | RejectCode::BelowMinNotional
        | RejectCode::UnsupportedOrderType
        | RejectCode::UnknownMarket => StatusCode::BAD_REQUEST,
        RejectCode::InsufficientBalance => StatusCode::UNPROCESSABLE_ENTITY,
        RejectCode::MarketHalted => StatusCode::SERVICE_UNAVAILABLE,
        RejectCode::IdempotencyConflict | RejectCode::OrderNotOpen => StatusCode::CONFLICT,
        RejectCode::OrderNotFound => StatusCode::NOT_FOUND,
    }
}

/// Place-order body. Identity fields (`account_id`, `user_id`) are unknown
/// fields and therefore rejected.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceOrderBody {
    pub market_id: u32,
    pub client_order_id: String,
    pub side: Side,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub time_in_force: TimeInForce,
    #[serde(default)]
    pub price: Option<String>,
    pub quantity: String,
}

#[derive(Debug, Clone)]
pub struct PreparedOrder {
    pub client_order_id: ClientOrderId,
    pub fingerprint: OrderFingerprint,
    pub validated: ValidatedOrder,
    pub reserve_asset: AssetConfig,
}

/// Validation steps 1-4 of the money contract, before any mutation.
pub fn prepare_order(
    registry: &MarketRegistry,
    body: &PlaceOrderBody,
) -> Result<PreparedOrder, RejectCode> {
    let client_order_id =
        ClientOrderId::parse(&body.client_order_id).map_err(|_| RejectCode::InvalidRequest)?;
    let market = registry.get(MarketId(body.market_id))?;
    let validated = market.validate_limit_order(LimitOrderInput {
        side: body.side,
        order_type: body.order_type,
        time_in_force: body.time_in_force,
        price: body.price.as_deref(),
        quantity: &body.quantity,
    })?;
    let reserve_asset = match body.side {
        Side::Buy => market.quote.clone(),
        Side::Sell => market.base.clone(),
    };
    Ok(PreparedOrder {
        client_order_id,
        fingerprint: OrderFingerprint {
            market_id: market.market_id,
            side: body.side,
            order_type: body.order_type,
            time_in_force: body.time_in_force,
            price: validated.price,
            quantity: validated.quantity,
        },
        validated,
        reserve_asset,
    })
}

/// Deposit body for simulated test funds. The account comes from identity.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepositBody {
    pub asset_id: u32,
    pub amount: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmountView {
    pub asset_id: u32,
    pub amount: String,
}

impl AmountView {
    pub fn new(asset: &AssetConfig, amount: AtomicAmount) -> Self {
        Self {
            asset_id: asset.asset_id.0,
            amount: asset.format_atomic(amount),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderView {
    pub order_id: String,
    pub client_order_id: String,
    pub market_id: u32,
    pub status: String,
    pub side: String,
    #[serde(rename = "type")]
    pub order_type: String,
    pub time_in_force: String,
    pub price: String,
    pub quantity: String,
    pub filled_quantity: String,
    pub remaining_quantity: String,
    pub config_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillView {
    pub trade_id: String,
    pub liquidity_role: String,
    pub price: String,
    pub quantity: String,
    pub notional: AmountView,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceOrderView {
    #[serde(flatten)]
    pub order: OrderView,
    pub reserved: AmountView,
    pub fills: Vec<FillView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderDetailView {
    #[serde(flatten)]
    pub order: OrderView,
    pub fills: Vec<FillView>,
}

pub fn side_str(value: i32) -> &'static str {
    match pb::Side::try_from(value) {
        Ok(pb::Side::Buy) => "buy",
        Ok(pb::Side::Sell) => "sell",
        _ => "unknown",
    }
}

pub fn time_in_force_str(value: i32) -> &'static str {
    match pb::TimeInForce::try_from(value) {
        Ok(pb::TimeInForce::Gtc) => "gtc",
        Ok(pb::TimeInForce::Ioc) => "ioc",
        Ok(pb::TimeInForce::Fok) => "fok",
        _ => "unknown",
    }
}

pub fn side_to_proto(side: Side) -> i32 {
    match side {
        Side::Buy => pb::Side::Buy as i32,
        Side::Sell => pb::Side::Sell as i32,
    }
}

pub fn order_type_to_proto(order_type: OrderType) -> i32 {
    match order_type {
        OrderType::Limit => pb::OrderType::Limit as i32,
        OrderType::Market => pb::OrderType::Market as i32,
    }
}

pub fn time_in_force_to_proto(tif: TimeInForce) -> i32 {
    match tif {
        TimeInForce::Gtc => pb::TimeInForce::Gtc as i32,
        TimeInForce::Ioc => pb::TimeInForce::Ioc as i32,
        TimeInForce::Fok => pb::TimeInForce::Fok as i32,
    }
}

pub fn order_view(market: &MarketConfig, order: &OrderState) -> OrderView {
    OrderView {
        order_id: order.order_id.to_string(),
        client_order_id: order.client_order_id.clone(),
        market_id: order.market_id,
        status: order.status.clone(),
        side: side_str(order.side).to_string(),
        order_type: "limit".to_string(),
        time_in_force: time_in_force_str(order.time_in_force).to_string(),
        price: market.format_price(PriceTicks(order.price_ticks)),
        quantity: market.format_quantity(QtyLots(order.quantity_lots)),
        filled_quantity: market.format_quantity(QtyLots(order.filled_lots)),
        remaining_quantity: market.format_quantity(QtyLots(order.remaining_lots)),
        config_version: order.config_version,
    }
}

/// A fill from the point of view of `order_id`. Counterparty accounts are not
/// exposed.
pub fn fill_view(market: &MarketConfig, trade: &TradeExecuted, order_id: u64) -> FillView {
    let role = if trade.maker_order_id == order_id {
        "maker"
    } else {
        "taker"
    };
    FillView {
        trade_id: trade.trade_id.clone(),
        liquidity_role: role.to_string(),
        price: market.format_price(PriceTicks(trade.price_ticks)),
        quantity: market.format_quantity(QtyLots(trade.quantity_lots)),
        notional: AmountView::new(&market.quote, AtomicAmount(trade.notional)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scorpius_core::market_config::DEFAULT_MARKETS_CONFIG;
    use serde_json::Value;
    use std::path::Path;

    fn fixture() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../core/tests/fixtures/sol_usdc_examples.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn registry() -> MarketRegistry {
        MarketRegistry::load(Path::new(DEFAULT_MARKETS_CONFIG)).unwrap()
    }

    fn parse_body(value: &Value) -> Result<PlaceOrderBody, serde_json::Error> {
        serde_json::from_value(value.clone())
    }

    #[test]
    fn example_7_1_reserves_notional_plus_fee_buffer() {
        let f = fixture();
        let ex = &f["valid_limit_buy"];
        let prepared = prepare_order(&registry(), &parse_body(&ex["request"]).unwrap()).unwrap();
        assert_eq!(
            prepared.reserve_asset.asset_id.0 as i64,
            ex["reserve_asset_id"].as_i64().unwrap()
        );
        assert_eq!(
            prepared.validated.reserve_amount.0,
            ex["reserve"].as_i64().unwrap()
        );
        assert_eq!(
            AmountView::new(&prepared.reserve_asset, prepared.validated.reserve_amount).amount,
            ex["reserve_display"].as_str().unwrap()
        );
    }

    #[test]
    fn sell_reserves_base_atomic_units() {
        let f = fixture();
        let ex = &f["valid_limit_sell"];
        let prepared = prepare_order(&registry(), &parse_body(&ex["request"]).unwrap()).unwrap();
        assert_eq!(prepared.reserve_asset.symbol, "SOL");
        assert_eq!(
            prepared.validated.reserve_amount.0,
            ex["reserve"].as_i64().unwrap()
        );
    }

    #[test]
    fn fixture_rejections_map_to_contract_codes_and_statuses() {
        let f = fixture();
        let registry = registry();
        let base = &f["valid_limit_buy"]["request"];
        for case in f["rejections"].as_array().unwrap() {
            let mut request = base.clone();
            for (key, value) in case["override"].as_object().unwrap() {
                request[key] = value.clone();
            }
            let expected: RejectCode = case["code"].as_str().unwrap().parse().unwrap();
            let actual = match parse_body(&request) {
                Err(_) => RejectCode::InvalidRequest,
                Ok(body) => prepare_order(&registry, &body).unwrap_err(),
            };
            assert_eq!(actual, expected, "{case}");
            assert_eq!(reject_status(actual), StatusCode::BAD_REQUEST, "{case}");
        }
    }

    #[test]
    fn equivalent_decimal_spellings_share_a_fingerprint() {
        let f = fixture();
        let mut a = f["valid_limit_buy"]["request"].clone();
        let mut b = a.clone();
        a["price"] = Value::from("65000");
        b["price"] = Value::from("65000.00");
        let registry = registry();
        let fa = prepare_order(&registry, &parse_body(&a).unwrap())
            .unwrap()
            .fingerprint;
        let fb = prepare_order(&registry, &parse_body(&b).unwrap())
            .unwrap()
            .fingerprint;
        assert_eq!(fa, fb);
    }

    #[test]
    fn invalid_client_order_id_is_rejected() {
        let f = fixture();
        let mut request = f["valid_limit_buy"]["request"].clone();
        request["client_order_id"] = Value::from("has space");
        let body = parse_body(&request).unwrap();
        assert_eq!(
            prepare_order(&registry(), &body).unwrap_err(),
            RejectCode::InvalidRequest
        );
    }

    #[test]
    fn status_codes_follow_contract() {
        assert_eq!(
            reject_status(RejectCode::InsufficientBalance),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            reject_status(RejectCode::MarketHalted),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            reject_status(RejectCode::IdempotencyConflict),
            StatusCode::CONFLICT
        );
        assert_eq!(
            reject_status(RejectCode::OrderNotFound),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            reject_status(RejectCode::OrderNotOpen),
            StatusCode::CONFLICT
        );
    }
}
