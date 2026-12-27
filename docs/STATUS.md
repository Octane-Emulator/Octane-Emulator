# State of the works

What of the Polaris emulator is here, and what is not. The reference is its `dev` branch at `7dcb420`.

**Last updated:** 2026-12-27

## In short

The core is finished, and so is most of what happens in a room. Nearly everything around the rooms is still to
be done: friends, the shop, guilds, moderation, games. It is a hotel to try things out in, and not one to open.

| Counted | Here | In the emulator | |
|---|---:|---:|---:|
| Requests of a client that are read | 100 | 719 | 14% |
| `:commands` | 63 | 145 | 43% |
| Wired boxes | 132 | 317 | 42% |

These count things and not work. The engine below them does not show up in any of the three, and many of the
requests that are left are small.

There are 1130 tests. Those named `fidelity` hold the Rust to what the emulator's own classes answered.

## By subject

✅ finished · 🟡 works, with parts missing · ⬜ not begun

| | Subject | What works | What is missing |
|---|---|---|---|
| ✅ | Protocol | frames, reading and writing packets | |
| ✅ | Runtime | rooms spread over workers, a cycle every half second | |
| 🟡 | Network | WebSocket, limits, keepalive | TLS and the client's own encryption |
| 🟡 | Sessions | logging in with a ticket, limits for each visitor | taking up a session after a lost connection |
| ✅ | Database access | the pool, the migrations, both structures there are | |
| 🟡 | Rooms | going in and out, making, setting and deleting them, rights, kicks, bans, mutes | doorbell, queue, word filter, wallpaper, promotions |
| 🟡 | Navigator | searching, categories, favourites, saved searches | the lists older clients ask for, staff picks |
| ✅ | Walking | finding the way, sitting, lying | riding, which comes with pets |
| 🟡 | Furniture | putting down, moving, turning, using, picking up | dimmers, teleporters, vending machines, gifts, stickies, games |
| 🟡 | Chat | talking, shouting, whispering, the filter, bubbles | mentions, tents |
| 🟡 | Commands | 63 of them | those that need what is not here yet |
| 🟡 | Bots | strolling, talking, serving, telling who has called | Frank's conversations, buying one |
| 🟡 | Pets | tricks, needs, levels, toys | riding, breeding, monster plants, buying one |
| 🟡 | Wired | see below | see below |
| 🟡 | Guild badges | drawing them | everything else about guilds |
| ⬜ | Friends and messages | | |
| ⬜ | Money, the shop, marketplace, trading | | |
| ⬜ | Guilds and their forums | | |
| ⬜ | Moderation, housekeeping, help | | |
| ⬜ | Games: Battle Banzai, Freeze, football | | |
| ⬜ | Achievements, quests, reward tracks | | |
| ⬜ | Camera, crafting, collectibles, soundboard, polls and the rest | | |

## Wired

| | Boxes | Here | In the emulator |
|---|---|---:|---:|
| 🟡 | Triggers | 18 | 45 |
| 🟡 | Effects | 37 | 123 |
| 🟡 | Conditions | 26 | 90 |
| 🟡 | Extras | 31 | 39 |
| ✅ | Selectors | 20 | 20 |

The engine is done: stacks, order, delays, limits, being set in the client and being kept in the database. So is
furniture that is moved, turned, sent after people or away from them, moved in groups, in curves or thrown, and
those who go along with it. People are pushed, turned, held, seated, put on furniture and followed by it.
Selectors find the furniture and the people that boxes are about, and stacks have others go off with signals.
People, furniture and rooms have variables, which boxes make, give, take, change, ask for and wait for, and
those that are for good are still there when the room opens again. What there is to know of everything without a box
is a variable as well: where somebody is, what they hold, how high a piece lies, what time it is. Boxes find, filter,
count and move by them, and changing one does what it says. Furniture falls if it is told to.
Points get people to levels, times come apart into days and hours, and numbers have names. Messages have all of
that written into them, and what people say is taken apart into variables. Links take messages and rows of numbers from one
room to another, and their owners put them on networks in a window of its own. The rooms of one owner go by the variables
and the texts of one another.

Still to come, in this order:

1. lists and tables of numbers, and variables that stand for others
2. bots, games and scores
3. rewards and chests
4. the creator tools

## What comes next

1. The rest of wired, as above
2. The rest of rooms: the doorbell and the queue
3. Friends and messages
4. Money, the shop and trading, for which everything that pays out is waiting
5. Guilds and their forums
6. Moderation and housekeeping
7. The rest of furniture, and then games
8. Quests, achievements, camera, marketplace, crafting and what else there is

## More

- [PORTING.md](PORTING.md) lists the requests that are left, subject by subject
- [ARCHITECTURE.md](ARCHITECTURE.md) says how each subject works, where it differs on purpose, and what is "Not
  here yet"
- [HANDOVER.md](HANDOVER.md) is for whoever goes on with the work
