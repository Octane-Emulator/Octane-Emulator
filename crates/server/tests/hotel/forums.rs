//! The forums of groups.

use std::time::{Duration, Instant};

use octane_protocol::PacketReader;
use octane_server::guild::forum::affairs::{self, Asker, Told};
use octane_server::guild::forum::records::ForumRecords;
use octane_server::guild::forum::{Condition, Post, Reader, Rules, Thread};
use octane_server::guild::records::GuildRecords;
use octane_server::guild::{Guild, Tie};

use crate::guilds::{ask, enter, house, with_guild};
use crate::memory::{Memory, Tables};
use crate::people::{grant, now, with};
use crate::world::{World, number};

const NOTICE: u16 = 1992;
const POST_CHANGED: u16 = 324;
const POSTS: u16 = 509;
const FAULT: u16 = 1004;
const THREADS: u16 = 1073;
const WRITTEN: u16 = 1634;
const STARTED: u16 = 1862;
const POSTED: u16 = 2049;
const UNREAD: u16 = 2379;
const LISTED: u16 = 3001;
const FORUM: u16 = 3011;

/// As long as a client has to wait before it writes again.
const PAUSE: Duration = Duration::from_millis(2020);

/// Group 3 of user 1 with a forum. User 7 is in it, and user 8 is not.
fn with_forum(tables: &mut Tables) {
    with_guild(tables);
    let guild = tables.guilds.get_mut(&3).unwrap();
    guild.has_forum = true;
    guild.room_owner = 1;
    guild.rules = Rules::numbered([0, 1, 1, 2]).unwrap();
}

fn name(body: &[u8]) -> String {
    let mut body = PacketReader::new(body);
    body.read_string().unwrap().into_owned()
}

/// What makes something not be done.
fn fault(body: &[u8]) -> i32 {
    let mut body = PacketReader::new(body);
    body.read_i32().unwrap();
    body.read_i32().unwrap()
}

#[tokio::test]
async fn people_write_to_each_other_in_a_thread() {
    let world = World::open(house(), with_forum).await;
    let [mut owner, mut member, mut guest] = enter(&world, [1, 7, 8]).await;
    let write = |thread: i32, subject: &'static str, text: &'static str| {
        move |body: &mut octane_protocol::PacketWriter| {
            body.write_i32(3);
            body.write_i32(thread);
            body.write_string(subject).unwrap();
            body.write_string(text).unwrap();
        }
    };
    guest
        .say(3529, write(0, "Hello everybody", "Is anybody there?"))
        .await;
    assert_eq!(fault(&guest.until(FAULT).await), 403);
    member
        .say(3529, write(0, " Hello everybody ", "Is anybody there?"))
        .await;
    member.until(STARTED).await;
    // Whose room it is hears that something was written, in which room, and how much.
    assert_eq!(number(&owner.until(WRITTEN).await), 1);
    assert_eq!(
        world.change(|tables| tables.threads[&1].subject.clone()),
        "Hello everybody"
    );

    owner.say(3529, write(1, "", "Yes, I am here.")).await;
    owner.until(POSTED).await;
    owner.say(3529, write(1, "", "Too soon to be read")).await;
    ask(&mut guest, 232, &[3, 1, 0, 20]).await;
    let body = guest.until(POSTS).await;
    let mut body = PacketReader::new(&body);
    let told: [i32; 4] = std::array::from_fn(|_| body.read_i32().unwrap());
    assert_eq!(told, [3, 1, 0, 2]);
    guest.until(FORUM).await;
}

#[tokio::test]
async fn what_somebody_hides_is_read_by_those_who_may() {
    let world = World::open(house(), |tables| {
        with_forum(tables);
        grant_staff(tables);
        thread(tables, 1, 0);
    })
    .await;
    let [mut owner, mut member, mut staff] = enter(&world, [1, 7, 8]).await;
    ask(&mut member, 286, &[3, 1, 1, 10]).await;
    assert_eq!(fault(&member.until(FAULT).await), 403);
    ask(&mut owner, 286, &[3, 1, 1, 10]).await;
    owner.until(POST_CHANGED).await;
    assert_eq!(name(&owner.until(NOTICE).await), "forums.message.hidden");
    let condition = |world: &World| world.change(|tables| tables.posts[&(1, 1)].condition);
    assert_eq!(condition(&world), Condition::Hidden);
    ask(&mut staff, 286, &[3, 1, 1, 20]).await;
    staff.until(POST_CHANGED).await;
    assert_eq!(condition(&world), Condition::HiddenByStaff);
}

