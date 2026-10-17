# M6 — Perpetuals test-funds MVP

```yaml
id: M6
type: phase
status: not_started
entry_gate: G-M4
exit_gate: G-M6
updated: 2026-10-17
```

**Outcome:** A separately specified, risk-tested perpetuals product using test collateral.

**Exit gate `G-M6`:** All M6 tasks accepted; approved risk specification implemented; deterministic position/margin/funding/loss accounting and extreme-market tests pass. Real collateral additionally requires G-M5 and a separate perpetuals release decision.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M6-E01 | [Perpetual market and risk specification](#m6-e01) | Risk + exchange technical lead | P0 |
| M6-E02 | [Price inputs and collateral risk engine](#m6-e02) | Risk + market data + ledger | P0 |
| M6-E03 | [Funding, liquidation and solvency handling](#m6-e03) | Risk + ledger + matching | P0 |
| M6-E04 | [Perpetual experience and risk validation](#m6-e04) | Frontend + risk QA | P1 |

<a id="m6-e01"></a>
## M6-E01 — Perpetual market and risk specification

```yaml
id: M6-E01
parent: M6
type: epic
status: not_started
owner_role: Risk + exchange technical lead
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Define complete financial semantics before leveraging the spot foundation.

**Code/document scope:** docs/references/HYPERLIQUID_CORE_CONCEPTS.md; proposed risk/clearing service; core types.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m6-e01-t01"></a>
### M6-E01-T01 — Specify contracts, collateral and position accounting

```yaml
id: M6-E01-T01
parent: M6-E01
type: task
status: not_started
depends_on: [M4-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** docs/specs/perpetuals-risk.md and worked examples.

**Acceptance:** Contract units, collateral, supported margin modes, PnL, leverage/tiers, fees and transfer constraints are decided; no unresolved critical formula ambiguity remains.

**Required evidence:** Risk-owner reviewed specification and independent calculation examples.

**Subtasks (execute in order):**

- [ ] `M6-E01-T01-S01` — Define first perpetual market, contract size, test collateral, eligible modes and explicit excluded features.
- [ ] `M6-E01-T01-S02` — Specify position increase/reduction/reversal, realized/unrealized PnL, initial/maintenance margin and collateral transfer rules.
- [ ] `M6-E01-T01-S03` — Write signed long/short examples for rounding, partial closes, margin boundaries and fees; obtain risk-owner decisions before implementation.

<a id="m6-e01-t02"></a>
### M6-E01-T02 — Specify oracle failures, liquidation and loss allocation

```yaml
id: M6-E01-T02
parent: M6-E01
type: task
status: not_started
depends_on: [M6-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Price/risk failure policy and stress acceptance matrix.

**Acceptance:** Every stale-price, illiquid-book and insolvency scenario has deterministic behavior; loss/backstop/ADL policy and quantitative gates are approved.

**Required evidence:** Risk policy, scenario catalog and agreed acceptance thresholds.

**Subtasks (execute in order):**

- [ ] `M6-E01-T02-S01` — Define index/mark sources, timestamps, stale/outlier handling and trading restrictions when price inputs fail.
- [ ] `M6-E01-T02-S02` — Define liquidation, backstop capital and loss-allocation rules, including who may bear losses and under what boundaries.
- [ ] `M6-E01-T02-S03` — Set stress cases and acceptance thresholds for gaps, exhausted liquidity, funding and concurrent risk changes; re-estimate M6 after design.

<a id="m6-e02"></a>
## M6-E02 — Price inputs and collateral risk engine

```yaml
id: M6-E02
parent: M6
type: epic
status: not_started
owner_role: Risk + market data + ledger
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Provide authoritative prices and consistent pre-trade/ongoing risk state.

**Code/document scope:** Proposed oracle and clearing services; ledger; matching adapters.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m6-e02-t01"></a>
### M6-E02-T01 — Implement oracle/index and mark-price pipeline

```yaml
id: M6-E02-T01
parent: M6-E02
type: task
status: not_started
depends_on: [M6-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Versioned price pipeline and health controls.

**Acceptance:** Recorded inputs reproduce the same index/mark; stale/outlier/missing inputs trigger exactly the specified restrictions.

**Required evidence:** Recorded-source replay, outage and manipulation-resistance fixtures.

**Subtasks (execute in order):**

- [ ] `M6-E02-T01-S01` — Implement chosen source ingestion with timestamps, provenance, quality checks and source-specific policies.
- [ ] `M6-E02-T01-S02` — Compute index/mark using approved deterministic rounding and smoothing; persist enough inputs for audit/replay.
- [ ] `M6-E02-T01-S03` — Test source outages, stale timestamps, outliers and divergence; verify risk and UI consumers use the intended price type.

<a id="m6-e02-t02"></a>
### M6-E02-T02 — Implement positions, margin and collateral reservations

```yaml
id: M6-E02-T02
parent: M6-E02
type: task
status: not_started
depends_on: [M6-E02-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Durable clearing state and matching/ledger risk integration.

**Acceptance:** Concurrent orders cannot overcommit collateral; positions/PnL and margin match the reference cases through replay, reductions and reversals.

**Required evidence:** Concurrency, invariant and position lifecycle tests.

**Subtasks (execute in order):**

- [ ] `M6-E02-T02-S01` — Implement durable positions and realized/unrealized PnL with explicit collateral balances and reservations.
- [ ] `M6-E02-T02-S02` — Enforce opening/execution/withdrawal risk checks and supported margin modes consistently with matching and ledger commits.
- [ ] `M6-E02-T02-S03` — Test simultaneous orders, price changes, partial closes, reversals and restart; prove no unauthorized collateral reuse.

<a id="m6-e03"></a>
## M6-E03 — Funding, liquidation and solvency handling

```yaml
id: M6-E03
parent: M6
type: epic
status: not_started
owner_role: Risk + ledger + matching
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Settle periodic and forced-risk operations deterministically.

**Code/document scope:** Proposed risk/clearing workers; ledger journal; matching.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m6-e03-t01"></a>
### M6-E03-T01 — Implement funding accrual and settlement

```yaml
id: M6-E03-T01
parent: M6-E03
type: task
status: not_started
depends_on: [M6-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Funding scheduler, snapshots and ledger postings.

**Acceptance:** Each eligible interval settles once with approved price basis/direction/rounding; restart and late execution do not double-charge or omit obligations.

**Required evidence:** Interval-boundary, long/short, restart and accounting tests.

**Subtasks (execute in order):**

- [ ] `M6-E03-T01-S01` — Implement approved rate calculation and define stored interval boundaries, eligible positions and price inputs.
- [ ] `M6-E03-T01-S02` — Post balanced funding transfers with durable interval/account identity and publish history to users.
- [ ] `M6-E03-T01-S03` — Test positive/negative rates, zero exposure, missed intervals and retry; compare with independent reference calculations.

<a id="m6-e03-t02"></a>
### M6-E03-T02 — Implement liquidation and final loss handling

```yaml
id: M6-E03-T02
parent: M6-E03
type: task
status: not_started
depends_on: [M6-E03-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Liquidation workflow, backstop and selected terminal loss mechanism.

**Acceptance:** Margin breaches produce the approved actions; cancel/fill races and insufficient liquidity do not create unexplained debt or violate the loss policy.

**Required evidence:** Thin-book/gap/backstop-exhaustion scenarios and invariant report.

**Subtasks (execute in order):**

- [ ] `M6-E03-T02-S01` — Implement liquidation triggering, order execution and allowed partial-liquidation behavior with durable workflow state.
- [ ] `M6-E03-T02-S02` — Implement approved backstop and terminal loss-allocation/ADL behavior with explicit funding capacity and ranking rules where applicable.
- [ ] `M6-E03-T02-S03` — Test concurrent liquidations, user cancellations, price gaps, unavailable matching and exhausted backstop; reconcile all transfers and remaining positions.

<a id="m6-e04"></a>
## M6-E04 — Perpetual experience and risk validation

```yaml
id: M6-E04
parent: M6
type: epic
status: not_started
owner_role: Frontend + risk QA
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Expose understandable risk state and prove the test-funds perpetual product end to end.

**Code/document scope:** apps/frontend; account APIs; proposed perpetuals test harness.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m6-e04-t01"></a>
### M6-E04-T01 — Build perpetual trading and risk UI

```yaml
id: M6-E04-T01
parent: M6-E04
type: task
status: not_started
depends_on: [M6-E03-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Perpetual trading views and account/risk streams.

**Acceptance:** User sees positions, margin, mark/index, PnL, funding and liquidation estimates; supported actions obey risk limits and stale-state handling.

**Required evidence:** Browser walkthrough and risk-API comparison tests.

**Subtasks (execute in order):**

- [ ] `M6-E04-T01-S01` — Add typed position, margin, funding and risk-state endpoints/streams with the existing account authorization model.
- [ ] `M6-E04-T01-S02` — Build position controls and risk displays; label estimates and distinguish execution, oracle and mark prices.
- [ ] `M6-E04-T01-S03` — Test rejected leverage/margin actions, price-feed outage, liquidation status and reconnect; verify displayed accounting against authoritative state.

<a id="m6-e04-t02"></a>
### M6-E04-T02 — Run stress validation and accept test-funds perpetuals

```yaml
id: M6-E04-T02
parent: M6-E04
type: task
status: not_started
depends_on: [M6-E04-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** docs/evidence/M6/acceptance.md.

**Acceptance:** Approved M6 stress gates pass; all accounting invariants and affected spot regressions pass; owners record test-funds acceptance and real-collateral exclusions.

**Required evidence:** Stress/replay reports, UI evidence and risk-owner decision.

**Subtasks (execute in order):**

- [ ] `M6-E04-T02-S01` — Execute approved extreme-market cases, deterministic replay, failover and long-duration funding/liquidation workloads.
- [ ] `M6-E04-T02-S02` — Rerun affected spot correctness/security/capacity gates; compare realized losses and collateral movements with the approved loss policy.
- [ ] `M6-E04-T02-S03` — Collect independent risk review and record acceptance/remediation; require G-M5 plus a separate decision before any real-collateral perpetual launch.
