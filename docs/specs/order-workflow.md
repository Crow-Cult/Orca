# Durable order workflow

Task: [M0-E03-T02](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e03-t02). Status: `accepted` (2026-10-17) as a planning contract. Reviewer: Ali Ahmadi (approved, DR-0012). It builds on the [markets, money and identity contract](markets-money-identity.md) and the [ownership plan](../planning/ownership.md), both also accepted. Implementation of this workflow still needs its own evidence and independent review (U-11).

This specification defines who owns each order state, what must be durable before anything is acknowledged, and how every step is retried and recovered. Security, identity and observability boundaries are in [security boundaries](security-boundaries.md). Implementation belongs to M1-E02 (ledger), M1-E03 (matching durability) and M1-E04 (orchestration).

## 1. Principles

1. **One writer per state.** The order workflow owns order lifecycle records. The ledger owns money. Each market's matching writer owns that market's sequence.
2. **Durable before acknowledged.** No response, event or downstream command claims a state that has not been committed in its owner's store.
3. **Unknown is not rejected.** A timeout or transport error leaves the order in a pending state. Only a durable record from the owner — a ledger rejection, or a sequenced rejection in the market log — makes it a confirmed rejection. Funds are never released on an unknown outcome.
4. **At-least-once delivery, exactly-once effects.** Every cross-service message can be redelivered. Every receiver deduplicates on a stable key in the same transaction as the effect.
5. **Reconcile continuously.** Fills, settlements and reservations are compared on a schedule. An invariant failure halts the affected market instead of retrying forever.

Today none of these hold in the serving path: services are in-memory, the gateway releases on a matching transport error, settlement is never called, and idempotency is process memory ([current state](../CURRENT_STATE.md), [baseline](../evidence/M0/baseline.md)).

## 2. Components and authoritative stores

| Component | Authoritative store (proposed) | Owns |
| --- | --- | --- |
| Order workflow (in `gateway-service`) | Postgres schema `workflow`: `orders`, `order_requests` (account, client key, payload hash, response), `outbox`, `inbox` | Order ID allocation, lifecycle status, command delivery, client responses |
| Ledger (`ledger-service`) | Postgres schema `ledger`: journal (`events`, stream `ledger`), reservations by `order_id`, settlement receipts by `trade_id`, `inbox`, `outbox` | Balances, reservations, fees, faucet grants |
| Matching writer, one per market (`matching-service`) | Postgres schema `matching`: stream `matching:<market_id>` holding commands and outcomes, snapshots, writer lease | Book state, price-time priority, fills, cancellations, `trade_seq` |
| Projections / market data | Read models with `last_processed_sequence` checkpoints | Derived views only; never authorize spending |

Services may share one Postgres server. Each service writes only its own schema.

## 3. Order states

```mermaid
stateDiagram-v2
  [*] --> admitted: request valid and recorded
  admitted --> rejected: ledger confirms insufficient balance
  admitted --> reserved: ledger reservation committed
  reserved --> submitted: outbox command recorded
  submitted --> open: market log accepts and rests
  submitted --> partially_filled: market log accepts with fills
  submitted --> filled: market log fills fully
  submitted --> rejected: market log sequences a rejection
  submitted --> cancelled: IOC remainder cancelled in market log
  open --> partially_filled: fill sequenced
  partially_filled --> filled: fill sequenced
  open --> cancel_requested: owner cancels
  partially_filled --> cancel_requested: owner cancels
  cancel_requested --> cancelled: market log sequences cancel
  cancel_requested --> filled: fill sequenced before cancel
  filled --> completed: all fills settled and remainder released
  cancelled --> completed: all fills settled and remainder released
  rejected --> completed: reservation, if any, released
  completed --> [*]
```

Client-visible statuses:
- **Open:** `open`, `partially_filled`.
- **Final:** `filled`, `cancelled`, `rejected`.
- **Pending:** `outcome_pending`, shown while the order is `submitted` and the matching outcome is not yet known; `cancel_pending`, shown while it is `cancel_requested`.
- **Per fill:** `settlement_pending`, then `settled`.

`admitted` and `reserved` are internal states. A client that retries during them receives `outcome_pending` with the allocated `order_id`. `completed` is internal; clients see the final status, with all fills `settled`.

## 4. Transition table

Dedup keys are unique constraints in the owner's store. Retries reuse the same key and return the original result.