fn grant_staff(tables: &mut Tables) {
    with(tables, 8, |account| grant(account, "acc_modtool_ticket_q"));
}

/// A thread of user 7 with this number in the forum of group 3, that was started this long ago.
fn thread(tables: &mut Tables, id: i32, ago: i64) {
    let at = now() - ago;
    let thread = Thread {
        id,
        guild: 3,
        opener: (7, "user-7".to_owned()),
        started: at,
        updated: at,
        ..Thread::default()
    };
    tables.threads.insert(id, thread);
    let post = Post {
        id,
        user: 7,
        at,
        ..Post::default()
    };
    tables.posts.insert((id, id), post);
}

#[tokio::test]
async fn whoever_has_read_a_forum_has_nothing_unread() {
    let world = World::open(house(), |tables| {
        with_forum(tables);
        thread(tables, 1, 10);
    })
    .await;
    let mut member = world.log_in(7).await;
    ask(&mut member, 2908, &[]).await;
    assert_eq!(number(&member.until(UNREAD).await), 1);
    // They have been there, and read nothing yet.
    ask(&mut member, 3149, &[3]).await;
    member.until(FORUM).await;
    let seen = |world: &World| world.change(|tables| tables.forums_seen.get(&(7, 3)).copied());
    assert_eq!(seen(&world), None);
    let written = world.change(|tables| tables.posts[&(1, 1)].at);
    for is_all in [false, true] {
        member
            .say(1855, |body| {
                body.write_i32(1);
                body.write_i32(3);
                body.write_i32(1);
                body.write_bool(is_all);
            })
            .await;
        ask(&mut member, 436, &[3, 0, 20]).await;
        member.until(THREADS).await;
        let seen = seen(&world).unwrap();
        assert!(if is_all {
            seen > written
        } else {
            seen == written
        });
        tokio::time::sleep(PAUSE).await;
    }

    // It is among those of late, those people are in, and their own. There are no others.
    for kind in 0..3 {
        ask(&mut member, 873, &[kind, 0, 20]).await;
        let body = member.until(LISTED).await;
        let mut body = PacketReader::new(&body);
        let told: [i32; 4] = std::array::from_fn(|_| body.read_i32().unwrap());
        assert_eq!(told, [kind, 1, 0, 1]);
        tokio::time::sleep(PAUSE / 4).await;
    }
}

#[tokio::test]
async fn an_owner_says_who_may_read() {
    let world = World::open(house(), with_forum).await;
    let [mut owner, mut guest] = enter(&world, [1, 8]).await;
    ask(&mut guest, 3149, &[3]).await;
    assert_eq!(number(&guest.until(FORUM).await), 3);
    ask(&mut owner, 2214, &[3, 1, 1, 1, 3]).await;
    let notice = name(&owner.until(NOTICE).await);
    assert_eq!(notice, "forums.forum_settings_updated");
    owner.until(FORUM).await;
    ask(&mut guest, 436, &[3, 0, 20]).await;
    let notice = name(&guest.until(NOTICE).await);
    assert_eq!(notice, "forums.error.access_denied");
    // The forum itself says why they may not, and nothing of what is in it.
    tokio::time::sleep(PAUSE).await;
    ask(&mut guest, 3149, &[3]).await;
    let body = guest.until(FORUM).await;
    assert!(String::from_utf8_lossy(&body).contains("not_member"));
}

#[tokio::test]
async fn a_forum_that_only_those_who_run_it_may_read_is_no_news_to_a_member() {
    let world = World::open(house(), |tables| {
        with_forum(tables);
        grant_staff(tables);
        crate::guilds::tie(tables, 8, Tie::Member);
        thread(tables, 1, 10);
        tables.guilds.get_mut(&3).unwrap().rules = Rules::numbered([2, 2, 2, 2]).unwrap();
    })
    .await;
    let mut news = Vec::new();
    for user in [1, 7, 8] {
        let mut client = world.log_in(user).await;
        ask(&mut client, 2908, &[]).await;
        let unread = number(&client.until(UNREAD).await);
        // It is still among their forums, without what is in it and who has written there.
        ask(&mut client, 873, &[2, 0, 20]).await;
        let body = client.until(LISTED).await;
        let mut body = PacketReader::new(&body);
        let told: [i32; 5] = std::array::from_fn(|_| body.read_i32().unwrap());
        assert_eq!(told, [2, 1, 0, 1, 3]);
        for _ in 0..3 {
            body.read_string().unwrap();
        }
        let totals: [i32; 6] = std::array::from_fn(|_| body.read_i32().unwrap());
        news.push((unread, totals));
    }
    let all = (1, [1, 0, 1, 1, 1, 7]);
    assert_eq!(news, [all, (0, [0, 0, 0, 0, -1, -1]), all]);
}

