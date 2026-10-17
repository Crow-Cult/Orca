# Scorpius project documentation

Updated: 2026-10-17. Project: Orca repository; exchange: Scorpius.

Start with [MVP plan, KPIs, and roadmap](MVP_PLAN.md).

| Document | Purpose |
| --- | --- |
| [MVP plan](MVP_PLAN.md) | Scope, milestones, dependencies, acceptance gates, KPIs, and first backlog |
| [Execution backlog](backlog/README.md) | AI-friendly phase → epic → task → subtask breakdown, dependencies, and acceptance evidence |
| [Base fee schedule](specs/fee-schedule.md) | Confirmed spot/perpetual base rates and deferred tier decisions |
| [Solana funding foundation](specs/solana-funding.md) | SOL/USDC, isolated mock/Devnet testing, wallet transfers, recovery and mainnet migration |
| [Current state](CURRENT_STATE.md) | Evidence of existing implementation and remaining gaps |
| [Architecture](ARCHITECTURE.md) | Proposed microservices, ownership, trading flow, and frontend approach |
| [Hyperliquid core concepts](references/HYPERLIQUID_CORE_CONCEPTS.md) | Sourced exchange concepts and their relevance to Scorpius |

### M0 outputs (accepted 2026-10-17; gate G-M0 passed)

| Document | Purpose | Task |
| --- | --- | --- |
| [Decision register](decisions/README.md) | Confirmed, proposed and unresolved decisions, with owner roles and due milestones | M0-E01-T01 |
| [Spot MVP contract](specs/spot-mvp.md) | Market, test-funds policy, audience, order semantics, launch boundaries, error states | M0-E01-T01 |
| [Ownership](planning/ownership.md) | Phase accountability, staffing and capacity blockers, review responsibilities | M0-E01-T02 |
| [Acceptance matrix](planning/acceptance-matrix.md) | Scenarios mapped to gates G-M0 to G-M4, KPI names, tasks and evidence paths | M0-E01-T02 |
| [Runtime map](services/runtime-map.md) | Supported Scorpius processes, ports, configuration, storage, health and unsupported entry points | M0-E02-T01 |
| [M0 baseline](evidence/M0/baseline.md) | Recorded Scorpius build, lint, test and startup results on an isolated test database | M0-E02-T02 |
| [Markets, money and identity](specs/markets-money-identity.md) | Units, ticks, lots, rounding, fees, reservations, public IDs, order and cancel examples | M0-E03-T01 |
| [Order workflow](specs/order-workflow.md) | Order states, transitions, failure matrix, event envelopes, outbox/inbox, replay and fencing | M0-E03-T02 |
| [Security boundaries](specs/security-boundaries.md) | Authentication, authorization, internal APIs, faucet and operator isolation, observability and audit | M0-E03-T02 |

Per-task evidence is in [docs/evidence/M0](evidence/M0/), and the gate evaluation is in [G-M0 acceptance](evidence/M0/acceptance.md). This is planning and baseline acceptance only; no later scenario has evidence yet. Phase status is in the [M0 backlog](backlog/M0_SCOPE_AND_BASELINE.md).

This root `docs/` folder is the canonical project planning location. The existing `doc/` directory has no documentation source visible in this checkout; its dependency folder is preserved. Existing [Scorpius testing guidance](../apps/scorpius/TESTING.md) and [manual testing guidance](../apps/scorpius/docs/MANUAL_TESTING.md) remain component references.

## Maintenance

Each milestone owner updates these documents when scope or acceptance evidence changes. Track work as Not started, In progress, Blocked, or Accepted. Accepted requires a linked test report, demo, or operational evidence; source code alone is not acceptance.

Add service documents here as implementation proceeds. Each should cover purpose, owner, APIs/events, data ownership, invariants, configuration without secrets, local setup, tests, monitoring, failure recovery, and known limitations. Record major choices in the [decision register](decisions/README.md) using numbered decision records when agreed. Record runbooks in `docs/runbooks/` as deployment and recovery procedures are verified.
