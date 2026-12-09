#!/usr/bin/env bash
# Push statement.json into the running Coolify container's /data volume.
#
#   ./scripts/push-data.sh <coolify-app-uuid> [path/to/statement.json]
#
# The server reads $DATA_DIR/statement.json per request, so no restart needed.
set -euo pipefail

APP_UUID="${1:?usage: push-data.sh <coolify-app-uuid> [statement.json]}"
SRC="${2:-$(cd "$(dirname "$0")/.." && pwd)/data/statement.json}"

[ -f "$SRC" ] || { echo "data file not found: $SRC" >&2; exit 1; }

echo "→ copying to pi4b:/tmp/statement.json"
scp -q "$SRC" pi4b:/tmp/statement.json

CONTAINER=$(ssh pi4b "docker ps --filter 'label=coolify.applicationUuid=${APP_UUID}' --format '{{.Names}}' | head -1")
[ -n "$CONTAINER" ] || { echo "no running container for app ${APP_UUID}" >&2; exit 1; }

echo "→ docker cp into ${CONTAINER}:/data/statement.json"
ssh pi4b "docker cp /tmp/statement.json ${CONTAINER}:/data/statement.json && rm -f /tmp/statement.json"

echo "→ verifying"
curl -fsS -o /dev/null -w "health %{http_code}\n" "https://statement.home.fosron.com/health"
curl -fsS -o /dev/null -w "data.js %{http_code}\n" "https://statement.home.fosron.com/data.js"
