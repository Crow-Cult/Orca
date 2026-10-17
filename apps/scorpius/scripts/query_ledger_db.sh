#!/usr/bin/env bash
# Query ledger and related tables in the Scorpius test Postgres (scripts/test_db.sh).
# Usage: ./scripts/query_ledger_db.sh [scorpius_test|postgres]
# Default DB: scorpius_test
# Override container: SCORPIUS_POSTGRES_CONTAINER=other-postgres ./scripts/query_ledger_db.sh

set -e
CONTAINER="${SCORPIUS_POSTGRES_CONTAINER:-scorpius-postgres-test}"
DB="${1:-scorpius_test}"

echo "=== Ledger state in $DB (container: $CONTAINER) ==="
echo ""

echo "--- 1) Stream sequences ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT stream_id, last_sequence, updated_at FROM stream_sequences ORDER BY stream_id;"

echo "--- 2) Event counts by category/type ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT category, event_type, COUNT(*) FROM events GROUP BY category, event_type ORDER BY category, event_type;"

echo "--- 3) Total events ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT COUNT(*) AS total_events FROM events;"

echo "--- 4) Ledger events (last 10) ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT sequence, event_type, event_id, created_at FROM ledger_events ORDER BY sequence DESC LIMIT 10;"

echo "--- 5) Balance snapshots ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT user_id, asset, available_amount, available_scale, locked_amount, locked_scale, last_processed_sequence FROM balance_snapshots ORDER BY user_id, asset;"

echo "--- 6) Order snapshots (order status) ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT order_id, market_id, user_id, side, order_type, price_amount, quantity_amount, filled_quantity_amount, status, created_at_ns FROM order_snapshots ORDER BY created_at_ns DESC LIMIT 20;"

echo "--- 7) Idempotency keys (count) ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT COUNT(*) AS idempotency_keys FROM idempotency_keys;"

echo "--- 8) Transaction log (pending) ---"
docker exec "$CONTAINER" psql -U postgres -d "$DB" -c "SELECT transaction_id, stream_id, status, started_at FROM transaction_log WHERE status = 'pending';"

echo ""
echo "Done."
