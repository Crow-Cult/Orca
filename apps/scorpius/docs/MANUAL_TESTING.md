# Manual Testing: Ledger, Events, and OME

Ways to manually query and test the **ledger**, **event store**, and **Order Matching Engine (OME)**.

---

## 1. Database queries (ledger + events)

The ledger and OME write **events** to PostgreSQL. You can inspect them directly.

### Prerequisites

- Test PostgreSQL running with schema applied: `./scripts/test_db.sh up` (container `scorpius-postgres-test`, `127.0.0.1:55432`)
- Note: `SKIP_LEDGER_TEST_CLEANUP=1` is **not implemented**; the ledger integration tests always clean up the `ledger` stream

### Quick summary script

From repo root:

```bash
./scripts/query_ledger_db.sh [scorpius_test|postgres]
```

Default DB is `scorpius_test`. Uses container `scorpius-postgres-test` (override with `SCORPIUS_POSTGRES_CONTAINER`).

The script prints: stream sequences, event counts, ledger events, **balance snapshots**, **order snapshots (order status)**, idempotency keys, and pending transactions.

### Manual SQL (psql)

Connect:

```bash
docker exec -it scorpius-postgres-test psql -U postgres -d scorpius_test
```

Useful queries:

```sql
-- Stream sequences (ledger stream counter)
SELECT stream_id, last_sequence, updated_at FROM stream_sequences;

-- Event counts by category and type
SELECT category, event_type, COUNT(*) FROM events GROUP BY category, event_type;

-- Last 20 ledger events
SELECT sequence, event_type, event_id, created_at
FROM ledger_events
ORDER BY sequence DESC LIMIT 20;

-- One ledger event with full payload
SELECT sequence, event_type, payload
FROM ledger_events
ORDER BY sequence DESC LIMIT 1;

-- Balance read model (from ledger events)
SELECT user_id, asset, available_amount, available_scale, locked_amount, locked_scale
FROM balance_snapshots
ORDER BY user_id, asset;

-- Order status (from matching events; only populated when events are projected)
SELECT order_id, market_id, user_id, side, order_type, price_amount, quantity_amount,
       filled_quantity_amount, status, created_at_ns
FROM order_snapshots
ORDER BY created_at_ns DESC
LIMIT 20;

-- Matching events (OME)
SELECT sequence, event_type, stream_id, created_at
FROM matching_events
ORDER BY sequence DESC LIMIT 20;
```

More examples (replay, idempotency, gaps, monitoring): **`infra/db/migrations/queries.sql`**.

### Getting data into the DB

- **Option A – Integration tests (event-sourced ledger + DB)**
  Run ledger integration tests; they use the real event store and balance read model:

  ```bash
  DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
    cargo test --package ledger --test integration_test
  ```

  Then run `./scripts/query_ledger_db.sh scorpius_test`. Each test cleans up its ledger events, so expect little data after the run (`SKIP_LEDGER_TEST_CLEANUP` is not implemented).

- **Option B – ledger-service**
  `ledger-service` writes the journal, balances, reservations, and settlement receipts to Postgres. It requires `DATABASE_URL` and the database name must end in `_test`. Deposits debit `LEDGER_SOURCE_ACCOUNT` (default `platform-source`). Settlement credits fees to `LEDGER_FEE_ACCOUNT` (default `platform-fees`). **matching-service** also requires `DATABASE_URL` (the name must end in `_test`). Each place or cancel commits the outcome on stream `matching:{market_id}` and one `matching.outbox` row per fill before the response. A restart does not rebuild the live book. The Balance API reads `balance_snapshots`, which `ledger-service` updates for numeric customer accounts.

---

## 2. gRPC (Ledger + OME)

Ledger and matching are exposed via gRPC. You can call them with **grpcurl** (or any gRPC client).

### Ports

| Service        | Address           | Reflection |
| -------------- | ----------------- | ---------- |
| Matching (OME) | `localhost:50051` | Yes        |
| Ledger         | `localhost:50052` | Yes        |

### Start services

```bash
# Terminal 1 – Matching (Postgres; database name must end in _test)
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
  cargo run --package matching-service

# Terminal 2 – Ledger (Postgres; database name must end in _test)
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
  cargo run --package ledger-service
```