| # | Transition | Owner | Durable acknowledgement rule | Dedup key | Retry rule | Recovery action |
| --- | --- | --- | --- | --- | --- | --- |
| W1 | (none) → `admitted` | Workflow | One transaction inserts the `orders` row (allocates `order_id`) and the `order_requests` row (account, `client_order_id`, SHA-256 of the canonical payload). Nothing is returned before commit | (`account_id`, `client_order_id`) | Same key and hash → return stored state. Different hash → 409 `idempotency_conflict` | Admitted orders with no reservation outcome are resumed by the workflow recovery loop |
| W2 | `admitted` → `reserved` | Ledger | Reservation posting and reservation row for `order_id` committed atomically, then acknowledged | `reserve:<order_id>` | Workflow retries with backoff until ledger answers; duplicates return the original reservation | Workflow queries the ledger reservation by `order_id` before retrying |
| W3 | `admitted` → `rejected` (insufficient balance, account restricted) | Ledger decides; workflow records | Ledger records the rejection under the same dedup key; workflow commits the final status, then responds 422/403 | `reserve:<order_id>` | Duplicates return the same rejection | None needed; final |
| W4 | `reserved` → `submitted` | Workflow | One transaction sets status and writes an outbox `PlaceOrder` command (order, account, market, ticks, lots, TIF, `config_version`) | Outbox `command_id = place:<order_id>` | Outbox relay redelivers until matching acknowledges | Relay resumes undelivered outbox rows on restart |
| W5 | `submitted` → `open` / `partially_filled` / `filled` / `cancelled` (IOC remainder) | Matching writer | Writer appends the command and its full outcome (fills with `trade_seq`, resting or cancelled remainder) to `matching:<market_id>` with the next sequence, under its fencing epoch, before acknowledging | `order_id` in the market log | A redelivered `PlaceOrder` for a logged `order_id` returns the logged outcome unchanged | Workflow inbox applies outcomes in market sequence order; gaps are fetched from the log |
| W6 | `submitted` → `rejected` (market halted, unknown market, config mismatch) | Matching writer | Rejection is a sequenced log entry for `order_id` | `order_id` | As W5 | Workflow releases the reservation (W11) after recording `rejected` |
| W7 | `submitted` with no answer (timeout, transport error) | Workflow | Nothing changes. Client receives 202 `outcome_pending` with `order_id` | `order_id` (the same command is redelivered) | Redeliver the same command; matching dedups. Never release funds | Reconciler queries the market log by `order_id`. If no entry exists after a bounded age, the workflow sends `AbandonOrder(order_id)`. The writer sequences either the original outcome (if it arrives first) or an abandonment rejection — so a late original cannot also execute |
| W8 | `open` → `partially_filled` → `filled` | Matching writer | Each fill is a sequenced log entry with `trade_id` | `trade_id` | No external retry: fills are produced inside the writer. The matching outbox redelivers each fill event until the consumer acknowledges it | Replay restores the book and fills deterministically |
| W9 | Fill `settlement_pending` → `settled` | Ledger | One transaction: debit buyer's reservation (notional + fee), credit buyer base, debit seller's reservation (base), credit seller quote minus fee, credit fee account, write settlement receipt | `trade_id` | Settlement messages come from the matching outbox; ledger inbox dedups on `trade_id` | Reconciler compares fills in the market log with settlement receipts. If a reservation is insufficient, the posting is refused, the market is halted and an incident is raised (no retry loop) |
| W10 | `open` / `partially_filled` → `cancel_requested` | Workflow | Authorized cancel recorded on the order row and outbox `CancelOrder` written in one transaction, then 202/200 | `cancel:<order_id>` | Repeated cancels return the current state | Relay resumes delivery |
| W11 | `cancel_requested` → `cancelled`, or `cancel_requested` → `filled` | Matching writer | Cancel is sequenced in the market log. Fills sequenced earlier stay valid. A cancel that arrives after full fill is logged as `order_not_open` | `cancel:<order_id>` | As W5 | As W5 |
| W12 | Final → `completed` | Workflow + ledger | After every fill of the order is `settled`, workflow requests release of the remaining reservation; ledger commits the release and the reservation reaches zero | `release:<order_id>` | Idempotent; repeated release is a no-op returning the original amount | Reconciler lists final orders whose reservations are non-zero and re-drives W12 |

Price-capped IOC orders follow W5 with the remainder cancelled in the same log entry; they never reach `open`.

