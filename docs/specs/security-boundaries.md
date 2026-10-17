# Security boundaries

Task: [M0-E03-T02](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e03-t02). Status: `accepted` (2026-10-17) as a planning contract. Reviewer: Ali Ahmadi, security reviewer role (approved, DR-0012, under the M0 planning exception DR-0013). Security implementation still needs independent review (U-11).

This defines the trust zones, authentication, authorization, internal-service exposure, faucet and operator isolation, observability identifiers and audit fields for the spot beta. Order states and failure recovery are in [order workflow](order-workflow.md). Implementation belongs to M2-E01-T01 (identity and credentials) and M2-E01-T02 (private streams, internal services, faucet). Verification belongs to M3-E02-T01.

## 1. Current gaps (2026-10-17)

| Gap | Where | Required by |
| --- | --- | --- |
| Gateway trusts `user_id` from the request body; no authentication | `gateway-service` `place_order`, `ledger_deposit` | M2-E01-T01 |
| `POST /ledger/deposit` credits any amount to any user, unauthenticated | `gateway-service` | M2-E01-T02 |
| `GET /ledger` returns every account's balances | `gateway-service` | M2-E01-T02 |
| gRPC `CancelOrder` takes only `order_id`, with no owner check | `matching` gRPC adapter | M1-E01-T02, M2-E01-T02 |
| gRPC services bind `0.0.0.0` without TLS and expose reflection | `matching-service`, `ledger-service` | M2-E01-T02 |
| Idempotency keys are process-global, so two accounts can collide | `gateway-service` idempotency store | M1-E04-T01 |
| Balance API exposes balances for any `user_id` in the path | `api` | M2-E03-T01 |

These are acceptable only on a developer machine with test data.

## 2. Trust zones

```mermaid
flowchart LR
  subgraph untrusted [Untrusted]
    browser[Browser_or_client]
  end
  subgraph publicEdge [Public edge]
    gateway[Gateway_HTTP_and_WebSocket]
    idp[Supabase_Auth]
  end
  subgraph internal [Private network]
    workflow[(Workflow_DB)]
    matching[Matching_writer]
    ledger[Ledger]
    projections[Projections_market_data]
    stores[(Service_schemas)]
  end
  subgraph ops [Operator zone]
    admin[Operator_API]
  end
  browser -->|"TLS, bearer token"| gateway
  browser -->|sign in| idp
  gateway -->|"verify token"| idp
  gateway -->|"mTLS gRPC"| matching
  gateway -->|"mTLS gRPC"| ledger
  gateway --> workflow
  matching --> stores
  ledger --> stores
  projections --> stores
  admin -->|"mTLS gRPC, audited"| ledger
  admin -->|"mTLS gRPC, audited"| matching
```

Only the gateway and the operator API accept traffic from outside the private network. The operator API is reachable only from the operator network or VPN.

## 3. Authentication and account authorization

