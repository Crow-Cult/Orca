# Scorpius execution backlog

Updated: 2026-10-17. Status: proposed decomposition; **no implementation work is marked complete by this document**.

This is the detailed execution companion to the [MVP plan](../MVP_PLAN.md). The plan owns scope, milestones, estimates and KPI definitions. This backlog owns task IDs, dependencies, implementation scope and acceptance evidence. Use the [architecture](../ARCHITECTURE.md), [source assessment](../CURRENT_STATE.md) and [Hyperliquid concepts](../references/HYPERLIQUID_CORE_CONCEPTS.md) as context. Hyperliquid is a reference, not an instruction to replicate its protocol.

## Hierarchy and phase index

`Phase → Epic → Main task → Subtask`

| Phase | Detailed backlog | Entry gate | Exit gate |
| --- | --- | --- | --- |
| M0 | [Scope and baseline](M0_SCOPE_AND_BASELINE.md) | `NONE` | `G-M0` |
| M1 | [Durable trading core](M1_DURABLE_TRADING_CORE.md) | `G-M0` | `G-M1` |
| M2 | [Connected trading product](M2_CONNECTED_TRADING_PRODUCT.md) | `G-M1` | `G-M2` |
| M3 | [Release hardening](M3_RELEASE_HARDENING.md) | `G-M2` | `G-M3` |
| M4 | [Private spot beta](M4_PRIVATE_SPOT_BETA.md) | `G-M3` | `G-M4` |
| M5 | [Real-money spot readiness](M5_REAL_MONEY_SPOT_READINESS.md) | `G-M4` | `G-M5` |
| M6 | [Perpetuals test-funds MVP](M6_PERPETUALS_TEST_FUNDS_MVP.md) | `G-M4` | `G-M6` |

Coverage: **7 phases, 25 epics, 50 main tasks, 150 subtasks**. Every epic contains two main tasks, and each task contains three ordered subtasks. These are work boundaries, not equal-size estimates. Split an oversized task before execution if it cannot be reviewed safely as one outcome.

## Machine-readable field contract

YAML blocks in the Markdown files are the canonical task metadata. The tables are navigation aids, not additional status stores. Field names, ID casing and status values are stable.

| Field | Meaning |
| --- | --- |
| `id` | Immutable identifier: phase `M1`, epic `M1-E02`, task `M1-E02-T01`, subtask `M1-E02-T01-S01` |
| `parent` | Direct parent ID; subtask parent is the task containing its checklist |
| `type` | `phase`, `epic` or `task`; subtasks are ID-bearing checklist items |
| `status` | `not_started`, `in_progress`, `blocked`, `in_review`, or `accepted` |
| `owner_role` | Accountable discipline; inherited by child tasks and subtasks |
| `accountable_person` | Ali Ahmadi for every epic (DR-0006); inherited by tasks. Total human capacity is 40 hours/week across all roles |
| `assignee` | Concrete executor, initially `unassigned`; never invent a person |
| `priority` | `P0` release/correctness prerequisite, `P1` required feature or readiness work; inherited from epic |
| `depends_on` | Task IDs that must be `accepted`; `[]` means no additional task prerequisite, not permission to bypass the phase entry gate |
| `entry_gate` | Accepted phase gate required to execute this phase; `NONE` for M0 |
| `exit_gate` | Acceptance identifier for the phase; generated only after verified phase acceptance |
| `evidence` | Relative links to actual reports, changes and test outputs; `[]` means none recorded |
| `blockers` | Concrete missing decisions, failed dependencies or unavailable external input; `[]` does not imply readiness |

A subtask `[ ]` is incomplete; `[x]` means its stated output has been produced and verified, with evidence in its parent task. Subtasks inherit phase/task dependencies, owner, scope and priority. Within a task, S02 depends on S01 and S03 on S02. Do not check a box merely because source code exists. Keep the main task `in_progress` until all subtasks and its acceptance criteria are satisfied, then `in_review`; set `accepted` only with evidence and the required accountable review. Epic/phase statuses roll up from children and their own acceptance gates.

