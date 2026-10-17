# G-M0 gate evaluation — Scope and baseline

```yaml
gate: G-M0
phase: M0
result: passed
date: 2026-10-17
evaluated_by: cursor-agent (AI executor), against the gate text in docs/backlog/M0_SCOPE_AND_BASELINE.md
accountable_approval: Ali Ahmadi, 2026-10-17 (DR-0012), review policy DR-0013
revision: 50cf15676643fee8d4efb856ef801064e9391450 plus uncommitted M0 working-tree changes; docs/ is untracked
tasks: [M0-E01-T01, M0-E01-T02, M0-E02-T01, M0-E02-T02, M0-E03-T01, M0-E03-T02]
```

**Gate text:** Named owners and capacity recorded; scope and decisions agreed; supported services start from documented setup; baseline failures and acceptance scenarios recorded. No production readiness is implied.

## Criteria

| Criterion | Evidence | Result |
| --- | --- | --- |
| Named owners and capacity recorded | [Ownership](../../planning/ownership.md): Ali Ahmadi is accountable for all 7 phases and every review domain; capacity is 40 hours/week total, shared across all roles (DR-0006, resolves U-08) | Met |
| Scope and decisions agreed | M0 scope approved, including the SOL/USDC and Solana Devnet revision (DR-0009–DR-0012, AC-M0-05). Market parameters (DR-0014) and fee policy (DR-0015) confirmed. Every still-open decision has an owner and a due point after G-M0 (table below) | Met |
| Supported services start from documented setup | [Baseline](baseline.md): the isolated test database started, reset and passed the tests (checks 4, 5, 8, 9). All four services started on override ports (check 10) and default ports (check 12), and HTTP health returned 200. gRPC health answered `SERVING` using the README procedure with an explicit `health.proto` (check 12); discovery through reflection fails (check 11, defect D2). No Scorpius file has changed since the final re-check (check 15; `find apps/scorpius -newer logs/13-final-tree-recheck.txt` returns nothing, excluding `target/`) | Met, with D2 recorded |
| Baseline failures recorded | [Baseline](baseline.md#reproducible-defects-and-findings): `cargo fmt` failure and defects D1–D9, each filed against a later task; none hidden or fixed | Met |
| Acceptance scenarios recorded | [Acceptance matrix](../../planning/acceptance-matrix.md): 48 scenarios mapped to gates, KPI names, tasks and evidence paths; traceability check passes ([output](logs/14-traceability-check.txt)) | Met |

## G-M0 scenarios

| ID | Scenario | Evidence | Result |
| --- | --- | --- | --- |
| AC-M0-01 | Supported services build, test and start from the documented setup on an isolated database | [baseline.md](baseline.md) | Passed |
| AC-M0-02 | Known baseline failures recorded without hiding them | [baseline.md](baseline.md#reproducible-defects-and-findings) | Passed |
| AC-M0-03 | Scope, decisions and contracts written and reviewed | Task evidence for M0-E01-T01, M0-E03-T01 and M0-E03-T02; DR-0012 | Passed |
| AC-M0-04 | Named owners and weekly capacity recorded | [ownership.md](../../planning/ownership.md); DR-0006 | Passed |
| AC-M0-05 | SOL/USDC market, mock/Devnet separation and custody decision timing reviewed | DR-0012; U-01 scheduled before M2-E05-T01 | Passed |

## Decisions still open after G-M0

None is due at G-M0. Each blocks the work shown, not this gate.

| ID | Open part | Due |
| --- | --- | --- |
| U-04 | Absolute price bounds and maximum order size | Before numeric validation in M1-E01-T01 |
| U-11 | Independent review of money, matching and security implementation, and of real-money release readiness | Before any acceptance that requires it |
| U-10 | Cancel-all or dead-man's switch in scope | Before M2-E02-T01 |
| U-06 | SOL/USDC mock faucet amounts, limits and resets | Before M2-E01-T02 |
| U-02 | Self-trade prevention scope and action | Before M2-E02-T02 |
| U-01 | Custody, signing and deposit attribution | Before M2-E05-T01 |
| U-13 | Storage-loss RPO/RTO and restore-drill acceptance | Before M3-E04-T01 |
| U-05, U-09 | Cohort definition; beta terms | Before M4-E01-T01 |
| U-12 | Perpetual maker tiers and rebates | Before enabling perpetual fee tiers |

Proposed records DR-0101–DR-0105, DR-0108, DR-0110 (bounds only) and DR-0112 remain proposed in the [decision register](../../decisions/README.md); their decide-by points are also after G-M0.

## KPI baselines

The [KPI scorecard](../../MVP_PLAN.md#kpi-scorecard) says M0 records actual baselines. No G-M0 scenario maps to a KPI, so this does not affect the gate result. No scorecard KPI could be measured as defined on the current implementation, so each baseline is recorded as not measurable, with the reason:

| KPI | Baseline on current code | Reason |
| --- | --- | --- |
| Accounting integrity | Not measurable; known failing | No settlement runs after a fill (D4); the serving ledger is in memory |
| Duplicate safety | Not measured; known failing | A different payload under a reused key returns the original 200 (D5) |
| Recovery correctness | Not measurable | Matching and ledger services keep state in memory only ([runtime map](../../services/runtime-map.md#4-authoritative-storage)) |
| Order/cancel latency, Throughput, Settlement lag | Not measurable | No durable acknowledgement or settlement exists to time; no load test run |
| Market-data freshness | Not measurable | `market-data` is a placeholder |
| API availability, Unexpected API errors | Not measurable | No deployed environment or synthetic probes |
| Account isolation | Not measurable; known failing | No authentication; the gateway trusts `user_id` from the request body ([security gaps](../../specs/security-boundaries.md)) |
| Release safety | Not measured | No security review or acceptance suite yet |
| Liquidity readiness | Not measurable | No test liquidity or simulation |
| Activation, Time to first trade, Week-one retention | Not measurable | No users |

## Limits of this result

- G-M0 passing allows M1 to start under its entry gate. It is planning and baseline acceptance only. It is not implementation or test evidence for any M1–M6 task or scenario, and it implies no production readiness.
- The baseline exercised today's BTC/USDT-only code. No SOL/USDC, Devnet, authentication, durability or settlement behavior has been implemented or tested.
- Ali Ahmadi's sole review is valid for M0 planning documents only (DR-0013). Money, matching and security implementation still need independent review (U-11).
- The roadmap estimate assumed several engineers and must be re-estimated for 40 hours/week of solo capacity before dates are set.