### grpcurl examples

List services:

```bash
grpcurl -plaintext localhost:50051 list
grpcurl -plaintext localhost:50052 list
```

**Matching (OME) – PlaceOrder**

- `market_id` is the numeric registry ID (`2` for SOL/USDC).
- Prices are integer **ticks** (0.01 USDC) and quantities integer **lots** (0.0001 SOL). Example 7.1: `65000.00` → `6500000` ticks, `0.0150` SOL → `150` lots.
- `account_id` is resolved by the gateway; grpcurl here is an internal call.
- `client_order_id` is the idempotency key, unique per account. A retry with the same payload returns the original `order_id`.

```bash
grpcurl -plaintext -d '{
  "account_id": 1,
  "client_order_id": "a-0001",
  "market_id": 2,
  "side": "BUY",
  "order_type": "LIMIT",
  "time_in_force": "GTC",
  "price_ticks": 6500000,
  "quantity_lots": 150
}' localhost:50051 exchange.matching.MatchingService/PlaceOrder
```

**Matching – CancelOrder**

Requires the owner `account_id` and `market_id`. Another account's order is reported as not found.

```bash
grpcurl -plaintext -d '{"account_id": 1, "market_id": 2, "order_id": 1}' \
  localhost:50051 exchange.matching.MatchingService/CancelOrder
```

**Matching – GetOrder**

```bash
grpcurl -plaintext -d '{"account_id": 1, "order_id": 1}' \
  localhost:50051 exchange.matching.MatchingService/GetOrder
```

**Matching – GetOrderBook (inspect live orderbook)**

Returns aggregated depth: bids (best first) and asks (best first). **In-memory only** – reflects the current state of the matching service, not the DB.

```bash
grpcurl -plaintext -d '{"market_id": 2}' localhost:50051 exchange.matching.MatchingService/GetOrderBook
```

**Matching – ListRestingOrders (which orders are on the book)**

Requires `market_id`. Returns each resting order (ticks/lots). **In-memory only**.

```bash
grpcurl -plaintext -d '{"market_id": 2}' localhost:50051 exchange.matching.MatchingService/ListRestingOrders
```

**Ledger – Reserve**

```bash
grpcurl -plaintext -d '{
  "request_id": "reserve-order-1",
  "user_id": "1001",
  "asset": "USDT",
  "amount": 10000,
  "scale": 2
}' localhost:50052 exchange.ledger.LedgerService/Reserve
```

**Ledger – Release**

```bash
grpcurl -plaintext -d '{
  "request_id": "reserve-order-1",
  "user_id": "1001",
  "asset": "USDT",
  "amount": 10000,
  "scale": 2
}' localhost:50052 exchange.ledger.LedgerService/Release
```

**Ledger – SettleTrade**

Settlement consumes an existing buyer quote reservation and seller base reservation. `buyer_order_id` and `seller_order_id` are required. Fees are supplied by the caller; the ledger credits `LEDGER_FEE_ACCOUNT` (default `platform-fees`) and does not recompute the ppm schedule. A repeated `trade_id` returns the original receipt.

```bash
grpcurl -plaintext -d '{
  "trade_id": "trade-1",
  "buyer_id": "1001",
  "seller_id": "1002",
  "base_asset": "SOL",
  "quote_asset": "USDC",
  "base_amount": 10000000,
  "base_scale": 9,
  "quote_notional": 649900000,
  "quote_scale": 6,
  "buyer_order_id": 11,
  "seller_order_id": 12,
  "buyer_fee": 454930,
  "seller_fee": 259960
}' localhost:50052 exchange.ledger.LedgerService/SettleTrade
```

Convenience script (same calls via script):

```bash
./scripts/manual_test_grpc.sh
```

Note: **ledger-service** persists to Postgres and rebuilds balances by replaying stream `ledger` on startup. **matching-service** persists each place or cancel to Postgres before it responds. A retry of the same command returns that stored outcome. A restart still clears the live book, because the process does not replay the matching log yet. Omitting `order_id` on reserve uses `request_id` as the reservation key. Release of that reservation must move exactly the unconsumed remainder. A release `request_id` ending in `:release` names the reservation created by the prefix, which is what the gateway sends.