Dependencies are AND conditions. Gate `G-Mn` means phase `Mn` is accepted with evidence. M0 → M1 → M2 → M3 → M4 is the release sequence. M5 and M6 both depend on G-M4; M6 test-funds development does **not** depend on M5. Real-money perpetuals require G-M5, G-M6 and a separate release decision. Do not treat discovery work or a prepared release package as launch authorization.

## Agent execution protocol

1. Read this file, the selected phase, the selected task's dependencies and applicable repository instructions. Inspect current source; the original assessment is dated and may have changed.
2. Confirm entry gate and dependency acceptance evidence. If a required decision is missing, mark the task `blocked` with the decision, owner and impacted scope; complete independent authorized preparation where possible.
3. State the selected task ID and intended deliverable. Assign the actual executor and set `in_progress`. Work only inside that task's scope; file related out-of-scope findings against the appropriate ID.
4. Implement the ordered subtasks. Preserve unrelated local changes. Use test-only fixtures for tests; existing databases, real assets, messages to users and production releases are not implicitly authorized by this backlog.
5. Verify the acceptance criteria with meaningful tests or review artifacts. Record exact commands/environment/revision, outcomes, skipped checks and limitations. Never fabricate benchmarks, mature retention data, independent reviews or owner decisions.
6. Update checkboxes, evidence and blockers in the task's YAML block. Save a concise handoff, request the applicable review, and advance status only when its requirements are satisfied. Update parent status without renumbering IDs.
7. At phase completion, evaluate the phase gate and applicable roadmap KPIs. Record acceptance or remaining blockers; completion of all coding tasks alone does not establish operational acceptance.

This is a planning deliverable. It does not instruct an agent to start executing every phase, delegate work, send invitations, move funds, or deploy. Execution requires an actual assigned work request. Documentation tasks require useful review/checks, not artificial unit tests; money, concurrency and security work require relevant behavioral verification.

## Evidence and handoff format

Create evidence only when the work occurs, under `docs/evidence/<phase>/<task-id>.md` or an equivalent linked report. Paths mentioned in task deliverables are proposed outputs until created. Include:

```yaml
task_id: M1-E02-T01
status: in_review
revision: <tested revision plus working-tree description if applicable>
environment: <isolated environment and relevant versions/configuration>
changes: []
checks: []
results: []
limitations: []
blockers: []
reviewer: unassigned
next_task_ids: []
```

Replace placeholders with facts; never place secrets in evidence. Each check needs its command/procedure, expected result, actual result and date. For performance/recovery, include raw measurements and failure-domain assumptions. For manual decisions, include accountable owner, date, chosen outcome and scope. Gate evidence belongs in `docs/evidence/<phase>/acceptance.md`; link it from the phase when accepted.

Suggested pickup request: “Execute task M0-E02-T01 from docs/backlog. Follow the backlog contract, inspect current code, produce its deliverable, verify acceptance and update its status/evidence. Do not implement unrelated tasks.”

## Backlog traceability to the original plan

| Original item | Detailed tasks |
| --- | --- |
| S-01 Supported binaries/setup | M0-E02-T01, M0-E02-T02, M3-E01-T01 |
| S-02 Markets/numeric/order contract | M0-E03-T01, M1-E01-T01, M2-E02-T01 |
| S-03 Isolation and IDs | M1-E01-T02 |
| S-04 Durable ledger/matching | M1-E02-T01, M1-E03-T01, M1-E03-T02 |
| S-05 Reserve/match/settle/cancel | M1-E02-T02, M1-E04-T01, M1-E04-T02 |
| S-06 Authentication/ownership | M0-E03-T02, M2-E01-T01, M2-E01-T02 |
| S-07 Order types/fees/self-trade | M2-E02-T01, M2-E02-T02 |
| S-08 Live/history data | M2-E03-T01, M2-E03-T02 |
| S-09 Trading UI | M2-E04-T01, M2-E04-T02 |
| S-10 Operational evidence | M3-E01-T01, M3-E01-T02, M3-E02-T01, M3-E02-T02 |
| S-11 Beta | M3-E03-T02, M4-E01-T01, M4-E01-T02, M4-E02-T01, M4-E02-T02 |

