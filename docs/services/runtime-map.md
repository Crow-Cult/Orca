# Scorpius runtime map

Task: [M0-E02-T01](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e02-t01). Status: `accepted` (2026-10-17; Ali Ahmadi, DR-0012). Source revision inspected: `50cf156` (2026-10-17) plus the M0 working-tree changes listed in [section 7](#7-working-tree-and-local-changes).

This map records which processes are supported for local development and how they connect. Being listed as supported means "this is the serving path we start and test", not "this behavior is accepted". Gaps are tracked in [current state](../CURRENT_STATE.md) and the backlog.

## 1. Supported processes

All supported processes are binaries in the Cargo workspace at `apps/scorpius` (no `[[bin]]` overrides; binary name equals package name). Start them from `apps/scorpius` with `cargo run --package <name>`.

| Process | Entry point | Purpose | Listen (default) | Config contract | Upstreams | State today |
| --- | --- | --- | --- | --- | --- | --- |
| `matching-service` | [crates/matching-service/src/main.rs](../../apps/scorpius/crates/matching-service/src/main.rs) | gRPC `exchange.matching.MatchingService`: `PlaceOrder`, `CancelOrder`, `GetOrder`, `GetOrderBook`, `ListRestingOrders` | `0.0.0.0:50051` | `MATCHING_LISTEN_ADDR`, `DATABASE_URL` (database name must end in `_test`), `SCORPIUS_MARKETS_CONFIG`, `RUST_LOG` | Postgres | Commands, outcomes, and fill outbox rows commit on stream `matching:{market_id}` before the response. The live book is still process memory and is not rebuilt on startup (M1-E03-T02) |
| `ledger-service` | [crates/ledger-service/src/main.rs](../../apps/scorpius/crates/ledger-service/src/main.rs) | gRPC `exchange.ledger.LedgerService`: `Reserve`, `Release`, `SettleTrade`, `Deposit`, `GetBalances` | `0.0.0.0:50052` | `LEDGER_LISTEN_ADDR`, `DATABASE_URL` (database name must end in `_test`), `LEDGER_FEE_ACCOUNT` (default `platform-fees`), `LEDGER_SOURCE_ACCOUNT` (default `platform-source`), `LEDGER_MIGRATIONS_DIR`, `RUST_LOG` | Postgres | Durable `DurableLedger` on stream `ledger`. Each command commits the journal row, idempotency key, and balances together. Startup applies pending migrations, then replays the journal before serving |
| `gateway-service` | [crates/gateway-service/src/main.rs](../../apps/scorpius/crates/gateway-service/src/main.rs) | HTTP façade: validate, reserve, then match; book, order status, resting orders, deposit and balance passthrough | `0.0.0.0:8080` | `GATEWAY_LISTEN_ADDR`, `MATCHING_GRPC_URL`, `LEDGER_GRPC_URL`, `SCORPIUS_MARKETS_CONFIG`, `SCORPIUS_TRUSTED_TEST_IDENTITY`, `RUST_LOG` | matching (`http://127.0.0.1:50051`), ledger (`http://127.0.0.1:50052`) | In-memory claims keyed by `(account_id, client_order_id)`; trusted-test identity header only; no settlement or cancel HTTP route |
| `api` | [crates/api/src/main.rs](../../apps/scorpius/crates/api/src/main.rs) | HTTP balance read API over the `balance_snapshots` read model | `0.0.0.0:8081` | `API_LISTEN_ADDR`, `DATABASE_URL`, `RUST_LOG` | Postgres | Reads `balance_snapshots`. `ledger-service` mirrors numeric customer accounts into that table; platform source and fee accounts stay in `ledger.balances` |

The env overrides were added in M0-E02-T02-S01. Each defaults to the value that was previously hard-coded, so running with no environment behaves as before. Variable names and safe local defaults are in [apps/scorpius/.env.example](../../apps/scorpius/.env.example). The binaries do not load `.env` files themselves; export the variables in the shell (for example `set -a; source .env; set +a`).

### HTTP routes

| Process | Method and path | Handler |
| --- | --- | --- |
| `gateway-service` | `GET /` | `health_routes` (static JSON: service, status, endpoint list) |
| `gateway-service` | `POST /orders` | `place_order` (decimal-string body; identity from `x-scorpius-test-subject` when trusted-test mode is on) |
| `gateway-service` | `GET /orders/:order_id` | `get_order` (caller-owned order only) |
| `gateway-service` | `GET /orderbook?market_id=` | `get_orderbook` (`market_id` required; unknown markets rejected) |
| `gateway-service` | `GET /orders/resting?market_id=` | `list_resting_orders` (`market_id` required; caller's orders only) |
| `gateway-service` | `POST /ledger/deposit` | `ledger_deposit` (test-funds credit to the resolved account; still a development tool) |
| `gateway-service` | `GET /ledger` | `get_ledger` (all balances, all users) |
| `api` | `GET /health` | `health_check` (returns `OK`) |
| `api` | `GET /balances/:user_id` | `handlers::get_user_balances` |
| `api` | `GET /balances/:user_id/:asset` | `handlers::get_balance` |

### gRPC contracts

Protos live in [crates/proto/protos](../../apps/scorpius/crates/proto/protos) and are compiled by `build.rs` into `crates/proto/src/generated` (honours `PROTOC`). `matching-service` and `ledger-service` also register `grpc.health.v1.Health` (tonic-health) and server reflection. `exchange.marketdata.MarketDataService` (`GetOrderBook`) is defined but **no binary serves it**.

## 2. Unsupported entry points (identified, not deleted)

| Entry point | Finding | Disposition |
| --- | --- | --- |
| `gateway` — [crates/gateway/src/main.rs](../../apps/scorpius/crates/gateway/src/main.rs) | Binary prints `Hello, world!`. The old `order_flow` library was removed during M1-E01 | Not supported. Delete under M1 gateway work |
| `matching` — [crates/matching/src/main.rs](../../apps/scorpius/crates/matching/src/main.rs) | Near-duplicate of `matching-service` on the same port 50051, without health or reflection; trailing comment is a pasted Cargo snippet | Not supported. Running both fails with address-in-use. Remove the binary target in M1 |
| `app` — [crates/app/src/main.rs](../../apps/scorpius/crates/app/src/main.rs) | `Hello, world!` placeholder | Not supported |
| `market-data` — [crates/market-data/src/main.rs](../../apps/scorpius/crates/market-data/src/main.rs) | `Hello, world!` placeholder; proto contract exists | Not supported. Implementation belongs to M2 market-data work |
| [apps/scorpius/liblib.rlib](../../apps/scorpius/liblib.rlib) | Tracked 86 KB Rust library archive built from a different checkout path (`Desktop/Scorpius/crates/core`); not referenced by any `Cargo.toml` | Stray build artifact. Removal needs owner approval; not deleted in M0 |

## 3. Startup dependencies

```mermaid
flowchart LR
  client[HTTP_client] --> gateway["gateway-service :8080"]
  gateway -->|"gRPC, connect at startup"| matching["matching-service :50051"]
  gateway -->|"gRPC, connect at startup"| ledger["ledger-service :50052"]
  balanceClient[HTTP_client] --> api["api :8081"]
  api -->|"SQL, connect at startup"| pg[("Postgres")]
  ledger -->|"SQL, migrate and replay at startup"| pg
  matching -->|"SQL, migrate at startup"| pg
  tests["ledger and matching tests"] -->|SQL| pg
```

Start order: `matching-service` and `ledger-service` first (independent of each other), then `gateway-service`. The gateway connects eagerly and exits if either upstream is down. Both `matching-service` and `ledger-service` exit if `DATABASE_URL` is missing or the database name does not end in `_test`. `ledger-service` also exits when journal replay disagrees with `ledger.balances`. `api` needs the same Postgres. [schema.sql](../../apps/scorpius/infra/db/migrations/schema.sql) is the baseline applied by the test container. Either service then applies pending `V*.sql` files through the shared `schema_migrations` table, including `V002_ledger_reservations.sql` and `V003_matching_outbox.sql`. There is no retry loop in any binary. Matching does not replay its log into the book on startup.

## 4. Authoritative storage

| Data | Authoritative store today | Notes |
| --- | --- | --- |
| Balances and reservations | Postgres `ledger.balances` and `ledger.reservations`, journaled in `public.events` stream `ledger` | One transaction posts the event, the business idempotency key, the balance rows, and any reservation or settlement receipt. Restart replays that stream. `EventSourcedLedger` remains for the older integration tests. The gateway still reserves before matching and does not call `SettleTrade` |
| Order books and resting orders | `matching-service` process memory | One engine per `market_id` from [config/markets.toml](../../apps/scorpius/config/markets.toml). Accepted commands and fills are in `public.events` stream `matching:{market_id}` and `matching.outbox` before the response is returned. A retry reads that log. The process does not rebuild the book from it yet (M1-E03-T02). The legacy `MatchingEvent` projector still has no producer |
| Gateway idempotency | `gateway-service` process memory | Keyed by `(account_id, client_order_id)` plus payload fingerprint. Durable claims are M1-E04-T01 |
| Event store, read models | Postgres | Baseline [schema.sql](../../apps/scorpius/infra/db/migrations/schema.sql): `events`, `stream_sequences`, `idempotency_keys`, `transaction_log`, `balance_snapshots`, `trades`, `order_snapshots`. Versioned [V002_ledger_reservations.sql](../../apps/scorpius/infra/db/migrations/V002_ledger_reservations.sql): `schema_migrations`, `ledger.balances`, `ledger.reservations`, `ledger.settlement_receipts`, and `idempotency_keys.payload_canonical`. Versioned [V003_matching_outbox.sql](../../apps/scorpius/infra/db/migrations/V003_matching_outbox.sql): `matching.outbox` (`delivered_at` null until M1-E04) |

`schema.sql` is applied by the Docker init hook in the [test setup](../../apps/scorpius/README.md#local-setup). The ledger and matching migration runners record each `V*.sql` file in the same `schema_migrations` table and skip files already recorded. The journal stays in `public.events`. `PostgresEventStore` still receives an injected pool and reads no environment itself.

Redis is not used by Scorpius. Root `docker-compose.yml` Redis belongs to the NestJS backend.

## 5. Health and readiness

| Process | Current check | Meaning today | Expected before M1 acceptance |
| --- | --- | --- | --- |
| `matching-service` | `grpc.health.v1.Health/Check` (empty service name) | Process is serving, which happens only after the database connects and migrations apply. The book is not replayed first | Ready only after market config load and durable replay complete; per-market status |
| `ledger-service` | `grpc.health.v1.Health/Check` | Process is serving, which happens only after the database connects, migrations apply, and stream `ledger` replays. A mismatch exits before listen | Ready only after journal connection and replay; not ready while storage unavailable |
| `gateway-service` | `GET /` (static JSON) | Process is serving; does not probe upstreams | Separate liveness and readiness; readiness reflects upstream and storage reachability |
| `api` | `GET /health` (`OK`) | Process is serving; Postgres was reachable at startup | Readiness includes projection checkpoint lag |

Health checks must not expose secrets, balances or account data.

## 6. Reconciliation of documented startup claims

| Claim | Location | Actual | Action |
| --- | --- | --- | --- |
| Scorpius has setup instructions | `apps/scorpius/README.md` | File contained only a title | Startup documented in M0-E02-T02-S03 |
| Test Postgres via `docker run --name scorpius-postgres -p 5432:5432` | [TESTING.md](../../apps/scorpius/TESTING.md), [tests/README.md](../../apps/scorpius/tests/README.md) | Works, but binds the common Postgres port and shares the container name expected by `query_ledger_db.sh`; collides with any local Postgres on 5432 | Replaced by isolated compose on port 55432 (M0-E02-T02) |
| `SKIP_LEDGER_TEST_CLEANUP=1` keeps test data | [docs/MANUAL_TESTING.md](../../apps/scorpius/docs/MANUAL_TESTING.md) | Not read anywhere in Rust; cleanup always runs | Docs corrected in M0-E02-T02-S03; keeping test data remains unimplemented (section 8) |
| `api` reads `scorpius_test` | MANUAL_TESTING.md examples | Code default is `postgresql://localhost/scorpius`; tests and scripts default to `scorpius_test` | Always set `DATABASE_URL` explicitly; documented in `.env.example` |
| Gateway upstreams fixed | MANUAL_TESTING.md run order | Previously hard-coded; now env-overridable with the same defaults | Documented |
| `cargo run --package matching` | Not documented | Starts a second matching server on 50051 without reflection; `manual_test_grpc.sh list` fails against it | Marked unsupported above |
| Root `pnpm start:dev` starts all applications | Root [README.md](../../README.md) | Runs Nx `start:dev` for JavaScript projects tagged `scope:js` (the Nest backend). Scorpius is not started; use `pnpm check:scorpius` or `nx run scorpius:...` | Recorded; root tooling outside M0 Scorpius scope |
| Root `docker-compose.yml` is the local stack | Root README, CURRENT_STATE | Contains only `redis` and `backend`; no Scorpius service or Postgres | Scorpius test DB uses its own compose project |
| Deploy workflow deploys Scorpius | [deploy-development.yml](../../apps/scorpius/.github/workflows/deploy-development.yml) | Runs `cargo build --release`; deploy step is an `echo` placeholder. It sits under `apps/scorpius/.github`, which GitHub does not run from a monorepo subdirectory | Recorded for M3-E01-T01 (CI) |

## 7. Working-tree and local changes

At inspection (2026-10-17, HEAD `50cf15676643fee8d4efb856ef801064e9391450`), before M0 edits:

| Path | State | Note |
| --- | --- | --- |
| `README.md` | Modified | Adds Scorpius planning links |
| `docs/` | Untracked | Planning, backlog and M0 deliverables |
| `apps/frontend/` | Untracked | Entire Next.js application is outside version control |
| `apps/scorpius/target/` | Ignored | Local build cache |

An earlier snapshot in the same session also showed `apps/financial-advisor-ai` edits and `apps/stella` bytecode deletions; HEAD `50cf156` already contains those removals, and they no longer appear in `git status`. M0 changes to Scorpius are listed in the [M0-E02-T02 evidence](../evidence/M0/M0-E02-T02.md).

## 8. Consolidation work filed

| Finding | Filed against |
| --- | --- |
| Remove or merge `gateway` crate draft into `gateway-service` | M1-E04-T01 |
| Remove duplicate `matching` binary target | Still open. M1-E03-T01 left the legacy binary in place |
| Serve `EventSourcedLedger` and durable matching instead of in-memory state | Ledger commands are durable (M1-E02-T01). Matching commands are durable (M1-E03-T01). The live book is still memory until M1-E03-T02 |
| One engine per market; honour `market_id` filters | Done in-process by M1-E01-T02. The command log exists (M1-E03-T01). Restart survival of the book remains M1-E03-T02 |
| Readiness that reflects replay, storage and upstreams | M1-E03-T02 (replay); verified in M3-E01-T02 |
| Migration runner instead of manual `schema.sql` | M1-E02-T01 |
| Working CI at the repository root | M3-E01-T01 |
| `liblib.rlib` removal; opt-in to keep ledger test data | Unfiled: needs an owner decision or a new backlog ID |
