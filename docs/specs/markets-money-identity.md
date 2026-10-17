# Markets, money and public identities

Task: [M0-E03-T01](../backlog/M0_SCOPE_AND_BASELINE.md#m0-e03-t01). Status: `accepted` (2026-10-17) as a planning contract. Reviewer: Ali Ahmadi (approved, DR-0012). It builds on the [spot contract](spot-mvp.md) and the [runtime map](../services/runtime-map.md), both also accepted. Acceptance does not make any implementation accepted; M1-E01 still needs its own evidence and independent money review (U-11).

This document defines the units, precision, arithmetic and identifiers that every Scorpius service and client must use. Market parameters are confirmed by DR-0014 (decimals, tick, lot, minimum notional) and DR-0016 (absolute price bounds and maximum order size), which together resolve U-04. The fee policy is confirmed by DR-0015. See the [decision register](../decisions/README.md); changing a parameter does not change the rules. Implementation belongs to M1-E01-T01 (numeric and market configuration) and M1-E01-T02 (identities and isolated books).

## 1. Current code versus this contract

| Topic | Current code (M1-E01, in-process) | Contract |
| --- | --- | --- |
| Amount type | `Money` uses `checked_add`/`checked_sub`/`checked_mul` (`MoneyError`). Serving path uses `PriceTicks`, `QtyLots`, `AtomicAmount` with checked `i128` intermediates ([numeric.rs](../../apps/scorpius/crates/core/src/numeric.rs), [money.rs](../../apps/scorpius/crates/core/src/money.rs)) | Integer atomic units per asset; price in ticks; quantity in lots; checked `i128` intermediates |
| Price × quantity | Gateway and matching both call `scorpius_core` (`notional`, `buy_reserve`, `sell_reserve`). Example 7.1 reserves **975,682,501** quote atomic units. Baseline D3 is fixed in-process | One formula, `notional = price_ticks × qty_lots × notional_unit`, exact by construction |
| Market identity | Numeric `market_id` from [config/markets.toml](../../apps/scorpius/config/markets.toml); unknown IDs rejected | Server-registered numeric `market_id`; the symbol is display only |
| Order identity | Server-allocated `order_id` (`u64`) at matching admission; `client_order_id` scoped per account. Surviving a restart is M1-E03-T01 | Server-allocated `order_id`; client key scoped per account |
| User identity | `account_id` from `AccountDirectory` via `x-scorpius-test-subject` when `SCORPIUS_TRUSTED_TEST_IDENTITY=1`; otherwise 401. Bodies with `user_id`/`account_id` are unknown fields. JWT/Supabase verification is M2-E01-T01 | `account_id` derived from the verified session; request bodies never carry it |
| Assets | Registered numeric `asset_id` in the market config (SOL=3, USDC=4). Ledger gRPC still names assets as strings until M1-E02-T01 | Registered numeric `asset_id`; the symbol is display only |
| Fill identity | `trade_id = "<market_id>-<trade_seq>"` per market engine, in memory. Persistence and restart survival are M1-E03-T01 | `trade_id = <market_id>-<trade_seq>`, persisted by the single market writer |
| Market rules | Versioned `MarketConfig` (tick, lot, bounds, fees) loaded at process start; invalid config refuses to start | Versioned market configuration (section 3) |

Rust documents that `DefaultHasher`'s algorithm "is not specified … and should not be relied upon over releases". Because of that, and because hashing a user-supplied string lets two strings collide into one order, any ID derived by hashing is **prohibited**. The serving matching adapter no longer hashes IDs.

Gateway in-process idempotency is now keyed by `(account_id, client_order_id)` plus a payload fingerprint: a conflicting retry returns 409 `idempotency_conflict` before any reserve (baseline D5 fixed in-process). Durable claims remain M1-E04-T01; keys still reset on process restart.

**Scope revision 2026-10-17:** the code observations above describe the earlier BTC/USDT baseline. Active market design is SOL/USDC (DR-0009). Those historical examples are not a second supported market.

## 2. Units and precision

| Concept | Representation | Rule |
| --- | --- | --- |
| Asset amount | Integer **atomic units** of that asset | `atomic = whole × 10^decimals` |
| SOL | `asset_id = 3`, decimals 9 | 1 atomic unit = 0.000000001 SOL |
| USDC | `asset_id = 4`, decimals 6 | 1 atomic unit = 0.000001 USDC |
| Price | Integer **ticks** of the market's `tick_size` | Quote per one whole base unit |
| Quantity | Integer **lots** of the market's `lot_size` | Base asset |
| Notional | Quote atomic units | `price_ticks × qty_lots × notional_unit` (section 3) |
| Fee rate | Integer parts per million (ppm) | 1,000 ppm = 0.1% |
| Storage and wire integers | `i64` / Postgres `BIGINT`, with `CHECK (amount >= 0)` on balances | JSON carries amounts as decimal strings, never JSON numbers |

API decimal strings follow these rules:
- Plain digits with an optional single `.`. No sign, exponent, whitespace or thousands separator.
- At most as many decimals as the unit allows (price 2, quantity 4, SOL 9, USDC 6). Trailing zeros are allowed.
- **User input is never rounded.** A value that is not an exact multiple of the tick or lot is rejected.

Rounding happens only in fee calculation and in display.

## 3. SOL/USDC market configuration

Confirmed by DR-0014: decimals, `tick_size`, `lot_size` and `min_notional`. Confirmed by DR-0016: `min_price`, `max_price` and `max_quantity`. IDs 1/2 for the old BTC/USDT assets and market 1 remain reserved to avoid reinterpreting historical records; new market 2 uses assets 3/4. Each deployment also namespaces its ledger by environment. Verify actual registry allocations before migrations:

```yaml
market_id: 2
symbol: "SOL/USDC"          # display only
config_version: 1
status: active             # active | halted | closed
base_asset_id: 3           # SOL, 9 decimals
quote_asset_id: 4          # USDC, 6 decimals
tick_size: "0.01"          # USDC; = 10,000 USDC atomic units per whole SOL
lot_size: "0.0001"         # SOL; = 100,000 SOL atomic units
notional_unit: 1           # USDC atomic units per (1 tick x 1 lot)
min_price: "1.00"          # 100 ticks (DR-0016)
max_price: "10000000.00"   # 1,000,000,000 ticks (DR-0016)
max_quantity: "1000.0000"  # 10,000,000 lots (DR-0016)
min_notional: "10.000000"  # 10,000,000 USDC atomic units
fee_schedule_id: 1         # see section 5
```

`notional_unit` is derived, not configured:

```text
notional_unit = (tick in quote atomic units × lot in base atomic units) / 10^base_decimals
              = (10^4 × 10^5) / 10^9 = 1
```

A configuration is valid only if `notional_unit` is a positive integer. The market service refuses to load a configuration that fails this check, which guarantees every notional is exact.

Configuration rules:
- Configuration is server-owned and versioned. Each order records the `config_version` it was admitted under.
- Tick, lot and fee changes take effect only for new orders, and only through an audited change while the market is halted.
- The market writer rejects any command for an unknown or non-active `market_id`.

## 4. Identity and public IDs

| ID | Type and format | Allocated by | Scope and rules |
| --- | --- | --- | --- |
| `asset_id` | `u32` | Asset registry (migration) | Never reused; the symbol is display only |
| `market_id` | `u32` | Market registry (migration) | Never reused; every command names it explicitly |
| `account_id` | `u64`, JSON string | Identity mapping on first authenticated request | One per application user in the MVP (DR-0103); never reused |
| `order_id` | `u64`, JSON string | Order workflow store, a Postgres identity column at durable admission, **before** any reservation | Globally unique; the same value is used by get, cancel, history, events and ledger reservations |
| `client_order_id` | String, 1–64 characters of `[A-Za-z0-9_-]` | Client | Required on place-order requests. Unique per `account_id`; it is the idempotency key for placing an order |
| `trade_id` | String `"<market_id>-<trade_seq>"`; `trade_seq` is a `u64` | Market's single matching writer, persisted with the fill event | Globally unique; settlement deduplicates on it |
| Fill (per participant) | (`trade_id`, `liquidity_role` `maker` or `taker`) | Derived | Each trade has exactly one maker leg and one taker leg |
| Faucet grant | `grant_id`, `u64` | Ledger | Unique per (account, grant); repeated claims never post twice |

**Identity mapping.** The table `account_identities` (`provider`, `subject`, `account_id`, `created_at`) is unique on (`provider`, `subject`) and unique on `account_id`. `provider = "supabase"` and `subject` is the verified token's `sub` (user UUID). The gateway resolves `account_id` from the verified session using an idempotent insert-or-select. It then passes `account_id` to internal services. Internal services never accept identity from client payloads.

Prohibited:
- IDs computed by hashing.
- Display symbols used as identity.
- `user_id` or `account_id` fields in client command bodies. These are rejected as unknown fields.
- Reuse of any retired ID.

## 5. Fees and reservations

**Confirmed spot base rates (DR-0007): maker 400 ppm (0.040%) and taker 700 ppm (0.070%).** See the [fee schedule](fee-schedule.md) for both products. The fee asset (USDC) and the cumulative per-order, per-role ceiling rule are confirmed by DR-0015. The reservation and release rules below are accepted as part of this contract (DR-0012).

- Fees are always charged in the quote asset (USDC).
- A buyer pays the fee on top of the notional. A seller has the fee deducted from proceeds.
- Fee rounding is **up** (ceiling) to one quote atomic unit. To bound the accumulated rounding, the fee is computed cumulatively per (order, liquidity role):
  `fee_to_date(role) = ceil(notional_to_date(role) × rate_ppm(role) / 10^6)`
  Each fill charges `fee_to_date` minus what that role has already been charged.
- Every fill records `fee_schedule_id`, rate, fee asset and the charged amount.

**Reservations.** Funds are reserved at admission against `order_id`:

| Order | Reserved asset | Reserved amount |
| --- | --- | --- |
| Buy (limit or price-capped IOC at limit/cap price `P`) | Quote | `N + ceil(N × max(maker, taker) / 10^6) + 1`, where `N = P_ticks × qty_lots × notional_unit` |
| Sell | Base | `qty_lots × lot_base_atomic` |

The `+ 1` covers the separate rounding of the maker and taker portions. Since `ceil(a) + ceil(b) ≤ ceil(a + b) + 1`, the reservation always covers the worst case. A seller's fee is taken from proceeds; it is always less than proceeds while the rate is below 100%.

Each fill consumes its notional plus fee (buyer) or its base quantity (seller) from the order's reservation. The order's remaining reservation is released only when the order becomes final: filled, cancelled, IOC remainder cancelled, or rejected. That release includes any surplus from price improvement or lower maker fees. A reservation is never released because an outcome is unknown ([order workflow](order-workflow.md)).

## 6. Arithmetic, validation order and overflow

1. Parse decimal strings into integer ticks, lots or atomic units. Wrong format or too many decimals → `invalid_request`, `invalid_price_tick` or `invalid_quantity_lot`.
2. Check bounds: `min_price ≤ price ≤ max_price` (`price_out_of_band`) and `1 ≤ qty_lots ≤ max_quantity` (`quantity_out_of_range`).
3. Compute notional and reservation in `i128` with checked operations. Converting to `i64` must succeed. Any failure → `amount_out_of_range`; this is unreachable with the section 3 bounds (max notional 10^9 × 10^7 = 10^16 atomic units, below 2^63 ≈ 9.22 × 10^18) but must still be enforced.
4. Check `N ≥ min_notional` at the limit or cap price → `below_min_notional`.
5. Reserve. Insufficient available balance → `insufficient_balance`, with nothing reserved.

All money arithmetic in services uses checked operations. The panicking `Money` operators (`+`, `-`, `*` and `assert_eq!` on scale) were removed in M1-E01-T01; callers use `checked_add`, `checked_sub` and `checked_mul`. Balances may never become negative: the ledger rejects such postings and the database `CHECK` constraint enforces it again.

## 7. Order and cancel examples

All examples are for `market_id = 2` with the section 3 parameters, confirmed spot base rates and the confirmed section 5 fee rules. The price-band and maximum-quantity rows in 7.4 use the DR-0016 bounds. Paths are the proposed `v1` gateway API. All requests carry a valid session for the stated account. Prices such as 65,000 are synthetic arithmetic fixtures, not SOL market quotes or recommended trading prices.

### 7.1 Valid limit buy

Account A has 10,000.000000 USDC available.

```http
POST /v1/orders
{"market_id": 2, "client_order_id": "a-0001", "side": "buy", "type": "limit",
 "time_in_force": "gtc", "price": "65000.00", "quantity": "0.0150"}
```

Calculation:
- Price is 6,500,000 ticks; quantity is 150 lots.
- `N = 6,500,000 × 150 = 975,000,000` atomic units (975.000000 USDC).
- Fee reserve is `ceil(975,000,000 × 700 / 10^6) + 1 = 682,501`.
- Reserved: **975,682,501** atomic units (975.682501 USDC).

```http
201 Created
{"order_id": "418", "client_order_id": "a-0001", "market_id": 2, "status": "open",
 "side": "buy", "type": "limit", "time_in_force": "gtc", "price": "65000.00",
 "quantity": "0.0150", "filled_quantity": "0.0000",
 "reserved": {"asset_id": 4, "amount": "975.682501"}, "config_version": 1}
```

Available USDC becomes 9,024.317499.

### 7.2 Fills with price improvement, then completion

Order 418 first takes a resting ask of 0.0100 at 64,990.00 (taker). Its remaining 0.0050 then rests and is later filled at 65,000.00 (maker).

| Step | Notional (atomic) | Fee to date by role | Fee charged | Reservation left |
| --- | --- | --- | --- | --- |
| Admission | — | — | — | 975,682,501 |
| Fill 1, taker: 6,499,000 × 100 | 649,900,000 | taker: ⌈649,900,000 × 700 / 10⁶⌉ = 454,930 | 454,930 | 325,327,571 |
| Fill 2, maker: 6,500,000 × 50 | 325,000,000 | maker: ⌈325,000,000 × 400 / 10⁶⌉ = 130,000 | 130,000 | 197,571 |
| Final (filled): release remainder | — | — | — | 0 (released 197,571 = 0.197571 USDC) |

Result: buyer A receives 0.0150 SOL (15,000,000 atomic). The total debit is 975,484,930 USDC atomic units: 974,900,000 notional plus 584,930 fees. The maker of fill 1 receives 649,900,000 − ⌈649,900,000 × 400 / 10⁶⌉ = 649,640,040 USDC atomic units for 10,000,000 SOL atomic units.

### 7.3 Rounding

Take a single taker fill of 1 lot at 65,000.01 (6,500,001 ticks). The notional is 6,500,001 atomic units (6.500001 USDC). The fee is ⌈6,500,001 × 700 / 10⁶⌉ = ⌈4,550.0007⌉ = **4,551**.

The fill is below the minimum notional on its own, but that's allowed: the minimum applies to the order at admission, not to each fill.

### 7.4 Invalid requests (nothing reserved)

| Request difference from 7.1 | Response |
| --- | --- |
| `"price": "65000.005"` | 400 `invalid_price_tick` |
| `"quantity": "0.00015"` | 400 `invalid_quantity_lot` |
| `"price": "6.5e4"` or `"-65000.00"` | 400 `invalid_request` |
| `"price": "20000000.00"` | 400 `price_out_of_band` |
| `"quantity": "2000.0000"` | 400 `quantity_out_of_range` |
| `"quantity": "0.0001"` (N = 6,500,000 < 10,000,000) | 400 `below_min_notional` |
| `"type": "market"` with no price | 400 `unsupported_order_type` |
| `"time_in_force": "fok"` | 400 `unsupported_order_type` |
| `"market_id": 999` | 400 `unknown_market` |
| `"account_id": "77"` added to body | 400 `invalid_request` (unknown field) |
| Account has 500.000000 USDC available | 422 `insufficient_balance` |
| Market halted | 503 `market_halted` |

### 7.5 Duplicates

| Case | Response |
| --- | --- |
| A repeats 7.1 exactly (same `client_order_id` and payload), including after a service restart | The original `201` body, unchanged, with header `Idempotent-Replayed: true`. No new order and no new reservation |
| A sends `client_order_id: "a-0001"` with `"quantity": "0.0100"` | 409 `idempotency_conflict`, `{"order_id": "418"}`. Nothing executed |
| Account B sends `client_order_id: "a-0001"` | Independent new order for B; keys are scoped per account. Today's gateway would return A's cached response (baseline D5) |
| A's request timed out internally after durable admission | 202 `outcome_pending`, `{"order_id": "418"}`. The client polls `GET /v1/orders/418` or retries with the same key |

### 7.6 Cancellation

| Case | Request | Response |
| --- | --- | --- |
| Cancel after fill 1 only | A: `DELETE /v1/orders/418` | 200 `{"order_id": "418", "status": "cancelled", "filled_quantity": "0.0100", "released": {"asset_id": 4, "amount": "325.327571"}}` |
| Repeat the same cancel | A: `DELETE /v1/orders/418` | 200 with the same final state; nothing released twice |
| Cancel a fully filled order | A: `DELETE /v1/orders/418` after 7.2 | 409 `order_not_open`, `{"status": "filled"}` |
| Cancel unknown order | A: `DELETE /v1/orders/999999` | 404 `order_not_found` |
| Cancel another account's order | B: `DELETE /v1/orders/418` | 404 `order_not_found`, the same body as unknown; attempt recorded in the audit log; order unaffected |
| Read another account's order | B: `GET /v1/orders/418` | 404 `order_not_found` |
| Cancel while matching outcome is unresolved | A: `DELETE /v1/orders/418` | 202 `cancel_pending`; final status is available from `GET` |

## 8. Review checklist

Planning review by Ali Ahmadi, who holds the ledger, matching and API roles (DR-0006), under the M0 planning exception (DR-0013):

- [x] Ledger owner agrees on the reservation formula and the release-at-final rule (DR-0012).
- [x] Matching owner agrees on ticks/lots on the wire into matching and on `trade_seq` allocation (DR-0012).
- [x] API lead agrees on decimal-string encoding, error codes and status codes (DR-0012).
- [x] Ali Ahmadi confirmed spot base maker/taker rates in DR-0007.
- [x] Fee asset and calculation policy confirmed (DR-0015; resolves U-03).
- [x] Market decimals, tick, lot and minimum notional confirmed (DR-0014).
- [x] Absolute price bounds and maximum order size decided (DR-0016; resolves U-04), before numeric validation is implemented.
- [x] Supported order semantics confirmed (DR-0017, confirming DR-0101).
