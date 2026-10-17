# Spot beta contract

Task: [M0-E01-T01](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e01-t01). Status: `accepted` (2026-10-17) as a planning contract. Reviewer: Ali Ahmadi (approved, DR-0012).

This defines what the first Scorpius release is, who it is for, and what it deliberately leaves out. [MVP plan](../MVP_PLAN.md) owns milestones and KPIs. The [decision register](../decisions/README.md) owns decision status. Numeric units and IDs are in [markets, money and identity](markets-money-identity.md); state transitions are in [order workflow](order-workflow.md).

## 1. Summary

An invite-only private beta of one spot market, **SOL/USDC**, with **separate mock trading and Solana Devnet wallet-funded test environments**. A signed-in user receives test funds and places and cancels limit and price-capped immediate orders. They trade against other participants and test liquidity, see a live book and trades, and can inspect balances, orders and fills. Accepted state survives restarts. No real assets are involved. Devnet deposits and withdrawals are part of the MVP funding foundation; mock faucet balances cannot be withdrawn or converted into Devnet-backed balances. See [Solana funding](solana-funding.md).

## 2. Assumption inventory

| # | Assumption | Status | Source | Notes |
| --- | --- | --- | --- | --- |
| A1 | Spot before perpetuals | Confirmed | DR-0001 | |
| A2 | First market is SOL/USDC | Confirmed | DR-0009 | Second market only after isolation tests pass (MVP plan) |
| A3 | Mock faucet and separate Devnet wallet-funded testing | Confirmed scope | DR-0010 | SOL/USDC mock amounts remain U-06; Devnet technical policy DR-0112 is proposed |
| A4 | Solana-only wallet deposits/withdrawals on test network; no mainnet funds | Confirmed scope | DR-0010 | Custody/signing choice U-01 is now needed before adapter implementation |
| A5 | No test balance has real monetary value; only reconciled Devnet-backed balances can leave for Devnet wallets | Scope confirmed; isolation design proposed | DR-0010 / DR-0112 | Mock funds never become externally backed funds; beta wording U-09 |
| A6 | Audience is invite-only | Confirmed | DR-0004 | Cohort size and selection are U-05; KPI plan uses the first 30 invited non-staff users |
| A7 | Supported orders: limit GTC, price-capped IOC, cancel, partial fills | Confirmed | DR-0101 / DR-0017 | IOC execution is M2-E02-T01; until then the serving path rejects IOC with `unsupported_order_type` |
| A8 | Off-chain services; Postgres is authoritative; Redis is cache only | Proposed | DR-0102 | Current serving binaries are in-memory ([runtime map](../services/runtime-map.md)) |
| A9 | Identity reuses Supabase auth; one user maps to one trading account | Proposed | DR-0103 | Gateway rejects `user_id` in bodies; trusted-test header maps to `account_id` when `SCORPIUS_TRUSTED_TEST_IDENTITY=1`. JWT verification is M2-E01-T01 |
| A10 | Portfolio imports are never spendable | Proposed | DR-0104 | |
| A11 | Spot maker 0.040%; taker 0.070%, charged in USDC, cumulative per order and role, rounded up | Confirmed | DR-0007, DR-0015 | U-03 resolved; see [fee schedule](fee-schedule.md) |
| A12 | Self-trade prevention scope and action | Unresolved | U-02 | |
| A13 | Desktop web first; no native mobile | Proposed | DR-0108 | |
| A14 | Test liquidity comes from a labelled simulator / market maker | Proposed | MVP plan M3 | Simulated volume is not evidence of demand |
| A15 | Operators can halt the market and restrict accounts | Proposed | MVP plan scope | Admin authorization in [security boundaries](security-boundaries.md) |
| A16 | Process-crash durability with intact storage; storage-loss restore may lose test activity | Confirmed policy | DR-0011 | U-07 resolved; concrete storage-loss RPO/RTO targets U-13 |
| A17 | Ali Ahmadi holds all roles, 40 hours/week total | Confirmed | DR-0006 | U-08 resolved; solo schedule needs re-estimation |

## 3. Test-funds policy

