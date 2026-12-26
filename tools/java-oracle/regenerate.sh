#!/usr/bin/env bash
# Regenerates every golden file from the Java oracles. Needs a JDK, 21 or newer.
#
#   tools/java-oracle/regenerate.sh
#
# CI runs this and fails if it changes a committed file.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
classes="$(mktemp -d)"
trap 'rm -rf "$classes"' EXIT

find "$here" -name '*.java' -print0 | xargs -0 javac -encoding UTF-8 -d "$classes"

run() { java -Dstdout.encoding=UTF-8 -cp "$classes" "$1" > "$root/$2"; }

run Oracle crates/protocol/tests/golden/java-oracle.txt
run HeightOracle crates/game/tests/golden/height-oracle.txt
run UnitOracle crates/game/tests/golden/unit-oracle.txt
run polaris.hotel.rooms.pathfinding.impl.PathOracle crates/game/tests/golden/path-oracle.txt
run polaris.hotel.rooms.RoomOracle crates/game/tests/golden/room-oracle.txt
