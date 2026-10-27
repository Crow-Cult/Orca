mod api;
mod idempotency;
mod identity;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tonic::transport::Channel;

use api::{
    AmountView, ApiError, DepositBody, OrderDetailView, PlaceOrderBody, PlaceOrderView,
    PreparedOrder, fill_view, order_type_to_proto, order_view, prepare_order, side_to_proto,
    time_in_force_to_proto,
};
use idempotency::{Claim, OrderClaims, StoredResponse};
use identity::{
    AccountDirectory, InMemoryAccountDirectory, TRUSTED_TEST_IDENTITY_ENV, resolve_account,
};
use proto::generated::{
    GetBalancesRequest, GetOrderRequest, ListRestingOrdersRequest, MatchingOrderBookRequest,
    PlaceOrderRequest, ReleaseRequest, ReserveRequest, ledger_service_client::LedgerServiceClient,
    matching_service_client::MatchingServiceClient,
};
use scorpius_core::numeric::{DecimalError, parse_decimal};
use scorpius_core::{
    AccountId, AssetId, AtomicAmount, MarketId, MarketRegistry, OrderId, PriceTicks, QtyLots,
    RejectCode,
};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    ledger: Arc<LedgerServiceClient<Channel>>,
    matching: Arc<MatchingServiceClient<Channel>>,
    registry: Arc<MarketRegistry>,
    accounts: Arc<dyn AccountDirectory>,
    claims: Arc<OrderClaims>,
    trusted_test_identity: bool,
}

impl AppState {
    fn account(&self, headers: &HeaderMap) -> Result<AccountId, ApiError> {
        Ok(resolve_account(
            headers,
            self.trusted_test_identity,
            self.accounts.as_ref(),
        )?)
    }
}

#[derive(Debug, Deserialize, Default)]
struct MarketQuery {
    market_id: Option<u32>,
    depth: Option<u32>,
}

#[derive(Debug, Serialize)]
struct BookLevelView {
    price: String,
    quantity: String,
}

#[derive(Debug, Serialize)]
struct OrderBookView {
    market_id: u32,
    bids: Vec<BookLevelView>,
    asks: Vec<BookLevelView>,
}

#[derive(Debug, Serialize)]
struct RestingOrdersView {
    orders: Vec<api::OrderView>,
}

#[derive(Debug, Serialize)]
struct DepositView {
    success: bool,
    reason: String,
    credited: AmountView,
}

#[derive(Debug, Serialize)]
struct LedgerBalanceEntry {
    user_id: String,
    asset: String,
    available_amount: i64,
    available_scale: u32,
    locked_amount: i64,
    locked_scale: u32,
}

#[derive(Debug, Serialize)]
struct LedgerHttpResponse {
    balances: Vec<LedgerBalanceEntry>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let (registry, config_path) = MarketRegistry::load_from_env()?;
    tracing::info!("market configuration loaded from {}", config_path.display());

    let trusted_test_identity = std::env::var(TRUSTED_TEST_IDENTITY_ENV).as_deref() == Ok("1");
    if trusted_test_identity {
        tracing::warn!(
            "{TRUSTED_TEST_IDENTITY_ENV}=1: identity is taken from the {} header; trusted test environments only",
            identity::TEST_SUBJECT_HEADER
        );
    } else {
        tracing::warn!(
            "no session verification yet (M2-E01-T01); account routes return 401 unless {TRUSTED_TEST_IDENTITY_ENV}=1"
        );
    }

