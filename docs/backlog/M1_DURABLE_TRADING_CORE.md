# M1 — Durable trading core

```yaml
id: M1
type: phase
status: in_progress
entry_gate: G-M0
exit_gate: G-M1
updated: 2026-10-27
```

**Outcome:** A durable, correct API-driven spot trading flow, initially restricted to trusted test environments.

**Exit gate** `G-M1`**:** All M1 tasks accepted; deposit/reserve/fill/settle/cancel flow passes with partial fills and restart; no duplicate financial effects, lost acknowledged state, market leakage or stranded completed-order reservations.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID     | Epic                                               | Owner role                  | Priority |
| ------ | -------------------------------------------------- | --------------------------- | -------- |
| M1-E01 | [Numeric correctness and market identity](#m1-e01) | Core + matching             | P0       |
| M1-E02 | [Authoritative ledger and reservations](#m1-e02)   | Ledger                      | P0       |
| M1-E03 | [Durable matching and recovery](#m1-e03)           | Matching                    | P0       |
| M1-E04 | [Reliable trading orchestration](#m1-e04)          | Gateway + ledger + matching | P0       |

## M1-E01 — Numeric correctness and market identity

```yaml
id: M1-E01
parent: M1
type: epic
status: in_progress
owner_role: Core + matching
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Apply the domain contract consistently before orders can mutate balances or books.

**Code/document scope:** apps/scorpius/crates/core; apps/scorpius/crates/proto; apps/scorpius/crates/matching/src/grpc.rs.

**Completion:** Both child tasks accepted and their combined outcome verified.

### M1-E01-T01 — Implement validated numeric and market configuration

```yaml
id: M1-E01-T01
parent: M1-E01
type: task
status: in_review
depends_on: [M0-E03-T01]
assignee: unassigned
evidence: [docs/evidence/M1/M1-E01-T01.md]
blockers: [U-11 independent review of money and matching implementation]
```

**Deliverable:** Validated core types and server-owned market configuration.

**Acceptance:** Invalid amounts, scales, ticks, lots, notional and unsupported order types are rejected before mutation; quote calculations agree across services.

**Required evidence:** Boundary/property tests and shared worked-example fixtures.

**Subtasks (execute in order):**

- [x] `M1-E01-T01-S01` — Implement checked conversions and multiplication/division with explicit scale and rounding rules.
- [x] `M1-E01-T01-S02` — Load authoritative market settings and validate incoming fields against them; reject unknown or disabled markets.
- [x] `M1-E01-T01-S03` — Test zero/negative values, overflow, precision mismatch and reserve-versus-settlement agreement.

### M1-E01-T02 — Implement stable identities and isolated books

```yaml
id: M1-E01-T02
parent: M1-E01
type: task
status: in_review
depends_on: [M1-E01-T01]
assignee: unassigned
evidence: [docs/evidence/M1/M1-E01-T02.md]
blockers:
  - U-11 independent review of money and matching implementation
  - Restart survival of public IDs depends on M1-E03-T02. M1-E03-T01 records the log and does not rebuild the book
  - M1-E01-T01 is in_review, not accepted
```

**Deliverable:** Public ID mappings and per-market matching routing.

**Acceptance:** Orders in different markets cannot interact; public IDs remain usable through status, fills, retries and cancellation after restart.

**Required evidence:** Two-market isolation tests and ID lifecycle tests.

**Subtasks (execute in order):**

- [x] `M1-E01-T02-S01` — Replace unsafe identity shortcuts with the agreed stable IDs and application-account mapping.
- [x] `M1-E01-T02-S02` — Route commands and queries to a market-specific engine; enforce configured-market restrictions until isolation is implemented.
- [ ] `M1-E01-T02-S03` — Verify deterministic IDs across replay and prevent order/fill ID collisions across markets and process restarts. In-process replay and cross-market uniqueness are verified. The matching log exists (M1-E03-T01). Survival across a process restart remains blocked on M1-E03-T02, which does not rebuild the book yet.

## M1-E02 — Authoritative ledger and reservations

```yaml
id: M1-E02
parent: M1
type: epic
status: in_progress
owner_role: Ledger
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Make durable accounting the serving source of truth.

**Code/document scope:** apps/scorpius/crates/ledger; apps/scorpius/crates/ledger-service; apps/scorpius/infra/db/migrations.

**Completion:** Both child tasks accepted and their combined outcome verified.

### M1-E02-T01 — Wire transactional accounting into the serving ledger

```yaml
id: M1-E02-T01
parent: M1-E02
type: task
status: in_review
depends_on: [M1-E01-T01, M0-E03-T02]
assignee: unassigned
evidence: [docs/evidence/M1/M1-E02-T01.md]
blockers:
  - U-11 independent review of the durable ledger
  - M1-E01-T01 is in_review, not accepted
```

**Deliverable:** Durable ledger service and versioned database migrations.

**Acceptance:** Each money operation atomically persists balanced per-asset postings, deduplication and its outcome; restart reconstructs the same state.

**Required evidence:** Ledger invariant, concurrency, migration and replay tests.

**Subtasks (execute in order):**

- [x] `M1-E02-T01-S01` — Inspect current event-store/ledger implementation against the contract; define transaction boundaries and journal invariants.
- [x] `M1-E02-T01-S02` — Wire the durable implementation into the selected gRPC service with required constraints and safe migrations.
- [x] `M1-E02-T01-S03` — Test crashes around commit, duplicate requests and concurrent changes; prove failed operations leave no partial postings.

### M1-E02-T02 — Implement order-scoped reserves and settlement receipts

```yaml
id: M1-E02-T02
parent: M1-E02
type: task
status: in_review
depends_on: [M1-E02-T01, M1-E01-T02]
assignee: unassigned
evidence: [docs/evidence/M1/M1-E02-T02.md]
blockers:
  - U-11 independent review of the durable ledger
  - M1-E01-T02 is in_review, not accepted
  - M1-E02-T01 is in_review, not accepted
```

**Deliverable:** Reservation records and idempotent settlement/release operations.

**Acceptance:** Concurrent orders cannot overspend; each fill settles both asset legs once; releases never exceed the unconsumed order reserve.

**Required evidence:** Partial/full-fill, fee, reserve race and release tests.

**Subtasks (execute in order):**

- [x] `M1-E02-T02-S01` — Track each reservation by account, order and asset with available, consumed and released amounts.
- [x] `M1-E02-T02-S02` — Implement atomic settlement receipts keyed by stable fill ID and explicit fee postings, including conservative reserve sizing.
- [x] `M1-E02-T02-S03` — Test partial fills, price improvement, duplicate settlements, excess release attempts and failed settlement rollback.

## M1-E03 — Durable matching and recovery

```yaml
id: M1-E03
parent: M1
type: epic
status: in_progress
owner_role: Matching
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Preserve accepted order outcomes and priority through failures.

**Code/document scope:** apps/scorpius/crates/matching; apps/scorpius/crates/matching-service.

**Completion:** Both child tasks accepted and their combined outcome verified.

### M1-E03-T01 — Persist matching commands, outcomes and fill events

```yaml
id: M1-E03-T01
parent: M1-E03
type: task
status: in_review
depends_on: [M1-E01-T02, M0-E03-T02]
assignee: unassigned
evidence: [docs/evidence/M1/M1-E03-T01.md]
blockers: [U-11, M1-E01-T02]
```

**Deliverable:** Durable matching log/outbox and original-response lookup.

**Acceptance:** Accepted commands and fills are recoverable before acknowledgement; completed orders retain duplicate lookup; rejected/conflicting retries cannot rematch.

**Required evidence:** Admission crash tests, filled-order retry tests and persistence reports.

**Subtasks (execute in order):**

- [x] `M1-E03-T01-S01` — Implement ordered per-market command storage and versioned event/outcome records with stable request keys.
- [x] `M1-E03-T01-S02` — Persist outcomes and publication intent under the selected durable commit protocol; return original outcomes on retries.
- [x] `M1-E03-T01-S03` — Test failures before/after persistence and acknowledgement, including fully filled orders absent from the live book.

### M1-E03-T02 — Implement replay, snapshots and writer fencing

```yaml
id: M1-E03-T02
parent: M1-E03
type: task
status: not_started
depends_on: [M1-E03-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Matching recovery path and leadership/fencing mechanism.

**Acceptance:** Replay preserves price-time priority and book state; only the active fenced writer can accept commands for a market.

**Required evidence:** State comparison, corrupt/incompatible snapshot and competing-writer tests.

**Subtasks (execute in order):**

- [ ] `M1-E03-T02-S01` — Rebuild books, IDs, request outcomes and counters from durable history; validate snapshots against log checkpoints.
- [ ] `M1-E03-T02-S02` — Implement single-writer ownership and fencing, readiness during replay and safe writer handoff.
- [ ] `M1-E03-T02-S03` — Exercise restart, duplicate delivery, stale writer and incomplete snapshot cases; record recovery duration and failure domain.

## M1-E04 — Reliable trading orchestration

```yaml
id: M1-E04
parent: M1
type: epic
status: not_started
owner_role: Gateway + ledger + matching
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Connect reservations, execution and settlement without unsafe timeout compensation.

**Code/document scope:** apps/scorpius/crates/gateway-service; apps/scorpius/crates/proto; ledger and matching adapters.

**Completion:** Both child tasks accepted and their combined outcome verified.

### M1-E04-T01 — Build durable submission and settlement workflow

```yaml
id: M1-E04-T01
parent: M1-E04
type: task
status: not_started
depends_on: [M1-E02-T02, M1-E03-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Gateway workflow store and durable settlement delivery.

**Acceptance:** Authorized test requests create one durable workflow; timeouts remain unresolved until reconciled; fills reach the ledger exactly once financially.

**Required evidence:** HTTP-to-gRPC integration, concurrent idempotency and ambiguous-timeout tests.

**Subtasks (execute in order):**

- [ ] `M1-E04-T01-S01` — Implement atomic request claims scoped to account and payload, stable order responses and workflow status queries.
- [ ] `M1-E04-T01-S02` — Connect reserve and matching admission; resolve ambiguous matching results without releasing potentially committed reserves.
- [ ] `M1-E04-T01-S03` — Deliver fills with durable outbox/inbox semantics and bounded retries; protect trusted-test endpoints and emit trace/lag telemetry.

### M1-E04-T02 — Complete cancellation, recovery and reconciliation

```yaml
id: M1-E04-T02
parent: M1-E04
type: task
status: not_started
depends_on: [M1-E04-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Cancel workflow, recovery worker and reconciliation report.

**Acceptance:** Cancel/fill races resolve to one authoritative outcome; confirmed unused reserves are released; discrepancies trigger a tested containment path.

**Required evidence:** Full trading journey and crash matrix report linked to G-M1.

**Subtasks (execute in order):**

- [ ] `M1-E04-T02-S01` — Add ownership-checked cancellation through the gateway; coordinate matching confirmation and release of remaining reserves.
- [ ] `M1-E04-T02-S02` — Resume interrupted workflows and reconcile fills, settlement receipts and open reservations; quarantine unknown or inconsistent state.
- [ ] `M1-E04-T02-S03` — Execute planned crash/retry/cancel-race scenarios; verify money/book invariants and document how an operator contains failures.
