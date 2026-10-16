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

echo "=== Matching (OME) – PlaceOrder (market_id must be BASE/QUOTE, e.g. BTC/USDT) ==="
grpcurl -plaintext -d '{
  "order_id": "manual-order-1",
  "user_id": "1001",
  "market_id": "BTC/USDT",
  "side": "BUY",
  "order_type": "LIMIT",
  "price": 50000,
  "quantity": 1000,
  "scale": 8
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

echo "Done. Ledger/Matching services use in-memory state (no DB persistence)."
