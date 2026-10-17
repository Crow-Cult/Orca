# Scorpius MVP plan, KPIs, and roadmap

Version 0.1 — 2026-10-16. Status: planning draft. Product direction confirmed: **spot trading first, perpetuals next**. Long-term ambition: an exchange with a trading experience comparable to Hyperliquid.

## Outcome and scope

Deliver a private spot beta in which a user can sign in, receive test balances, place and cancel orders, trade against another participant, see live market data, and inspect correct balances and history. Accepted trading state must survive service restarts. The team must be able to detect incidents, halt a market and recover safely.

The initial market is **SOL/USDC**, with **Solana-only wallet funding**. MVP development uses mock balances; acceptance additionally requires a separate Solana Devnet wallet deposit/trade/withdrawal journey. No test balance becomes mainnet money. Custody/signing design is needed before the test-network adapter; real-money readiness remains a separate M5 gate. See [funding foundation](specs/solana-funding.md). Perpetuals follow spot acceptance.

| Included in spot MVP | Deferred |
| --- | --- |
| SOL/USDC initially; a second market only after isolation tests | Broad asset listings and permissionless markets |
| Limit orders, cancel, partial fills, protected immediate execution with a price/slippage cap | Advanced order types, margin and leverage |
| Explicit tick size, lot size, minimum notional, fees, self-trade prevention | Complex fee tiers, referrals, rewards and token economics |
| Account-scoped balances, orders and trade history; Solana Devnet deposit/withdrawal foundation | Cross-margin, derivatives and portfolio margin |
| Live book, recent trades, basic candles/chart and reconnect recovery | Native mobile apps and advanced analytics |
| Durable ledger, matching recovery, reconciliation, admin halt and audit trail | Custom L1, consensus, bridge and on-chain settlement unless separately chosen |
| Authentication, authorization, rate limits, observability and deploy/runbooks | Exchange AI expansion and microfrontends |

Confirmed base fees: spot maker **0.040%**, taker **0.070%**; future perpetual maker **0.015%**, taker **0.045%**. See the [fee schedule](specs/fee-schedule.md) for confirmed rates and unresolved calculation/tier details.

Use existing frontend components, identity and backend foundations. Existing external-portfolio features may remain, but imported portfolio data must never be treated as exchange spendable balances.

## Starting point

See [current implementation](CURRENT_STATE.md) for evidence. Matching and ledger primitives, gRPC adapters, event-store/projection code, a gateway, a Next.js portfolio frontend and a NestJS backend exist. The served trading path is incomplete: settlement orchestration, durable runtime wiring, authentication, market isolation and live exchange UI are primary gaps. Current performance, uptime and test pass rate are unknown.

## Roadmap

Confirmed staffing (DR-0006, 2026-10-17): **Ali Ahmadi holds all roles with 40 hours/week total**. The week ranges below are the original multi-person planning scenario (two backend engineers, one frontend engineer and shared infrastructure/QA), not a solo delivery commitment. Re-estimate from the backlog before setting dates. Role labels below all map to Ali; reviewer assignment does not imply acceptance.

| Phase | Indicative window | Deliverables | Dependency and exit gate | Accountable role |
| --- | --- | --- | --- | --- |
| M0: Scope and baseline | Week 1 | Confirm markets, users, test-funds model, contracts, identity mapping, supported binaries; repeatable local setup; baseline builds/tests; decision records | Known failures recorded; end-to-end acceptance checklist agreed; named owners and capacity assigned | Product + technical lead |
| M1: Durable trading core | Weeks 2–4 | Safe fixed-point math, market isolation, stable IDs, durable matching/replay, serving ledger persistence, reservation accounting, settlement and cancellation workflows, durable idempotency | M0; API-driven deposit → reserve → fill → settle → cancel flow passes; crash/retry tests show no lost accepted commands, duplicate postings or stranded completed-order reserves | Exchange backend lead |
| M2: Connected trading product | Weeks 5–7 | Authenticated gateway/private reads, sequenced market-data service, reconnect recovery, trading screen, history, fees, bounded immediate orders and Solana Devnet wallet funding | M1 contracts and events; two users complete trading through UI and see reconciled state; user A cannot access or cancel user B's private orders | Frontend + API leads |
| M3: Release hardening | Weeks 8–10 | CI, staging, metrics, load/soak tests, backups and restore, market halt, security fixes, market-maker simulator, operational runbooks, Devnet funding and storage-loss recovery drills | M1–M2; technical KPI gates pass on documented hardware; restore and incident drills completed; no unresolved critical/high security findings | Infrastructure + QA leads |
| M4: Private spot beta | Weeks 11–12 | Invite cohort, onboarding and support, instrument activation/retention, review liquidity and failures | M3; technical gates hold during 14-day beta; product targets reviewed and usability problems prioritized | Product + operations |
| M5: Real-money spot readiness | Estimate after custody decision | Harden the existing Solana Devnet funding adapter for mainnet: confirmations, withdrawals, approvals/key controls, storage-node-loss durability, reserve reconciliation, external security review, operating/jurisdiction review | Spot beta accepted; funding, reconciliation and custody failure drills pass; explicit release decision with exposure limits | Product + security + operations |
| M6: Perpetuals test-funds MVP | Separate estimate after design | Positions/PnL, margin, oracle/index/mark, funding, liquidation, loss waterfall/backstop, risk UI and stress suite | Durable spot foundation and approved risk specification; deterministic accounting and extreme-market stress gates pass before any real collateral | Risk + exchange leads |

