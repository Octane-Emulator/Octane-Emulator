---
paths:
  - "crates/persistence/**/*.rs"
  - "crates/server/src/**/table.rs"
  - "crates/server/src/store/**/*.rs"
  - "crates/server/tests/database/**"
  - "database/**"
---

# Database

There are two schemas. Do not mix them up:
- **The emulator's**, which the server reads and writes today. Its structure is in
  `crates/server/tests/database/schema.sql`, dumped from a real one. Do not redesign it.
  `Old_setup/export.sql` is that of a hotel that has run for years, and has to keep working as well. It lacks
  a few columns and unique keys, has foreign keys, leaves some columns empty (`NULL`) and compares some
  names by their capitals. `POLARIS_TEST_DB_SCHEMA=old` runs the tests over it; `test-db.sh` does both.
- **The hotel's own**, in `database/tables/`, not used yet. Its rules are in `docs/DATABASE.md` and are
  held by `crates/server/tests/database/tables.rs`.

- Values are always parameters (`?`), never formatted into the text. `format!` is for joining constant
  SQL only. The pool's `Prepared` type offers nothing else; do not work around it.
- `Database::migration_conn` accepts several statements at once. Nothing from a client may reach it.
- A new question to the database is a method on `Store`, implemented twice: in
  `crates/server/src/store/mysql.rs`, and in `crates/server/tests/hotel/memory.rs` for the tests.
- Read rows with `Columns`, so that a bad column is a `StoreError` naming it.
- If the emulator's tables needed a column that `schema.sql` lacks, take it from the emulator's schema.
- MariaDB does not roll back DDL. Migrations are named `V<YYYYMMDDhhmmss>__<what>.sql`; one older than the
  latest applied is refused, and an applied one must not change.
- Test with `.claude/skills/check/test-db.sh`. Without a server these tests are skipped and look green.
