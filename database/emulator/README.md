# The emulator's migrations

`migrations/`, `contract.json`, `integrity.json` and `indexes.json` are copies of `Emulator/src/main/resources/db/migration/*.sql`,
`db/runtime-schema-contract.json`, `db/integrity-contract.json` and `db/index-contract.json` of
[Polaris-Emulator](https://github.com/duckietm/Polaris-Emulator), `dev` at `a78e959`. The hotel runs them when it opens; see "Bringing it up to
date" in [`docs/ARCHITECTURE.md`](../../docs/ARCHITECTURE.md).

Do not change one. The history of every hotel has a sum of each, and a hotel whose history says something else does not open. They are
kept as they are by `.gitattributes`, line ends included.

The three that are written in Java there are in `crates/server/src/upgrade/coded/`. When the emulator has new ones, copy them here, and correct the
number in `crates/server/tests/database/upgrade.rs`.