Frontend prototypes can proceed during M1 against agreed contracts. Production integration depends on durable order/events semantics. Observability and authorization design start in M0–M1; M3 is their verification gate, not their first implementation. M5 and M6 discovery can overlap after spot beta, but real-money perpetuals require both relevant custody and risk gates.

Critical path: market/money semantics → durable command and ledger state → safe settlement/recovery → authorized APIs and live UI → operational evidence → beta.

## KPI scorecard

All targets below are proposed MVP acceptance targets, not current measurements or Hyperliquid benchmarks. Baseline is **unmeasured** for every row. M0 records actual baseline and owners; changes to targets require a documented reason. Correctness/security thresholds are release blockers. Product adoption goals guide iteration and do not override technical gates.

| KPI | Target / gate | Measurement and window | Owner |
| --- | --- | --- | --- |
| Accounting integrity | Zero unbalanced postings, unauthorized negative balances or unexplained reconciliation differences | Assert per-asset balanced journal entries and reservations; reconcile all fills/fees/faucet events every minute during 24-hour soak and 14-day beta | Ledger |
| Duplicate safety | Zero duplicate orders or financial effects | Replay 10,000 duplicate/concurrent commands, including filled/cancelled orders and process restarts; check stable original responses and payload-conflict rejection | Exchange QA |
| Recovery correctness | Zero acknowledged commands lost in tested failure domain; recover service within 5 minutes | At least 20 crash/restart scenarios across reserve, match, settle and cancel; compare replayed state and journal; report process-failure and storage-failure scope separately | Backend + infrastructure |
| Order/cancel latency | p95 ≤ 150 ms; p99 ≤ 300 ms | Gateway ingress to durable acknowledgement, measured separately for place/cancel at target load; report business rejections separately and count unexpected errors | Backend |
| Throughput | Sustain 100 order commands/sec and 100 cancel commands/sec for 60 minutes, with 500 concurrent WebSocket clients | Fixed reproducible mix of fills, partial fills and resting orders; measure both latency and backlog on documented hardware/dataset; exclude fixture loading | Performance QA |
| Settlement lag | p99 ≤ 1 second; no unexplained backlog older than 5 seconds | Committed fill time to committed ledger posting; continuously during load test and beta; alert/halt policy for breaches | Ledger |
| Market-data freshness | p95 ≤ 250 ms from committed event to client receipt; no silently missed sequence gaps | Instrument same-region test clients at target load; measure reconnect snapshot recovery ≤ 5 seconds in controlled network tests | Market data |
| API availability | ≥ 99.9% over the 14-day beta | One-minute authenticated synthetic order/read/cancel probes; successful eligible probes / all scheduled probes, including maintenance; failed/unrun probes count as unavailable | Infrastructure |
| Unexpected API errors | < 0.1% | Unexpected server errors/timeouts divided by eligible requests over load test and beta; validation/auth/business rejections reported separately | API |
| Account isolation | Zero unauthorized cross-account operations or private data disclosures in suite | Positive and negative tests for every private route/topic, forged identity, expired token and role boundaries on each release | Security/QA |
| Release safety | Zero unresolved critical/high security findings; all mandatory trading scenarios pass | Review dependency/auth/secret/abuse findings and acceptance suite each release; do not use line coverage as a substitute | Technical lead |
| Liquidity readiness | Two-sided quotes ≥ 95% of eligible sampled time; spread ≤ 30 bps and ≥ $1,000 test notional per side within 50 bps | Five-second samples over 24-hour simulation and beta; define mid/reference and exclude declared halts from liquidity denominator; report halts separately | Liquidity/operations |
| Activation | ≥ 60% of invited users complete first trade within 24 hours of first sign-in | First 30 invited non-staff users; activated / signed-in invited users, with sample count shown | Product |
| Time to first trade | Median ≤ 5 minutes | First sign-in to first filled trade among activated non-staff beta users; report failures separately | Product |
| Week-one retention | ≥ 30% | Users who trade again on days 7–13 / activated users with a full 14-day observation window; exclude staff/bots | Product |

Use one test market for the initial load baseline. Record market configuration, fixture book depth, account count, order mix, machine resources, database configuration, client region and software revision with every performance report. Re-run isolation and aggregate capacity checks before enabling a second market. Simulator volume validates behavior only; it is not evidence of customer demand or genuine liquidity.

