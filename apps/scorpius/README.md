# Scorpius

Rust exchange services for the Orca repository: order matching, ledger, HTTP gateway and a balance read API. Planning, scope and acceptance live in the repository [docs](../../docs/README.md). The supported processes, ports and storage are described in the [runtime map](../../docs/services/runtime-map.md). The latest recorded build/test results are in the [M0 baseline](../../docs/evidence/M0/baseline.md).

Current state: ledger commands and matching commands commit to Postgres before they are acknowledged. The live order book is still process memory and is not rebuilt on startup. Gateway claims are still in memory. Do not use any of this with real funds.

## Prerequisites

- Rust stable with `rustfmt` and `clippy` (pinned channel in `rust-toolchain.toml`)
- `protoc` (set `PROTOC` if it is not on `PATH`)
- Docker with Compose v2, for the test database
- Optional: `psql`, `grpcurl`

## Local setup

All commands run from `apps/scorpius`.

```bash
cp .env.example .env          # optional; values equal the built-in defaults
set -a; source .env; set +a   # binaries read environment variables, not .env files
./scripts/test_db.sh up       # disposable Postgres on 127.0.0.1:55432 with schema.sql applied
```

The test database is compose project `scorpius-test` ([infra/docker/compose.test.yml](infra/docker/compose.test.yml)). It uses its own container (`scorpius-postgres-test`), volume (`scorpius_test_pgdata`) and port. It never touches a Postgres on 5432, the Supabase stack, or an older `scorpius-postgres` container.

## Build and test

```bash
cargo build --workspace --all-targets
cargo clippy --workspace --all-targets
export DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test
./scripts/test_all.sh                 # ledger + matching integration tests, then unit tests
cargo test --workspace --no-fail-fast # everything
```

The ledger integration tests delete the whole `ledger` event stream during cleanup. Both `test_all.sh` and the tests refuse to run unless the database name ends in `_test`.

## Run the services

Start matching and ledger first. The gateway connects to both at startup and exits if either is down.

```bash
cargo run --package matching-service   # gRPC :50051, needs DATABASE_URL
cargo run --package ledger-service     # gRPC :50052, needs DATABASE_URL
cargo run --package gateway-service    # HTTP :8080
cargo run --package api                # HTTP :8081, needs DATABASE_URL
```

| Variable | Default | Used by |
| --- | --- | --- |
| `MATCHING_LISTEN_ADDR` | `0.0.0.0:50051` | matching-service |
| `LEDGER_LISTEN_ADDR` | `0.0.0.0:50052` | ledger-service |
| `GATEWAY_LISTEN_ADDR` | `0.0.0.0:8080` | gateway-service |
| `MATCHING_GRPC_URL` | `http://127.0.0.1:50051` | gateway-service |
| `LEDGER_GRPC_URL` | `http://127.0.0.1:50052` | gateway-service |
| `SCORPIUS_MARKETS_CONFIG` | `apps/scorpius/config/markets.toml` | matching-service, gateway-service |
| `SCORPIUS_TRUSTED_TEST_IDENTITY` | unset (401 on account routes) | gateway-service; set to `1` only on a developer machine |
| `API_LISTEN_ADDR` | `0.0.0.0:8081` | api |
| `DATABASE_URL` | `postgresql://localhost/scorpius` in `api` (set it explicitly). The name must end in `_test` for matching-service and ledger-service | matching-service, ledger-service, api, tests, scripts |
| `RUST_LOG` | unset | all |

Place-order bodies use decimal strings and a numeric `market_id` (SOL/USDC is `2`). They must not include `user_id` or `account_id`. With `SCORPIUS_TRUSTED_TEST_IDENTITY=1`, send `x-scorpius-test-subject: <subject>`. Example 7.1 from the money contract:

```bash
curl -s -X POST http://localhost:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-scorpius-test-subject: user-a" \
  -d '{"market_id":2,"client_order_id":"a-0001","side":"buy","type":"limit","time_in_force":"gtc","price":"65000.00","quantity":"0.0150"}'
```

Do not run `cargo run --package matching`, `gateway`, `app` or `market-data`. They are duplicates or placeholders (see the runtime map).

## Health checks

```bash
curl -s http://localhost:8080/          # gateway: static JSON, does not probe upstreams
curl -s http://localhost:8081/health    # api: "OK"

# gRPC health: reflection does not publish the health service, so pass its proto explicitly
HEALTH_PROTO_DIR="$(ls -d ~/.cargo/registry/src/*/tonic-health-0.11.0/proto | head -1)"
grpcurl -plaintext -import-path "$HEALTH_PROTO_DIR" -proto health.proto localhost:50051 grpc.health.v1.Health/Check
grpcurl -plaintext -import-path "$HEALTH_PROTO_DIR" -proto health.proto localhost:50052 grpc.health.v1.Health/Check
```

Each check means the process is serving. None of them shows that state has been recovered or that upstreams are reachable.

Manual gRPC and HTTP flows: [docs/MANUAL_TESTING.md](docs/MANUAL_TESTING.md) and `./scripts/manual_test_grpc.sh`.

## Reset and cleanup

```bash
./scripts/test_db.sh status    # container state and tables
./scripts/test_db.sh reset     # drop the test volume, recreate, reapply schema.sql
./scripts/test_db.sh down      # stop and remove the container, keep data
./scripts/test_db.sh destroy   # remove the container and the test volume
./scripts/query_ledger_db.sh   # read-only summary of events and read models
```

Stopping a service process (Ctrl+C) discards its in-memory state. Nothing else needs cleaning up.
