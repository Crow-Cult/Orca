#!/usr/bin/env bash
# Manual gRPC calls for Ledger and Matching (OME).
# Requires: grpcurl (e.g. brew install grpcurl)
# Start matching-service (50051) and ledger-service (50052) first.

set -e
MATCHING="${MATCHING_ADDR:-localhost:50051}"
LEDGER="${LEDGER_ADDR:-localhost:50052}"

if ! command -v grpcurl >/dev/null 2>&1; then
  echo "grpcurl not found. Install it (e.g. brew install grpcurl) and try again."
  exit 1
fi

echo "=== Listing services (reflection) ==="
echo "Matching ($MATCHING):"
grpcurl -plaintext "$MATCHING" list 2>/dev/null || true
echo "Ledger ($LEDGER):"
grpcurl -plaintext "$LEDGER" list 2>/dev/null || true
echo ""

echo "=== Matching (OME) – PlaceOrder (market_id 2 SOL/USDC; ticks/lots) ==="
grpcurl -plaintext -d '{
  "account_id": 1,
  "client_order_id": "manual-order-1",
  "market_id": 2,
  "side": "BUY",
  "order_type": "LIMIT",
  "time_in_force": "GTC",
  "price_ticks": 6500000,
  "quantity_lots": 150
}' "$MATCHING" exchange.matching.MatchingService/PlaceOrder
echo ""

echo "=== Ledger – Reserve ==="
grpcurl -plaintext -d '{
  "request_id": "manual-reserve-1",
  "user_id": "1001",
  "asset": "USDT",
  "amount": 10000,
  "scale": 2
}' "$LEDGER" exchange.ledger.LedgerService/Reserve
echo ""

echo "=== Ledger – Release ==="
grpcurl -plaintext -d '{
  "request_id": "manual-reserve-1",
  "user_id": "1001",
  "asset": "USDT",
  "amount": 10000,
  "scale": 2
}' "$LEDGER" exchange.ledger.LedgerService/Release
echo ""

echo "Done. ledger-service and matching-service persist to Postgres. A matching-service restart does not rebuild the live book."