## Detailed execution backlog

The [AI-friendly execution backlog](backlog/README.md) decomposes every phase M0–M6 into stable epic, main-task and subtask IDs, with dependencies, deliverables, acceptance criteria and required evidence. It includes 25 epics, 50 main tasks and 150 subtasks. Use that backlog for implementation assignments and progress; this plan remains the source for scope, KPI definitions and milestone estimates. All detailed work starts as not accepted until verified, even when related component code already exists.

## First prioritized backlog

| ID | Priority | Work item | Acceptance evidence | Phase |
| --- | --- | --- | --- | --- |
| S-01 | P0 | Select supported service binaries and reproducible setup | Fresh checkout startup and build/test report; failing baseline cases recorded | M0 |
| S-02 | P0 | Define markets, numeric units and order contract | Tick/lot/notional/overflow/rounding and unsupported-order tests; server-owned market config | M0–M1 |
| S-03 | P0 | Enforce isolated markets and stable account/order/trade IDs | Cross-market orders cannot match; public order ID works for get/cancel; identity mapping documented | M1 |
| S-04 | P0 | Connect durable ledger and matching recovery | Restart preserves accepted state and deduplication; transactional journal invariants pass | M1 |
| S-05 | P0 | Implement durable reserve/match/settle/cancel workflow | Full and partial fill, cancel/fill race, rejection, timeout and crash matrix passes; reconciled reservations | M1 |
| S-06 | P0 | Enforce exchange authentication and ownership | Cross-user negative suite; internal gRPC restricted; faucet/admin operations authorized | M1–M2 |
| S-07 | P1 | Implement supported order types, fees and self-trade prevention | Deterministic examples including capped execution and unfilled remainder release | M2 |
| S-08 | P1 | Deliver live and historical data | Sequence-gap recovery, private subscriptions and projection freshness tests | M2 |
| S-09 | P1 | Build trading interface | Two-user browser acceptance flow; pending, rejected, stale and disconnected states demonstrated | M2 |
| S-10 | P1 | Add operational controls and evidence | CI, alerts, market halt, restore, load/soak and incident exercise reports | M3 |
| S-11 | P1 | Recruit and run measured beta | Cohort dashboard, feedback log, KPI review and next-phase recommendation | M4 |

## Risks and decisions

| Decision / risk | Proposed position or mitigation | Resolve by |
| --- | --- | --- |
| Initial product | Spot first, then perpetuals — confirmed by user | Decided |
| Initial funds and audience | Confirmed 2026-10-17: SOL/USDC, Solana-only test-network funding plus isolated mock trading, invite-only cohort (DR-0009/0010); cohort size and mock faucet amounts remain U-05/U-06 | Decided; details by M2/M4 |
| Custody / settlement ambition | Decide Solana custody/signing and deposit attribution before M2-E05; revalidate for mainnet at M5. Ethereum, fiat and custom-chain work are outside scope | Before M2-E05; revalidate M5 |
| Team capacity | Ali Ahmadi, 40 hours/week total (DR-0006); re-estimate the multi-person schedule for solo delivery | Capacity decided; estimates pending |
| Inconsistent distributed outcomes | Durable workflow state, inbox/outbox, reconciliation and failure injection; never release on ambiguous timeout alone | M1 |
| Empty markets | Seed simulation with explicit test liquidity; obtain liquidity-provider commitments before real trading | M3 / M5 |
| Premature service fragmentation | Core microservices with clear ownership; keep noncritical application modules together initially | M0 |
| Frontend fragmentation | One modular frontend; reconsider microfrontends when team/release needs justify them | Decided as proposal |
| False progress signals | Require acceptance evidence; distinguish component code, deployed behavior and measured production readiness | Every review |

## Definition of MVP completion

The spot test-funds MVP is complete when M0–M4 acceptance gates, including Devnet deposit/trade/withdrawal and documented storage-loss recovery, pass, the full user journey works in staging/beta, balances and orders survive tested failures, all technical release KPIs hold, and owners can operate/recover the system using documented procedures. Review adoption KPIs with their sample sizes and agree follow-up improvements. Do not equate MVP completion with real-money readiness or Hyperliquid feature parity.

Weekly review: update milestone state, link acceptance evidence, review KPI trends and incidents, record scope changes and choose the next highest-priority blocker. Before each release, verify money correctness, authorization, recovery and market halt evidence.

See [architecture and reference sources](ARCHITECTURE.md) and [repository assessment](CURRENT_STATE.md).

Durability policy DR-0011 resolves U-07: zero acknowledged-order loss for process crashes with intact storage; storage-loss restore may lose recent beta activity, with explicit RPO/RTO targets and measured evidence (U-13). Storage-node-loss protection for acknowledged orders and financial records is mandatory before real money. The expanded Devnet scope requires re-estimation at Ali's 40 hours/week capacity.
