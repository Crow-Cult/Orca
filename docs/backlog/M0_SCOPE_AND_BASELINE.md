# M0 — Scope and baseline

```yaml
id: M0
type: phase
status: accepted
entry_gate: NONE
exit_gate: G-M0
evidence: [docs/evidence/M0/acceptance.md]
updated: 2026-10-17
```

**Outcome:** An agreed executable spot-MVP specification and reproducible engineering baseline.

**Exit gate `G-M0`:** Named owners and capacity recorded; scope and decisions agreed; supported services start from documented setup; baseline failures and acceptance scenarios recorded. No production readiness is implied.

**Gate status (2026-10-17):** Passed. Ali Ahmadi approved all six tasks (DR-0012) under the M0 planning review exception (DR-0013); the evaluation is in [G-M0 acceptance](../evidence/M0/acceptance.md). This is planning and baseline acceptance only, not implementation or test evidence for later phases. Open decisions are listed there with their due points; none is due at G-M0.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M0-E01 | [Product scope and decision baseline](#m0-e01) | Product + technical lead | P0 |
| M0-E02 | [Runnable repository baseline](#m0-e02) | Infrastructure + backend | P0 |
| M0-E03 | [Domain contracts and failure design](#m0-e03) | Exchange technical lead | P0 |

<a id="m0-e01"></a>
## M0-E01 — Product scope and decision baseline

```yaml
id: M0-E01
parent: M0
type: epic
status: accepted
owner_role: Product + technical lead
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Remove ambiguity about the first release and record decisions that affect implementation.

**Code/document scope:** docs/MVP_PLAN.md; docs/ARCHITECTURE.md; docs/references/HYPERLIQUID_CORE_CONCEPTS.md.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m0-e01-t01"></a>
### M0-E01-T01 — Define the spot beta contract

```yaml
id: M0-E01-T01
parent: M0-E01
type: task
status: accepted
depends_on: []
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E01-T01.md, docs/specs/spot-mvp.md, docs/decisions/README.md]
blockers: []
```

**Deliverable:** docs/specs/spot-mvp.md and decision register.

**Acceptance:** Specification identifies initial market, test-funds policy, audience, supported order semantics, excluded features and unresolved decisions with owners.

**Required evidence:** Reviewed specification and decision links.

**Subtasks (execute in order):**

- [x] `M0-E01-T01-S01` — Inventory existing assumptions; mark each as confirmed, proposed or unresolved, including simulated funds and custody.
- [x] `M0-E01-T01-S02` — Define the first user journey, market choice, launch boundaries and required failure/error states; obtain the product decisions needed to settle scope.
- [x] `M0-E01-T01-S03` — Record decision owners and due milestones; update the roadmap only for explicitly agreed scope changes.

<a id="m0-e01-t02"></a>
### M0-E01-T02 — Assign delivery and acceptance ownership

```yaml
id: M0-E01-T02
parent: M0-E01
type: task
status: accepted
depends_on: [M0-E01-T01]
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E01-T02.md, docs/planning/ownership.md, docs/planning/acceptance-matrix.md]
blockers: []
```

**Deliverable:** docs/planning/ownership.md and release acceptance matrix.

**Acceptance:** Every phase has an accountable role/person or explicit unassigned blocker; test scenarios trace to roadmap gates and KPI names.

**Required evidence:** Ownership table, capacity estimate and scenario matrix.

**Subtasks (execute in order):**

- [x] `M0-E01-T02-S01` — Record available staffing and weekly capacity; preserve conditional estimates instead of promising the current schedule.
- [x] `M0-E01-T02-S02` — Assign acceptance and review responsibility for money, matching, API, frontend, security, operations and product metrics.
- [x] `M0-E01-T02-S03` — Map happy paths, failures and KPI measurements to phase exits; define where evidence and unresolved blockers are recorded.

<a id="m0-e02"></a>
## M0-E02 — Runnable repository baseline

```yaml
id: M0-E02
parent: M0
type: epic
status: accepted
owner_role: Infrastructure + backend
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Make the current implementation reproducible without treating existing code as accepted functionality.

**Code/document scope:** package.json; docker-compose.yml; apps/scorpius/Cargo.toml; apps/frontend; apps/backend.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m0-e02-t01"></a>
### M0-E02-T01 — Select supported service entry points

```yaml
id: M0-E02-T01
parent: M0-E02
type: task
status: accepted
depends_on: []
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E02-T01.md, docs/services/runtime-map.md]
blockers: []
```

**Deliverable:** docs/services/runtime-map.md.

**Acceptance:** Each supported process has a source entry point, port/config contract and purpose; duplicate/placeholder binaries are identified without silently deleting them.

**Required evidence:** Source map and startup dependency diagram.

**Subtasks (execute in order):**

- [x] `M0-E02-T01-S01` — Inspect Rust binaries, frontend/backend scripts and existing test scripts; identify the serving path and unsupported alternatives.
- [x] `M0-E02-T01-S02` — Document service dependencies, authoritative storage and health/readiness expectations; keep secrets out of the document.
- [x] `M0-E02-T01-S03` — Reconcile README startup claims with actual entry points; record consolidation work and existing untracked/local changes.

<a id="m0-e02-t02"></a>
### M0-E02-T02 — Establish repeatable startup and test baseline

```yaml
id: M0-E02-T02
parent: M0-E02
type: task
status: accepted
depends_on: [M0-E02-T01]
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E02-T02.md, docs/evidence/M0/baseline.md]
blockers: []
```

**Deliverable:** Local setup configuration and docs/evidence/M0/baseline.md.

**Acceptance:** A fresh isolated development environment can start supported dependencies; build/test results list passes, failures, skips and environment constraints accurately.

**Required evidence:** Exact commands, tool versions, revision, logs and safe fixture setup.

**Subtasks (execute in order):**

- [x] `M0-E02-T02-S01` — Add or repair environment examples and startup configuration for the selected services and an isolated test database.
- [x] `M0-E02-T02-S02` — Run appropriate Rust/backend/frontend baseline checks; record reproducible failures rather than changing unrelated code to hide them.
- [x] `M0-E02-T02-S03` — Document startup, health checks, reset and cleanup with test-only safeguards; verify no existing user database is overwritten.

<a id="m0-e03"></a>
## M0-E03 — Domain contracts and failure design

```yaml
id: M0-E03
parent: M0
type: epic
status: accepted
owner_role: Exchange technical lead
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Specify money, identity, consistency and event boundaries before service integration.

**Code/document scope:** apps/scorpius/crates/core; apps/scorpius/crates/proto; docs/ARCHITECTURE.md.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m0-e03-t01"></a>
### M0-E03-T01 — Specify markets, money and public identities

```yaml
id: M0-E03-T01
parent: M0-E03
type: task
status: accepted
depends_on: [M0-E01-T01, M0-E02-T01]
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E03-T01.md, docs/specs/markets-money-identity.md]
blockers: []
```

**Deliverable:** docs/specs/markets-money-identity.md.

**Acceptance:** Contract defines units, rounding, precision bounds, stable market/account/order/fill IDs and identity mapping; worked examples have unambiguous outputs.

**Required evidence:** Contract examples and reviewed identity mapping.

**Subtasks (execute in order):**

- [x] `M0-E03-T01-S01` — Define price/quantity/asset units, tick/lot/minimum notional, checked arithmetic, overflow handling and fee reserve rules.
- [x] `M0-E03-T01-S02` — Define stable public IDs and mappings from application users; prohibit implicit hash-only or display-symbol identity.
- [x] `M0-E03-T01-S03` — Specify order request/response and cancellation examples for valid, invalid, duplicate and cross-account cases.

<a id="m0-e03-t02"></a>
### M0-E03-T02 — Specify durable workflow and security boundaries

```yaml
id: M0-E03-T02
parent: M0-E03
type: task
status: accepted
depends_on: [M0-E03-T01, M0-E01-T02]
assignee: cursor-agent (AI executor, 2026-10-17)
evidence: [docs/evidence/M0/M0-E03-T02.md, docs/specs/order-workflow.md, docs/specs/security-boundaries.md]
blockers: []
```

**Deliverable:** docs/specs/order-workflow.md and docs/specs/security-boundaries.md.

**Acceptance:** Every order state transition has an owner, durable acknowledgement rule, retry rule and recovery action; authentication, observability and threat boundaries are included.

**Required evidence:** State transition table, failure matrix and contract review.

**Subtasks (execute in order):**

- [x] `M0-E03-T02-S01` — Model reserve, admission, execution, settlement, cancellation and rejection; distinguish unknown outcome from confirmed rejection.
- [x] `M0-E03-T02-S02` — Define event envelopes, ordering keys, schema versions, outbox/inbox deduplication, replay rules and single-writer fencing.
- [x] `M0-E03-T02-S03` — Define account authorization, private/internal APIs, faucet isolation, trace/metric IDs and audit fields; map each failure boundary to an acceptance scenario.

Scope review completed: DR-0009/0010/0011 superseded the initial market and faucet-only scope; the revision was reviewed and approved as AC-M0-05 (DR-0012). Earlier BTC/USDT evidence is retained as history of the current code.
