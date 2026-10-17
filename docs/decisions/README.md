# Decision register

Created 2026-10-17 by task [M0-E01-T01](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e01-t01). This is the single register for Scorpius scope and design decisions. IDs are stable. When a decision changes, add a new record that supersedes the old one; do not edit the old outcome.

Status values:
- **Confirmed**: the repository owner has explicitly agreed to it.
- **Proposed**: it is written in a planning or spec document but has not been agreed.
- **Unresolved**: a decision is required and has not been made.

Ali Ahmadi holds all accountable roles, with **40 hours/week total shared across roles** (DR-0006). Role names below identify responsibilities, not additional people. See [ownership](../planning/ownership.md).

## Confirmed decisions

| ID | Decision | Scope | Decided by | Date | Source |
| --- | --- | --- | --- | --- | --- |
| DR-0001 | Spot trading first; perpetuals follow spot acceptance | Roadmap order | Repository owner | 2026-10-16 | [MVP plan](../MVP_PLAN.md) |
| DR-0002 | The first and only initial market is **BTC/USDT** (base BTC, quote USDT) | Spot MVP, M1–M4 | Repository owner | 2026-10-17 | M0 execution request |
| DR-0003 | Beta balances are **simulated test funds credited by a faucet**. There is no custody, no external deposit and no withdrawal, and test balances have no monetary value | Spot MVP, M1–M4 | Repository owner | 2026-10-17 | M0 execution request |
| DR-0004 | The beta audience is an **invite-only cohort** | M4 | Repository owner | 2026-10-17 | M0 execution request |
| DR-0005 | M0 records owners as roles; every named person and capacity entry stays an explicit `unassigned` blocker until provided | M0 | Repository owner | 2026-10-17 | M0 execution request |
| DR-0006 | Ali Ahmadi holds every project role, with 40 hours/week total shared across all roles. Supersedes the unassigned-person/capacity outcome in DR-0005. No second engineer or independent reviewer is implied | All phases; resolves U-08 | Ali Ahmadi | 2026-10-17 | User staffing and capacity confirmation |
| DR-0007 | Spot base maker fee 0.040% (400 ppm); spot base taker fee 0.070% (700 ppm) | Spot trading, including simulated beta fee calculations | Ali Ahmadi | 2026-10-17 | User fee instruction |
| DR-0008 | Perpetual base maker fee 0.015% (150 ppm); base taker fee 0.045% (450 ppm). Higher-tier maker fees may reach zero or negative rebates, but eligibility, thresholds and rebate amounts remain undefined | Future perpetuals; tier implementation deferred | Ali Ahmadi | 2026-10-17 | User fee instruction |
| DR-0009 | Replace initial BTC/USDT with **SOL/USDC** (base SOL, quote USDC). Supersedes DR-0002; old evidence remains historical | Spot MVP | Ali Ahmadi | 2026-10-17 | User market clarification |
| DR-0010 | Solana-only crypto-wallet funding; no Ethereum or fiat rails. MVP includes mock-data development and test-network wallet deposit/withdrawal verification before real assets. Supersedes DR-0003's prohibition of all external transfers, but preserves the no-real-money MVP boundary | M0–M4 test-network integration; M5 mainnet gate | Ali Ahmadi | 2026-10-17 | User funding scope and Solana-only clarification |
| DR-0011 | Beta acknowledged orders survive application/database process crashes with intact durable storage. Storage node/zone loss may lose recent test activity; backup restoration must document/test RPO and RTO. Before real money, define and verify storage-node-loss protection for acknowledged orders and financial records | Resolves U-07 policy; recovery evidence still required | Ali Ahmadi | 2026-10-17 | User durability instruction |
| DR-0012 | The six M0 deliverables (M0-E01-T01, M0-E01-T02, M0-E02-T01, M0-E02-T02, M0-E03-T01, M0-E03-T02) are approved, including the SOL/USDC market and Solana Devnet scope revision (AC-M0-05), subject to DR-0013–DR-0015. This is planning approval only: it is not implementation or test evidence for any later task or scenario | M0 | Ali Ahmadi | 2026-10-17 | User M0 approval |
| DR-0013 | Review-policy exception: for M0 planning documents only, Ali Ahmadi's review is sufficient without another human reviewer. It does not waive independent review of money, matching or security implementation, or of real-money release readiness | M0 planning documents; partially resolves U-11 | Ali Ahmadi | 2026-10-17 | User M0 approval |
| DR-0014 | SOL/USDC market parameters: SOL 9 decimals, USDC 6 decimals, price tick 0.01 USDC, quantity lot 0.0001 SOL, minimum order notional 10 USDC. Confirms those parts of DR-0110; the absolute price bounds and maximum order size stay proposed | Spot MVP; partially resolves U-04 | Ali Ahmadi | 2026-10-17 | User M0 approval |
| DR-0015 | Spot fees are charged in USDC at maker 0.040% and taker 0.070% (DR-0007). Fees are calculated cumulatively per order and liquidity role and rounded up to one USDC atomic unit; each fill charges only the increment. Confirms DR-0111. Perpetual rebate tiers remain deferred (U-12) | Spot trading; resolves U-03 | Ali Ahmadi | 2026-10-17 | User M0 approval |
| DR-0016 | SOL/USDC absolute price bounds 1.00–10,000,000.00 USDC (100–1,000,000,000 ticks) and maximum order size 1,000.0000 SOL (10,000,000 lots). These are validation limits, not reference prices. Completes DR-0110 together with DR-0014 | Spot MVP; resolves U-04 | Ali Ahmadi | 2026-10-17 | User M1 planning answer (approve proposed bounds) |
| DR-0017 | Supported order semantics are confirmed as proposed in DR-0101: limit GTC, price-capped IOC, cancel and partial fills; every other type (including market orders without a price cap, and FOK) is rejected explicitly with `unsupported_order_type`. Until IOC execution is implemented by M2-E02-T01, the serving path also rejects IOC with `unsupported_order_type` | Spot MVP; confirms DR-0101 | Ali Ahmadi | 2026-10-17 | User M1 planning answer (approve DR-0101 semantics) |