---

## 3. HTTP (Gateway + Balance API)

### Gateway (orders → OME + Ledger)

- **URL:** `http://localhost:8080`
- **Run order:** Start **matching-service** and **ledger-service** first, then the gateway. If the gateway fails to connect, start the other two in separate terminals.

```bash
# Terminal 1 – Matching (port 50051). DATABASE_URL must name a *_test database.
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
  cargo run --package matching-service

# Terminal 2 – Ledger (port 50052). DATABASE_URL must name a *_test database.
DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
  cargo run --package ledger-service

# Terminal 3 – Gateway (port 8080). Trusted-test identity is local-only.
SCORPIUS_TRUSTED_TEST_IDENTITY=1 cargo run --package gateway-service
```

**If you get 404 on `/ledger` or `/ledger/deposit`:** the gateway process was likely started before those routes were added. Stop the gateway (Ctrl+C), then start it again with `cargo run --package gateway-service`. Verify with `curl -s http://localhost:8080/` — you should see JSON listing endpoints including `POST /ledger/deposit` and `GET /ledger`.

**If deposit returns 502 or "insufficient_funds" when placing an order:** (1) **Restart ledger-service** so it runs the version that has the `Deposit` and `GetBalances` RPCs (stop it with Ctrl+C, then `cargo run --package ledger-service`). (2) Start gateway only after matching and ledger are up. (3) Call **deposit first**, then place the order. Check the deposit response: `{"success":true,"reason":""}` means it worked; 502 with a JSON body means the ledger call failed (e.g. ledger not running or old binary without Deposit). Use `curl -s http://localhost:8080/ledger` after depositing to confirm balances.

**Place order** (example 7.1). Identity comes from `x-scorpius-test-subject`, not from the body. Bodies with `user_id` or `account_id` are rejected. `client_order_id` is the idempotency key per account.

```bash
curl -s -X POST http://localhost:8080/orders \
  -H "Content-Type: application/json" \
  -H "x-scorpius-test-subject: user-a" \
  -d '{
    "market_id": 2,
    "client_order_id": "a-0001",
    "side": "buy",
    "type": "limit",
    "time_in_force": "gtc",
    "price": "65000.00",
    "quantity": "0.0150"
  }'
```

A successful buy reserves **975.682501 USDC** (975,682,501 atomic units): notional plus the fee buffer.

**Order status:**

```bash
curl -s -H "x-scorpius-test-subject: user-a" http://localhost:8080/orders/1
```

**Orderbook (bids and asks, aggregated by price):**

```bash
curl -s "http://localhost:8080/orderbook?market_id=2"
```

