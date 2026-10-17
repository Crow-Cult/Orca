#!/usr/bin/env bash
# Manage the disposable Scorpius test Postgres (infra/docker/compose.test.yml).
# Only touches compose project "scorpius-test" and volume "scorpius_test_pgdata".
#
# Usage: ./scripts/test_db.sh up|status|reset|down|destroy
#   up       start (or keep) the container and wait until healthy; applies schema on first start
#   status   show container state and the tables present
#   reset    delete the test volume and start again with a freshly applied schema
#   down     stop and remove the container, keeping data
#   destroy  stop and remove the container and its data volume

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
COMPOSE_FILE="$SCRIPT_DIR/../infra/docker/compose.test.yml"
PROJECT="scorpius-test"
CONTAINER="scorpius-postgres-test"
DB="scorpius_test"
URL="postgresql://postgres:postgres@127.0.0.1:55432/$DB"

compose() {
    docker compose -f "$COMPOSE_FILE" -p "$PROJECT" "$@"
}

case "${1:-}" in
    up)
        compose up -d --wait
        echo "Ready: DATABASE_URL=$URL"
        ;;
    status)
        compose ps
        docker exec "$CONTAINER" psql -U postgres -d "$DB" -c '\dt'
        ;;
    reset)
        compose down -v
        compose up -d --wait
        echo "Reset complete: DATABASE_URL=$URL"
        ;;
    down)
        compose down
        ;;
    destroy)
        compose down -v
        ;;
    *)
        echo "Usage: $0 up|status|reset|down|destroy" >&2
        exit 2
        ;;
esac