#[tokio::test]
async fn nobody_waits_for_what_somebody_else_reads_in_a_forum() {
    let slow = Duration::from_secs(2);
    let world = World::open(house(), |tables| {
        with_forum(tables);
        thread(tables, 1, 10);
        tables.slow_to_count_posts = slow;
    })
    .await;
    let [mut owner, mut member] = enter(&world, [1, 7]).await;
    let began = Instant::now();
    ask(&mut member, 873, &[0, 0, 20]).await;
    // By then somebody is looking for them.
    tokio::time::sleep(slow / 10).await;
    ask(&mut owner, 286, &[3, 1, 1, 10]).await;
    owner.until(POST_CHANGED).await;
    ask(&mut owner, 3149, &[3]).await;
    owner.until(FORUM).await;
    assert!(began.elapsed() < slow);
    member.until(LISTED).await;
    assert!(began.elapsed() >= slow);
}

/// When the emulator was asked.
const THEN: i64 = 1_790_000_000;

/// The forum of which the emulator's answers tell.
fn asked_of(tables: &mut Tables, rules: Rules, has_forum: bool) {
    let guild = |id, name: &str, description: &str| Guild {
        id,
        name: name.to_owned(),
        description: description.to_owned(),
        badge: "b001020".to_owned(),
        room: 38 + id,
        room_owner: 7,
        owner: 7,
        has_forum: true,
        ..Guild::default()
    };
    for room in [41, 42] {
        let mut its = octane_server::sample::room(room);
        "Room".clone_into(&mut its.name);
        tables.rooms.insert(room, its);
    }
    let ours = Guild {
        rules,
        has_forum,
        ..guild(3, "Group", "What we do")
    };
    tables.guilds = [(3, ours), (4, guild(4, "Other", ""))].into();
    let ties = [Tie::Owner, Tie::Admin, Tie::Member, Tie::Asking];
    tables.ties = [7, 20, 21, 22]
        .into_iter()
        .zip(ties)
        .map(|(user, tie)| ((3, user), (tie, THEN)))
        .collect();
    tables.forums_seen = [7, 20, 21, 22, 23, 24]
        .map(|user| ((user, 3), THEN - 3500))
        .into();
    tables.written = [7, 20, 21, 22, 23, 24].map(|user| (user, 4)).into();
    let called = |user: i32| match user {
        0 => String::new(),
        _ => format!("user-{user}"),
    };
    for (id, opener, ago, condition, admin) in [
        (10, 7, 900, 0, 0),
        (11, 20, 8000, 1, 0),
        (12, 21, 700, 10, 7),
        (13, 22, 600, 20, 20),
        (14, 20, 500, 0, 0),
        (15, 23, 400, 0, 0),
        (499, 7, 300, 0, 0),
    ] {
        let thread = Thread {
            id,
            guild: if id == 499 { 4 } else { 3 },
            opener: (opener, called(opener)),
            subject: format!("What thread {id} is about"),
            started: THEN - 9000,
            updated: THEN - ago,
            condition: Condition::numbered(condition),
            is_pinned: id == 11,
            is_locked: id == 14,
            admin: (admin, called(admin)),
            ..Thread::default()
        };
        tables.threads.insert(id, thread);
    }
    for (thread, id, user, ago, condition, admin) in [
        (10, 100, 7, 5000, 0, 0),
        (10, 101, 21, 4000, 10, 20),
        (10, 102, 20, 3000, 20, 24),
        (10, 103, 21, 900, 1, 7),
        (11, 110, 20, 8000, 0, 0),
        (12, 120, 21, 700, 0, 0),
        (13, 130, 23, 600, 0, 0),
        (14, 140, 20, 500, 0, 0),
        (499, 499, 7, 300, 0, 0),
    ] {
        let post = Post {
            id,
            place: if id < 104 { id - 100 } else { 0 },
            user,
            name: called(user),
            figure: "hd-180-1".to_owned(),
            written: 4,
            at: THEN - ago,
            text: format!("What post {id} says"),
            condition: Condition::numbered(condition),
            admin: (admin, called(admin)),
        };
        tables.posts.insert((thread, id), post);
    }
}

