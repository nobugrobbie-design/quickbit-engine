#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

echo "Checking that quickbit-engine has no host/API dependencies..."

if cargo tree -p quickbit-engine | grep -Eiq '(^|[ /])(actix-web|axum|sqlx|reqwest|redis|tokio-postgres)([ /]|$)'; then
    echo "ERROR: quickbit-engine must not depend on HTTP, database, or Redis crates." >&2
    cargo tree -p quickbit-engine >&2
    exit 1
fi

echo "OK: dependency boundary is clean."
