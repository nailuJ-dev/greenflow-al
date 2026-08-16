#!/usr/bin/env bash
set -Eeuo pipefail
base_url="${BASE_URL:-http://127.0.0.1:8080}"
auth=()
if [[ -n "${APP_API_KEY:-}" ]]; then auth=(-H "Authorization: Bearer $APP_API_KEY"); fi
curl --fail --silent "$base_url/healthz" >/dev/null
curl --fail --silent "${auth[@]}" -H 'content-type: application/json' --data @examples/request.json "$base_url/v1/suggest" >/dev/null
echo "smoke test passed"