- A **faucet grant** is a ledger posting with reason `faucet_grant`, a stable grant ID and the receiving account. It goes through the same balanced journal as every other posting. It is not a direct balance edit.
- Mock SOL/USDC grant amounts remain U-06. The previous BTC/USDT grant proposal is superseded; do not reinterpret old amounts as SOL. Users cannot choose arbitrary grants. Additional grants require an audited operator action.
- The faucet is idempotent per (account, grant ID): retries never credit twice.
- Faucet credits are clearly labelled in history as test funds. They count toward the accounting-integrity reconciliation like any other posting.
- Mock trading has no withdrawal path. A separate Devnet environment accepts verified wallet deposits and permits reconciled Devnet withdrawals; no fiat or Ethereum funding. Never share books or balances across mock, Devnet and mainnet environments.
- The current unauthenticated `POST /ledger/deposit` gateway route is a development tool and must not be reachable in the beta ([security boundaries](security-boundaries.md#4-faucet-and-operator-isolation)).
- Whether and how balances may be reset during the beta is U-06; any reset is an audited operation and is announced to the cohort.

## 4. Audience and access

- Invite-only. Access requires a signed-in identity that is on the invite list. Uninvited users see a "not invited" state and get no faucet.
- Staff, bots and the liquidity simulator are tagged accounts, excluded from product KPIs (U-05).
- Every account has the same permissions. There are no API trading keys in the MVP: the browser session is the only trading credential. Operators use a separate role.

## 5. Supported order semantics

| Capability | Behavior | Notes |
| --- | --- | --- |
| Limit, GTC | Matches at the limit price or better; any remainder rests on the book until filled or cancelled | Default order type |
| Price-capped IOC ("immediate" in the UI) | Matches immediately up to a required limit price; any unfilled remainder is cancelled and its reservation released; it never rests | The UI may label it "market" only if it always sends a cap |
| Partial fill | An order can fill across multiple trades; each fill has its own stable fill ID | |
| Cancel | Owner cancels the resting remainder of their own open order; filled quantity is final | Cancelling an unknown, foreign or already-final order gets a defined result ([examples](markets-money-identity.md#7-order-and-cancel-examples)) |
| Price-time priority | Best price first; equal prices fill in acceptance order | |
| Fees | Charged on each fill according to the versioned schedule (DR-0015) | Fee reserve rules in the money spec |

Explicitly rejected with `unsupported_order_type`: market orders without a price cap, FOK, post-only/ALO, stop and trigger orders, TWAP, reduce-only, iceberg, modify/replace (cancel and place a new order instead) and leverage/margin. Cancel-all is undecided (U-10).

## 6. First user journey

| Step | User action | System result | Visible states |
| --- | --- | --- | --- |
| 1 | Opens invite link and signs in | Session verified; trading account created or found (one per user) | Signed out, not invited, signed in |
| 2 | Claims test funds | One mock SOL/USDC faucet grant posted (amounts pending U-06); in Devnet mode, balances follow verified wallet deposits | Grant pending, granted, already granted |
| 3 | Opens SOL/USDC | Book snapshot and recent trades load, then live updates | Loading, live, stale, disconnected and reconnecting |
| 4 | Places a limit buy below the best ask | Funds reserved; order accepted and resting; available balance drops | Submitting, accepted, rejected (with reason), outcome unknown |
| 5 | Places an order that crosses the book | Fills fully or partially; fills appear in history | Partially filled, filled, settlement pending, settled |
| 6 | Cancels the remaining open order | Remainder removed; its unused reservation released | Cancel pending, cancelled, cancel rejected (already filled) |
| 7 | Reviews history | Orders, fills with fees, and balance movements reconcile with the visible balance | |

Time-to-first-trade is measured from step 1 to the first fill in step 5.

## 7. Launch boundaries

In scope: the "Included in spot MVP" column of the [MVP plan](../MVP_PLAN.md#outcome-and-scope), limited to the single SOL/USDC market and the order semantics above. The plan also defines the exit gates G-M0 to G-M4.

In scope additionally: Solana Devnet wallet connect/link, verified deposits, withdrawal lifecycle, external reconciliation and recovery tests under [the funding specification](solana-funding.md).

Out of scope for this release: real/mainnet funds and their custody; fiat and Ethereum rails; additional markets before isolation tests pass; margin, leverage and perpetuals; advanced order types; API keys and programmatic trading accounts; fee tiers, referrals and rewards; native mobile apps; on-chain settlement, a custom chain or a bridge; exchange-specific AI features; microfrontends.

## 8. Required error and failure states

Every API response and UI state must distinguish these cases. Proposed HTTP mapping:

| Case | Code | HTTP | Client expectation |
| --- | --- | --- | --- |
| Not signed in / expired session | `unauthenticated` | 401 | Re-authenticate; nothing was executed |
| Not invited / account restricted | `forbidden` | 403 | No action possible |
| Malformed request, wrong units, unknown market | `invalid_request`, `unknown_market` | 400 | Fix input |
| Price off tick, quantity off lot, below minimum notional, outside price band | `invalid_price_tick`, `invalid_quantity_lot`, `below_min_notional`, `price_out_of_band` | 400 | Fix input; no funds reserved |
| Unsupported order type or time-in-force | `unsupported_order_type` | 400 | |
| Insufficient available balance (including fee reserve) | `insufficient_balance` | 422 | No funds reserved |
| Same idempotency key, same payload | — | Original status | Original response returned unchanged |
| Same idempotency key, different payload | `idempotency_conflict` | 409 | Nothing executed |
| Order not found, or owned by another account | `order_not_found` | 404 | The two cases are indistinguishable |
| Cancel of an order that is already filled or rejected | `order_not_open` | 409 | Final state included in response |
| Cancel of an order that is already cancelled | — | 200 | Same final state as the first cancel; nothing released twice |
| Market halted | `market_halted` | 503 | Cancels are still accepted while halted unless an operator blocks them explicitly |
| Rate limited | `rate_limited` | 429 | Retry after the indicated delay; cancels have a separate allowance |
| Outcome unknown (internal timeout after the request was durably recorded) | `outcome_pending` | 202 | Query the order by its returned ID; do not resubmit with a new key |
| Settlement pending after fill | order status `settlement_pending` | 200 | Balances update when settled |
| Market data stale or disconnected | UI state | — | Show stale indicator; resubscribe and reload snapshot |
| Faucet already granted | `faucet_already_granted` | 409 | |
| Internal failure before durable recording | `unavailable` | 503 | Safe to retry with the same key |

## 9. Unresolved decisions

Tracked with owner roles and due milestones in the [decision register](../decisions/README.md#unresolved-decisions): U-01 custody, U-02 self-trade prevention, U-03 fees (resolved by DR-0015), U-04 market parameters (resolved by DR-0014 and DR-0016), U-05 cohort, U-06 faucet amounts and resets, U-07 durability policy (resolved by DR-0011), U-13 storage-loss recovery targets, U-08 owners and capacity (resolved by DR-0006), U-09 beta terms, U-10 cancel-all, U-11 independent review for implementation (M0 planning exception DR-0013).
