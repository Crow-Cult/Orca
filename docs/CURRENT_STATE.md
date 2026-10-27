# Current implementation assessment

Review date: 2026-10-16. Tracked baseline: `50cf156`, plus the local frontend directory, which is currently untracked. This is a source inspection, not a runtime certification. Builds, test suites, deployments, security posture, and performance were not verified in this planning pass. Existing testing documents describe intended coverage; their checkmarks are not new test results.

Status vocabulary: **Implemented component** means substantive code exists; **Partial** means integration or required behavior is incomplete; **Placeholder** means scaffold only; **Not found** means no implementation was identified in the reviewed source.

| Area | Status | Evidence | Remaining MVP work |
| --- | --- | --- | --- |
| Workspace | Implemented component | Root `package.json`, `pnpm-workspace.yaml`, `nx.json` (Nx task runner), `apps/scorpius/Cargo.toml` | Unified startup of Rust services and the frontend |
| Matching | Partial | [engine](../apps/scorpius/crates/matching/src/engine.rs), [order book](../apps/scorpius/crates/matching/src/orderbook.rs), unit/integration test source | Durable commands/events, replay, market isolation, stable IDs, validated order semantics |
| Matching gRPC | Partial | [adapter](../apps/scorpius/crates/matching/src/grpc.rs), [entry point](../apps/scorpius/crates/matching-service/src/main.rs) | Single engine receives different market IDs; book queries ignore market filter; duplicates rely on current resting orders |
| Ledger core | Implemented component | [core](../apps/scorpius/crates/ledger/src/core.rs) | Deposit, reserve, release, settlement primitives exist; validate arithmetic, atomicity, accounting invariants, and reservations per order |
| Durable ledger | Partial | [event ledger](../apps/scorpius/crates/ledger/src/ledger_with_events.rs), [Postgres store](../apps/scorpius/crates/ledger/src/postgres_store.rs), [replay](../apps/scorpius/crates/ledger/src/replay.rs) | Wire durable implementation into serving path; verify transaction and concurrency guarantees |
| Ledger gRPC | Partial | [entry point](../apps/scorpius/crates/ledger-service/src/main.rs), [adapter](../apps/scorpius/crates/ledger/src/grpc.rs) | Entry point constructs in-memory `Ledger`, not `EventSourcedLedger` |
| HTTP gateway | Partial | [gateway service](../apps/scorpius/crates/gateway-service/src/main.rs) | Reserve → match flow exists; durable orchestration, settlement, authenticated cancellation, account-scoped reads, stable order response IDs |
| Idempotency | Partial | [store](../apps/scorpius/crates/gateway-service/src/idempotency.rs) | Process-memory cache; persist account-scoped keys and payload hashes with atomic claims and original responses |
| Read models | Partial | [balance projection](../apps/scorpius/crates/ledger/src/balance_read_model.rs), [order projection](../apps/scorpius/crates/matching/src/order_read_model.rs), [trade projection](../apps/scorpius/crates/matching/src/trade_read_model.rs), [balance API](../apps/scorpius/crates/api/src/main.rs) | Connect production events and workers; expose freshness/checkpoints and protected history APIs |
| Market data | Placeholder | [service](../apps/scorpius/crates/market-data/src/main.rs), [contract](../apps/scorpius/crates/proto/protos/market-data.proto) | Service prints Hello world; implement sequenced snapshots/deltas, trades, candles, WebSocket recovery |
| Identity and application backend | Implemented component | [NestJS modules](../apps/backend/src/app.module.ts), [auth module](../apps/backend/src/auth/auth.module.ts) | Auth, assets, price, portfolio, connections, feedback and agent modules exist; securely bridge identity to Scorpius |
| Frontend | Partial for exchange MVP | [package](../apps/frontend/package.json), [routes](../apps/frontend/src/app), [API adapters](../apps/frontend/src/api/revenant/adapter) | Next.js UI, portfolio/dashboard/transactions/connection and chat screens exist; exchange order entry and live Scorpius integration not found |
| AI assistant | Existing adjacent component | [agents](../apps/agents/README.md), `apps/agents/stella` | Defer exchange-specific AI work until trading MVP passes gates |
| Local infrastructure | Partial | [Compose](../docker-compose.yml), [schema](../apps/scorpius/infra/db/migrations/schema.sql) | Root Compose includes backend and Redis, not a complete Scorpius deployment; add durable storage, service configuration, migrations, CI and operational tooling |
| Tests | Test source exists | [matching tests](../apps/scorpius/crates/matching/tests/integration_test.rs), [ledger tests](../apps/scorpius/crates/ledger/tests/integration_test.rs) | Establish executable baseline; add full HTTP → gRPC → persistence → UI and failure tests |
| Custody / chain settlement | Not found | Reviewed Scorpius services and contracts | Ledger deposit/withdraw primitives do not implement external transfers, wallet custody, or chain finality |
| Perpetuals | Not found | Reviewed core models and services | Positions, margin, oracle/mark price, funding, liquidation and loss handling required in later phase |

## Priority findings

1. **P0 — Matching does not complete settlement through the gateway.** Gateway returns matching trades but does not call ledger settlement or enqueue a durable settlement workflow. A fill response is not proof of transferred balances.
2. **P0 — Serving paths are volatile.** Matching and ledger service constructors use fresh in-memory state. Persistence libraries do not make these processes recoverable automatically.
3. **P0 — Market isolation is missing in the adapter.** One engine is instantiated, while requests may contain different market IDs. Enforce a single configured market immediately, then route to an isolated engine per market before enabling additional markets.
4. **P0 — Exchange authorization is not wired.** Gateway accepts a supplied `user_id`, exposes deposit and ledger routes, and shows no authentication middleware. Reuse identity infrastructure, but derive account identity from verified credentials and restrict faucet/admin access.
5. **P0 — Money validation is incomplete.** Gateway reserve calculation directly multiplies price and quantity; matching quote conversion applies a scale divisor. Standardize units, checked arithmetic, precision limits, positive amounts, tick/lot rules and rounding before execution.
6. **P0 — Timeout compensation can be unsafe.** Gateway releases reserves on matching transport error even when the matching outcome may be unknown. Resolve durable order status before releasing funds.
7. **P1 — Cancellation is incomplete across services.** gRPC cancellation exists, but the gateway has no cancel route or complete cancel → reserve release workflow. Returned internal order IDs also need a stable public mapping.
8. **P1 — Market order labels exceed engine behavior.** Adapter accepts market order type, while matching uses limit-price logic and can rest remaining quantity. Implement bounded immediate execution explicitly or reject unsupported types.
9. **P1 — Duplicate entry points create ambiguity.** `gateway` and `gateway-service`, plus matching binaries, coexist; `app` is a placeholder. Select supported binaries and document/deprecate alternatives.

No percentage-complete claim is justified until the chosen MVP acceptance tests and deployment path are baselined.
