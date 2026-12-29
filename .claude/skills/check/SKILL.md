---
name: check
description: Run everything CI runs on Octane-Emulator, including the database tests that a plain cargo test silently skips. Use before a commit, push or pull request, or when asked whether the build is green.
---

# Check

1. Run `.claude/skills/check/check.sh`: formatting, clippy, tests, doc tests, documentation. It runs them
   all, prints the output of what failed, and exits with 1 if anything did.
2. If the change touches `database/`, `crates/persistence/`, or in `crates/server/` any `table.rs`,
   `store/` or `tests/database/`, run `.claude/skills/check/test-db.sh` as well. It needs Docker. With a server
   already at hand, set `OCTANE_TEST_DB_HOST` (and `_PORT`, `_USER`, `_PASSWORD`) and it uses that.
3. Fix causes. Do not silence a lint crate-wide, change a golden file or skip a test.
4. If a feature was finished, check that these were updated:
   - counts and status in the tables of `README.md` and `docs/ARCHITECTURE.md`
   - the subject's differences and "Not here yet" in `docs/ARCHITECTURE.md`
   - `docs/STATUS.md`
   - `docs/HANDOVER.md`, if it speaks of this work
   - `docs/LESSONS.md`, if something tricky was solved
5. Report what ran and what did not. If the database tests could not run, say so.
