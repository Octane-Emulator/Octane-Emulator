# The hotel's own tables

> **The server does not use these yet.** It reads and writes the database the emulator made, as
> [the architecture](ARCHITECTURE.md#the-database-of-a-hotel-that-already-exists) says. These are the tables
> it is to have in place of those, for everything it does so far, and the way there from an old hotel.

`database/tables/` has a file for each subject, named as migrations are and run in their order.
`database/import/` fills them from the emulator's database, which it leaves as it is.

| File | Holds |
|---|---|
| `hotel_and_ranks` | settings, texts, ranks, and what each rank may do |
| `users` | who people are, what they sign in with, what they have chosen, their friends |
| `rooms` | rooms, their plans, looks and rules, and what people are to them |
| `guilds_and_profiles` | guilds, their members, and what people show of themselves |
| `furniture` | the articles there are, the copies people have, and what wired boxes are set to |
| `bots_and_pets` | those who live in rooms, and what each kind of animal is like |
| `chat` | speech bubbles, and the words nobody wants to read |
| `moderation_and_logs` | bans, visits, what was said and which commands were used |

## The rules

The first six are held by a test that asks a real MariaDB, so a table that breaks one does not get in.

1. **Every table has a primary key**, InnoDB, and one collation.
2. **Names are lower case.** What belongs to something is named after it: `room_bans`, `user_friends`.
3. **`_id` is a foreign key, always.** The numbers the client has for things are named without it: `sprite`,
   `effect`.
4. **A time is a `DATETIME` in UTC**, and called `…_at`, `…_until` or `since`.
5. **Yes or no is a `BOOLEAN`**, and reads as one: `is_public`, `can_walk`, `allows_pets`.
6. **A few words to choose from are an `ENUM` of those words**, and not of digits.
7. **What is not there is `NULL`**, and not number 0 or -1. Furniture in no room has no room and no square.
8. **Everything is said once.** A room has its owner's number and not also their name; a guild has its room,
   and the room does not have its guild as well.
9. **A list is rows**, and not a text with semicolons in it.
10. **A row that would make no sense is refused**: furniture cannot lie on the floor and hang on a wall, and
    nobody can wear two prefixes at once.
11. **What describes something goes with it** when it is deleted. What people own does not: a room with
    furniture in it, or somebody with rooms, cannot be deleted by mistake. A log outlives its room.

## What became of the emulator's

| The emulator's | Here |
|---|---|
| `users`, 45 columns, of which the website and the game each need some | `users`, `user_logins`, `user_profiles` |
| `users_settings`, 74 columns | `user_preferences`, `user_scores`, `user_restrictions` |
| `rooms`, 56 columns | `rooms`, `room_looks`, `room_rules`, `room_chat`, `room_tags` |
| `permission_definitions`, with a column for each rank | `permissions`, and in `rank_permissions` a row for whatever a rank may do |
| `items`, with `limited_data` and `wired_data` in it | `items`, `item_wired` |
| `items_base`, with heights in one text | `articles`, `article_heights` |
| `bots`, with all they say in one text | `bots`, `bot_lines` |
| `pet_actions`, `pet_commands`, `pet_commands_data`, `pet_items`, `pet_vocals` | `pet_kinds`, `pet_gestures`, `pet_tricks`, `pet_kind_tricks`, `pet_kind_articles`, `pet_lines` |
| `user_…` and `users_…`, as it came | `user_…` |

## Moving a hotel

Make an empty database, its tables, and fill it:

```bash
mariadb -e "CREATE DATABASE new_hotel CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
```

```bash
cat database/tables/*.sql | mariadb new_hotel
```

```bash
sed 's/\bemulator\b/old_hotel/g' database/import/from_the_emulator.sql | mariadb --table new_hotel
```

It ends by saying how many rows there were of each and how many came along. Those stay behind that are
about somebody or something that is not there any more. Tickets do too, being good for one visit.

**What this server has no use for yet stays behind as well**: money, the shop, badges, achievements, forums,
monster plants, and columns such as those for tours and helpers. Each comes with the part of the hotel it is
for, tables and import together. So this is not the day to give the old database up.

**The website has to move too.** It makes accounts and writes tickets, and would do that in `users` and
`user_logins`.