M5 and M6 expand the later roadmap phases beyond the original S-01–S-11 list. Their quantitative risk/funding parameters remain design decisions; implementation tasks depend on the specification tasks instead of inventing limits now.

## KPI ownership and evidence routing

The [roadmap scorecard](../MVP_PLAN.md#kpi-scorecard) is the canonical source of thresholds and denominators. Do not fork target definitions here.

| KPI group | Implementation/evidence tasks | Final observation gate |
| --- | --- | --- |
| Accounting integrity, duplicate safety | M1-E02-T01, M1-E02-T02, M1-E04-T01, M1-E04-T02, M3-E02-T02 | G-M3 and G-M4 |
| Recovery correctness | M1-E03-T02, M3-E02-T01 | G-M3 |
| Order/cancel latency, throughput, settlement lag | M3-E02-T02 | G-M3; beta lag monitoring in G-M4 |
| Market-data freshness/reconnect | M2-E03-T02, M3-E02-T02 | G-M3 and G-M4 |
| Availability and unexpected errors | M3-E01-T02, M4-E02-T01 | G-M4 for the full beta window |
| Account isolation/release safety | M2-E01-T01, M2-E01-T02, M3-E02-T01, M3-E03-T02 | G-M3 and release reviews |
| Liquidity readiness | M3-E03-T01, M4-E02-T01 | G-M3 and G-M4 |
| Activation, time to first trade, retention | M4-E01-T01, M4-E01-T02, M4-E02-T02 | G-M4 product review |

Product KPIs guide iteration; they do not permit overriding correctness/security gates. Retention may require observation beyond the nominal two-week beta for late-activated users. Record incomplete cohorts honestly.

## Scheduling and change control

Ali Ahmadi is the accountable owner for all roles, with 40 hours/week total (DR-0006). Executor assignments remain distinct from ownership. The original multi-person timing needs solo re-estimation; this breakdown creates no new calendar promise. Custody choices and risk specifications must still be resolved before reliable later-phase estimates.

Task dependencies express integration order. Read-only discovery, approved specifications and UI prototypes can happen earlier, as allowed by the roadmap, but do not mark an implementation task accepted before its prerequisites. The execution list conservatively gates accepted production integration by phase; separately assigned early discovery should record its provisional output.

Do not add microfrontends, custom-chain work, advanced order products or real-money perpetuals to an existing task silently. Record a scope decision and add new stable IDs. Preserve old IDs with a superseded note if work is replaced, and update dependents. When splitting a task, append new IDs, state how acceptance rolls up, and retain traceability.

## Solana scope revision — 2026-10-17

DR-0009 replaces BTC/USDT with SOL/USDC. DR-0010 adds Solana-only test-network wallet funding to the MVP. M2-E05 implements the adapter/journey; M3-E04 verifies Devnet funding and storage-loss recovery. M5 hardens this foundation for mainnet instead of starting wallet funding from scratch. DR-0011 resolves U-07 policy; U-13 supplies concrete storage-loss RPO/RTO targets. Custody/signing decision U-01 now precedes M2-E05-T01.

New tasks: M2-E05-T01 → M2-E05-T02 → M3-E04-T01 → M3-E04-T02 → M3-E03-T02 (release dossier), plus their explicit dependencies. Original IDs are unchanged. Existing M0 evidence describes the prior scope and must be reviewed again against these revisions; it is not SOL/USDC or Devnet implementation evidence. No tasks are accepted by this scope update. Re-estimate delivery against Ali's shared 40-hour week.
