use tonic::{Request, Response, Status};

use proto::generated::{
    ledger_service_server::LedgerService, BalanceEntry, DepositRequest, DepositResponse,
    GetBalancesRequest, GetBalancesResponse, ReleaseRequest, ReleaseResponse, ReserveRequest,
    ReserveResponse, SettleTradeRequest, SettleTradeResponse,
};

use scorpius_core::Money;

use crate::durable::{
    DepositCommand, DurableLedger, ReleaseCommand, ReserveCommand, SettleCommand,
};

#[derive(Clone)]
pub struct LedgerGrpcService {
    ledger: DurableLedger,
}

impl LedgerGrpcService {
    pub fn new(ledger: DurableLedger) -> Self {
        Self { ledger }
    }
}

fn unavailable(error: impl std::fmt::Display) -> Status {
    tracing::error!("ledger command failed: {error}");
    Status::unavailable("ledger unavailable")
}

#[tonic::async_trait]
impl LedgerService for LedgerGrpcService {
    async fn reserve(
        &self,
        request: Request<ReserveRequest>,
    ) -> Result<Response<ReserveResponse>, Status> {
        let req = request.into_inner();
        match self
            .ledger
            .reserve(ReserveCommand {
                request_id: req.request_id,
                order_id: req.order_id,
                account: req.user_id,
                asset: req.asset,
                amount: Money::new(req.amount, req.scale),
            })
            .await
        {
            Ok(outcome) => Ok(Response::new(ReserveResponse {
                success: outcome.success,
                reason: outcome.reason,
            })),
            Err(error) => Err(unavailable(error)),
        }
    }

    async fn release(
        &self,
        request: Request<ReleaseRequest>,
    ) -> Result<Response<ReleaseResponse>, Status> {
        let req = request.into_inner();
        match self
            .ledger
            .release(ReleaseCommand {
                request_id: req.request_id,
                order_id: req.order_id,
                account: req.user_id,
                asset: req.asset,
                amount: Money::new(req.amount, req.scale),
            })
            .await
        {
            Ok(outcome) => Ok(Response::new(ReleaseResponse {
                success: outcome.success,
                reason: outcome.reason,
            })),
            Err(error) => Err(unavailable(error)),
        }
    }

    async fn settle_trade(
        &self,
        request: Request<SettleTradeRequest>,
    ) -> Result<Response<SettleTradeResponse>, Status> {
        let req = request.into_inner();
        match self
            .ledger
            .settle(SettleCommand {
                trade_id: req.trade_id,
                buyer_id: req.buyer_id,
                seller_id: req.seller_id,
                buyer_order_id: req.buyer_order_id,
                seller_order_id: req.seller_order_id,
                base_asset: req.base_asset,
                quote_asset: req.quote_asset,
                base_amount: req.base_amount,
                base_scale: req.base_scale,
                quote_amount: req.quote_amount,
                quote_notional: req.quote_notional,
                quote_scale: req.quote_scale,
                legacy_scale: req.scale,
                buyer_fee: req.buyer_fee,
                seller_fee: req.seller_fee,
            })
            .await
        {
            Ok(outcome) => Ok(Response::new(SettleTradeResponse {
                success: outcome.success,
                reason: outcome.reason,
            })),
            Err(error) => Err(unavailable(error)),
        }
    }

    async fn deposit(
        &self,
        request: Request<DepositRequest>,
    ) -> Result<Response<DepositResponse>, Status> {
        let req = request.into_inner();
        match self
            .ledger
            .deposit(DepositCommand {
                request_id: req.request_id,
                account: req.user_id,
                asset: req.asset,
                amount: Money::new(req.amount, req.scale),
            })
            .await
        {
            Ok(outcome) => Ok(Response::new(DepositResponse {
                success: outcome.success,
                reason: outcome.reason,
            })),
            Err(error) => Err(unavailable(error)),
        }
    }

    async fn get_balances(
        &self,
        _request: Request<GetBalancesRequest>,
    ) -> Result<Response<GetBalancesResponse>, Status> {
        match self.ledger.balances().await {
            Ok(balances) => {
                let balances = balances
                    .into_iter()
                    .map(|balance| BalanceEntry {
                        user_id: balance.account,
                        asset: balance.asset,
                        available_amount: balance.available,
                        available_scale: balance.scale,
                        locked_amount: balance.locked,
                        locked_scale: balance.scale,
                    })
                    .collect();
                Ok(Response::new(GetBalancesResponse { balances }))
            }
            Err(error) => Err(unavailable(error)),
        }
    }
}
