# Delivery and acceptance ownership

Task: [M0-E01-T02](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e01-t02). Status: `accepted` (2026-10-17). Reviewer: Ali Ahmadi (approved, DR-0012).

Ali Ahmadi holds **all project roles** and has **40 hours/week total** across development, product, infrastructure, QA, security and reviews (DR-0006, confirmed 2026-10-17). U-08 is resolved. This is one person's shared capacity, not 40 hours per role. Detailed weekly allocation remains a scheduling activity. Assigning reviewers does not record their approval, and one person occupying multiple roles is not an independent second reviewer (U-11).

## 1. Phase accountability

| Phase | Accountable role | Person | Epic owner roles | Exit gate | Blocker |
| --- | --- | --- | --- | --- | --- |
| M0 Scope and baseline | Product + technical lead | Ali Ahmadi | E01 Product + technical lead; E02 Infrastructure + backend; E03 Exchange technical lead | G-M0 | — |
| M1 Durable trading core | Exchange backend lead | Ali Ahmadi | E01 Core + matching; E02 Ledger; E03 Matching; E04 Gateway + ledger + matching | G-M1 | — |
| M2 Connected trading product | Frontend + API leads | Ali Ahmadi | E01 Identity + API; E02 Matching + ledger; E03 Market data + API; E04 Frontend + QA | G-M2 | — |
| M3 Release hardening | Infrastructure + QA leads | Ali Ahmadi | E01 Infrastructure + operations; E02 QA + security + infrastructure; E03 Liquidity + product + operations | G-M3 | — |
| M4 Private spot beta | Product + operations | Ali Ahmadi | E01 Product + frontend; E02 Operations + QA + product | G-M4 | U-05, U-09 |
| M5 Real-money spot readiness | Product + security + operations | Ali Ahmadi | E01 Product + security + operations; E02 Funding + ledger; E03 Security + operations + ledger | G-M5 | U-01 |
| M6 Perpetuals test-funds MVP | Risk + exchange leads | Ali Ahmadi | E01 Risk + exchange technical lead; E02 Risk + market data + ledger; E03 Risk + ledger + matching; E04 Frontend + risk QA | G-M6 | risk specification |

Roles are taken from the [MVP plan roadmap](../MVP_PLAN.md#roadmap) and the epic tables in the [backlog](../backlog/README.md). One person may hold several roles. The table records who is accountable; it does not decide who implements.

## 2. Staffing and weekly capacity

| Role / responsibility | Person | Weekly capacity |
| --- | --- | --- |
| Product owner + technical lead | Ali Ahmadi | Shared pool; allocation varies by week |
| Rust/backend, core, ledger, matching, gateway, API and identity | Ali Ahmadi | Shared pool; allocation varies by week |
| Frontend and market data | Ali Ahmadi | Shared pool; allocation varies by week |
| Infrastructure, operations, liquidity and QA | Ali Ahmadi | Shared pool; allocation varies by week |
| Security, funding and later perpetual risk | Ali Ahmadi | Shared pool; allocation varies by week |
| **Total unique human capacity** | **Ali Ahmadi** | **40 hours/week** |

Capacity confirmed 2026-10-17; no calendar start date was specified. Plan role allocations so their sum is at most 40 hours/week, including review and operational work. There is no second backend engineer. Agent assistance is not additional guaranteed human capacity or independent signoff.

**Estimate update required.** The original 12-week roadmap assumed multiple engineers and shared infrastructure/QA. It is a historical planning scenario, not a commitment for this solo capacity. Re-estimate phase effort and sequencing from the task backlog before setting dates. M5 and M6 still require their design decisions before estimates.

## 3. Review and acceptance responsibility

A task becomes `accepted` only when the accountable reviewer for its domain signs off on the required evidence. Agent-produced work always requires a human reviewer. For money, matching and security changes, the author must not be the only reviewer.

| Domain | Accountable reviewer role | Second reviewer role | Accepts | Required evidence | Person |
| --- | --- | --- | --- | --- | --- |
| Money (ledger, reservations, settlement, fees, faucet) | Ledger owner | Exchange technical lead | Journal invariants, reservation lifecycle, fee arithmetic, reconciliation | Invariant and reconciliation test output; worked numeric examples | Ali Ahmadi |
| Matching (books, priority, isolation, replay) | Matching owner | Exchange technical lead | Price-time priority, market isolation, deterministic replay, writer fencing | Deterministic replay comparison; isolation and crash tests | Ali Ahmadi |
| API and order workflow | API lead | Ledger owner | Command and query contracts, idempotency, error codes, outcome-unknown handling | Contract tests; duplicate and timeout matrix | Ali Ahmadi |
| Frontend | Frontend lead | Product owner | Trading journey and pending, rejected, stale and disconnected states | Two-user browser acceptance run with recordings or screenshots | Ali Ahmadi |
| Security | Security reviewer | Technical lead | Authentication, account isolation, internal-service exposure, faucet/admin authorization, secrets | Negative test suite; findings log with no open critical or high items | Ali Ahmadi |
| Operations | Infrastructure lead | QA lead | Deploy, monitoring, alerts, market halt, backup/restore, runbooks | Drill reports, restore timings, alert tests | Ali Ahmadi |
| Product metrics | Product owner | Operations | Activation, time to first trade, retention, beta feedback | Cohort dashboard export with sample sizes and windows | Ali Ahmadi |

**Review constraint (U-11):** Ali is the accountable reviewer for every domain above. The second-reviewer column names a required review responsibility, not a second assigned human. For money, matching and security, preserve the author-not-only-reviewer rule: author attribution and distinct review must be recorded. If Ali authors a change, another reviewer or an explicit policy decision is needed before acceptance under this rule. No review approval or policy waiver is inferred from staffing confirmation.

**M0 exception (DR-0013):** for M0 planning documents only, Ali's review is sufficient without another human reviewer. It does not cover money, matching or security implementation, or real-money release readiness; for those, U-11 remains open.

## 4. Where evidence and blockers live

- **Task evidence:** `docs/evidence/<phase>/<task-id>.md`, in the backlog [handoff format](../backlog/README.md#evidence-and-handoff-format). Link it from the task's `evidence` field.
- **Gate evidence:** `docs/evidence/<phase>/acceptance.md`. It is created only when the gate is evaluated, and linked from the phase YAML.
- **Blockers:** list the concrete missing input in the task's `blockers` field. If it is a decision, also add it to the [decision register](../decisions/README.md) with an owner role and due milestone.
- **Scenario-to-gate mapping:** the [acceptance matrix](acceptance-matrix.md).
- **KPI thresholds:** only in the [MVP plan scorecard](../MVP_PLAN.md#kpi-scorecard).
