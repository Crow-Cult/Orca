# M2 — Connected trading product

```yaml
id: M2
type: phase
status: not_started
entry_gate: G-M1
exit_gate: G-M2
updated: 2026-10-17
```

**Outcome:** A complete authenticated spot user experience with live data and correct execution options.

**Exit gate `G-M2`:** All M2 tasks accepted; two distinct users trade and cancel through the UI; balances/history reconcile; cross-account access is denied; stale/disconnected and retry behavior is verified; Solana Devnet deposit/trade/withdrawal and mock isolation pass (M2-E05).

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M2-E01 | [Identity and protected exchange access](#m2-e01) | Identity + API | P0 |
| M2-E02 | [Complete spot execution policy](#m2-e02) | Matching + ledger | P1 |
| M2-E03 | [Market data and historical queries](#m2-e03) | Market data + API | P1 |
| M2-E04 | [Trading frontend and user journey](#m2-e04) | Frontend + QA | P1 |
| M2-E05 | [Solana Devnet wallet funding](#m2-e05) | Funding + ledger + frontend | P0 |

<a id="m2-e01"></a>
## M2-E01 — Identity and protected exchange access

```yaml
id: M2-E01
parent: M2
type: epic
status: not_started
owner_role: Identity + API
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Enforce ownership at every account-sensitive boundary.

**Code/document scope:** apps/backend/src/auth; apps/scorpius/crates/gateway-service; apps/scorpius/crates/api.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m2-e01-t01"></a>
### M2-E01-T01 — Integrate exchange identity and credential validation

```yaml
id: M2-E01-T01
parent: M2-E01
type: task
status: not_started
depends_on: [M0-E03-T02, M1-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Verified gateway identity and trading-account mapping.

**Acceptance:** Client-supplied user IDs cannot impersonate accounts; expired, invalid and wrong-audience credentials are rejected.

**Required evidence:** Authentication and account-mapping integration tests.

**Subtasks (execute in order):**

- [ ] `M2-E01-T01-S01` — Integrate the chosen identity provider verification with issuer/audience/expiry rules and stable account resolution.
- [ ] `M2-E01-T01-S02` — Derive account ownership from verified credentials and apply it to place/cancel/status/balance/history operations.
- [ ] `M2-E01-T01-S03` — Test token failures, disabled accounts and attempts to override account IDs; define credential revocation behavior.

<a id="m2-e01-t02"></a>
### M2-E01-T02 — Secure private streams, internal services and faucet

```yaml
id: M2-E01-T02
parent: M2-E01
type: task
status: not_started
depends_on: [M2-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Authorization policies and restricted test-funding/admin access.

**Acceptance:** All private routes/topics enforce ownership; public clients cannot invoke internal ledger mutations or unrestricted test credits.

**Required evidence:** Route/topic authorization matrix and negative test report.

**Subtasks (execute in order):**

- [ ] `M2-E01-T02-S01` — Apply role and resource checks to read models, subscriptions, faucet and operations endpoints.
- [ ] `M2-E01-T02-S02` — Restrict service-to-service access using the selected authentication/network controls; separate test-only funding from normal user APIs.
- [ ] `M2-E01-T02-S03` — Test cross-user reads/cancels/subscriptions, replayed credentials and unauthorized internal calls; document access boundaries.

<a id="m2-e02"></a>
## M2-E02 — Complete spot execution policy

```yaml
id: M2-E02
parent: M2
type: epic
status: not_started
owner_role: Matching + ledger
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Deliver explicit order options, fees and self-trade behavior.

**Code/document scope:** apps/scorpius/crates/core; matching; ledger; gateway-service.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m2-e02-t01"></a>
### M2-E02-T01 — Implement bounded immediate orders and time-in-force

```yaml
id: M2-E02-T01
parent: M2-E02
type: task
status: not_started
depends_on: [M1-E04-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Supported order-option contract and matching behavior.

**Acceptance:** GTC remainder rests; IOC remainder cancels; slippage/price limits hold; unsupported combinations are rejected without mutation.

**Required evidence:** Execution option tests including empty and thin books.

**Subtasks (execute in order):**

- [ ] `M2-E02-T01-S01` — Finalize supported limit/GTC and bounded immediate/IOC options; explicitly decide whether post-only is included or rejected.
- [ ] `M2-E02-T01-S02` — Implement matching and reservation transitions for each supported option, including unfilled remainder release.
- [ ] `M2-E02-T01-S03` — Test partial immediate fills, no liquidity, price bounds and duplicate requests; update client-facing error definitions.

<a id="m2-e02-t02"></a>
### M2-E02-T02 — Implement fee policy and self-trade prevention

```yaml
id: M2-E02-T02
parent: M2-E02
type: task
status: not_started
depends_on: [M2-E02-T01, M1-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Versioned fee configuration and ownership-scoped self-trade policy.

**Acceptance:** Fills use the configured fee asset/rate/rounding; prevented self-trades create no fill or fee and release eligible holds.

**Required evidence:** Maker/taker, fee-reserve and self-trade scenario fixtures.

**Subtasks (execute in order):**

- [ ] `M2-E02-T02-S01` — Configure initial maker/taker rates and fee ownership; persist the applied fee policy with settlement evidence.
- [ ] `M2-E02-T02-S02` — Implement the chosen self-trade prevention scope and behavior while allowing eligible matching to continue.
- [ ] `M2-E02-T02-S03` — Test price improvement, fee rounding, partial fills and self-trade cancellation; reconcile final balances and reservations.

<a id="m2-e03"></a>
## M2-E03 — Market data and historical queries

```yaml
id: M2-E03
parent: M2
type: epic
status: not_started
owner_role: Market data + API
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Expose committed state with explicit freshness and reconnect rules.

**Code/document scope:** apps/scorpius/crates/market-data; matching read models; ledger read models; crates/api.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m2-e03-t01"></a>
### M2-E03-T01 — Build projections and history APIs

```yaml
id: M2-E03-T01
parent: M2-E03
type: task
status: not_started
depends_on: [M1-E04-T02, M2-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Running projectors and account-scoped query endpoints.

**Acceptance:** Replay produces identical balance/order/trade views; history is paginated and scoped; projection lag is visible.

**Required evidence:** Projection rebuild, duplicate/out-of-order and query authorization tests.

**Subtasks (execute in order):**

- [ ] `M2-E03-T01-S01` — Connect committed matching/ledger events to idempotent projection workers with durable checkpoints.
- [ ] `M2-E03-T01-S02` — Implement market metadata, depth/trades/candles and account order/fill/balance history queries with stable pagination.
- [ ] `M2-E03-T01-S03` — Test rebuilds and lag behavior; ensure projections cannot authorize spend and protect account-specific responses.

<a id="m2-e03-t02"></a>
### M2-E03-T02 — Build sequenced streaming and reconnect recovery

```yaml
id: M2-E03-T02
parent: M2-E03
type: task
status: not_started
depends_on: [M2-E03-T01, M2-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Public and protected account WebSocket feeds.

**Acceptance:** A client can detect missing/stale updates, reconnect and reconcile without duplicate fills or silent gaps.

**Required evidence:** Snapshot/live-race, heartbeat, dropped-message and reconnect tests.

**Subtasks (execute in order):**

- [ ] `M2-E03-T02-S01` — Define snapshot checkpoint, sequence, heartbeat, subscription and backpressure contracts; avoid unsupported delivery promises.
- [ ] `M2-E03-T02-S02` — Implement committed-event streams and snapshot reconciliation with authorized account subscriptions.
- [ ] `M2-E03-T02-S03` — Test disconnections, slow consumers, duplicate events and gap recovery; instrument event-to-client freshness.

<a id="m2-e04"></a>
## M2-E04 — Trading frontend and user journey

```yaml
id: M2-E04
parent: M2
type: epic
status: not_started
owner_role: Frontend + QA
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Integrate one modular trading frontend with the authoritative exchange services.

**Code/document scope:** apps/frontend/src/app; apps/frontend/src/api; shared UI components.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m2-e04-t01"></a>
### M2-E04-T01 — Build the trading workspace

```yaml
id: M2-E04-T01
parent: M2-E04
type: task
status: not_started
depends_on: [M2-E03-T02, M2-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Trading screen and typed exchange adapters.

**Acceptance:** User can select the configured market, inspect data/fees/balances, place supported orders and cancel open orders using stable IDs.

**Required evidence:** Browser walkthrough plus contract/error-state checks.

**Subtasks (execute in order):**

- [ ] `M2-E04-T01-S01` — Add typed adapters for metadata, orders, balances, history and streams; separate exchange balances from external portfolios.
- [ ] `M2-E04-T01-S02` — Build order entry, depth/trades/chart, open orders, cancellation and history using existing UI components.
- [ ] `M2-E04-T01-S03` — Implement validation and explicit pending/rejected/stale/disconnected states; prevent accidental repeated submissions.

<a id="m2-e04-t02"></a>
### M2-E04-T02 — Verify the complete two-user trading experience

```yaml
id: M2-E04-T02
parent: M2-E04
type: task
status: not_started
depends_on: [M2-E04-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Browser acceptance suite and G-M2 evidence.

**Acceptance:** Two independent accounts complete full/partial fills and cancellation; displayed state agrees with ledger/history after reconnect and refresh.

**Required evidence:** Browser test report with account isolation and ledger comparisons.

**Subtasks (execute in order):**

- [ ] `M2-E04-T02-S01` — Create isolated two-account test fixtures and execute deposit-to-trade-to-history flows.
- [ ] `M2-E04-T02-S02` — Exercise partial fills, insufficient balance, cancel/fill races, auth expiry, page reload and lost network responses.
- [ ] `M2-E04-T02-S03` — Compare UI results with authoritative ledger/order state; resolve regressions and update user-facing behavior documentation.

<a id="m2-e05"></a>
## M2-E05 — Solana Devnet wallet funding

```yaml
id: M2-E05
parent: M2
type: epic
status: not_started
owner_role: Funding + ledger + frontend
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Connect SOL/USDC trading to verified test-network funding while keeping synthetic balances isolated.

**Code/document scope:** docs/specs/solana-funding.md; proposed Solana funding adapter; ledger; frontend

**Completion:** Both child tasks accepted with required evidence. Added for DR-0009/0010/0011; existing IDs retain their meaning.

<a id="m2-e05-t01"></a>
### M2-E05-T01 — Define custody and implement verified Devnet deposits

```yaml
id: M2-E05-T01
parent: M2-E05
type: task
status: not_started
depends_on: [M2-E01-T02, M1-E04-T02]
assignee: unassigned
evidence: []
blockers: [U-01 custody/signing and deposit attribution model undecided]
```

**Deliverable:** Approved custody/signing/attribution decision and deposit adapter.

**Acceptance:** U-01 is resolved for Devnet; wallet binding and native SOL/allowlisted USDC transfer validation work; retries credit once; mock and Devnet state cannot mix.

**Required evidence:** Decision record, wallet challenge tests, Devnet signatures and ledger reconciliation.

**Subtasks (execute in order):**

- [ ] `M2-E05-T01-S01` — Resolve U-01 custody/signing and deposit attribution; review DR-0112 and define network/mint allowlists, credential separation and external fee policy.
- [ ] `M2-E05-T01-S02` — Implement environment isolation, one-use wallet linking challenges and verified finalized transfer ingestion with durable transfer identities/checkpoints.
- [ ] `M2-E05-T01-S03` — Exercise native SOL and USDC deposits, wrong network/mint, failed execution and duplicate callbacks; compare ledger credits with actual Devnet transaction outcomes.

<a id="m2-e05-t02"></a>
### M2-E05-T02 — Implement withdrawal lifecycle and wallet trading journey

```yaml
id: M2-E05-T02
parent: M2-E05
type: task
status: not_started
depends_on: [M2-E05-T01, M2-E04-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Devnet withdrawals and wallet → deposit → trade → withdrawal UI.

**Acceptance:** Only reconciled Devnet-backed assets may leave; requests/signatures survive retries; ambiguous submissions cannot duplicate payouts; both trading assets reconcile.

**Required evidence:** End-to-end Devnet transaction references, unauthorized/mock-withdrawal tests and external-fee accounting.

**Subtasks (execute in order):**

- [ ] `M2-E05-T02-S01` — Implement persisted withdrawal intents, balance reservation, authorization, signer boundary and recoverable signed transaction identity.
- [ ] `M2-E05-T02-S02` — Add deposit/withdrawal status and network indicators to the UI; verify insufficient SOL for network fees, destination errors and unsupported assets.
- [ ] `M2-E05-T02-S03` — Run deposit/trade/withdraw for native SOL and USDC, including timeout and blockhash-expiry handling; prove mock grants are ineligible and no real-money connection is enabled.