## 5. Unknown outcome versus confirmed rejection

| Signal | Classification | Funds |
| --- | --- | --- |
| Validation failure before W1 | Rejected; no order created | None reserved |
| Ledger durable rejection (W3) | Confirmed rejection | None reserved |
| Sequenced rejection or abandonment in the market log (W6, W7) | Confirmed rejection | Released by W12 |
| gRPC timeout, connection reset, process crash, 5xx from an internal service | **Unknown** | Stay reserved |
| Matching acknowledgement lost but entry exists in the log | Accepted (found by query) | Stay reserved for the open quantity |

## 6. Failure matrix

| ID | Failure point | Durable state left | Client sees | Recovery | Acceptance scenario |
| --- | --- | --- | --- | --- | --- |
| F1 | Crash before W1 commit | Nothing | Error or timeout | Retry with the same key creates the order once | AC-M1-05 |
| F2 | Crash after W1, before W2 | `admitted` | Timeout or 202 on retry | Recovery loop runs W2 | AC-M1-06 |
| F3 | Ledger unavailable during W2 | `admitted` | 202 `outcome_pending` or 503 if nothing admitted | Backoff retry; no reservation, no matching | AC-M1-06 |
| F4 | Crash after W2, before W4 | `reserved` | 202 on retry | Recovery writes W4 | AC-M1-06 |
| F5 | Matching timeout after W4 | `submitted` | 202 `outcome_pending` | W7; never release | AC-M1-08 |
| F6 | Matching crash after log append, before ack | Entry in market log | 202 | Replay restores state; redelivery returns logged outcome | AC-M1-10 |
| F7 | Matching crash before log append | `submitted`, no log entry | 202 | Redelivery executes once | AC-M1-06 |
| F8 | Settlement message lost after fill | Fill in log; outbox undelivered | Fill shown `settlement_pending` | Relay redelivers; ledger dedups on `trade_id` | AC-M1-07 |
| F9 | Duplicate or concurrent settlement delivery | Receipt exists | No change | Inbox no-op | AC-M3-04 |
| F10 | Events arrive out of order | Inbox has gap | Projection marked stale | Apply strictly by stream sequence; fetch the gap | AC-M1-07, AC-M2-06 |
| F11 | Reservation insufficient at settlement | Fill logged, posting refused | `settlement_pending`, market halted | Halt and incident; manual resolution with audit | AC-M3-09 |
| F12 | Cancel races fill | Both commands in log order | Final state per log | Log order decides; release only the remainder | AC-M1-09 |
| F13 | Client retries with a changed payload | Original request | 409 | None | AC-M1-05 |
| F14 | Two matching writers for one market | Two processes, one lease | Unaffected | Stale writer's append fails the epoch check; it stops serving | AC-M1-10 |
| F15 | Projection crash or lag | Checkpoint | Stale indicator | Resume from checkpoint or rebuild | AC-M2-08 |
| F16 | Postgres unavailable | Last committed state | 503 `unavailable`; no new acks | Services refuse writes; readiness fails | AC-M3-05 |
| F17 | Gateway crash mid-request | Whatever W-step committed | Timeout; retry gives stored state | Recovery loop resumes | AC-M1-06 |
| F18 | Faucet claim retried or raced | Grant row | Same grant result | Dedup on (`account_id`, `grant_id`) | AC-M1-01, AC-M2-03 |

## 7. Events and delivery

### 7.1 Envelope

All persisted events use the existing `EventMetadata` fields ([ledger_event.rs](../../apps/scorpius/crates/core/src/ledger_event.rs), `events` table in [schema.sql](../../apps/scorpius/infra/db/migrations/schema.sql)), plus one addition:

