#!/usr/bin/env bash
# The database tests, as the second job of .github/workflows/ci.yml runs them. Uses the server that
# POLARIS_TEST_DB_HOST names, or else starts a MariaDB in Docker and removes it afterwards.
set -euo pipefail
cd "$(dirname "$0")/../../.."

if [ -z "${POLARIS_TEST_DB_HOST:-}" ]; then
    container=$(docker run --rm -d -e MARIADB_ROOT_PASSWORD=polaris -p 127.0.0.1::3306 mariadb:11 --max-connections=500)
    trap 'docker stop "$container" >/dev/null' EXIT

    ready=
    for _ in $(seq 60); do
        if docker exec "$container" healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1; then
            ready=1
            break
        fi
        sleep 1
    done
    if [ -z "$ready" ]; then
        echo "MariaDB did not start within a minute" >&2
        exit 1
    fi

    address=$(docker port "$container" 3306/tcp | head -n 1)
    export POLARIS_TEST_DB_HOST=127.0.0.1
    export POLARIS_TEST_DB_PORT=${address##*:}
    export POLARIS_TEST_DB_USER=root
    export POLARIS_TEST_DB_PASSWORD=polaris
fi

# Makes a missing server a failure rather than a pass.
export POLARIS_TEST_DB_REQUIRED=1
cargo test -p polaris-persistence -p polaris-server --test database --no-run

# The hotel's tests run twice at once: over the tables as the emulator's migrations leave them, and over
# those of a hotel that has been running for years, Old_setup/export.sql.
logs=$(mktemp -d)
pids=()
names=("migrations" "the hotel" "an old hotel")
cargo test -p polaris-persistence --test database "$@" >"$logs/0" 2>&1 &
pids+=("$!")
cargo test -p polaris-server --test database "$@" >"$logs/1" 2>&1 &
pids+=("$!")
POLARIS_TEST_DB_SCHEMA=old cargo test -p polaris-server --test database "$@" >"$logs/2" 2>&1 &
pids+=("$!")

failed=0
for i in "${!pids[@]}"; do
    wait "${pids[$i]}" || failed=1
    echo "== ${names[$i]}"
    cat "$logs/$i"
done
rm -rf "$logs"
exit "$failed"