**Resting orders (the caller's orders on the book):**

```bash
curl -s -H "x-scorpius-test-subject: user-a" \
  "http://localhost:8080/orders/resting?market_id=2"
```

**Ledger – deposit (fund the caller's account; persisted, balanced by `platform-source`):**

```bash
curl -s -X POST http://localhost:8080/ledger/deposit \
  -H "Content-Type: application/json" \
  -H "x-scorpius-test-subject: user-a" \
  -d '{"asset_id": 4, "amount": "10000.000000"}'
```

**Ledger – list all balances (durable ledger, including source and fee accounts):**

```bash
curl -s http://localhost:8080/ledger
```

---

### Step-by-step test roadmap (all via gateway)

Run **matching-service**, **ledger-service**, then **gateway-service** (see run order above). Every step below is an HTTP endpoint on the gateway (`http://localhost:8080`).

| Step | What | Method | Endpoint | Example |
|------|------|--------|----------|---------|
| **0** | Fund the caller so they can place orders | POST | `/ledger/deposit` | Credit USDC (`asset_id` 4) for `user-a` (see curl above). |
| **1** | Place a **buy** order | POST | `/orders` | Example 7.1 body above; expect reserved `975.682501`. |
| **2** | Place a **sell** order | POST | `/orders` | Same URL, `"side":"sell"`. Deposit SOL (`asset_id` 3) for a second subject first. |
| **3** | Check the **orderbook** (bids/asks) | GET | `/orderbook?market_id=2` | `curl -s "http://localhost:8080/orderbook?market_id=2"` |
| **3b** | Check **resting orders** (each of the caller's orders on the book) | GET | `/orders/resting?market_id=2` | Include the test-subject header. |
| **4** | Check the **ledger** (durable balances) | GET | `/ledger` | `curl -s http://localhost:8080/ledger` |

To inspect **database** state (events, balance snapshots, `ledger.reservations`, `ledger.settlement_receipts`, `matching.outbox`) use `./scripts/query_ledger_db.sh` or the Balance API (section below). The gateway’s **GET /ledger** reads the durable ledger. Matching outcomes are in `public.events` where `stream_id` is `matching:{market_id}`. The live order book is still matching-service memory and is empty after a matching-service restart.

**Why is the orderbook empty after I placed a buy and a sell?** If the buy and sell are at the **same price** (e.g. both at `65000.00`), they **match immediately**: the second order fills against the first, so both leave the book. You get empty bids and asks. To see orders on the book, use **different prices** (e.g. buy at `65000.00`, sell at `65100.00`) so they don't match.

### Balance API (read model from DB)

- **URL:** `http://localhost:8081`
- **Start:** `cargo run --package api` (needs `DATABASE_URL` pointing to DB with schema and projected balances)

Get all balances for a user:

```bash
curl -s http://localhost:8081/balances/1001
```

Get one asset:

```bash
curl -s http://localhost:8081/balances/1001/USDT
```

Balances come from `balance_snapshots`. `ledger-service` updates that table for numeric customer accounts in the same transaction as the journal. Platform source and fee accounts are in `ledger.balances` and are not copied into `balance_snapshots`. A gateway deposit of a numeric test account therefore shows up here after the ledger commits.

---

## 4. End-to-end manual flow

1. **Postgres + schema**

   - `./scripts/test_db.sh up` (applies `infra/db/migrations/schema.sql` on first start).

2. **Generate ledger + OME data in DB**

   - Run ledger integration tests (they clean up after each test):
     ```bash
     DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test \
       cargo test --package ledger --test integration_test
     ```

3. **Inspect DB**

   - `./scripts/query_ledger_db.sh scorpius_test`
   - Or run the SQL from section 1 in `psql`.

4. **Inspect via Balance API** (optional)

   - Start API: `DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:55432/scorpius_test cargo run --package api`
   - `curl http://localhost:8081/balances/1001` (and 1002, 1003 if tests created them).

5. **Test OME + Ledger gRPC**

   - Start matching-service and ledger-service with `DATABASE_URL` pointing at `scorpius_test` (the name must end in `_test`).
   - Use grpcurl or `./scripts/manual_test_grpc.sh` to call PlaceOrder, Reserve, Release, SettleTrade.

6. **Test Gateway** (optional)
   - Start matching-service and ledger-service, then gateway-service (see section 3 run order).
   - Place order: `curl -X POST http://localhost:8080/orders ...`
   - Check orderbook: `curl http://localhost:8080/orderbook` and `curl http://localhost:8080/orders/resting`

---

## Summary

| Goal                                 | Tool / approach                                                           |
| ------------------------------------ | ------------------------------------------------------------------------- |
| Query ledger events + DB             | `./scripts/query_ledger_db.sh`, `psql`, `queries.sql`                     |
| Populate DB with events              | Ledger integration tests (cleanup always runs)                            |
| Call OME (PlaceOrder, etc.)          | grpcurl to `localhost:50051` or `manual_test_grpc.sh`                     |
| Call Ledger (Reserve/Release/Settle) | grpcurl to `localhost:50052` or `manual_test_grpc.sh`                     |
| Place order via HTTP                 | Gateway `POST /orders` (run matching + ledger first)                      |
| Orderbook (bids/asks)                | Gateway `GET /orderbook` or `GET /orders/resting`                         |
| Ledger (durable balances)           | Gateway `GET /ledger`; fund users with `POST /ledger/deposit`             |
| Read balances from DB                | Balance API `GET /balances/:user_id` (needs DB + projected ledger events) |