| Field | Rule |
| --- | --- |
| `event_id` | UUID, globally unique (`UNIQUE (event_id)` exists) |
| `stream_id` | `ledger` or `matching:<market_id>` using the numeric ID (`matching:1`, not `matching:BTC/USDT` as the schema comment suggests) |
| `sequence` | Gapless, monotonic per stream, assigned in the same transaction by the stream's single writer (`UNIQUE (stream_id, sequence)` exists) |
| `event_type`, `schema_version` | Type discriminator and integer version |
| `timestamp_ns` | Writer clock; informational only, never used for ordering |
| `causation_id` | Command or event that caused it (for example, the `place:<order_id>` command ID) |
| `correlation_id` | The originating trace ID ([security boundaries](security-boundaries.md#7-observability-and-audit)) |
| `source` | Service name and instance |
| `writer_epoch` (**new**) | Fencing epoch of the writer that appended the event |

Business keys (`account_id`, `order_id`, `trade_id`, `market_id`, `asset_id`) are payload fields typed as in the identity contract.

### 7.2 Ordering keys

- **`matching:<market_id>`** gives a total order of all commands and outcomes for that market. Price-time priority, fill order and cancel/fill races are decided by this order alone.
- **`ledger`** remains a single stream for the MVP, because a settlement touches two accounts and a fee account. Partitioning is a later design.
- Consumers rely only on order within a stream and join across streams by ID. No cross-stream ordering is assumed.

### 7.3 Schema versions

- Additive changes increase `schema_version`. Consumers must read every version still present in the retained log, upcasting when they read.
- Stored events are never rewritten.
- Removing a field or changing a type requires a new `event_type`.

### 7.4 Outbox and inbox

- **Outbox:** a service writes outgoing commands and events to its `outbox` in the same transaction as the state change. A relay delivers at least once and marks rows delivered after the receiver acknowledges.
- **Inbox:** a receiver records (`source_stream`, `sequence`) or the dedup key in the same transaction as applying the effect. A duplicate is skipped and returns the stored result. A gap stops processing for that stream until the missing entries are fetched.
- The existing `idempotency_keys (idempotency_key, category)` table can serve the ledger's dedup keys. The gateway's in-memory `DashMap` store is replaced by `order_requests`.

### 7.5 Replay

- Matching rebuilds each book from its latest snapshot (which records the sequence and a state hash), then replays the market stream. Matching decisions use no wall clock, randomness or iteration order of hashed collections, so replay produces identical outcomes and `trade_seq`.
- The ledger rebuilds balances and reservations from the journal. Read models resume from `last_processed_sequence`.
- Replay never re-sends side effects: delivered outbox rows stay delivered, and receivers deduplicate in any case.

### 7.6 Single-writer fencing

- Each stream has a lease row (`stream_id`, `epoch`, `holder`, `expires_at`). A writer takes over by incrementing `epoch` in a transaction.
- Every append checks, inside the appending transaction and under a row lock, that its epoch is still current. Otherwise the append fails.
- A writer that loses or cannot renew its lease stops accepting commands and reports not ready.
- Stale writers therefore cannot append, even if they keep running. Running several unfenced matching processes for one market is prohibited.

## 8. Acknowledgement durability

Confirmed policy DR-0011 resolves U-07. Acknowledged orders must survive application and database process crashes with intact durable storage. The proposed implementation commits to the Postgres primary with `synchronous_commit = on`, with WAL/fsync and storage durability settings verified by tests. Configuration alone is not acceptance evidence.

Storage-node/zone loss in the test-funds beta may require backup restoration and lose activity after the recoverable checkpoint. Record the recovery point objective (RPO: acceptable lost interval) and recovery time objective (RTO: acceptable recovery duration), backup retention and actual measured results. Concrete storage-loss targets remain U-13; the existing five-minute process-recovery KPI is not automatically a storage-loss RTO.

Restore matching, ledger, workflows and deduplication to a consistent recovery boundary. Reconcile Devnet transfers from the last safe external cursor before resuming funding or trading; chain history cannot recover lost off-chain orders. If external history is incomplete, quarantine affected state rather than inventing balances. See [Solana funding](solana-funding.md).

Before real money, define and verify protection against storage-node loss for acknowledged orders and financial records, including failover and duplicate-transfer prevention. A backup-only design with recent acknowledged-state loss does not pass that mainnet gate. Document zone-loss scope separately. Test-network completion never implies mainnet approval.

## 9. Review checklist

Planning items were reviewed by Ali Ahmadi, holding each role (DR-0006), under the M0 planning exception (DR-0013). Implementation review is separate (U-11).

- [x] Ledger owner: W2, W3, W9 and W12 postings and dedup keys (DR-0012).
- [x] Matching owner: W5–W8, W11, abandonment rule, deterministic replay and fencing (DR-0012).
- [x] API lead: client-visible statuses and the `outcome_pending` contract (DR-0012).
- [x] Ali confirmed durability failure-domain policy (DR-0011/U-07).
- [ ] Infrastructure: implementation, backup RPO/RTO targets (U-13), recovery evidence and outbox relay operation.