## Proposed decisions (awaiting accountable review)

| ID | Proposal | Owner role | Decide by | Source |
| --- | --- | --- | --- | --- |
| DR-0101 | Confirmed by DR-0017. Supported order semantics: limit GTC, price-capped IOC, cancel and partial fills. Every other order type (including market orders without a price cap) is rejected explicitly | Exchange technical lead | Before M1-E01-T01 | [Spot contract](../specs/spot-mvp.md#5-supported-order-semantics) |
| DR-0102 | Off-chain microservices. Postgres is authoritative for money and accepted orders; Redis is only a disposable cache; no chain, bridge or consensus work | Technical lead | Before M1 | [Architecture](../ARCHITECTURE.md) |
| DR-0103 | Exchange identity reuses the existing Supabase authentication. Each application user maps to exactly one Scorpius trading account | Technical lead + API lead | Before M1-E01-T02 | [Markets, money and identity](../specs/markets-money-identity.md#4-identity-and-public-ids) |
| DR-0104 | Imported portfolio data is never treated as spendable exchange balance | Product + ledger | Before M1 | [MVP plan](../MVP_PLAN.md#outcome-and-scope) |
| DR-0105 | One modular Next.js frontend; no microfrontends for the MVP | Frontend lead | Before M2-E04-T01 | [Architecture](../ARCHITECTURE.md#frontend-decision) |
| DR-0106 | Historical proposal, superseded for active planning by DR-0110. BTC/USDT market parameters: tick 0.01 USDT, lot 0.0001 BTC (so one tick × one lot = 1 USDT atomic unit), minimum notional 10 USDT, price band 1–10,000,000 USDT, maximum order 1,000 BTC | Exchange technical lead | Before M1-E01-T01 | [Markets, money and identity](../specs/markets-money-identity.md#3-solusdc-market-configuration) |
| DR-0109 | Historical USDT-specific proposal, replaced for active planning by DR-0111. Fees are always charged in the quote asset (USDT), as integer parts-per-million rates, rounded up per order and liquidity role | Exchange technical lead + product | Before M2-E02-T02 | [Markets, money and identity](../specs/markets-money-identity.md#5-fees-and-reservations) |
| DR-0107 | Historical BTC/USDT faucet proposal; inactive for SOL/USDC until U-06 is resolved. Faucet grant: 10,000 USDT and 0.1 BTC once per account, re-grant only by an audited operator action; no user-chosen amounts | Product + exchange lead | Before M2-E01-T02 | [Spot contract](../specs/spot-mvp.md#3-test-funds-policy) |
| DR-0108 | Web only, desktop browser first; native mobile deferred | Product | Before M2-E04-T01 | [MVP plan](../MVP_PLAN.md) |
| DR-0110 | Confirmed by DR-0014 (decimals, tick, lot, minimum notional) and DR-0016 (price bounds and maximum order). SOL/USDC configuration: SOL 9 decimals, USDC 6; tick 0.01 USDC, lot 0.0001 SOL, minimum notional 10 USDC. Absolute price bounds and max order were proposed as 1–10,000,000 USDC and 1,000 SOL (confirmed unchanged by DR-0016); these are validation limits, not live market reference prices. Supersedes DR-0106 for review | Ali Ahmadi | Before M1-E01-T01 | [Money spec](../specs/markets-money-identity.md#3-solusdc-market-configuration) |
| DR-0111 | Confirmed by DR-0015. Spot fees charged in quote asset USDC using the existing proposed per-order/per-role cumulative ceiling rule. Replaces DR-0109's USDT-specific proposal; rates remain DR-0007 | Ali Ahmadi | Before M2-E02-T02 | [Fee schedule](../specs/fee-schedule.md) |
| DR-0112 | Use Solana Devnet for application-level wallet testing; separate mock, Devnet and mainnet ledger environments. Credit deposits only after verified finalized success; test wallet funding for native SOL and allowlisted Devnet USDC | Ali Ahmadi | Before M2-E05-T01 | [Funding foundation](../specs/solana-funding.md) |

## Unresolved decisions

| ID | Question | Owner role | Due | Blocks |
| --- | --- | --- | --- | --- |
| U-01 | Solana custody/signing and deposit attribution model (operator/provider custody versus program-controlled escrow); wallet funding alone does not select non-custodial settlement | Ali Ahmadi | Before M2-E05-T01; revalidate before M5 | Devnet adapter design and mainnet readiness |
| U-02 | Self-trade prevention scope (account, user or account group) and action (cancel resting, cancel incoming or both) | Exchange technical lead | Before M2-E02-T02 | Self-trade tests, fee accounting |
| U-05 | Cohort size, selection criteria, and how staff and bots are excluded from KPIs | Product | Before M4-E01-T01 | Activation and retention denominators |
| U-06 | SOL/USDC mock faucet amounts, limits and reset policy; old BTC/USDT grant DR-0107 no longer applies; mock grants cannot fund Devnet withdrawals | Product + exchange lead | Before M2-E01-T02 | Faucet isolation, beta communications |
| U-09 | Beta terms stating that test balances have no value and may be reset | Product | Before M4-E01-T01 | Invitations |
| U-10 | Whether a cancel-all or dead-man's-switch endpoint is part of the MVP | Exchange technical lead + product | Before M2-E02-T01 | API scope |
| U-11 | Partially resolved by DR-0013 (exception for M0 planning documents only). Still open: how the author-not-only-reviewer rule is satisfied for money, matching and security implementation and for real-money release readiness; role duplication does not create a second reviewer | Ali Ahmadi | Before acceptance requiring independent review | Money, matching and security implementation acceptance; M5 |
| U-12 | Perpetual maker tier thresholds, eligibility, zero/negative rates, rebate funding and accounting; deferred beyond initial spot MVP | Ali Ahmadi (product + risk) | Before enabling perpetual fee tiers | Perpetual tier implementation |
| U-13 | Concrete storage-loss beta RPO/RTO targets, backup frequency/retention and restore drill acceptance; mainnet durability design remains an M5 gate | Ali Ahmadi | Before M3-E04-T01 | Storage-loss recovery acceptance |

## Resolved open decisions

| ID | Resolution | Decision | Date |
| --- | --- | --- | --- |
| U-07 | Process-crash durability required; storage-loss backup recovery may lose recent beta activity. Stronger storage-node-loss protection required before real money | DR-0011 | 2026-10-17 |
| U-08 | Ali Ahmadi owns all roles; capacity is 40 hours/week total, shared rather than counted once per role. Detailed weekly allocation is scheduled from this pool | DR-0006 | 2026-10-17 |
| U-03 | Spot fees in USDC at 400/700 ppm, cumulative per order and liquidity role, rounded up, incremental per fill. Perpetual tier parameters continue as U-12 | DR-0007, DR-0015 | 2026-10-17 |
| U-04 | SOL/USDC decimals, tick, lot and minimum notional (DR-0014); absolute price bounds 1–10,000,000 USDC and maximum order 1,000 SOL (DR-0016) | DR-0014, DR-0016 | 2026-10-17 |

The M0 approval (DR-0012) accepts the M0 specifications as planning contracts. U-04 was resolved afterwards by DR-0016, and the order semantics were confirmed by DR-0017; neither decision is implementation or test evidence. The M0 approval does not approve U-01 custody and signing, U-13 storage-loss targets, or the still-proposed records above. It is not implementation or test evidence: every later scenario in the [acceptance matrix](../planning/acceptance-matrix.md) still needs its own evidence, and money, matching and security implementation still needs independent review (U-11).
