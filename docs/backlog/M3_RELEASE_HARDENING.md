# M3 — Release hardening

```yaml
id: M3
type: phase
status: not_started
entry_gate: G-M2
exit_gate: G-M3
updated: 2026-10-17
```

**Outcome:** An observable, recoverable and measured staging release ready for a private beta.

**Exit gate `G-M3`:** All M3 tasks accepted; technical KPI tests and 24-hour soak pass on documented infrastructure; restore/incident drills pass; no unresolved critical/high security findings. Solana funding assurance and storage-loss recovery pass M3-E04. Beta-window KPIs are measured in M4, not pre-claimed here.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M3-E01 | [Delivery pipeline and operational controls](#m3-e01) | Infrastructure + operations | P1 |
| M3-E02 | [Resilience, capacity and security evidence](#m3-e02) | QA + security + infrastructure | P0 |
| M3-E03 | [Liquidity simulation and beta readiness](#m3-e03) | Liquidity + product + operations | P1 |
| M3-E04 | [Funding assurance and storage-loss recovery](#m3-e04) | Infrastructure + funding + QA | P0 |

<a id="m3-e01"></a>
## M3-E01 — Delivery pipeline and operational controls

```yaml
id: M3-E01
parent: M3
type: epic
status: not_started
owner_role: Infrastructure + operations
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Make releases repeatable and failures visible and containable.

**Code/document scope:** docker-compose.yml; service configuration; proposed CI configuration; docs/runbooks.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m3-e01-t01"></a>
### M3-E01-T01 — Build CI and reproducible staging releases

```yaml
id: M3-E01-T01
parent: M3-E01
type: task
status: not_started
depends_on: [M0-E02-T02, M2-E04-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** CI pipeline, staged deployment definition and release procedure.

**Acceptance:** Required builds/contracts/trading tests gate releases; staged services have verified configuration, migrations and readiness.

**Required evidence:** CI run, staging smoke report and release/rollback rehearsal.

**Subtasks (execute in order):**

- [ ] `M3-E01-T01-S01` — Add repeatable checks for Rust/backend/frontend, schema and generated contract compatibility.
- [ ] `M3-E01-T01-S02` — Package selected services and configure secret injection, health/readiness and service-owned storage access.
- [ ] `M3-E01-T01-S03` — Exercise deployment, migration compatibility and rollback/roll-forward paths in staging; document limitations for irreversible migrations.

<a id="m3-e01-t02"></a>
### M3-E01-T02 — Add monitoring, market halt and incident controls

```yaml
id: M3-E01-T02
parent: M3-E01
type: task
status: not_started
depends_on: [M3-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Dashboards, alerts, protected operational actions and runbooks.

**Acceptance:** Operators can detect settlement/reconciliation failures, halt new risk safely, preserve defined cancellation behavior and audit all actions.

**Required evidence:** Alert injection and halt/resume incident drill report.

**Subtasks (execute in order):**

- [ ] `M3-E01-T02-S01` — Instrument latency, errors, workflow age, settlement lag, projection lag, writer ownership and accounting discrepancies.
- [ ] `M3-E01-T02-S02` — Implement audited market/account restrictions and safe halt/resume checks with explicit order/settlement behavior.
- [ ] `M3-E01-T02-S03` — Trigger representative failures; verify alerts reach the assigned responder and the documented containment steps work.

<a id="m3-e02"></a>
## M3-E02 — Resilience, capacity and security evidence

```yaml
id: M3-E02
parent: M3
type: epic
status: not_started
owner_role: QA + security + infrastructure
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Prove correctness under failures and satisfy the roadmap technical thresholds.

**Code/document scope:** Scorpius test suites; staging infrastructure; docs/evidence/M3.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m3-e02-t01"></a>
### M3-E02-T01 — Validate recovery and security boundaries

```yaml
id: M3-E02-T01
parent: M3-E02
type: task
status: not_started
depends_on: [M3-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Recovery report, security findings register and restore runbook.

**Acceptance:** Zero accepted-state loss within tested failure scope; recovery ≤5 minutes; account isolation passes; no unresolved critical/high findings.

**Required evidence:** At least 20 failure scenarios, backup restore comparison and security review results.

**Subtasks (execute in order):**

- [ ] `M3-E02-T01-S01` — Exercise crashes at reserve/match/settle/cancel boundaries, dependency loss, duplicate events and stale writers; verify durable state.
- [ ] `M3-E02-T01-S02` — Restore an isolated backup and replay to the documented recovery point; distinguish process-loss guarantees from storage-loss guarantees.
- [ ] `M3-E02-T01-S03` — Review authentication, dependencies, secrets, input abuse and privileges; fix findings and rerun affected scenarios.

<a id="m3-e02-t02"></a>
### M3-E02-T02 — Run load, duplicate-safety and soak gates

```yaml
id: M3-E02-T02
parent: M3-E02
type: task
status: not_started
depends_on: [M3-E02-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Reproducible workload harness and KPI evidence report.

**Acceptance:** Roadmap throughput, latency, settlement lag, freshness, error and accounting thresholds pass; 10,000 duplicate/concurrent commands have no duplicate effects.

**Required evidence:** Hardware/config/revision, raw results, percentiles and 24-hour soak report.

**Subtasks (execute in order):**

- [ ] `M3-E02-T02-S01` — Build representative fills/partial fills/resting/cancel workloads and 500 WebSocket clients; record fixture depth and account distribution.
- [ ] `M3-E02-T02-S02` — Run 100 order and 100 cancel commands/sec for 60 minutes; measure place/cancel p95/p99 and stream/settlement lag against the scorecard.
- [ ] `M3-E02-T02-S03` — Run duplicate/restart scenarios and a 24-hour soak with continuous reconciliation; investigate every unexplained discrepancy before acceptance.

<a id="m3-e03"></a>
## M3-E03 — Liquidity simulation and beta readiness

```yaml
id: M3-E03
parent: M3
type: epic
status: not_started
owner_role: Liquidity + product + operations
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P1
```

**Outcome:** Supply transparent test liquidity and assemble a concrete release dossier.

**Code/document scope:** Proposed test-liquidity harness; docs/runbooks; docs/evidence/M3.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m3-e03-t01"></a>
### M3-E03-T01 — Provide measured test-market liquidity

```yaml
id: M3-E03-T01
parent: M3-E03
type: task
status: not_started
depends_on: [M3-E01-T02, M2-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Test-only liquidity simulator and market-quality report.

**Acceptance:** Simulator respects account/fee/rate/self-trade rules; 24-hour sampling meets the roadmap spread/depth/two-sided targets with halts reported.

**Required evidence:** Seed config, simulator account labels and five-second sample report.

**Subtasks (execute in order):**

- [ ] `M3-E03-T01-S01` — Create labeled test maker accounts and configurable quotes/inventory limits without access to real funding.
- [ ] `M3-E03-T01-S02` — Exercise quoting, cancel/requote, empty-side and disconnect behavior through public trading interfaces.
- [ ] `M3-E03-T01-S03` — Measure eligible two-sided time, spread and depth using the agreed reference; exclude simulator volume from human adoption metrics.

<a id="m3-e03-t02"></a>
### M3-E03-T02 — Assemble the private-beta readiness decision

```yaml
id: M3-E03-T02
parent: M3-E03
type: task
status: not_started
depends_on: [M3-E02-T02, M3-E03-T01, M3-E04-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** docs/evidence/M3/release-readiness.md.

**Acceptance:** Technical evidence is complete; open limitations and rollback/stop criteria are explicit; responsible owners record the beta decision.

**Required evidence:** Linked release dossier and recorded go/no-go decision.

**Subtasks (execute in order):**

- [ ] `M3-E03-T02-S01` — Collect correctness/security/performance/recovery and liquidity evidence against every applicable KPI.
- [ ] `M3-E03-T02-S02` — Publish support, escalation, known-issues and operating runbooks with named owners and beta exposure restrictions.
- [ ] `M3-E03-T02-S03` — Review outstanding blockers and record a concrete go/no-go result; an agent must not infer launch approval from elapsed time.

<a id="m3-e04"></a>
## M3-E04 — Funding assurance and storage-loss recovery

```yaml
id: M3-E04
parent: M3
type: epic
status: not_started
owner_role: Infrastructure + funding + QA
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Prove wallet-funding correctness and the confirmed beta durability policy.

**Code/document scope:** docs/specs/solana-funding.md; docs/runbooks; docs/evidence/M3

**Completion:** Both child tasks accepted with required evidence. Added for DR-0009/0010/0011; existing IDs retain their meaning.

<a id="m3-e04-t01"></a>
### M3-E04-T01 — Set storage-loss objectives and execute restore drill

```yaml
id: M3-E04-T01
parent: M3-E04
type: task
status: not_started
depends_on: [M2-E05-T02, M3-E02-T01]
assignee: unassigned
evidence: []
blockers: [U-13 storage-loss RPO/RTO targets and restore-drill acceptance undecided]
```

**Deliverable:** U-13 RPO/RTO decision and consistent backup/restore report.

**Acceptance:** Process-loss preserves acknowledged orders; isolated storage-loss recovery meets explicit approved objectives; actual loss/time is disclosed; signing stays disabled until external transfers reconcile.

**Required evidence:** Backup manifest, expected outcome ledger, restored checkpoints, measured RPO/RTO and transfer reconciliation.

**Subtasks (execute in order):**

- [ ] `M3-E04-T01-S01` — Set storage-loss RPO/RTO targets, backup cadence/retention and consistent cross-service recovery boundaries; keep these distinct from the process-recovery KPI.
- [ ] `M3-E04-T01-S02` — Create a test backup, generate known orders/deposits/withdrawals, simulate test storage loss and restore; measure lost activity and time to reconciled readiness.
- [ ] `M3-E04-T01-S03` — Rescan external transfer history and recover uncertain withdrawals without double payment; test missing RPC history and Devnet reset, halting or quarantining unrecoverable state.

<a id="m3-e04-t02"></a>
### M3-E04-T02 — Verify Devnet funding and migration-readiness gate

```yaml
id: M3-E04-T02
parent: M3-E04
type: task
status: not_started
depends_on: [M3-E04-T01, M3-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Devnet acceptance report and mainnet hardening checklist.

**Acceptance:** Native SOL/USDC round trips and failure cases reconcile; no duplicate credit/payout, environment leakage or unexplained balance difference; mainnet remains gated.

**Required evidence:** Devnet references, adversarial test results, mock-isolation proof and recovery evidence linked to G-M3.

**Subtasks (execute in order):**

- [ ] `M3-E04-T02-S01` — Run native SOL and allowlisted USDC round trips through wallet, exchange and ledger; test RPC outages, duplicate events, wrong assets and unauthorized withdrawals.
- [ ] `M3-E04-T02-S02` — Retest environment/credential separation, gas/rent accounting and restored-state deduplication; report Devnet external dependencies separately from mock core performance.
- [ ] `M3-E04-T02-S03` — Document reusable adapter contracts and remaining M5 work: fresh mainnet state, asset/signing review and verified storage-node-loss protection for acknowledged orders and financial records.
