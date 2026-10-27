// crates/ledger-service/src/main.rs

use std::net::SocketAddr;

use tonic::transport::Server;

use ledger::durable::{DurableConfig, DurableLedger};
use ledger::grpc::LedgerGrpcService;

use proto::generated::ledger_service_server::LedgerServiceServer;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let addr: SocketAddr = std::env::var("LEDGER_LISTEN_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:50052".to_string())
        .parse()?;
    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL is required and the database name must end in _test")?;
    let migrations_dir = std::env::var("LEDGER_MIGRATIONS_DIR")
        .ok()
        .map(std::path::PathBuf::from);

    let ledger = DurableLedger::connect(
        &database_url,
        DurableConfig {
            stream_id: "ledger".to_string(),
            source_account: std::env::var("LEDGER_SOURCE_ACCOUNT")
                .unwrap_or_else(|_| "platform-source".to_string()),
            fee_account: std::env::var("LEDGER_FEE_ACCOUNT")
                .unwrap_or_else(|_| "platform-fees".to_string()),
            migrations_dir,
        },
    )
    .await?;
    let service = LedgerGrpcService::new(ledger);

    tracing::info!("Ledger gRPC service listening on {}", addr);

    Server::builder()
        .add_service(LedgerServiceServer::new(service))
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
