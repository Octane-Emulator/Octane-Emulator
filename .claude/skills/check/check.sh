#!/usr/bin/env bash
# What the first job of .github/workflows/ci.yml runs, all at once: cargo takes turns compiling by itself.
# Reports every step that failed, and not just the first.
set -uo pipefail
cd "$(dirname "$0")/../../.."

logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
names=()
pids=()

step() {
    local name=$1
    shift
    "$@" >"$logs/$name" 2>&1 &
    names+=("$name")
    pids+=("$!")
}

step formatting cargo fmt --check
step tests cargo test --all-targets
step lints cargo clippy --all-targets -- -D warnings
step doc-tests cargo test --doc
step documentation env RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items

failed=0
for i in "${!pids[@]}"; do
    if wait "${pids[$i]}"; then
        echo "ok      ${names[$i]}"
    else
        echo "FAILED  ${names[$i]}"
        tail -n 60 "$logs/${names[$i]}"
        failed=1
    fi
done

if [ -z "${POLARIS_TEST_DB_HOST:-}" ]; then
    echo "note    the database tests were skipped; test-db.sh runs them"
fi
exit "$failed"