    let matching_url =
        std::env::var("MATCHING_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let ledger_url =
        std::env::var("LEDGER_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50052".to_string());

    let matching_channel = Channel::from_shared(matching_url)?.connect().await?;
    let ledger_channel = Channel::from_shared(ledger_url)?.connect().await?;

    let state = AppState {
        ledger: Arc::new(LedgerServiceClient::new(ledger_channel)),
        matching: Arc::new(MatchingServiceClient::new(matching_channel)),
        registry: Arc::new(registry),
        accounts: Arc::new(InMemoryAccountDirectory::new()),
        claims: Arc::new(OrderClaims::new()),
        trusted_test_identity,
    };

    let app = Router::new()
        .route("/", get(health_routes))
        .route("/orders", post(place_order))
        .route("/orders/resting", get(list_resting_orders))
        .route("/orders/:order_id", get(get_order))
        .route("/orderbook", get(get_orderbook))
        .route("/ledger/deposit", post(ledger_deposit))
        .route("/ledger", get(get_ledger))
        .with_state(state);

    let addr: SocketAddr = std::env::var("GATEWAY_LISTEN_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8080".to_string())
        .parse()?;
    tracing::info!("HTTP Gateway listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

fn into_response(result: Result<Response, ApiError>) -> Response {
    result.unwrap_or_else(IntoResponse::into_response)
}

fn json_response<T: Serialize>(status: StatusCode, value: &T) -> Result<Response, ApiError> {
    let body = serde_json::to_vec(value).map_err(|e| ApiError::upstream(e.to_string()))?;
    Ok(stored_response(
        StoredResponse {
            status: status.as_u16(),
            body,
        },
        false,
    ))
}

fn stored_response(stored: StoredResponse, replayed: bool) -> Response {
    let status = StatusCode::from_u16(stored.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut response = (
        status,
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        stored.body,
    )
        .into_response();
    if replayed {
        response
            .headers_mut()
            .insert("idempotent-replayed", HeaderValue::from_static("true"));
    }
    response
}

/// Ledger request key for an order's reservation. It names every validated
/// field, so a different payload under the same client key never reuses (or
/// releases) another payload's reservation.
fn reservation_request_id(account: AccountId, prepared: &PreparedOrder) -> String {
    let f = &prepared.fingerprint;
    format!(
        "order:{}:{}:m{}:s{}:t{}:f{}:p{}:q{}",
        account,
        prepared.client_order_id,
        f.market_id,
        side_to_proto(f.side),
        order_type_to_proto(f.order_type),
        time_in_force_to_proto(f.time_in_force),
        f.price,
        f.quantity
    )
}

async fn place_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<PlaceOrderBody>, JsonRejection>,
) -> Response {
    into_response(place_order_inner(&state, &headers, body).await)
}

async fn place_order_inner(
    state: &AppState,
    headers: &HeaderMap,
    body: Result<Json<PlaceOrderBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let account = state.account(headers)?;
    let Json(body) = body.map_err(|e| ApiError::invalid_request(e.body_text()))?;
    let prepared = prepare_order(&state.registry, &body).map_err(ApiError::reject)?;

    let key = (account, prepared.client_order_id.clone());
    match state.claims.claim(key.clone(), prepared.fingerprint) {
        Claim::Acquired => {}
        Claim::Replay(stored) => return Ok(stored_response(stored, true)),
        Claim::InFlight => return Err(ApiError::outcome_pending()),
        Claim::Conflict { order_id } => {
            let error = ApiError::reject(RejectCode::IdempotencyConflict);
            return Err(match order_id {
                Some(id) => error.with_order_id(id),
                None => error,
            });
        }
    }

    match execute_order(state, account, &prepared).await {
        Ok((order_id, stored, replayed)) => {
            state
                .claims
                .complete(key, prepared.fingerprint, order_id, stored.clone());
            Ok(stored_response(stored, replayed))
        }
        Err(error) => {
            state.claims.abandon(&key);
            Err(error)
        }
    }
}

/// Reserve, then match. Returns the order ID, the response to store and
/// whether matching replayed an earlier identical request.
async fn execute_order(
    state: &AppState,
    account: AccountId,
    prepared: &PreparedOrder,
) -> Result<(u64, StoredResponse, bool), ApiError> {
    let validated = &prepared.validated;
    let user_id = account.to_string();
    let request_id = reservation_request_id(account, prepared);
    let asset = &prepared.reserve_asset;

    let mut ledger = (*state.ledger).clone();
    let reserve = ledger
        .reserve(ReserveRequest {
            request_id: request_id.clone(),
            user_id: user_id.clone(),
            asset: asset.symbol.clone(),
            amount: validated.reserve_amount.0,
            scale: asset.decimals,
            order_id: 0,
        })
        .await
        .map_err(|e| {
            tracing::error!(%request_id, "ledger reserve failed: {e}");
            ApiError::upstream("ledger unavailable; retry with the same client_order_id")
        })?
        .into_inner();
    if !reserve.success {
        tracing::warn!(%request_id, reason = %reserve.reason, "reserve rejected");
        return Err(match reserve.reason.as_str() {
            "insufficient_funds" => ApiError::reject(RejectCode::InsufficientBalance),
            other => ApiError::upstream(format!("ledger rejected reservation: {other}")),
        });
    }

    let mut matching = (*state.matching).clone();
    let placed = matching
        .place_order(PlaceOrderRequest {
            account_id: account.0,
            client_order_id: prepared.client_order_id.to_string(),
            market_id: validated.market_id.0,
            side: side_to_proto(validated.side),
            order_type: order_type_to_proto(prepared.fingerprint.order_type),
            time_in_force: time_in_force_to_proto(prepared.fingerprint.time_in_force),
            price_ticks: validated.price.0,
            quantity_lots: validated.quantity.0,
        })
        .await;
    let placed = match placed {
        Ok(response) => response.into_inner(),
        Err(e) => {
            // The order may have been admitted: keep the reservation. A retry
            // with the same key is deduplicated by the ledger and matching.
            tracing::error!(%request_id, "matching place_order outcome unknown: {e}");
            return Err(ApiError::outcome_pending());
        }
    };

    if !placed.accepted {
        let code: RejectCode = placed
            .reject_code
            .parse()
            .unwrap_or(RejectCode::InvalidRequest);
        if code == RejectCode::IdempotencyConflict {
            // The reservation call was deduplicated against the original
            // request's reservation; releasing would free the original order's funds.
            return Err(ApiError::reject(code).with_order_id(placed.order_id));
        }
        release_reservation(
            &mut ledger,
            &request_id,
            &user_id,
            asset,
            validated.reserve_amount,
        )
        .await;
        return Err(ApiError::reject(code));
    }

    let order = placed
        .order
        .as_ref()
        .ok_or_else(|| ApiError::upstream("matching returned no order state"))?;
    let market = state
        .registry
        .get(validated.market_id)
        .map_err(ApiError::reject)?;
    let view = PlaceOrderView {
        order: order_view(market, order),
        reserved: AmountView::new(asset, validated.reserve_amount),
        fills: placed
            .trades
            .iter()
            .map(|t| fill_view(market, t, placed.order_id))
            .collect(),
    };
    let body = serde_json::to_vec(&view).map_err(|e| ApiError::upstream(e.to_string()))?;
    Ok((
        placed.order_id,
        StoredResponse {
            status: StatusCode::CREATED.as_u16(),
            body,
        },
        placed.replayed,
    ))
}

/// Releases a reservation after a definitive rejection. Idempotent by request ID.
async fn release_reservation(
    ledger: &mut LedgerServiceClient<Channel>,
    reserve_request_id: &str,
    user_id: &str,
    asset: &scorpius_core::AssetConfig,
    amount: AtomicAmount,
) {
    let request_id = format!("{reserve_request_id}:release");
    let result = ledger
        .release(ReleaseRequest {
            request_id: request_id.clone(),
            user_id: user_id.to_string(),
            asset: asset.symbol.clone(),
            amount: amount.0,
            scale: asset.decimals,
            order_id: 0,
        })
        .await;
    match result {
        Ok(response) if response.get_ref().success => {
            tracing::info!(%request_id, "released reservation after rejection");
        }
        Ok(_) => tracing::error!(%request_id, "CRITICAL: release rejected; funds remain locked"),
        Err(e) => {
            tracing::error!(%request_id, "CRITICAL: release call failed: {e}; funds remain locked")
        }
    }
}

async fn get_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
) -> Response {
    into_response(get_order_inner(&state, &headers, &order_id).await)
}

async fn get_order_inner(
    state: &AppState,
    headers: &HeaderMap,
    order_id: &str,
) -> Result<Response, ApiError> {
    let account = state.account(headers)?;
    let order_id: OrderId = order_id
        .parse()
        .map_err(|_| ApiError::reject(RejectCode::OrderNotFound))?;
    let mut matching = (*state.matching).clone();
    let found = matching
        .get_order(GetOrderRequest {
            account_id: account.0,
            order_id: order_id.0,
        })
        .await
        .map_err(|e| ApiError::upstream(e.message().to_string()))?
        .into_inner();
    let order = match (found.found, found.order) {
        (true, Some(order)) => order,
        _ => return Err(ApiError::reject(RejectCode::OrderNotFound)),
    };
    let market = state
        .registry
        .get(MarketId(order.market_id))
        .map_err(ApiError::reject)?;
    let view = OrderDetailView {
        order: order_view(market, &order),
        fills: found
            .fills
            .iter()
            .map(|t| fill_view(market, t, order.order_id))
            .collect(),
    };
    json_response(StatusCode::OK, &view)
}

fn required_market(state: &AppState, query: &MarketQuery) -> Result<MarketId, ApiError> {
    let market_id = MarketId(
        query
            .market_id
            .ok_or_else(|| ApiError::invalid_request("market_id is required"))?,
    );
    state.registry.get(market_id).map_err(ApiError::reject)?;
    Ok(market_id)
}

async fn get_orderbook(
    State(state): State<AppState>,
    Query(query): Query<MarketQuery>,
) -> Response {
    into_response(get_orderbook_inner(&state, &query).await)
}

async fn get_orderbook_inner(state: &AppState, query: &MarketQuery) -> Result<Response, ApiError> {
    let market_id = required_market(state, query)?;
    let market = state.registry.get(market_id).map_err(ApiError::reject)?;
    let mut matching = (*state.matching).clone();
    let book = matching
        .get_order_book(MatchingOrderBookRequest {
            market_id: market_id.0,
            depth: query.depth.unwrap_or(0),
        })
        .await
        .map_err(|e| ApiError::upstream(e.message().to_string()))?
        .into_inner();
    let level = |l: &proto::generated::MatchingPriceLevel| BookLevelView {
        price: market.format_price(PriceTicks(l.price_ticks)),
        quantity: market.format_quantity(QtyLots(l.quantity_lots)),
    };
    json_response(
        StatusCode::OK,
        &OrderBookView {
            market_id: market_id.0,
            bids: book.bids.iter().map(level).collect(),
            asks: book.asks.iter().map(level).collect(),
        },
    )
}

async fn list_resting_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MarketQuery>,
) -> Response {
    into_response(list_resting_inner(&state, &headers, &query).await)
}

/// The caller's own resting orders in one market.
async fn list_resting_inner(
    state: &AppState,
    headers: &HeaderMap,
    query: &MarketQuery,
) -> Result<Response, ApiError> {
    let account = state.account(headers)?;
    let market_id = required_market(state, query)?;
    let market = state.registry.get(market_id).map_err(ApiError::reject)?;
    let mut matching = (*state.matching).clone();
    let resting = matching
        .list_resting_orders(ListRestingOrdersRequest {
            market_id: market_id.0,
        })
        .await
        .map_err(|e| ApiError::upstream(e.message().to_string()))?
        .into_inner();
    let orders = resting
        .orders
        .iter()
        .filter(|o| o.account_id == account.0)
        .map(|o| order_view(market, o))
        .collect();
    json_response(StatusCode::OK, &RestingOrdersView { orders })
}

#[derive(Debug, Serialize)]
struct HealthRoutesResponse {
    service: &'static str,
    status: &'static str,
    endpoints: Vec<&'static str>,
}

async fn health_routes() -> Json<HealthRoutesResponse> {
    Json(HealthRoutesResponse {
        service: "gateway",
        status: "ok",
        endpoints: vec![
            "GET  /",
            "POST /orders",
            "GET  /orders/{order_id}",
            "GET  /orders/resting?market_id=",
            "GET  /orderbook?market_id=&depth=",
            "POST /ledger/deposit",
            "GET  /ledger",
        ],
    })
}

async fn ledger_deposit(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<DepositBody>, JsonRejection>,
) -> Response {
    into_response(ledger_deposit_inner(&state, &headers, body).await)
}

/// Credits simulated test funds to the caller's account. Not idempotent; the
/// faucet policy (U-06) replaces this route.
async fn ledger_deposit_inner(
    state: &AppState,
    headers: &HeaderMap,
    body: Result<Json<DepositBody>, JsonRejection>,
) -> Result<Response, ApiError> {
    let account = state.account(headers)?;
    let Json(body) = body.map_err(|e| ApiError::invalid_request(e.body_text()))?;
    let asset = state
        .registry
        .asset(AssetId(body.asset_id))
        .ok_or_else(|| ApiError::invalid_request("unknown asset_id"))?;
    let amount = parse_decimal(&body.amount, asset.decimals).map_err(|e| match e {
        DecimalError::Overflow => ApiError::reject(RejectCode::AmountOutOfRange),
        _ => {
            ApiError::invalid_request("amount must be a plain decimal within the asset's decimals")
        }
    })?;
    let amount = i64::try_from(amount)
        .map(AtomicAmount)
        .map_err(|_| ApiError::reject(RejectCode::AmountOutOfRange))?;
    if amount.0 == 0 {
        return Err(ApiError::invalid_request("amount must be positive"));
    }

    let request_id = format!("deposit:{}:{}:{}", account, asset.asset_id, Uuid::new_v4());
    let mut ledger = (*state.ledger).clone();
    let inner = ledger
        .deposit(proto::generated::DepositRequest {
            request_id,
            user_id: account.to_string(),
            asset: asset.symbol.clone(),
            amount: amount.0,
            scale: asset.decimals,
        })
        .await
        .map_err(|e| ApiError::upstream(e.message().to_string()))?
        .into_inner();
    json_response(
        StatusCode::OK,
        &DepositView {
            success: inner.success,
            reason: inner.reason,
            credited: AmountView::new(asset, amount),
        },
    )
}

async fn get_ledger(State(state): State<AppState>) -> Response {
    let mut ledger = (*state.ledger).clone();
    let result = ledger.get_balances(GetBalancesRequest {}).await;
    let inner = match result {
        Ok(response) => response.into_inner(),
        Err(e) => return ApiError::upstream(e.message().to_string()).into_response(),
    };
    let balances = inner
        .balances
        .into_iter()
        .map(|b| LedgerBalanceEntry {
            user_id: b.user_id,
            asset: b.asset,
            available_amount: b.available_amount,
            available_scale: b.available_scale,
            locked_amount: b.locked_amount,
            locked_scale: b.locked_scale,
        })
        .collect();
    Json(LedgerHttpResponse { balances }).into_response()
}