/// What somebody is told who asks this.
fn answer(store: &Memory, by: Asker, what: &[&str]) -> Vec<Told> {
    let [what, numbers @ ..] = what else {
        panic!("nothing is asked");
    };
    let numbers: Vec<i32> = numbers.iter().map(|n| n.parse().unwrap()).collect();
    let text = "This is long enough";
    match (*what, &numbers[..]) {
        ("open", &[guild]) => affairs::open(store, guild, by, THEN),
        ("threads", &[guild, from]) => affairs::threads(store, guild, from, by),
        ("thread", &[guild, thread]) => affairs::thread(store, guild, thread, by),
        ("posts", &[guild, thread, from, most]) => {
            affairs::posts(store, (guild, thread), from, most, by)
        }
        ("write", &[guild, thread]) => {
            affairs::write(store, (guild, thread), "And so is this", text, by, THEN)
        }
        ("moderate", &[guild, thread, wanted]) => {
            affairs::moderate_thread(store, (guild, thread), wanted, by)
        }
        ("arrange", &[guild, thread, how]) => {
            affairs::arrange(store, (guild, thread), how & 1 == 1, how & 2 == 2, by)
        }
        ("hide", &[guild, thread, post, wanted]) => {
            affairs::moderate_post(store, (guild, thread), post, wanted, by)
        }
        ("rules", &[read, post, start, moderate]) => {
            affairs::set_rules(store, 3, [read, post, start, moderate], by)
        }
        _ => panic!("nobody asks {what}"),
    }
    .unwrap()
}

fn hex(packet: &octane_protocol::Packet) -> String {
    let frame = packet.frame().iter();
    frame.fold(String::new(), |hex, b| format!("{hex}{b:02x}"))
}

/// What is told that the database decides on: that the forum is listed, or how many are unread.
fn listed(what: &str) -> Told {
    let store = Memory::default();
    asked_of(
        &mut store.tables().unwrap(),
        Rules::numbered([0, 0, 0, 2]).unwrap(),
        true,
    );
    let guild = store.guild(3).unwrap().unwrap();
    let reader = Reader {
        user: 21,
        is_staff: false,
        is_owner: false,
        tie: Some(Tie::Member),
    };
    let totals = store.forum_totals(3, reader, THEN - 3500).unwrap();
    let (kind, from, forums) = match what {
        "listed 0" => (2, 0, vec![(guild, totals)]),
        "listed 1" => (0, 1, vec![]),
        "listed -1" => (1, -1, vec![(guild, totals)]),
        _ => return Told::Unread(3),
    };
    Told::Forums {
        kind,
        count: 1,
        from,
        forums,
    }
}

#[test]
fn everybody_is_answered_about_forums_as_by_the_emulator() {
    let path = std::env::var("OCTANE_FORUMS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/forums.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let rules = [
        [0, 0, 0, 2],
        [1, 1, 1, 2],
        [2, 2, 2, 3],
        [0, 3, 3, 3],
        [1, 2, 0, 2],
        [0, 1, 2, 3],
    ];
    let mut compared = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, theirs) = line.split_once('\t').unwrap();
        let Ok([row, who, what]) = <[&str; 3]>::try_from(what.split('/').collect::<Vec<_>>())
        else {
            let ours = listed(what).packet(THEN).unwrap();
            assert_eq!(hex(&ours), theirs, "{what}");
            continue;
        };
        let (row, user): (usize, i32) = (row.parse().unwrap(), who.parse().unwrap());
        let store = Memory::default();
        let rule = Rules::numbered(rules[row % rules.len()]).unwrap();
        asked_of(&mut store.tables().unwrap(), rule, row < rules.len());
        let by = Asker {
            user,
            is_staff: user == 24,
        };
        let what: Vec<&str> = what.split(' ').collect();
        let mut ours = Vec::new();
        for told in answer(&store, by, &what) {
            let is_for_owner = matches!(told, Told::ToOwner(_));
            if is_for_owner && user == 7 {
                continue;
            }
            let packet = told.packet(THEN).unwrap();
            let mut hex = hex(&packet);
            if row > 0 {
                hex.truncate(68);
            }
            ours.push(if is_for_owner {
                format!("7:{hex}")
            } else {
                hex
            });
        }
        assert_eq!(ours.join(" "), theirs, "{line:.40}");
        compared += 1;
    }
    assert!(compared > 5000);
}