**Authentication** happens at the gateway, for every HTTP request and WebSocket connection:
- The client sends a Supabase-issued access token as `Authorization: Bearer`. For WebSocket, the token goes in the first message; it is never placed in the URL.
- The gateway verifies the signature against the identity provider's keys and checks `iss`, `aud`, `exp` and `nbf`, allowing at most 60 seconds of clock skew. Missing, malformed, forged or expired tokens get 401 `unauthenticated`.
- Signing keys and secrets come from the deployment's secret store. They never appear in the repository, documents or evidence.
- `sub` is mapped to `account_id` through `account_identities` ([identity contract](markets-money-identity.md#4-identity-and-public-ids)). Account status is checked on every request: `invited`, `active` or `restricted`. Uninvited or restricted accounts get 403 `forbidden`.
- WebSocket sessions are closed when the token expires (unless refreshed) and when the account becomes restricted.

**Authorization:**
- Every private query and command is scoped to the session's `account_id`. Internal calls carry that `account_id`.
- Matching and ledger enforce ownership again (for example, cancel requires `order_id` and `account_id` to match) instead of trusting the gateway alone.
- A resource that belongs to another account is reported exactly like a missing one (404 `order_not_found`).

| Route class | Examples | Access |
| --- | --- | --- |
| Public | Market list, book, trades, candles, public WebSocket topics | Anonymous, rate-limited per IP |
| Private | Place, cancel and get orders; fills; balances; faucet claim; private WebSocket topics | Authenticated, invited, active account; own data only |
| Operator | Market halt and resume, account restriction, faucet re-grant, reconciliation views | Operator role (section 4) |
| Internal | All gRPC services | Service identity only; never reachable by clients |

## 4. Faucet and operator isolation

**Faucet:**
- The only path is `POST /v1/faucet/claim`, a private route. The gateway calls the ledger with the server-configured grant (DR-0107). The amount never comes from the client.
- The ledger accepts faucet postings only from the gateway's service identity, deduplicated on (`account_id`, `grant_id`).
- Faucet credits are a separate posting reason (`faucet_grant`), reconciled like any other posting.
- The development routes `POST /ledger/deposit` and `GET /ledger` must be removed from, or disabled in, every non-local build. A deployment fails its readiness check if they are reachable.

**Operators:**
- The operator API is a separate listener with its own credentials. The operator role comes from a server-side allowlist bound to the identity, never from a client-supplied claim. Operators sign in with MFA at the identity provider.
- Every operator action requires a reason and writes an audit record (section 7).
- Balance-affecting operator actions (re-grant, reset, manual settlement resolution) also require a linked incident or ticket ID. Two-person approval is deferred to M5 and is required before real funds.

## 5. Internal APIs

- In deployed environments gRPC services bind to private interfaces only. The current `0.0.0.0` defaults are for local development.
- Network policy allows only: gateway → matching, ledger and workflow DB; operator API → matching and ledger; each service → its own schema.
- Service-to-service calls use mTLS with per-service identities. Each request carries the caller identity, `account_id` (where applicable) and trace context as gRPC metadata.
- gRPC reflection is disabled outside local development. Health endpoints report status only and contain no account data.
- Each service connects with its own database role, which can write only its own schema. No service writes another service's tables.

## 6. Rate limits and abuse controls

Separate budgets per account and per IP for:
- Place-order commands.
- Cancel commands, with a larger allowance so an account can always reduce exposure.
- Private reads.
- Public reads.
- WebSocket connections and subscriptions.
- Faucet claims (once per grant).

Exceeding a budget returns 429 `rate_limited` with a retry delay. Limits are configuration and are verified in M3 load tests.

## 7. Observability and audit

**Identifiers propagated end to end:**

| ID | Created at | Carried in |
| --- | --- | --- |
| `trace_id` (W3C `traceparent`) | Gateway ingress (or accepted from a trusted upstream) | gRPC metadata, logs, event `correlation_id` |
| `request_id` | Gateway, per HTTP request or WebSocket message | Logs, audit records, error responses |
| `account_id`, `order_id`, `client_order_id`, `trade_id`, `market_id` | As defined in the identity contract | Logs and events |
| (`stream_id`, `sequence`, `writer_epoch`) | Stream writer | Events, projection checkpoints |

Logs must never contain tokens, secrets, email addresses or full request bodies with credentials. Log `account_id`, not personal data.

**Metrics (names proposed):**
- `order_commands_total{market_id,command,outcome}`
- `order_ack_latency_seconds{command}`
- `settlement_lag_seconds`
- `settlement_backlog_oldest_seconds`
- `reconciliation_differences{asset_id}`
- `reservation_outstanding_final_orders`
- `md_event_to_client_seconds`
- `ws_connections`
- `matching_writer_epoch{market_id}`
- `http_requests_total{route,status_class}`

Metric labels never include `account_id`, `order_id` or other unbounded values.

**Audit records** are append-only, in a dedicated table written in the same transaction as the action. One record is written for every authentication failure, cross-account access attempt, faucet grant, operator action, market status change and configuration change.

| Field | Description |
| --- | --- |
| `audit_id` | UUID |
| `occurred_at` | Commit timestamp |
| `actor_type` | `user`, `operator` or `service` |
| `actor_id` | `account_id`, operator identity or service identity |
| `action` | For example `order.cancel_denied`, `faucet.grant`, `market.halt` |
| `target` | `order_id`, `market_id`, `account_id` or config key |
| `affected_account_id` | Account whose data or funds are affected, if any |
| `request_id`, `trace_id` | Correlation |
| `source_ip_hash`, `user_agent` | For user and operator actions |
| `reason`, `ticket_id` | Required for operator actions |
| `result` | `allowed`, `denied` or `failed`, with error code |
| `before`, `after` | For configuration and status changes |

## 8. Failure and threat boundaries mapped to acceptance scenarios

Workflow failure points F1–F18 are mapped to scenarios in the [order workflow failure matrix](order-workflow.md#6-failure-matrix). The security boundaries map as follows (scenario IDs from the [acceptance matrix](../planning/acceptance-matrix.md)):

| Boundary | Threat or failure | Control | Acceptance scenario |
| --- | --- | --- | --- |
| Client → gateway | Missing, forged or expired token | Token verification (section 3) | AC-M2-02 |
| Client → gateway | Reading or cancelling another account's order by guessing IDs | Session-scoped queries; 404 for foreign resources; audit | AC-M2-02 |
| Client → gateway | Identity injected through body fields | Unknown-field rejection; identity only from session | AC-M2-02 |
| Client → gateway | Retry storms and abuse | Rate limits with protected cancel budget | AC-M3-10 |
| Client → WebSocket | Subscribing to another account's private topic | Topic bound to the session account | AC-M2-02 |
| Client → faucet | Unlimited or arbitrary minting | Server-defined grant; dedup; dev routes removed | AC-M2-03 |
| Gateway → internal services | Direct client access to gRPC; spoofed callers | Private network, mTLS, ownership rechecked in services | AC-M2-03 |
| Operator → services | Unauthorized or unaudited balance and market changes | Separate API, allowlisted role, MFA, mandatory audit | AC-M3-09, AC-M3-10 |
| Services → data stores | Cross-service writes; read models used to authorize spending | Per-service roles; only the ledger authorizes spending | AC-M1-01, AC-M2-08 |
| Matching writer | Split brain: two writers for one market | Lease epoch fencing | AC-M1-10 |
| Ledger settlement | Invariant violation | Halt market and raise incident | AC-M3-09 |
| Supply chain and secrets | Vulnerable dependencies; secrets leaked to repo or logs | Dependency review; secret scanning; log rules (section 7) | AC-M3-10 |

## 9. Review checklist

Planning items were reviewed by Ali Ahmadi, holding each role (DR-0006), under the M0 planning exception (DR-0013). Security implementation still needs independent review (U-11).

- [x] Security reviewer: trust zones, token validation and operator controls (DR-0012).
- [x] API lead: route classes, error codes and rate-limit budgets (DR-0012).
- [x] Infrastructure: network policy, mTLS and per-service database roles (DR-0012).
- [ ] Product: SOL/USDC mock faucet policy (U-06; the BTC/USDT proposal DR-0107 is inactive) and the beta's restricted-account behavior.

## Solana funding boundary — scope revision 2026-10-17

The [funding specification](solana-funding.md) expands this design with Solana Devnet wallet linking, verified transfers and withdrawals. Extend the trust-zone diagram before implementation: browser/wallet and RPC responses are untrusted inputs; the private funding verifier authorizes ledger credit only after validating transfer and finality; the restricted signer authorizes withdrawals only from durable approved intents. The custody/signing choice is U-01, due before M2-E05-T01.

Mock, Devnet and mainnet use separate ledger/book/deployment namespaces and credentials. Mock credits are never externally withdrawable. Account authentication and a wallet ownership challenge have different purposes; neither alone verifies a deposit. Restrict RPC/network/mint configuration, signer access, destination/amount tampering and environment switching. Verify duplicate callbacks, ambiguous submissions, replayed wallet challenges, wrong mint, unauthorized withdrawals and attempted mock-to-Devnet transfers. Mainnet remains disabled pending G-M5.

Funding boundaries map to the scenarios added to the [acceptance matrix](../planning/acceptance-matrix.md#added-solana-funding-and-durability-acceptance--2026-10-17):

| Boundary | Threat or failure | Control | Acceptance scenario |
| --- | --- | --- | --- |
| RPC and chain → funding verifier | Duplicate callbacks; failed transaction; wrong network, mint or destination | Independent transaction inspection at `finalized`; dedup on network + signature + transfer position; allowlisted mints | AC-M2-NEW01 |
| Browser/wallet → gateway | Replayed or forged wallet-link challenge; client-claimed deposit | One-use nonce bound to domain, account, network and expiry; browser callbacks are hints only | AC-M3-NEW02 |
| Mock ledger → Devnet ledger | Mock credits moved, traded or withdrawn as Devnet funds | Separate namespaces, books, accounts and credentials per environment | AC-M2-NEW02 |
| Withdrawal request → signer | Unauthorized withdrawal; destination or amount tampering | Authenticated owner; durable approved intent before signing; restricted signer | AC-M3-NEW02 |
| Signer → chain | Ambiguous submission or timeout leading to a second payment | Reconcile the known transaction before re-signing; funds stay reserved while the outcome is unknown | AC-M3-NEW01, AC-M3-NEW02 |
| External history | RPC history gap or Devnet reset | Quarantine affected state or start an audited new test epoch | AC-M3-NEW02 |
| Environment switch → mainnet | Test balances, keys or IDs carried into mainnet | Mainnet disabled until G-M5; fresh credentials and storage with no imported balances | AC-M5-NEW01 |
