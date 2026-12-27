---
name: add-table
description: Add or change a table of the hotel's own future schema in database/tables, with its import from the emulator's database and its tests. Not for the emulator's tables that the server uses today.
---

# Add a table to the hotel's own schema

The server does not use this schema yet. If the task is about what the server reads today, stop: that is
the emulator's schema, and it is not ours to change.

1. Read the rules in `docs/DATABASE.md`, and a file in `database/tables/` on a neighbouring subject.
2. Add the table to the file of its subject. A new subject is a new file, `V<YYYYMMDDhhmmss>__<subject>.sql`,
   later than all others. The files may be edited only for as long as no hotel runs on them: once one
   does, every change is a new migration.
3. Order matters: whatever a foreign key points to has to exist already.
4. Fill it in `database/import/from_the_emulator.sql`. Leave out rows about something that is gone, turn
   0 and -1 for "none" into `NULL`, and add it to the counts at the end. The import only reads the old
   database.
5. Extend `crates/server/tests/database/tables.rs`: awkward old rows, and where they end up. If the import
   reads an emulator table that `schema.sql` lacks, take its definition from the emulator, not from memory.
6. Update the tables in `docs/DATABASE.md`.
7. Run `.claude/skills/check/test-db.sh`.
