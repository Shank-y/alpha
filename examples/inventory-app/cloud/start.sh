#!/bin/sh
set -eu
: "${ALPHA_STOCKROOM_DATABASE_URL:?provide isolated PostgreSQL runtime URL}"
: "${ALPHA_INVENTORY_MANAGER_HASH:?provide manager Argon2id PHC hash}"
: "${ALPHA_INVENTORY_VIEWER_HASH:?provide observer Argon2id PHC hash}"
alpha server check core /app/server.alpha /app/server-postgres.json
alpha server serve core /app/server.alpha /app/server-postgres.json 127.0.0.1:8765 &
backend=$!
caddy run --config /app/Caddyfile --adapter caddyfile &
proxy=$!
trap 'kill "$backend" "$proxy" 2>/dev/null || true; wait "$backend" "$proxy" 2>/dev/null || true' EXIT INT TERM
while kill -0 "$backend" 2>/dev/null && kill -0 "$proxy" 2>/dev/null; do sleep 1; done
exit 1
