use std::sync::{Arc, Mutex, MutexGuard};

use tonic::{Request, Response, Status};

use proto::generated::{
    self as pb, matching_service_server::MatchingService, CancelOrderRequest, CancelOrderResponse,
    GetOrderRequest, GetOrderResponse, ListRestingOrdersRequest, ListRestingOrdersResponse,
    MatchingOrderBookRequest, MatchingOrderBookResponse, MatchingPriceLevel, OrderState,
    PlaceOrderRequest, PlaceOrderResponse, TradeExecuted,
};
use scorpius_core::{
    AccountId, ClientOrderId, MarketId, Order, OrderId, OrderType, PriceTicks, QtyLots, RejectCode,
    Side, TimeInForce,
};

use crate::engine::{CancelOutcome, Trade};
use crate::router::{MarketRouter, PlaceCommand};

/// gRPC adapter around the synchronous [`MarketRouter`].
#[derive(Clone)]
pub struct MatchingGrpcService {
    router: Arc<Mutex<MarketRouter>>,
}

impl MatchingGrpcService {
    pub fn new(router: MarketRouter) -> Self {
        Self {
            router: Arc::new(Mutex::new(router)),
        }
    }

    #[allow(clippy::result_large_err)]
    fn router(&self) -> Result<MutexGuard<'_, MarketRouter>, Status> {
        self.router
            .lock()
            .map_err(|_| Status::internal("matching state unavailable"))
    }
}

pub fn side_from_proto(value: i32) -> Option<Side> {
    match pb::Side::try_from(value).ok()? {
        pb::Side::Buy => Some(Side::Buy),
        pb::Side::Sell => Some(Side::Sell),
        pb::Side::Unspecified => None,
    }
}

pub fn side_to_proto(side: Side) -> i32 {
    match side {
        Side::Buy => pb::Side::Buy as i32,
        Side::Sell => pb::Side::Sell as i32,
    }
}

pub fn order_type_from_proto(value: i32) -> Option<OrderType> {
    match pb::OrderType::try_from(value).ok()? {
        pb::OrderType::Limit => Some(OrderType::Limit),
        pb::OrderType::Market => Some(OrderType::Market),
        pb::OrderType::Unspecified => None,
    }
}

pub fn time_in_force_from_proto(value: i32) -> Option<TimeInForce> {
    match pb::TimeInForce::try_from(value).ok()? {
        pb::TimeInForce::Gtc => Some(TimeInForce::Gtc),
        pb::TimeInForce::Ioc => Some(TimeInForce::Ioc),
        pb::TimeInForce::Fok => Some(TimeInForce::Fok),
        pb::TimeInForce::Unspecified => None,
    }
}

pub fn time_in_force_to_proto(tif: TimeInForce) -> i32 {
    match tif {
        TimeInForce::Gtc => pb::TimeInForce::Gtc as i32,
        TimeInForce::Ioc => pb::TimeInForce::Ioc as i32,
        TimeInForce::Fok => pb::TimeInForce::Fok as i32,
    }
}

pub fn order_to_proto(order: &Order) -> OrderState {
    OrderState {
        order_id: order.id.0,
        account_id: order.account_id.0,
        client_order_id: order.client_order_id.to_string(),
        market_id: order.market_id.0,
        config_version: order.config_version,
        side: side_to_proto(order.side),
        time_in_force: time_in_force_to_proto(order.time_in_force),
        price_ticks: order.price.0,
        quantity_lots: order.quantity.0,
        filled_lots: order.filled.0,
        remaining_lots: order.remaining().0,
        status: order.status.as_api_str().to_string(),
    }
}

pub fn trade_to_proto(trade: &Trade) -> TradeExecuted {
    TradeExecuted {
        trade_id: trade.trade_id.to_string(),
        market_id: trade.market_id().0,
        trade_seq: trade.trade_id.trade_seq.0,
        maker_order_id: trade.maker_order_id.0,
        taker_order_id: trade.taker_order_id.0,
        buyer_account_id: trade.buyer_account_id.0,
        seller_account_id: trade.seller_account_id.0,
        taker_side: side_to_proto(trade.taker_side),
        price_ticks: trade.price.0,
        quantity_lots: trade.quantity.0,
        notional: trade.notional.0,
    }
}

fn place_rejected(code: RejectCode, order_id: Option<OrderId>) -> PlaceOrderResponse {
    PlaceOrderResponse {
        accepted: false,
        reject_code: code.as_str().to_string(),
        order_id: order_id.map(|id| id.0).unwrap_or(0),
        order: None,
        trades: vec![],
        replayed: false,
    }
}

