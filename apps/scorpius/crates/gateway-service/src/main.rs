mod idempotency;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::Query,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tonic::transport::Channel;

use idempotency::{
    IdempotencyResponse, IdempotencyStore, InMemoryIdempotencyStore, OperationState,
};
use proto::generated::{
    GetBalancesRequest, ListRestingOrdersRequest, MatchingOrderBookRequest, PlaceOrderRequest,
    ReleaseRequest, ReserveRequest, ledger_service_client::LedgerServiceClient,
    matching_service_client::MatchingServiceClient,
};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    ledger: Arc<LedgerServiceClient<Channel>>,
    matching: Arc<MatchingServiceClient<Channel>>,
    idempotency_store: Arc<dyn IdempotencyStore>,
}

#[derive(Debug, Deserialize)]
struct PlaceOrderHttpRequest {
    user_id: String,
    market_id: String,
    side: String,       // "buy" | "sell"
    order_type: String, // "limit" | "market"
    price: i64,
    quantity: i64,
    scale: u32,
    // Optional: base_asset and quote_asset for reserve calculation
    // If not provided, we'll parse from market_id (e.g., "BTC/USDT")
    base_asset: Option<String>,
    quote_asset: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TradeExecutedResponse {
    trade_id: String,
    buyer_id: String,
    seller_id: String,
    base_asset: String,
    quote_asset: String,
    base_amount: i64,
    quote_amount: i64,
    scale: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct PlaceOrderHttpResponse {
    accepted: bool,
    trades: Vec<TradeExecutedResponse>,
}

#[derive(Debug, Serialize)]
struct OrderBookLevelResponse {
    price: i64,
    quantity: i64,
    scale: u32,
}

#[derive(Debug, Serialize)]
struct OrderBookHttpResponse {
    bids: Vec<OrderBookLevelResponse>,
    asks: Vec<OrderBookLevelResponse>,
}

#[derive(Debug, Serialize)]
struct RestingOrderHttpResponse {
    order_id: String,
    user_id: String,
    side: String, // "buy" | "sell"
    price: i64,
    price_scale: u32,
    quantity: i64,
    quantity_scale: u32,
    filled: i64,
    filled_scale: u32,
    remaining: i64,
    remaining_scale: u32,
    status: String,
}

#[derive(Debug, Serialize)]
struct ListRestingOrdersHttpResponse {
    orders: Vec<RestingOrderHttpResponse>,
}

#[derive(Debug, Deserialize, Default)]
struct OrderBookQuery {
    market_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DepositHttpRequest {
    user_id: String,
    asset: String,
    amount: i64,
    scale: u32,
}

#[derive(Debug, Serialize)]
struct DepositHttpResponse {
    success: bool,
    reason: String,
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

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
    details: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let matching_url =
        std::env::var("MATCHING_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let ledger_url =
        std::env::var("LEDGER_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50052".to_string());

    let matching_channel = Channel::from_shared(matching_url)?.connect().await?;

    let ledger_channel = Channel::from_shared(ledger_url)?.connect().await?;

    let matching_client = MatchingServiceClient::new(matching_channel);
    let ledger_client = LedgerServiceClient::new(ledger_channel);

    let state = AppState {
        ledger: Arc::new(ledger_client),
        matching: Arc::new(matching_client),
        idempotency_store: Arc::new(InMemoryIdempotencyStore::new()),
    };

    let app = Router::new()
        .route("/", get(health_routes))
        .route("/orders", post(place_order))
        .route("/orderbook", get(get_orderbook))
        .route("/orders/resting", get(list_resting_orders))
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

/// Release reserved funds using an idempotent release call
/// Returns true if release was successful, false otherwise
async fn release_funds(
    ledger_client: &mut LedgerServiceClient<Channel>,
    order_id: &str,
    user_id: &str,
    asset: &str,
    amount: i64,
    scale: u32,
) -> bool {
    // Use a derived request_id for idempotency: "{order_id}:release"
    let release_request_id = format!("{}:release", order_id);
    let release_req = ReleaseRequest {
        request_id: release_request_id.clone(),
        user_id: user_id.to_string(),
        asset: asset.to_string(),
        amount,
        scale,
    };

    let release_resp = ledger_client.release(release_req).await;
    match release_resp {
        Ok(resp) => {
            if resp.into_inner().success {
                tracing::info!(
                    "Successfully released {} {} for order {}",
                    amount,
                    asset,
                    order_id
                );
                true
            } else {
                tracing::error!(
                    "Release failed for order {} - funds may be locked!",
                    order_id
                );
                false
            }
        }
        Err(e) => {
            tracing::error!(
                "Release call failed for order {}: {:?} - funds may be locked!",
                order_id,
                e
            );
            false
        }
    }
}

async fn place_order(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PlaceOrderHttpRequest>,
) -> Result<Json<PlaceOrderHttpResponse>, axum::http::StatusCode> {
    // Extract idempotency key from header (case-insensitive lookup)
    let idempotency_key = headers
        .get("idempotency-key")
        .or_else(|| headers.get("Idempotency-Key"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    // If idempotency key is provided, check for cached response
    if let Some(ref key) = idempotency_key {
        if let Some(cached_response) = state.idempotency_store.get(key).await {
            tracing::info!("Returning cached response for idempotency key: {}", key);
            let response: PlaceOrderHttpResponse = serde_json::from_slice(&cached_response.body)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            return Ok(Json(response));
        }

        // Check for in-progress operation state (crash recovery)
        if let Some(op_state) = state.idempotency_store.get_state(key).await {
            tracing::info!(
                "Found in-progress operation state for key {}: {:?}",
                key,
                op_state
            );
            match op_state {
                OperationState::Reserved { order_id } => {
                    // Resume from after reserve - attempt matching
                    // Will be handled below by continuing with the flow
                    tracing::info!(
                        "Resuming operation from reserved state for order {}",
                        order_id
                    );
                }
                OperationState::MatchingAttempted { order_id } => {
                    // This shouldn't happen if we cache properly, but handle it
                    tracing::warn!(
                        "Found matching attempted state without cached response for order {}",
                        order_id
                    );
                    // Return error - operation was incomplete
                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                }
                OperationState::Completed => {
                    // Should have been cached, but if not, return error
                    tracing::error!(
                        "Found completed state without cached response for key {}",
                        key
                    );
                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                }
            }
        }
    }

    // Generate order_id (use idempotency key if provided, otherwise generate UUID)
    let order_id = idempotency_key
        .clone()
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    // Validate request
    let side = match req.side.as_str() {
        "buy" => 1,
        "sell" => 2,
        _ => return Err(axum::http::StatusCode::BAD_REQUEST),
    };

    let order_type = match req.order_type.as_str() {
        "limit" => 1,
        "market" => 2,
        _ => return Err(axum::http::StatusCode::BAD_REQUEST),
    };

    // Parse market_id to get base_asset and quote_asset if not provided
    let (base_asset, quote_asset) =
        if let (Some(base), Some(quote)) = (&req.base_asset, &req.quote_asset) {
            (base.clone(), quote.clone())
        } else {
            // Parse from market_id (format: "BTC/USDT" or "BTC-USDT")
            let parts: Vec<&str> = req.market_id.split(['/', '-']).collect();
            if parts.len() != 2 {
                return Err(axum::http::StatusCode::BAD_REQUEST);
            }
            (parts[0].to_string(), parts[1].to_string())
        };

    // Determine which asset and amount to reserve based on side
    let (reserve_asset, reserve_amount) = if side == 1 {
        // Buy order: reserve quote asset (e.g., USDT)
        (quote_asset.clone(), req.price * req.quantity)
    } else {
        // Sell order: reserve base asset (e.g., BTC)
        (base_asset.clone(), req.quantity)
    };

    // 1. Reserve funds (idempotent operation)
    let reserve_req = ReserveRequest {
        request_id: order_id.clone(),
        user_id: req.user_id.clone(),
        asset: reserve_asset.clone(),
        amount: reserve_amount,
        scale: req.scale,
    };

    let mut ledger_client = (*state.ledger).clone();
    let reserve_resp = ledger_client.reserve(reserve_req).await;

    if reserve_resp.is_err() {
        tracing::error!("Ledger reserve failed: {:?}", reserve_resp.as_ref().err());
        return Err(axum::http::StatusCode::BAD_GATEWAY);
    }

    let reserve_inner = reserve_resp.unwrap().into_inner();
    if !reserve_inner.success {
        tracing::warn!(
            "Reserve failed for order {}: {}",
            order_id,
            reserve_inner.reason
        );
        return Err(axum::http::StatusCode::BAD_REQUEST);
    }

    tracing::info!(
        "Reserved {} {} for order {}",
        reserve_amount,
        reserve_asset,
        order_id
    );

    // Store state after successful reserve (for crash recovery)
    if let Some(ref key) = idempotency_key {
        state
            .idempotency_store
            .set_state(
                key,
                OperationState::Reserved {
                    order_id: order_id.clone(),
                },
            )
            .await;
    }

    // 2. Place order in matching engine
    let grpc_req = PlaceOrderRequest {
        order_id: order_id.clone(), // Pass order_id for idempotency
        user_id: req.user_id.clone(),
        market_id: req.market_id.clone(),
        side,
        order_type,
        price: req.price,
        quantity: req.quantity,
        scale: req.scale,
    };

    // Update state before matching attempt
    if let Some(ref key) = idempotency_key {
        state
            .idempotency_store
            .set_state(
                key,
                OperationState::MatchingAttempted {
                    order_id: order_id.clone(),
                },
            )
            .await;
    }

    let mut matching_client = (*state.matching).clone();
    let match_resp = matching_client.place_order(grpc_req).await;

    // 3. If matching fails, release the reserved funds
    if match_resp.is_err() {
        tracing::error!(
            "Matching failed for order {}, releasing reserved funds",
            order_id
        );
        let release_success = release_funds(
            &mut ledger_client,
            &order_id,
            &req.user_id,
            &reserve_asset,
            reserve_amount,
            req.scale,
        )
        .await;

        // Cache error response even on failure to prevent retries
        if let Some(ref key) = idempotency_key {
            let error_response = PlaceOrderHttpResponse {
                accepted: false,
                trades: vec![],
            };
            let response_body = serde_json::to_vec(&error_response)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let idempotency_response = IdempotencyResponse {
                status_code: StatusCode::BAD_GATEWAY.as_u16(),
                body: response_body,
            };

            state.idempotency_store.set(key, idempotency_response).await;
            state
                .idempotency_store
                .set_state(key, OperationState::Completed)
                .await;
        }

        if !release_success {
            tracing::error!(
                "CRITICAL: Failed to release funds for order {} - funds may be permanently locked!",
                order_id
            );
        }

        return Err(axum::http::StatusCode::BAD_GATEWAY);
    }

    let inner = match_resp.unwrap().into_inner();

    // 4. If order was not accepted, release the reserved funds
    if !inner.accepted {
        tracing::warn!(
            "Order {} was not accepted by matching engine, releasing reserved funds",
            order_id
        );
        let release_success = release_funds(
            &mut ledger_client,
            &order_id,
            &req.user_id,
            &reserve_asset,
            reserve_amount,
            req.scale,
        )
        .await;

        // Cache rejection response
        if let Some(ref key) = idempotency_key {
            let rejection_response = PlaceOrderHttpResponse {
                accepted: false,
                trades: vec![],
            };
            let response_body = serde_json::to_vec(&rejection_response)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

            let idempotency_response = IdempotencyResponse {
                status_code: StatusCode::OK.as_u16(),
                body: response_body,
            };

            state.idempotency_store.set(key, idempotency_response).await;
            state
                .idempotency_store
                .set_state(key, OperationState::Completed)
                .await;
        }

        if !release_success {
            tracing::error!(
                "CRITICAL: Failed to release funds for order {} - funds may be permanently locked!",
                order_id
            );
        }
    }

    let trades: Vec<TradeExecutedResponse> = inner
        .trades
        .into_iter()
        .map(|t| TradeExecutedResponse {
            trade_id: t.trade_id,
            buyer_id: t.buyer_id,
            seller_id: t.seller_id,
            base_asset: t.base_asset,
            quote_asset: t.quote_asset,
            base_amount: t.base_amount,
            quote_amount: t.quote_amount,
            scale: t.scale,
        })
        .collect();

    let http_response = PlaceOrderHttpResponse {
        accepted: inner.accepted,
        trades,
    };

    // Store the response if idempotency key was provided (cache early for safety)
    if let Some(ref key) = idempotency_key {
        let response_body =
            serde_json::to_vec(&http_response).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let idempotency_response = IdempotencyResponse {
            status_code: StatusCode::OK.as_u16(),
            body: response_body,
        };

        // Store response and mark as completed atomically
        state.idempotency_store.set(key, idempotency_response).await;
        state
            .idempotency_store
            .set_state(key, OperationState::Completed)
            .await;
        tracing::info!("Stored response for idempotency key: {}", key);
    }

    Ok(Json(http_response))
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
            "GET  /orderbook",
            "GET  /orders/resting",
            "POST /ledger/deposit",
            "GET  /ledger",
        ],
    })
}

async fn get_orderbook(
    axum::extract::State(state): axum::extract::State<AppState>,
    Query(q): Query<OrderBookQuery>,
) -> Result<Json<OrderBookHttpResponse>, StatusCode> {
    let req = MatchingOrderBookRequest {
        market_id: q.market_id.unwrap_or_default(),
    };
    let mut matching_client = (*state.matching).clone();
    let resp = matching_client.get_order_book(req).await.map_err(|_| StatusCode::BAD_GATEWAY)?;
    let inner = resp.into_inner();
    let bids: Vec<OrderBookLevelResponse> = inner
        .bids
        .into_iter()
        .map(|l| OrderBookLevelResponse {
            price: l.price,
            quantity: l.quantity,
            scale: l.scale,
        })
        .collect();
    let asks: Vec<OrderBookLevelResponse> = inner
        .asks
        .into_iter()
        .map(|l| OrderBookLevelResponse {
            price: l.price,
            quantity: l.quantity,
            scale: l.scale,
        })
        .collect();
    Ok(Json(OrderBookHttpResponse { bids, asks }))
}

async fn list_resting_orders(
    axum::extract::State(state): axum::extract::State<AppState>,
    Query(q): Query<OrderBookQuery>,
) -> Result<Json<ListRestingOrdersHttpResponse>, StatusCode> {
    let req = ListRestingOrdersRequest {
        market_id: q.market_id.unwrap_or_default(),
    };
    let mut matching_client = (*state.matching).clone();
    let resp = matching_client
        .list_resting_orders(req)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let inner = resp.into_inner();
    let orders: Vec<RestingOrderHttpResponse> = inner
        .orders
        .into_iter()
        .map(|o| RestingOrderHttpResponse {
            order_id: o.order_id,
            user_id: o.user_id,
            side: match o.side {
                1 => "buy".to_string(),
                2 => "sell".to_string(),
                _ => "unknown".to_string(),
            },
            price: o.price,
            price_scale: o.price_scale,
            quantity: o.quantity,
            quantity_scale: o.quantity_scale,
            filled: o.filled,
            filled_scale: o.filled_scale,
            remaining: o.remaining,
            remaining_scale: o.remaining_scale,
            status: o.status,
        })
        .collect();
    Ok(Json(ListRestingOrdersHttpResponse { orders }))
}

async fn ledger_deposit(
    axum::extract::State(state): axum::extract::State<AppState>,
    Json(req): Json<DepositHttpRequest>,
) -> Result<
    Json<DepositHttpResponse>,
    (StatusCode, Json<ErrorBody>),
> {
    let request_id = format!("deposit:{}:{}:{}", req.user_id, req.asset, Uuid::new_v4());
    let grpc_req = proto::generated::DepositRequest {
        request_id,
        user_id: req.user_id.clone(),
        asset: req.asset.clone(),
        amount: req.amount,
        scale: req.scale,
    };
    tracing::info!(
        "Deposit request: user_id={} asset={} amount={} scale={}",
        req.user_id,
        req.asset,
        req.amount,
        req.scale
    );
    let mut ledger_client = (*state.ledger).clone();
    let resp = ledger_client.deposit(grpc_req).await.map_err(|e| {
        let msg = format!("{:?}", e);
        tracing::error!("Ledger deposit gRPC failed: {}", msg);
        (
            StatusCode::BAD_GATEWAY,
            Json(ErrorBody {
                error: "Ledger request failed".to_string(),
                details: msg,
            }),
        )
    })?;
    let inner = resp.into_inner();
    if !inner.success {
        tracing::warn!(
            "Ledger deposit rejected: user_id={} asset={} reason={}",
            req.user_id,
            req.asset,
            inner.reason
        );
    } else {
        tracing::info!(
            "Deposit success: user_id={} asset={} amount={}",
            req.user_id,
            req.asset,
            req.amount
        );
    }
    Ok(Json(DepositHttpResponse {
        success: inner.success,
        reason: inner.reason,
    }))
}

async fn get_ledger(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Result<
    Json<LedgerHttpResponse>,
    (StatusCode, Json<ErrorBody>),
> {
    let req = GetBalancesRequest {};
    let mut ledger_client = (*state.ledger).clone();
    let resp = ledger_client.get_balances(req).await.map_err(|e| {
        let msg = format!("{:?}", e);
        tracing::error!("Ledger get_balances gRPC failed: {}", msg);
        (
            StatusCode::BAD_GATEWAY,
            Json(ErrorBody {
                error: "Ledger request failed".to_string(),
                details: msg,
            }),
        )
    })?;
    let inner = resp.into_inner();
    let balances: Vec<LedgerBalanceEntry> = inner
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
    Ok(Json(LedgerHttpResponse { balances }))
}
