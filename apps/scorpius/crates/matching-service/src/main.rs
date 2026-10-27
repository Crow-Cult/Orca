use std::net::SocketAddr;

use tonic::transport::Server;

use matching::durable::DurableMatcher;
use matching::grpc::MatchingGrpcService;
use matching::router::MarketRouter;
use scorpius_core::MarketRegistry;

use proto::generated::matching_service_server::MatchingServiceServer;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let addr: SocketAddr = std::env::var("MATCHING_LISTEN_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:50051".to_string())
        .parse()?;

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL is required and the database name must end in _test")?;
    let (registry, config_path) = MarketRegistry::load_from_env()?;
    for market in registry.markets() {
        tracing::info!(
            market_id = market.market_id.0,
            symbol = %market.symbol,
            config_version = market.config_version,
            status = ?market.status,
            "market loaded"
        );
    }
    tracing::info!("market configuration loaded from {}", config_path.display());

    let matcher = DurableMatcher::connect(&database_url, MarketRouter::new(&registry)).await?;
    let service = MatchingGrpcService::durable(matcher);

    tracing::info!("Matching gRPC service listening on {}", addr);

    Server::builder()
        .add_service(MatchingServiceServer::new(service))
        .add_service(tonic_health::server::health_reporter().1)
        .add_service(
            tonic_reflection::server::Builder::configure()
                .register_encoded_file_descriptor_set(proto::FILE_DESCRIPTOR_SET)
                .build()?,
        )
        .serve(addr)
        .await?;

    Ok(())
}