fn parse_place(req: &PlaceOrderRequest) -> Result<PlaceCommand, RejectCode> {
    let invalid = RejectCode::InvalidRequest;
    if req.account_id == 0 {
        return Err(invalid);
    }
    Ok(PlaceCommand {
        account_id: AccountId(req.account_id),
        client_order_id: ClientOrderId::parse(&req.client_order_id).map_err(|_| invalid)?,
        market_id: MarketId(req.market_id),
        side: side_from_proto(req.side).ok_or(invalid)?,
        order_type: order_type_from_proto(req.order_type).ok_or(invalid)?,
        time_in_force: time_in_force_from_proto(req.time_in_force).ok_or(invalid)?,
        price: PriceTicks(req.price_ticks),
        quantity: QtyLots(req.quantity_lots),
    })
}

fn unknown_market(code: RejectCode) -> Status {
    Status::invalid_argument(code.as_str())
}

#[tonic::async_trait]
#[allow(clippy::result_large_err)]
impl MatchingService for MatchingGrpcService {
    async fn place_order(
        &self,
        request: Request<PlaceOrderRequest>,
    ) -> Result<Response<PlaceOrderResponse>, Status> {
        let req = request.into_inner();
        let command = match parse_place(&req) {
            Ok(command) => command,
            Err(code) => return Ok(Response::new(place_rejected(code, None))),
        };
        let outcome = self.router()?.place(command);
        let response = match outcome {
            Ok(outcome) => PlaceOrderResponse {
                accepted: true,
                reject_code: String::new(),
                order_id: outcome.order.id.0,
                order: Some(order_to_proto(&outcome.order)),
                trades: outcome.trades.iter().map(trade_to_proto).collect(),
                replayed: outcome.replayed,
            },
            Err(reject) => place_rejected(reject.code, reject.order_id),
        };
        Ok(Response::new(response))
    }

    async fn cancel_order(
        &self,
        request: Request<CancelOrderRequest>,
    ) -> Result<Response<CancelOrderResponse>, Status> {
        let req = request.into_inner();
        let result = self.router()?.cancel(
            AccountId(req.account_id),
            MarketId(req.market_id),
            OrderId(req.order_id),
        );
        let response = match result {
            Ok(CancelOutcome::Cancelled { order, cancelled }) => CancelOrderResponse {
                success: true,
                reject_code: String::new(),
                order: Some(order_to_proto(&order)),
                already_final: false,
                cancelled_lots: cancelled.0,
            },
            Ok(CancelOutcome::AlreadyCancelled { order }) => CancelOrderResponse {
                success: true,
                reject_code: String::new(),
                order: Some(order_to_proto(&order)),
                already_final: true,
                cancelled_lots: 0,
            },
            Err(error) => CancelOrderResponse {
                success: false,
                reject_code: error.code.as_str().to_string(),
                order: error.order.as_ref().map(order_to_proto),
                already_final: false,
                cancelled_lots: 0,
            },
        };
        Ok(Response::new(response))
    }

    async fn get_order(
        &self,
        request: Request<GetOrderRequest>,
    ) -> Result<Response<GetOrderResponse>, Status> {
        let req = request.into_inner();
        let found = self
            .router()?
            .order(AccountId(req.account_id), OrderId(req.order_id));
        let response = match found {
            Some((order, fills)) => GetOrderResponse {
                found: true,
                order: Some(order_to_proto(&order)),
                fills: fills.iter().map(trade_to_proto).collect(),
            },
            None => GetOrderResponse {
                found: false,
                order: None,
                fills: vec![],
            },
        };
        Ok(Response::new(response))
    }

    async fn get_order_book(
        &self,
        request: Request<MatchingOrderBookRequest>,
    ) -> Result<Response<MatchingOrderBookResponse>, Status> {
        let req = request.into_inner();
        let depth = self
            .router()?
            .depth(MarketId(req.market_id), req.depth as usize)
            .map_err(unknown_market)?;
        let level = |(price, qty): (PriceTicks, QtyLots)| MatchingPriceLevel {
            price_ticks: price.0,
            quantity_lots: qty.0,
        };
        Ok(Response::new(MatchingOrderBookResponse {
            market_id: req.market_id,
            bids: depth.bids.into_iter().map(level).collect(),
            asks: depth.asks.into_iter().map(level).collect(),
        }))
    }

    async fn list_resting_orders(
        &self,
        request: Request<ListRestingOrdersRequest>,
    ) -> Result<Response<ListRestingOrdersResponse>, Status> {
        let req = request.into_inner();
        let orders = self
            .router()?
            .resting_orders(MarketId(req.market_id))
            .map_err(unknown_market)?;
        Ok(Response::new(ListRestingOrdersResponse {
            orders: orders.iter().map(order_to_proto).collect(),
        }))
    }
}
