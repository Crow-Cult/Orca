//! Unsupported legacy binary; `matching-service` is the serving entry point.

use std::net::SocketAddr;

use tonic::transport::Server;

use matching::grpc::MatchingGrpcService;
use matching::router::MarketRouter;
use scorpius_core::MarketRegistry;

use proto::generated::matching_service_server::MatchingServiceServer;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let addr: SocketAddr = "0.0.0.0:50051".parse()?;

    let (registry, _) = MarketRegistry::load_from_env()?;
    let service = MatchingGrpcService::new(MarketRouter::new(&registry));

    tracing::info!("Matching gRPC service listening on {}", addr);

    Server::builder()
        .add_service(MatchingServiceServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}
