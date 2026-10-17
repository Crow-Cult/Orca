# M5 — Real-money spot readiness

```yaml
id: M5
type: phase
status: not_started
entry_gate: G-M4
exit_gate: G-M5
updated: 2026-10-17
```

**Outcome:** Mainnet hardening of the tested Solana Devnet foundation, with a reviewed funding/custody design and verified real-money release decision; no automatic fund movement.

**Exit gate `G-M5`:** All M5 tasks accepted, custody/operating decisions settled, independent review findings resolved, external funding/recovery reconciles, and an authorized owner records a bounded release decision. The decision may be no-go.

**Execution rules:** Read [the backlog contract](README.md) before using task states, dependencies or evidence paths. All tasks inherit the phase entry gate. Existing source is a starting point, not completion evidence. Paths for proposed documents/services are outputs to create, not claims they already exist.

## Epic index

| ID | Epic | Owner role | Priority |
| --- | --- | --- | --- |
| M5-E01 | [Custody and operating specification](#m5-e01) | Product + security + operations | P0 |
| M5-E02 | [External funding and financial reconciliation](#m5-e02) | Funding + ledger | P0 |
| M5-E03 | [Funding assurance and release decision](#m5-e03) | Security + operations + ledger | P0 |

<a id="m5-e01"></a>
## M5-E01 — Custody and operating specification

```yaml
id: M5-E01
parent: M5
type: epic
status: not_started
owner_role: Product + security + operations
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Resolve the dependencies that prevent honest real-money implementation estimates.

**Code/document scope:** docs/decisions; proposed funding service; docs/ARCHITECTURE.md.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m5-e01-t01"></a>
### M5-E01-T01 — Select funding rails and custody responsibilities

```yaml
id: M5-E01-T01
parent: M5-E01
type: task
status: not_started
depends_on: [M4-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Mainnet revalidation of the M2-E05 custody/signing decision and Solana-only funding requirements.

**Acceptance:** Chosen providers/chains, asset identity, control of keys, trust boundaries and applicable finality/reorg rules are explicit; alternatives are not silently assumed.

**Required evidence:** Decision record, threat model and provider requirements.

**Subtasks (execute in order):**

- [ ] `M5-E01-T01-S01` — Compare candidate custody/provider/non-custodial paths against product constraints and available engineering capacity.
- [ ] `M5-E01-T01-S02` — Define deposit/withdrawal ownership, confirmations/finality, reconciliation, key lifecycle and failure-domain requirements.
- [ ] `M5-E01-T01-S03` — Obtain the accountable product/security decision and re-estimate delivery; chain/bridge construction requires a separately approved scope.

<a id="m5-e01-t02"></a>
### M5-E01-T02 — Define operating controls and release limits

```yaml
id: M5-E01-T02
parent: M5-E01
type: task
status: not_started
depends_on: [M5-E01-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Operating requirements, role matrix and exposure-limit specification.

**Acceptance:** Qualified owners resolve applicable operating/jurisdiction requirements; approval roles, asset/account limits and stop conditions are explicit.

**Required evidence:** Owner review records and implementable control matrix.

**Subtasks (execute in order):**

- [ ] `M5-E01-T02-S01` — Identify the operating entity, users/regions, providers and reviews that require qualified human input; do not infer legal clearance.
- [ ] `M5-E01-T02-S02` — Define segregation of duties, key access, signing/approval thresholds, withdrawal limits and audit retention.
- [ ] `M5-E01-T02-S03` — Define incident, funding-pause, market-halt and reconciliation escalation policies with measurable release/stop thresholds.

<a id="m5-e02"></a>
## M5-E02 — External funding and financial reconciliation

```yaml
id: M5-E02
parent: M5
type: epic
status: not_started
owner_role: Funding + ledger
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Represent external transfers as verified, durable financial workflows.

**Code/document scope:** Proposed funding adapter; ledger service; protected account APIs.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m5-e02-t01"></a>
### M5-E02-T01 — Implement verified deposit ingestion

```yaml
id: M5-E02-T01
parent: M5-E02
type: task
status: not_started
depends_on: [M5-E01-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Mainnet hardening and configuration of the Devnet-tested deposit adapter and durable credit workflow.

**Acceptance:** Only supported verified transfers are credited once; late/duplicate/out-of-order events and applicable chain reorganizations follow the approved policy.

**Required evidence:** Provider sandbox/testnet fixtures and ledger credit reconciliation.

**Subtasks (execute in order):**

- [ ] `M5-E02-T01-S01` — Implement asset/network/address validation and a durable external-transfer identity with observation/finality states.
- [ ] `M5-E02-T01-S02` — Credit ledger balances only after the selected finality policy; persist processing checkpoints and atomic deduplication.
- [ ] `M5-E02-T01-S03` — Test duplicate callbacks, provider outages, wrong asset/network and applicable reorg recovery; reconcile external amounts to journal postings.

<a id="m5-e02-t02"></a>
### M5-E02-T02 — Implement controlled withdrawal lifecycle

```yaml
id: M5-E02-T02
parent: M5-E02
type: task
status: not_started
depends_on: [M5-E02-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Mainnet hardening of the tested withdrawal API, approval/signing adapter and status reconciliation.

**Acceptance:** Funds cannot be withdrawn twice or bypass approvals; ambiguous submissions remain tracked; external fees and terminal outcomes reconcile.

**Required evidence:** Sandbox withdrawal, timeout/retry, approval-bypass and accounting tests.

**Subtasks (execute in order):**

- [ ] `M5-E02-T02-S01` — Implement authenticated withdrawal intent, balance reservation, address checks, limits and required approvals.
- [ ] `M5-E02-T02-S02` — Integrate isolated signing/submission with stable external identity and explicit pending/confirmed/failed states.
- [ ] `M5-E02-T02-S03` — Test duplicate requests, signing failure, delayed confirmation and unknown submission outcome; release reserves only under the approved final-state policy.

<a id="m5-e03"></a>
## M5-E03 — Funding assurance and release decision

```yaml
id: M5-E03
parent: M5
type: epic
status: not_started
owner_role: Security + operations + ledger
accountable_person: Ali Ahmadi
assignee: unassigned
priority: P0
```

**Outcome:** Prove custody/accounting controls before exposing real assets.

**Code/document scope:** Funding adapter; docs/runbooks; docs/evidence/M5.

**Completion:** Both child tasks accepted and their combined outcome verified.

<a id="m5-e03-t01"></a>
### M5-E03-T01 — Verify custody reconciliation and independent review

```yaml
id: M5-E03-T01
parent: M5-E03
type: task
status: not_started
depends_on: [M5-E02-T02]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** Reserve reconciliation, funding recovery runbooks and independent review report.

**Acceptance:** Custody balances, in-flight transfers, fees and customer liabilities reconcile; key/recovery drills and applicable security findings satisfy release criteria.

**Required evidence:** Independent findings, resolved retests and simulated discrepancy/recovery exercises.

**Subtasks (execute in order):**

- [ ] `M5-E03-T01-S01` — Build asset-level reconciliation across customer liabilities, controlled assets and pending external transfers with documented timing differences.
- [ ] `M5-E03-T01-S02` — Exercise provider failure, key rotation/recovery, withdrawal pause and restored-state duplicate protection in a safe environment.
- [ ] `M5-E03-T01-S03` — Obtain independent security review of the chosen implementation and resolve blocking findings; document evidence an agent cannot generate itself.

<a id="m5-e03-t02"></a>
### M5-E03-T02 — Prepare the bounded real-money release decision

```yaml
id: M5-E03-T02
parent: M5-E03
type: task
status: not_started
depends_on: [M5-E03-T01]
assignee: unassigned
evidence: []
blockers: []
```

**Deliverable:** docs/evidence/M5/release-decision.md.

**Acceptance:** A complete review package states limits, custody/operating signoffs and rollback/containment actions; launch authority is explicit and recorded.

**Required evidence:** Signed/recorded owner decision with exact allowed scope.

**Subtasks (execute in order):**

- [ ] `M5-E03-T02-S01` — Collect funding, security, operating and reserve evidence and revalidate affected spot gates after integration.
- [ ] `M5-E03-T02-S02` — Prepare rollout limits and monitoring with named responders and stop criteria; disclose rollback limits for settled transfers.
- [ ] `M5-E03-T02-S03` — Present the concrete go/no-go package to the authorized owner; document the result without initiating real transfers or launch implicitly.

Scope revision DR-0010/0011: M2-E05 and M3-E04 deliver test-network funding and recovery first. M5 reuses those reviewed state machines but requires fresh mainnet balances/keys, no imported mock/Devnet assets, and verified protection of acknowledged orders and financial records through storage-node failure before release. Ethereum and fiat rails remain excluded.
