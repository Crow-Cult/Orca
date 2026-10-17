# Release acceptance matrix

Task: [M0-E01-T02](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e01-t02). Status: `accepted` (2026-10-17). Reviewer: Ali Ahmadi (approved, DR-0012).

Each scenario below is mapped to the phase gate it must pass, the [KPI scorecard](../MVP_PLAN.md#kpi-scorecard) row it measures, the tasks that produce its evidence, and the path where that evidence is recorded. Thresholds live only in the scorecard. "—" in the KPI column means the scenario is a gate condition without a scorecard KPI. Only the G-M0 scenarios (AC-M0-01 to AC-M0-05) have passed; every later scenario still needs its own evidence.

Scenario types:
- **H**: happy path.
- **F**: failure or adversarial case.
- **K**: KPI measurement.
- **P**: product measurement.

## G-M0 — Scope and baseline

| ID | Type | Scenario | KPI | Tasks | Evidence | State |
| --- | --- | --- | --- | --- | --- | --- |
| AC-M0-01 | H | Supported services build, test and start from the documented setup on an isolated database | — | M0-E02-T01, M0-E02-T02 | [baseline.md](../evidence/M0/baseline.md) | Passed 2026-10-17 ([G-M0 acceptance](../evidence/M0/acceptance.md)) |
| AC-M0-02 | F | Known baseline failures recorded without hiding them | — | M0-E02-T02 | [baseline.md](../evidence/M0/baseline.md#reproducible-defects-and-findings) | Passed 2026-10-17 ([G-M0 acceptance](../evidence/M0/acceptance.md)) |
| AC-M0-03 | H | Scope, decisions and contracts written and reviewed | — | M0-E01-T01, M0-E03-T01, M0-E03-T02 | [E01-T01](../evidence/M0/M0-E01-T01.md), [E03-T01](../evidence/M0/M0-E03-T01.md), [E03-T02](../evidence/M0/M0-E03-T02.md) | Passed 2026-10-17; approved by Ali Ahmadi (DR-0012) |
| AC-M0-04 | H | Named owners and weekly capacity recorded | — | M0-E01-T02 | [ownership.md](ownership.md) | Passed 2026-10-17 (DR-0006, DR-0012) |

## G-M1 — Durable trading core

| ID | Type | Scenario | KPI | Tasks | Evidence |
| --- | --- | --- | --- | --- | --- |
| AC-M1-01 | H | API flow: faucet credit, reserve, full fill, settle, both legs and fees posted, reservation consumed | Accounting integrity | M1-E02-T02, M1-E04-T01 | `docs/evidence/M1/M1-E04-T01.md` |
| AC-M1-02 | H | Partial fill, then cancel: exactly the unused reservation is released | Accounting integrity | M1-E02-T02, M1-E04-T02 | `docs/evidence/M1/M1-E04-T02.md` |
| AC-M1-03 | F | Invalid tick, lot, minimum notional, price band, overflow and unknown market are rejected before any reservation | — | M1-E01-T01 | `docs/evidence/M1/M1-E01-T01.md` |
| AC-M1-04 | F | Orders on two configured test markets never match each other; book queries honour market | — | M1-E01-T02 | `docs/evidence/M1/M1-E01-T02.md` |
| AC-M1-05 | F | Same idempotency key and payload returns the original response; different payload returns conflict, including after restart | Duplicate safety | M1-E04-T01 | `docs/evidence/M1/M1-E04-T01.md` |
| AC-M1-06 | F | Crash after reserve, before matching acknowledgement: recovery yields exactly one order or one release | Recovery correctness | M1-E04-T02, M1-E03-T02 | `docs/evidence/M1/M1-E04-T02.md` |
| AC-M1-07 | F | Crash after fill, before settlement: settlement completes exactly once on recovery | Duplicate safety, Accounting integrity | M1-E04-T01, M1-E02-T01 | `docs/evidence/M1/M1-E04-T01.md` |
| AC-M1-08 | F | Matching timeout with unknown outcome: funds stay reserved until the durable outcome is resolved | Accounting integrity | M1-E04-T01 | `docs/evidence/M1/M1-E04-T01.md` |
| AC-M1-09 | F | Cancel racing a fill: final state is consistent and reservations reconcile | Accounting integrity | M1-E04-T02 | `docs/evidence/M1/M1-E04-T02.md` |
| AC-M1-10 | F | Restart and replay preserve price-time priority, open orders and deduplication records; stale writer is fenced | Recovery correctness | M1-E03-T01, M1-E03-T02 | `docs/evidence/M1/M1-E03-T02.md` |
| AC-M1-11 | F | No completed order leaves a stranded reservation (reconciliation query returns zero rows) | Accounting integrity | M1-E04-T02 | `docs/evidence/M1/M1-E04-T02.md` |

## G-M2 — Connected trading product

| ID | Type | Scenario | KPI | Tasks | Evidence |
| --- | --- | --- | --- | --- | --- |
| AC-M2-01 | H | Two users sign in, claim test funds, trade and cancel through the UI; balances and history reconcile | Accounting integrity | M2-E04-T02 | `docs/evidence/M2/M2-E04-T02.md` |
| AC-M2-02 | F | User A cannot read, cancel or subscribe to user B's private data; forged, expired and missing tokens rejected | Account isolation | M2-E01-T01, M2-E01-T02 | `docs/evidence/M2/M2-E01-T02.md` |
| AC-M2-03 | F | Internal gRPC and faucet/admin operations are unreachable or denied for client credentials | Account isolation, Release safety | M2-E01-T02 | `docs/evidence/M2/M2-E01-T02.md` |
| AC-M2-04 | F | Price-capped IOC remainder never rests and its reservation is released | Accounting integrity | M2-E02-T01 | `docs/evidence/M2/M2-E02-T01.md` |
| AC-M2-05 | F | Fee and self-trade examples produce deterministic postings; prevented self-trades create no fill or fee (policy U-02) | Accounting integrity | M2-E02-T02 | `docs/evidence/M2/M2-E02-T02.md` |
| AC-M2-06 | F | Market-data sequence gap is detected and recovered from a snapshot without duplicate fills | Market-data freshness | M2-E03-T02 | `docs/evidence/M2/M2-E03-T02.md` |
| AC-M2-07 | F | UI shows pending, rejected, outcome-pending, stale and disconnected states and recovers on reconnect | — | M2-E04-T01, M2-E04-T02 | `docs/evidence/M2/M2-E04-T02.md` |
| AC-M2-08 | H | Order, fill and balance history APIs return account-scoped data with freshness checkpoints | — | M2-E03-T01 | `docs/evidence/M2/M2-E03-T01.md` |

## G-M3 — Release hardening

| ID | Type | Scenario | KPI | Tasks | Evidence |
| --- | --- | --- | --- | --- | --- |
| AC-M3-01 | K | Place and cancel latency at target load | Order/cancel latency | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-02 | K | Sustained order, cancel and WebSocket load | Throughput | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-03 | K | Fill-to-posting lag during load | Settlement lag | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-04 | K | Replay of 10,000 duplicate and concurrent commands with restarts | Duplicate safety | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-05 | K | At least 20 crash/restart scenarios across reserve, match, settle and cancel; recovery time | Recovery correctness | M3-E02-T01 | `docs/evidence/M3/M3-E02-T01.md` |
| AC-M3-06 | K | 24-hour soak with per-minute reconciliation | Accounting integrity | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-07 | K | Unexpected server errors and timeouts during load and soak | Unexpected API errors | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-08 | K | Committed-event-to-client latency and reconnect recovery at load | Market-data freshness | M3-E02-T02 | `docs/evidence/M3/M3-E02-T02.md` |
| AC-M3-09 | F | Backup restore drill and incident drill, including market halt when a settlement invariant fails | Recovery correctness | M3-E01-T02, M3-E02-T01 | `docs/evidence/M3/M3-E02-T01.md` |
| AC-M3-10 | F | Security review of dependencies, auth, secrets and abuse; no open critical/high findings; mandatory scenarios pass | Release safety, Account isolation | M3-E02-T01 | `docs/evidence/M3/M3-E02-T01.md` |
| AC-M3-11 | K | 24-hour liquidity simulation: two-sided quotes, spread and depth | Liquidity readiness | M3-E03-T01 | `docs/evidence/M3/M3-E03-T01.md` |
| AC-M3-12 | H | CI and reproducible staging release from a clean checkout | Release safety | M3-E01-T01 | `docs/evidence/M3/M3-E01-T01.md` |

## G-M4 — Private spot beta

| ID | Type | Scenario | KPI | Tasks | Evidence |
| --- | --- | --- | --- | --- | --- |
| AC-M4-01 | K | One-minute authenticated order/read/cancel probes over the 14-day window | API availability | M4-E02-T01 | `docs/evidence/M4/M4-E02-T01.md` |
| AC-M4-02 | K | Accounting integrity, settlement lag, freshness and unexpected errors hold during the beta | Accounting integrity, Settlement lag, Market-data freshness, Unexpected API errors | M4-E02-T01 | `docs/evidence/M4/M4-E02-T01.md` |
| AC-M4-03 | K | Liquidity sampled throughout the beta, with halts reported separately | Liquidity readiness | M4-E02-T01 | `docs/evidence/M4/M4-E02-T01.md` |
| AC-M4-04 | P | Invited users completing a first trade within 24 hours of first sign-in | Activation | M4-E01-T01, M4-E02-T02 | `docs/evidence/M4/M4-E02-T02.md` |
| AC-M4-05 | P | Median first sign-in to first fill | Time to first trade | M4-E01-T01, M4-E02-T02 | `docs/evidence/M4/M4-E02-T02.md` |
| AC-M4-06 | P | Trading again on days 7–13 among activated users with a full window | Week-one retention | M4-E02-T02 | `docs/evidence/M4/M4-E02-T02.md` |
| AC-M4-07 | H | Cohort onboarding, support and feedback loop operated | — | M4-E01-T02 | `docs/evidence/M4/M4-E01-T02.md` |

M5 and M6 scenarios are defined by their own specification tasks (M5-E01, M6-E01) and are not listed here.

## Coverage check

Every KPI in the scorecard appears at least once:
- Accounting integrity, Duplicate safety and Recovery correctness: G-M1 and G-M3.
- Order/cancel latency, Throughput and Settlement lag: G-M3; Settlement lag also in G-M4.
- Market-data freshness: G-M2, G-M3 and G-M4.
- API availability: G-M4.
- Unexpected API errors: G-M3 and G-M4.
- Account isolation: G-M2 and G-M3.
- Release safety: G-M2 and G-M3.
- Liquidity readiness: G-M3 and G-M4.
- Activation, Time to first trade and Week-one retention: G-M4.

## Added Solana funding and durability acceptance — 2026-10-17

These rows extend the existing gates. AC-M0-05 passed with G-M0; evidence for the others is not yet produced. Previous M0 baseline reports remain evidence of the earlier BTC/USDT implementation only.

| ID | Gate | Scenario | Tasks | Required evidence |
| --- | --- | --- | --- | --- |
| AC-M0-05 | G-M0 | Review revised SOL/USDC market, mock/Devnet separation and custody decision timing | M0-E01-T01, M0-E03-T01, M0-E03-T02 | Updated spec reviews and decision links. Passed 2026-10-17 (DR-0012; [G-M0 acceptance](../evidence/M0/acceptance.md)) |
| AC-M2-NEW01 | G-M2 | Verify native SOL and allowlisted USDC deposits; duplicate/wrong-network/wrong-mint events cannot mint ledger funds | M2-E05-T01 | Devnet transaction references and credit reconciliation |
| AC-M2-NEW02 | G-M2 | Deposit → trade → withdrawal; mock balances cannot enter the Devnet ledger or withdrawal path | M2-E05-T02 | Native SOL/USDC round trips and isolation tests |
| AC-M3-NEW01 | G-M3 | Process-crash recovery loses no acknowledged state; storage-loss restore meets documented RPO/RTO and reconciles external transfers before resuming | M3-E04-T01 | Target/actual RPO/RTO, checkpoint manifest and no duplicate payments |
| AC-M3-NEW02 | G-M3 | Funding outages, reset/history gaps and malicious requests produce explicit safe states | M3-E04-T02 | Adversarial/failure report and mainnet-hardening checklist |
| AC-M5-NEW01 | G-M5 | Storage-node loss preserves acknowledged orders and financial records; fresh mainnet state imports no test balances | M5-E03-T01, M5-E03-T02 | Failover/reconciliation evidence and release decision |
