# Proposed MVP architecture

Status: proposal, 2026-10-16. Confirmed product sequence: spot first, perpetuals later. Deployment assumption: off-chain microservices with test balances for the initial beta. Initial market: SOL/USDC. Solana-only Devnet funding is now part of MVP; custody/signing choice is required before adapter implementation and revalidated for mainnet.

## Service boundaries

| Boundary | Responsibility and authoritative data | MVP implementation direction |
| --- | --- | --- |
| Identity / application backend | Users, sessions, account mapping, preferences | Reuse NestJS/Supabase integration; map its user IDs to stable Scorpius account IDs |
| Exchange gateway / order workflow | Authorized commands, durable request state, idempotency, rate limits | Consolidate Rust gateway; persist workflow state and expose order status |
| Matching | Ordered commands, books, order lifecycle, fills, market sequencing | Single writer per market; durable log and replay before acknowledging acceptance; fence stale writers |
| Ledger / settlement | Journal, balances, reservations, fees, settlement receipts | Single authoritative owner of money; atomic balanced postings and durable deduplication |
| Market data / query projections | Public book/trades/candles, private account/order views | Consume committed events; sequenced WebSocket snapshots/deltas and recovery; authenticated private topics |
| Operations | Market halt, account restrictions, audits, reconciliation, incidents | Protected admin API/UI; audited actions and least privilege; may remain a module initially |
| Solana funding adapter, MVP test network | Verified native SOL/allowlisted USDC deposits, withdrawal intents and reconciliation | Devnet first after custody/signing decision; mock and mainnet isolated. Cannot credit from an untrusted client request; mainnet activation remains M5 |

Use separate deployable services for core boundaries, with service-owned schemas and credentials. A shared PostgreSQL server is acceptable initially; services must not directly modify each other's tables. Rust crates are implementation modules, not a requirement to deploy each crate separately. Keep portfolio aggregation and AI off the trading execution path.

Use gRPC for internal request/response and HTTP/WebSocket for clients. Start with transactional outbox/inbox delivery using durable storage if it meets load goals; choose a broker only after ordering, retention, replay and operational requirements are documented. Redis is a disposable cache, never the source of balances or accepted orders. Scale gateways and projections horizontally; do not run competing unfenced matching writers for the same market.

## Order and settlement flow

1. Verify identity, permissions, limits, market configuration and client request key. Create a durable workflow record scoped to account and request payload; conflicting key reuse is rejected.
2. Ledger reserves sufficient available assets, including the worst-case fee/slippage allowance, against a stable order ID. Persist reservation and response atomically.
3. Route the command to the market's active writer. Persist command/outcome and sequence before acknowledging acceptance. Return the same public ID on all order endpoints.
4. Deliver committed fills to settlement with stable globally unique fill IDs. A ledger transaction posts both asset legs and fees, consumes matching reservations, and records deduplication. At-least-once delivery must have exactly-once financial effects.
5. Release only confirmed unused funds: cancellation after matching confirmation, unfilled immediate-order remainder, price improvement, or final rejection. If matching times out, query/reconcile its durable outcome; never assume failure.
6. Publish projections and private notifications from committed events. Distinguish accepted, partially filled, filled, cancelled, rejected, and settlement pending. Read-model balances cannot authorize spending.
7. Reconcile fills, settlements and open reservations continuously. A settlement invariant failure halts affected trading and triggers investigation; it must not be silently retried forever.

Failure model: test crashes between every step, duplicate deliveries, out-of-order events, unavailable dependencies, client retries and reconnects. Recovery must preserve accepted orders, price-time priority, balances and deduplication records. Define acknowledgement durability against process loss and, before real funds, against loss of the chosen infrastructure failure domain.

## Frontend decision

Use one modular Next.js application for MVP. Separate trading, account, portfolio and operations modules, sharing identity, design components and typed contracts. Trading requires order entry, book, trades/chart, open orders, cancellation, balances, fees and history, with explicit stale/disconnected/pending/error states.

Microfrontends are optional later: adopt them only when independently staffed teams need independent releases and measured coordination costs justify the extra integration, authentication and shared-state complexity. Backend microservices do not require microfrontends.

## Perpetuals extension

Introduce a clearinghouse/risk boundary owning positions, collateral eligibility, margin checks and account risk. Add oracle/index and mark pricing, funding, liquidation execution, insurance/backstop and deterministic loss handling. Pre-trade risk and collateral reservations must be consistent with matching and ledger state. These require a separate design and acceptance phase; a spot ledger cannot simply treat leverage as another order field.

## Hyperliquid reference and scope distinction

Hyperliquid documents on-chain order books in HyperCore, with perpetual position/margin handling in its clearinghouse. Scorpius can pursue a comparable trading experience while initially using conventional microservices. This proposal does not claim equivalent decentralization or settlement guarantees. Building a chain, consensus, bridge, or verifiable settlement is a separate program if selected.

References checked 2026-10-16: [HyperCore overview](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/overview), [order book](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/order-book), [clearinghouse](https://hyperliquid.gitbook.io/hyperliquid-docs/hypercore/clearinghouse).

## Solana funding scope revision

See [the funding specification](specs/solana-funding.md) for wallet identity, environment isolation, transfer deduplication, withdrawal recovery and mainnet migration. SOL is the base asset; USDC is the quote asset. External funding does not change matching into an on-chain engine. Confirmed beta durability is process-crash protection with intact storage, with tested backup restoration for storage loss and stronger storage-node-loss guarantees before real assets.
