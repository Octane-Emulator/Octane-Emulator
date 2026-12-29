# State of the works

What of the Polaris emulator is here, and what is not. The reference is its `dev` branch at `404e846`.

**Last updated:** 2026-12-28

## In short

The core is finished, and so is most of what happens in a room and of what is around the rooms: friends, money, the
shop, trading, guilds and moderation. The rest of wired and of games are still to be done. It is
a hotel to try things out in, and not one to open.

| Counted | Here | In the emulator | |
|---|---:|---:|---:|
| Requests of a client that are read | 659 | 719 | 92% |
| `:commands` | 142 | 145 | 98% |
| Wired boxes | 144 | 327 | 44% |

These count things and not work. The engine below them does not show up in any of the three, and many of the
requests that are left are small.

There are 2790 tests. Those named `fidelity` hold the Rust to what the emulator's own classes answered.

## By subject

✅ finished · 🟡 works, with parts missing · ⬜ not begun

| | Subject | What works | What is missing |
|---|---|---|---|
| ✅ | Protocol | frames, reading and writing packets | |
| ✅ | Runtime | rooms spread over workers, a cycle every half second | |
| ✅ | Network | WebSocket, limits, keepalive, TLS, the client's own encryption, `/api/emustats` | |
| ✅ | Logging in on a web page | making an account, a forgotten password, changing name, password or address, Turnstile | |
| ✅ | Sessions | logging in with a ticket, limits for each visitor, coming back after a lost connection or after the hotel has closed | |
| ✅ | Database access | the pool, the migrations, both structures there are | |
| ✅ | Rooms | going in and out, making, setting and deleting them, rights, kicks, bans, mutes, the doorbell and the queue, wallpaper, floors and landscapes, events, dancing, waving, signs and respect, the word filter, drawing a floor plan, furniture on loan from the builders' club, trying a room out as a guest would | |
| ✅ | Navigator | searching, categories, favourites, saved searches, staff picks, the lists older clients ask for | |
| ✅ | Walking | finding the way, sitting, lying | |
| 🟡 | Furniture | putting down, moving, turning, using, picking up; dice, machines, plates, gates for everybody, a club, a group or a costume, furniture of a group, dimmers, teleporters, hoppers, notes on the walls, gifts, building at a height of one's own, renting, mannequins, love locks, the colour or a picture behind a room, switches that rule the room, areas where nobody is heard, others may build or things are hidden, passing on what one holds, rollers, eggs and other things that break, clothing for the wardrobe, boxes with a pet in them, water, totems, fireworks, pyramids, boxes with an effect, traps, slopes, gym equipment, effect tiles, ways out, puzzle boxes, cannons, mystery boxes, mystery trophies, spaces for rent, furniture in any colour, jukeboxes, screens with videos, plants to water, tents and furniture that talks, fences for horses, the effects one has | games, chests and keys to press for wired, and seeds |
| ✅ | Chat | talking, shouting, whispering, the filters, bubbles, naming people | |
| 🟡 | Commands | 142 of them | those that need what is not here yet |
| ✅ | Bots | strolling, talking, serving, telling who has called, Frank, who shows people out | |
| ✅ | Pets | tricks, needs, levels, toys, saddles and dyes for horses, riding, breeding, monster plants, retiring, swimming | |
| 🟡 | Wired | see below | see below |
| ✅ | Friends and messages | asking, accepting, writing to each other, following | |
| 🟡 | Money, the shop, trading | buying, vouchers, the club and its gifts and payday, gifts, deals, whole rooms, trading, the marketplace with collectibles, private offers and tokens, the builders' club, changing the shop and furniture from within it | boxes of somebody's web API, which are wired |
| ✅ | Guilds and their forums | making and running them, members, invitations, forums; their badges are drawn, as files for a website as well | |
| ✅ | Moderation, housekeeping, help | calls for help, what is done to people, the staff's own window, maintenance | |
| 🟡 | Games | clocks, teams and their scores, Battle Banzai with its puck and its teleporters, Freeze, football with its goals, boards, kits and pets, tag on grass, ice and roller skates | the boxes of wired for games |
| ✅ | Names | texts and icons beside a name, bought, made up or given, and their order | |
| ✅ | Another name | looking whether it can be had, taking it, and paying to be allowed to | |
| ✅ | People who are new | the tour and its gift, a look and a room to begin with, and an address for mail | |
| ✅ | Profiles | the window about somebody, what is behind them, blocking people, how they like their client, and pictures of their own, also ones that move | |
| ✅ | Looks | what people look like, their motto, the looks they keep, clothing that is sold or for the club, furniture that dresses people, repairing looks by `figuredata.xml` | |
| 🟡 | Achievements and badges | seeing one's badges and wearing them; the levels, what one is paid and the badge and points for it, the list of them, what friends and the room are told, what waits for somebody who is away; what is done in rooms, in games, with pets and furniture, in the shop, among friends and in the club counts; citizens and helpers; promises on statues | what counts for things that are not here yet |
| 🟡 | Quests | campaigns, those of a season and of the day, what counts for them, the reward and the badge | what counts for things that are not here yet |
| 🟡 | Tasks of the day, reward tracks | doing them, taking what there is for it, paying for more, the window of staff to change tracks, `:reloadrewards` and `:rewardpoints` | the boxes of wired |
| ✅ | Camera | photos that clients or the hotel draw: taking, buying and publishing them, the competition, reporting them, pictures of rooms for the navigator; the livecam, on which a website shows rooms to whoever is on it | |
| ✅ | Crafting | making things by their recipes, finding out secret ones, what can only be made so often | |
| ✅ | The recycler | giving furniture for a box, what that costs and how long one waits, prizes that are furniture or bubbles, opening the boxes | |
| ✅ | Collectibles | buying them, sets and levels with their rewards, boxes, relics and stamps, emeralds for furniture, whole looks, clothing, passing them on, `:givecollectible` | |
| ✅ | Soundboard | pads and who may press them, pauses, changing and ordering them, `:update_soundboard` | |
| ✅ | Polls | asking them in a room, answers, badges, `:setpoll`, and `:wordquiz` for a whole room | |
| ✅ | Wheel of fortune | spinning, buying spins, prizes, the last winners, changing what is on it | |
| ✅ | RCON | what a website has done: messages, money, bans, mutes, ranks, rooms, calls for help, badges, effects, clubs, achievements, furniture, presents, pets, bots, copied rooms, places in guilds and the like, reading things again, housekeeping, typing commands, events, texts and icons for names, habbicons | |
| ✅ | Habbicons | collecting, buying, claiming and liking them, holding them up, sending them to friends, and as prizes | what wired makes of them |
| ✅ | Guides and guardians | going on duty, helping newcomers, talking to them, judging bullies | |
| ✅ | Competitions between rooms | entering a room, voting for one you visit, the list of those taking part | |
| ✅ | Making songs, the hub of games | buying, changing and removing songs of your own with their discs; hopping to any of the hotel's rooms | |
| ✅ | Videos in a room, translations | putting a video on for the room, who watches; a line of chat translated by Google | |
| ✅ | Raids | a room notices them, shows raiders out or bans them, keeps others out, tells the owner | |
| ✅ | Small windows | looks to begin with, worth of rarities, the two quizzes, Discord, things for nothing, furniture by room, ambassadors | |
| ✅ | The window for earnings | daily gifts, sales, paydays, steps of the score, levels of talents, the notice | wired putting credits into it |
| ✅ | Treasure hunts | furniture hidden in rooms, what there is for finding it all, who was first | |
| ✅ | The calendar | doors, rewards, closing again, `:calendar`, `:update_calendar`, the offer of the day | |
| ✅ | The front of the hotel | the scene and its slots, choosing there, news, the bonus rare, countdowns, badges by name, goals for everybody and what is won by them, `:update_hotel_view`, `:update_all` | |

## Wired

| | Boxes | Here | In the emulator |
|---|---|---:|---:|
| 🟡 | Triggers | 18 | 45 |
| 🟡 | Effects | 39 | 123 |
| 🟡 | Conditions | 27 | 90 |
| 🟡 | Extras | 40 | 49 |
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
and the texts of one another. A variable can be a whole table of numbers, whose rows boxes put in, take out, search and
mark. It can go by another name, or be whichever one is called for, and bars, numbers and icons beside people and furniture
show what it is.

Still to come, in this order:

1. bots, games and scores
2. rewards and chests
3. the creator tools

## What comes next

1. The rest of wired, as above
2. What else there is

## More

- [PORTING.md](PORTING.md) lists the requests that are left, subject by subject
- [ARCHITECTURE.md](ARCHITECTURE.md) says how each subject works, where it differs on purpose, and what is "Not
  here yet"
- [HANDOVER.md](HANDOVER.md) is for whoever goes on with the work
