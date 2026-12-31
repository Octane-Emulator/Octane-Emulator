//! Groups, and who is what to them.

use octane_server::guild::affairs;
use octane_server::guild::badge::PartKind;
use octane_server::guild::forum::records::ForumRecords;
use octane_server::guild::forum::{Condition, Reader, Rules, Totals};
use octane_server::guild::invitation::affairs as invitations;
use octane_server::guild::invitation::records::InvitationRecords;
use octane_server::guild::invitation::{Invitation, Openness as MayAsk, Search};
use octane_server::guild::records::GuildRecords;
use octane_server::guild::{Actor, Charter, Founded, Leaf, Openness, Tie};

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`, look,
        credits)
    VALUES (1, 'Ada', '', 0, '', '', 1, 'hd-1', 100), (2, 'Zoe', '', 0, '', '', 1, 'hd-2', 0),
        (3, 'Bo', '', 0, '', '', 1, 'hd-3', 0), (4, 'Al_x', '', 0, '', '', 1, 'hd-4', 0);
INSERT INTO users_settings (user_id) VALUES (1), (2), (3), (4);
INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 1, 'Ada', 'Five'), (6, 1, 'Ada', 'Six'),
    (7, 2, 'Zoe', 'Seven');
INSERT INTO room_rights (room_id, user_id) VALUES (5, 2);
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn charter(price: i32) -> Charter {
    Charter {
        user: 1,
        name: "Zoë's & co".to_owned(),
        description: "What we do".to_owned(),
        room: 5,
        colours: (3, 4),
        badge: "b001020".to_owned(),
        price,
        is_locked: false,
    }
}

/// Has the group made that the tests are about, and tells its number.
fn found(hotel: &Fixture) -> i32 {
    match affairs::found(&hotel.store, &charter(10), None, 1000).unwrap() {
        Founded::Done { guild, .. } => guild.id,
        refused => panic!("{refused:?}"),
    }
}

fn actor(user: i32) -> Actor {
    Actor {
        user,
        runs_all: false,
    }
}

fn leaf(page: i32, level: i32, query: &str) -> Leaf {
    Leaf {
        page,
        level,
        query: query.to_owned(),
    }
}

#[test]
fn a_group_is_paid_for_and_made_or_neither() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let rooms = store.rooms_without_guild(1).unwrap();
    let rooms: Vec<_> = rooms.iter().map(|r| (r.id, r.has_right_holders)).collect();
    assert_eq!(rooms, [(6, false), (5, true)]);

    assert!(store.found_guild(&charter(101), 1000).unwrap().is_none());
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM guilds"), "0");
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 1"), "100");

    let id = found(&hotel);
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 1"), "90");
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM room_rights"), "0");
    let guild = store.guild(id).unwrap().unwrap();
    assert_eq!(guild.name, "Zoë's & co");
    assert_eq!((guild.room, guild.room_name.as_str()), (5, "Five"));
    assert_eq!((guild.owner_name.as_str(), guild.made), ("Ada", 1000));
    assert_eq!((guild.members, guild.asking), (1, 0));
    assert_eq!(guild.openness, Openness::Open);
    assert_eq!(store.guild_of_room(5).unwrap(), Some((1, id)));
    assert_eq!(store.guild_of_room(99).unwrap(), None);
    assert_eq!(store.tie(id, 1).unwrap().unwrap().tie, Tie::Owner);
    // The room has one now.
    assert!(matches!(
        affairs::found(store, &charter(0), None, 1000).unwrap(),
        Founded::Refused(_)
    ));
}

#[test]
fn people_come_into_a_group_and_go() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    let mut guild = store.guild(id).unwrap().unwrap();
    guild.openness = Openness::Exclusive;
    guild.members_decorate = true;
    guild.has_forum = true;
    guild.members_invite = true;
    guild.badge = "b003".to_owned();
    store.set_guild(&guild).unwrap();
    let kept = store.guild(id).unwrap().unwrap();
    assert_eq!(kept, guild);

    for user in [2, 3, 4] {
        affairs::join(store, id, user, 2000 + i64::from(user)).unwrap();
    }
    assert_eq!(store.asking(id, 2).unwrap(), [2, 3]);
    assert_eq!(store.count_guilds_of(2).unwrap(), 0);
    let let_in = affairs::let_in(store, id, Some(2), actor(1), 3000).unwrap();
    assert_eq!(let_in.unwrap().who, [2]);
    assert_eq!(store.guilds_of(2).unwrap(), [id]);
    affairs::let_in(store, id, None, actor(1), 3001).unwrap();
    assert_eq!(store.guild(id).unwrap().unwrap().members, 4);

    affairs::rank(store, id, 3, true, actor(1)).unwrap();
    let page = |leaf: Leaf| {
        let (members, count) = store.guild_members(id, &leaf).unwrap();
        let users: Vec<i32> = members.iter().map(|member| member.user).collect();
        (users, count)
    };
    assert_eq!(page(leaf(0, 0, "")), (vec![1, 3, 2, 4], 4));
    assert_eq!(page(leaf(1, 0, "")), (vec![], 4));
    assert_eq!(page(leaf(0, 1, "")), (vec![1, 3], 2));
    assert_eq!(page(leaf(0, 0, "Zo")), (vec![2], 1));

    affairs::remove(store, id, 2, true, actor(3))
        .unwrap()
        .unwrap();
    assert_eq!(store.tie(id, 2).unwrap().unwrap().tie, Tie::Blocked);
    assert_eq!(page(leaf(0, 3, "")), (vec![2], 1));
    assert!(affairs::unblock(store, id, 2, actor(3)).unwrap());
    assert_eq!(store.tie(id, 2).unwrap(), None);
}

/// The emulator has whoever was not in the hotel go on showing it, and does not let them stop as they are not in it.
#[test]
fn whoever_is_put_out_of_a_group_does_not_show_it_any_more() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    let shown = |user| {
        hotel.ask(&format!(
            "SELECT guild_id FROM users_settings WHERE user_id = {user}"
        ))
    };
    for (user, for_good) in [(2, false), (3, true)] {
        store.enter_guild(id, user, Tie::Member, 1).unwrap();
        store.wear_guild(user, id).unwrap();
        affairs::remove(store, id, user, for_good, actor(1))
            .unwrap()
            .unwrap();
        assert_eq!(shown(user), "0");
    }
    // Another group stays on show.
    store.enter_guild(id, 4, Tie::Member, 1).unwrap();
    store.wear_guild(4, 77).unwrap();
    affairs::remove(store, id, 4, false, actor(1))
        .unwrap()
        .unwrap();
    assert_eq!(shown(4), "77");
}

#[test]
fn what_is_a_groups_goes_with_it() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    hotel.run(&format!(
        "INSERT INTO guilds_forums_threads (id, guild_id, opener_id, subject) VALUES
             (1, {id}, 1, 'Ours'), (2, 999, 1, 'Theirs');
         INSERT INTO guilds_forums_comments (id, thread_id, user_id, message, created_at) VALUES
             (1, 1, 1, 'Hello', 0), (2, 2, 1, 'Hello', 0);
         INSERT INTO items_base (id, sprite_id, item_name, public_name, type)
             VALUES (1, 1, 'chair', 'Chair', 's');
         INSERT INTO items (id, user_id, room_id, item_id, guild_id) VALUES (1, 2, 5, 1, {id});"
    ));
    assert_eq!(store.count_furniture(5, 2).unwrap(), 1);
    assert!(store.is_in_room(1, 5).unwrap());
    assert!(!store.is_in_room(1, 6).unwrap());
    store.wear_guild(1, id).unwrap();

    store.clear_forum(id).unwrap();
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(id) FROM guilds_forums_threads"),
        "2"
    );
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(id) FROM guilds_forums_comments"),
        "2"
    );
    store.delete_guild(id).unwrap();
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM guilds"), "0");
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM guilds_members"), "0");
    assert_eq!(hotel.ask("SELECT guild_id FROM rooms WHERE id = 5"), "0");
    assert_eq!(hotel.ask("SELECT guild_id FROM items WHERE id = 1"), "0");
    assert_eq!(
        hotel.ask("SELECT guild_id FROM users_settings WHERE user_id = 1"),
        "0"
    );
}

#[test]
fn a_hotel_knows_what_badges_are_made_of() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "INSERT INTO guilds_elements (id, firstvalue, secondvalue, type) VALUES
             (1, 'base_1', 'mask_1', 'base'), (1, 'ffffff', '', 'base_color'), (2, '000000', '', 'symbol_color'),
             (3, 'symbol_3', '', 'symbol'), (4, 'c0ffee', '', 'background_color')",
    );
    let mut kinds: Vec<_> = hotel.store.guild_parts().unwrap();
    kinds.sort_by_key(|part| (part.id, part.first.clone()));
    let kinds: Vec<_> = kinds.iter().map(|part| part.kind).collect();
    assert_eq!(
        kinds,
        [
            PartKind::Base,
            PartKind::BaseColour,
            PartKind::SymbolColour,
            PartKind::Symbol,
            PartKind::BackgroundColour
        ]
    );
}

/// What somebody looks for in the window with groups.
fn search(shelf: i32, query: &str) -> Search {
    Search {
        request: 1,
        shelf,
        chunk: 0,
        query: query.to_owned(),
        order: -1,
    }
}

#[test]
fn people_are_asked_to_join_and_do() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    let ask = |user: i32, now: i64| Invitation {
        id: 0,
        guild: id,
        user,
        inviter: 1,
        inviter_name: String::new(),
        room: 5,
        since: now,
    };
    let first = store.invite(&ask(2, 1000)).unwrap();
    let second = store.invite(&ask(3, 1001)).unwrap();
    assert_eq!(store.asked_to_join(id).unwrap(), [(first, 2), (second, 3)]);
    let mut asked = store.invitation_to(id, 2).unwrap().unwrap();
    assert_eq!((asked.id, asked.room, asked.since), (first, 5, 1000));
    asked.since = 2000;
    store.renew_invitation(&asked).unwrap();
    let of_them = store.invitations_of(2).unwrap();
    assert_eq!(of_them.len(), 1);
    assert_eq!(
        (of_them[0].since, of_them[0].inviter_name.as_str()),
        (2000, "Ada")
    );

    let (invited, count) = store.invited(id, &leaf(0, 4, "")).unwrap();
    let names: Vec<_> = invited.iter().map(|i| i.name.as_str()).collect();
    assert_eq!((names, count), (vec!["Bo", "Zoe"], 2));
    assert_eq!(store.invited(id, &leaf(0, 4, "Zo")).unwrap().1, 1);

    // Whoever had asked by themselves is let in with the same row.
    store.enter_guild(id, 3, Tie::Asking, 1500).unwrap();
    let asked = store.invitation(second).unwrap().unwrap();
    store
        .accept_invitation(&asked, Some(Tie::Asking), 3000)
        .unwrap();
    let asked = store.invitation(first).unwrap().unwrap();
    store.accept_invitation(&asked, None, 3001).unwrap();
    let ties = store.ties_of(3).unwrap();
    assert_eq!(ties, [(id, Tie::Member, 3000)]);
    assert_eq!(store.tie(id, 2).unwrap().unwrap().since, 3001);
    assert_eq!(store.count_invitations(2).unwrap(), 0);

    store.invite(&ask(4, 1)).unwrap();
    store.drop_invitations_of(4).unwrap();
    let last = store.invite(&ask(4, 1)).unwrap();
    assert!(store.drop_invitation(last).unwrap());
    assert!(!store.drop_invitation(last).unwrap());
}

#[test]
fn wired_asks_people_to_join_and_puts_them_out() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    let own = |user| {
        let own = store.guilds_owned_by(user).unwrap().into_iter();
        own.map(|guild| (guild.id, guild.name)).collect::<Vec<_>>()
    };
    assert_eq!(own(1), [(id, "Zoë's & co".to_owned())]);
    assert_eq!(own(2), []);

    affairs::join(store, id, 3, 1000).unwrap();
    affairs::let_in(store, id, Some(3), actor(1), 1000).unwrap();
    let guild = store.guild(id).unwrap().unwrap();
    let askable = || invitations::askable(store, &guild, vec![1, 2, 3, 4]);
    assert_eq!(askable(), [2, 4]);
    let asked = invitations::invite_by_wired(store, (id, 5), 2, 2000).unwrap();
    let (invitation, _, count) = asked.unwrap();
    assert_eq!((invitation.user, invitation.inviter, count), (2, 0, 1));
    assert_eq!(askable(), [4]);
    let again = invitations::invite_by_wired(store, (id, 5), 2, 3000).unwrap();
    assert!(again.is_none(), "the one they have stays as it is");
    // It is there as any other, although nobody has asked them.
    let of_them = store.invitations_of(2).unwrap();
    let [kept] = &of_them[..] else {
        panic!("they have one: {of_them:?}");
    };
    assert_eq!((kept.id, kept.room, kept.since), (invitation.id, 5, 2000));
    assert_eq!((kept.inviter, kept.inviter_name.as_str()), (0, ""));

    let gone = |user| affairs::dismiss(store, &guild, user).unwrap();
    assert!(gone(1).is_none() && gone(2).is_none());
    assert_eq!(gone(3).map(|removed| removed.user), Some(3));
    assert_eq!(store.tie(id, 3).unwrap(), None);
}

#[test]
fn a_hotel_knows_who_may_ask_whom() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    assert_eq!(store.may_be_invited(2).unwrap(), MayAsk::Friends);
    assert!(store.set_may_be_invited(2, MayAsk::Close).unwrap());
    assert!(store.set_may_be_invited(2, MayAsk::Close).unwrap());
    assert!(!store.set_may_be_invited(99, MayAsk::Close).unwrap());
    assert_eq!(store.may_be_invited(2).unwrap(), MayAsk::Close);
    hotel.run(
        "INSERT INTO messenger_friendships (user_one_id, user_two_id, relation)
             VALUES (1, 2, 0), (2, 1, 3);
         INSERT INTO users_blocked (user_id, target_id) VALUES (3, 1)",
    );
    assert!(store.is_close(2, 1).unwrap());
    assert!(!store.is_close(1, 2).unwrap());
    assert!(store.is_blocked(1, 3).unwrap() && store.is_blocked(3, 1).unwrap());
    assert!(!store.is_blocked(1, 2).unwrap());
}

#[test]
fn groups_are_found_by_how_new_and_how_popular_they_are() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "INSERT INTO guilds (id, user_id, name, room_id, rights, badge, date_created) VALUES
             (1, 1, 'One', 5, '1', 'b', 30), (2, 1, 'Two', 6, '1', 'b', 10),
             (3, 2, 'Three_', 7, '1', 'b', 30);
         INSERT INTO guilds_members (guild_id, user_id, level_id, member_since) VALUES
             (1, 1, 0, 500), (2, 1, 0, 500), (2, 2, 2, 600), (3, 2, 0, 100), (3, 3, 3, 600)",
    );
    let store = &hotel.store;
    assert_eq!(store.newest(&search(5, "")).unwrap(), (vec![3, 1, 2], 3));
    assert_eq!(store.newest(&search(5, "_")).unwrap(), (vec![3], 1));
    let trending = store.trending(&search(4, ""), 400).unwrap();
    assert_eq!(trending, (vec![(2, 2), (1, 1)], 2));
    let guilds = store.guilds(&[2, 99, 1]).unwrap();
    let guilds: Vec<_> = guilds.iter().map(|guild| guild.id).collect();
    assert_eq!(guilds, [2, 1]);
    assert_eq!(store.guild_badges().unwrap(), ["b"]);
}

/// Somebody who is this to a group.
const fn reader(user: i32, tie: Option<Tie>) -> Reader {
    Reader {
        user,
        is_staff: false,
        is_owner: false,
        tie,
    }
}

#[test]
fn a_forum_keeps_what_people_write() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let id = found(&hotel);
    let first = store.start_thread(id, 1, "A subject", "Text", 100).unwrap();
    let second = store.start_thread(id, 2, "Another", "Text", 200).unwrap();
    let answer = store.write_post(first, 3, "An answer", 300).unwrap();
    let mut thread = store.thread(first, 1000).unwrap().unwrap();
    assert_eq!((thread.guild, thread.posts, thread.unread), (id, 2, 0));
    assert_eq!((thread.started, thread.updated), (100, 300));
    assert_eq!(thread.opener, (1, "Ada".to_owned()));
    let last = thread.last.clone().unwrap();
    assert_eq!((last.id, last.user, last.at), (answer, 3, 300));

    let of = |reader: Reader, from, seen| {
        let threads = store.threads(id, reader, from, seen).unwrap();
        let threads = threads.iter().map(|thread| (thread.id, thread.unread));
        threads.collect::<Vec<_>>()
    };
    let member = reader(2, Some(Tie::Member));
    assert_eq!(of(member, 0, 150), [(first, 1), (second, 1)]);
    assert_eq!(of(member, 1, 250), [(second, 0)]);
    thread.condition = Condition::Hidden;
    store.set_thread(&thread).unwrap();
    assert_eq!(of(member, 0, 0), [(second, 1)]);
    assert_eq!(of(reader(2, Some(Tie::Admin)), 0, 0).len(), 2);
    thread.condition = Condition::Restored;
    (thread.is_pinned, thread.is_locked) = (true, true);
    store.set_thread(&thread).unwrap();
    let thread = store.thread(first, 1000).unwrap().unwrap();
    assert!(thread.is_pinned && thread.is_locked);

    let posts = store.posts(first, 1, 20).unwrap();
    assert_eq!(posts.len(), 1);
    assert_eq!((posts[0].place, posts[0].written), (1, 1));
    assert_eq!(
        (posts[0].name.as_str(), posts[0].text.as_str()),
        ("Bo", "An answer")
    );
    store.set_post(answer, Condition::HiddenByStaff, 1).unwrap();
    let post = store.post(first, answer).unwrap().unwrap();
    assert_eq!((post.condition, post.place), (Condition::HiddenByStaff, 1));
    assert_eq!(post.admin, (1, "Ada".to_owned()));
    assert_eq!(store.post(second, answer).unwrap(), None);

    let totals = store.forum_totals(id, member, 150).unwrap();
    assert_eq!((totals.threads, totals.posts, totals.unread), (2, 3, 2));
    assert_eq!(totals.last.unwrap().id, answer);
    assert_eq!(
        store.forum_totals(99, member, 0).unwrap(),
        Totals::default()
    );
    let mut hidden = store.thread(first, 150).unwrap().unwrap();
    assert_eq!((hidden.unread, &*hidden.admin.1), (1, ""));
    hidden.condition = Condition::HiddenByStaff;
    hidden.admin.0 = 1;
    store.set_thread(&hidden).unwrap();
    assert_eq!(store.thread(first, 1000).unwrap().unwrap().admin.1, "Ada");
    let totals = store.forum_totals(id, member, 0).unwrap();
    assert_eq!((totals.threads, totals.posts, totals.unread), (1, 1, 1));
    assert_eq!(totals.last.unwrap().user, 2);
    assert_eq!(store.written_at(id, answer).unwrap(), Some(300));
    assert_eq!(store.written_at(99, answer).unwrap(), None);

    let mut guild = store.guild(id).unwrap().unwrap();
    assert_eq!(guild.rules, Rules::numbered([0, 0, 0, 2]).unwrap());
    guild.rules = Rules::numbered([2, 3, 1, 3]).unwrap();
    store.set_guild(&guild).unwrap();
    assert_eq!(store.guild(id).unwrap().unwrap(), guild);
}

#[test]
fn a_hotel_knows_which_forums_are_read() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "INSERT INTO guilds (id, user_id, name, room_id, badge, date_created, forum, read_forum)
             VALUES (1, 1, 'One', 5, 'b', 1, '1', 'EVERYONE'),
                 (2, 1, 'Two', 6, 'b', 1, '1', 'MEMBERS'),
                 (3, 1, 'Three', 7, 'b', 1, '0', 'EVERYONE');
         INSERT INTO guilds_members (guild_id, user_id, level_id) VALUES (1, 2, 2), (2, 2, 3), (3, 2, 2)",
    );
    let store = &hotel.store;
    store.start_thread(1, 1, "A subject", "Text", 100).unwrap();
    let thread = store.start_thread(2, 1, "A subject", "Text", 100).unwrap();
    store.write_post(thread, 1, "Text", 200).unwrap();
    store.start_thread(3, 1, "A subject", "Text", 100).unwrap();
    // Only those that everybody may read are listed, and only those of groups one is in are one's own.
    assert_eq!(store.active_forums(50).unwrap(), [1]);
    assert_eq!(store.active_forums(100).unwrap(), [0; 0]);
    assert_eq!(store.forums_of(2).unwrap(), [1]);
    hotel.run(
        "UPDATE guilds_members SET level_id = 2 WHERE guild_id = 2;
         UPDATE guilds SET read_forum = 'EVERYONE' WHERE id = 2",
    );
    assert_eq!(store.active_forums(50).unwrap(), [2, 1]);
    assert_eq!(store.forums_of(2).unwrap(), [2, 1]);

    assert_eq!(store.unread_forums(2, false).unwrap(), 2);
    hotel.run("UPDATE guilds_forums_threads SET state = 10 WHERE guild_id = 2");
    let mut unread = vec![store.unread_forums(2, false).unwrap()];
    unread.push(store.unread_forums(2, true).unwrap());
    hotel.run("UPDATE guilds_members SET level_id = 1 WHERE guild_id = 2");
    unread.push(store.unread_forums(2, false).unwrap());
    assert_eq!(unread, [1, 2, 2]);
    // What only those who run a group may read is no news to anybody else in it.
    hotel.run("UPDATE guilds SET read_forum = 'ADMINS' WHERE id = 1");
    unread = vec![store.unread_forums(2, false).unwrap()];
    unread.push(store.unread_forums(2, true).unwrap());
    hotel.run("UPDATE guilds SET user_id = 2 WHERE id = 1");
    unread.push(store.unread_forums(2, false).unwrap());
    hotel.run("UPDATE guilds SET user_id = 1, read_forum = 'EVERYONE' WHERE id = 1");
    assert_eq!(unread, [1, 2, 2]);

    assert_eq!(store.forum_seen(2, 1).unwrap(), 0);
    store.visit_forum(2, 1, 150).unwrap();
    store.visit_forum(2, 1, 900).unwrap();
    // Where nobody writes down apart who has been there, whoever has been has read it.
    let read_at_first = if Fixture::is_old() { 150 } else { 0 };
    assert_eq!(store.forum_seen(2, 1).unwrap(), read_at_first);
    store.read_forum(2, 1, 160).unwrap();
    store.read_forum(2, 1, 90).unwrap();
    store.read_forum(2, 2, 160).unwrap();
    store.visit_forum(3, 2, 160).unwrap();
    store.visit_forum(1, 2, 160).unwrap();
    store.visit_forum(1, 3, 160).unwrap();
    assert_eq!(store.forum_seen(2, 1).unwrap(), 160);
    assert_eq!(store.unread_forums(2, false).unwrap(), 1);
    assert_eq!(store.visited_forums(155).unwrap(), [2, 1]);
}
