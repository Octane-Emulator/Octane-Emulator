//! What web pages have the database asked before anybody is in.

use octane_server::housekeeping::records::HousekeepingRecords as _;
use octane_server::reception::care::{ReceptionCare, Secret, Welcome};
use octane_server::reception::records::{
    Admission, Barred, Family, NewPassword, Newcomer, Objection, ReceptionRecords, Renaming, Reset,
    Trait,
};

use crate::fixture::Fixture;

const NOW: i64 = 1_800_000_000;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, `rank`, auth_ticket, access_token_version)
    VALUES (1, 'Ada', 'a-hash', 'ada@example.com', 50, '10.0.0.1', '', 6, 'A-ticket', 4),
           (2, 'Zoe', '', NULL, 60, '10.0.0.1', '', 1, '', 0);
INSERT INTO bans (user_id, ip, user_staff_id, timestamp, ban_expire, ban_reason, type)
    VALUES (1, '', 2, 1, 1800000100, 'Rude', 'account'), (1, '', 2, 1, 1800000300, 'Worse', 'super'),
           (1, '', 2, 1, 1900000000, 'Not on them', 'machine'), (2, '', 2, 1, 1799999999, 'Over', 'account'),
           (9, '10.0.0.9', 2, 1, 1800000000, 'There', 'ip');
INSERT INTO items_base (id, public_name, item_name, interaction_type)
    VALUES (20, 'chair', 'chair', 'default'), (21, 'api', 'wf_xtra_var_web_api', 'default');
INSERT INTO room_templates (template_id, title, description, thumbnail, sort_order, enabled, name, room_description, model, users_max, override_model, heightmap, door_x, door_y, door_dir)
    VALUES (3, 'Loft', 'High', 'loft.png', 2, '1', 'My loft', 'Mine', 'model_a', 30, '1', 'xxx', 1, 2, 4),
           (4, 'Flat', 'Low', '', 1, '1', 'My flat', '', 'model_b', 25, '0', '', 0, 0, 2),
           (5, 'Shed', '', '', 0, '0', 'My shed', '', 'model_c', 25, '0', '', 0, 0, 2);
INSERT INTO room_templates_items (template_id, item_id, wall_pos, x, y, z, rot, extra_data, wired_data)
    VALUES (3, 20, '', 1, 2, 0.5, 4, '1', NULL), (3, 21, '', 0, 0, 0, 0, '', NULL), (4, 20, '', 0, 0, 0, 0, '', '');
INSERT INTO ui_news (id, title, body, image, link_text, link_url, enabled, sort_order)
    VALUES (1, 'Old', 'o', NULL, '', '', 1, 0), (2, 'New', 'n', 'pic', 'Go', '/go', 1, 0), (3, 'Off', '', NULL, '', '', 0, 0), (4, 'Last', '', NULL, '', '', 1, 5);
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

#[test]
fn somebody_is_found_by_name_and_by_number() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let ada = store.holder_named("aDA").unwrap().unwrap();
    assert_eq!(
        (ada.user, &*ada.name, &*ada.password.0),
        (1, "Ada", "a-hash")
    );
    assert_eq!((ada.rank, ada.version), (6, 4));
    assert_eq!(store.holder(1).unwrap(), Some(ada));
    assert_eq!(store.holder_named("Bo").unwrap(), None);
    assert_eq!(store.holder(9).unwrap(), None);
}

#[test]
fn the_ban_that_lasts_longest_counts() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let bar = |who| hotel.store.bar(who, NOW).unwrap();
    let ada = bar(Barred::User(1)).unwrap();
    assert_eq!(
        (&*ada.kind, &*ada.reason, ada.until),
        ("super", "Worse", 1_800_000_300)
    );
    assert_eq!(bar(Barred::User(2)), None);
    assert_eq!(bar(Barred::Address("10.0.0.9")).unwrap().reason, "There");
    assert_eq!(bar(Barred::Address("10.0.0.8")), None);

    // The emulator writes newer addresses with all their zeros, and those of a proxy as they come.
    for written in ["2001:db8:0:0:0:0:0:1", "2001:db8::1"] {
        hotel.run(&format!(
            "UPDATE bans SET ip = '{written}' WHERE type = 'ip';\n"
        ));
        let there = bar(Barred::Address("2001:db8::1"));
        assert_eq!(there.unwrap().reason, "There", "{written}");
    }
}

#[test]
fn a_ticket_is_good_until_it_is_over_or_somebody_leaves() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    assert_eq!(store.ticket_holder("A-ticket").unwrap(), Some(1));
    assert_eq!(store.ticket_holder("a-ticket").unwrap(), None);
    let admit = |until| {
        let ticket = Admission {
            user: 1,
            ticket: Secret("nitro-x".to_owned()),
            until,
            address: "10.0.0.7".to_owned(),
        };
        store.admit(&ticket).unwrap();
        store.ticket_holder("nitro-x").unwrap()
    };
    // The database has a clock of its own, which is not at `NOW`.
    assert_eq!(admit(1_000_000_000), None);
    assert_eq!(admit(2_100_000_000), Some(1));
    let until =
        "SELECT CAST(UNIX_TIMESTAMP(auth_ticket_expires_at) AS CHAR) FROM users WHERE id = 1";
    assert_eq!(hotel.ask(until), "2100000000");
    assert_eq!(
        hotel.ask("SELECT ip_current FROM users WHERE id = 1"),
        "10.0.0.7"
    );

    hotel.run("UPDATE users SET online = '1' WHERE id = 1");
    store.leave(1).unwrap();
    store.call_in(1).unwrap();
    let left = "SELECT CONCAT(auth_ticket, '|', online, access_token_version, auth_ticket_expires_at IS NULL) FROM users WHERE id = 1";
    assert_eq!(hotel.ask(left), "|051");
}

#[test]
fn what_is_remembered_goes_on_one_at_a_time_until_it_ends() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let name = "11111111-2222-3333-4444-555555555555";
    store.begin_family(name, 1, "::1", (NOW, NOW + 50)).unwrap();
    let first = Family {
        version: 1,
        is_over: false,
        until: NOW + 50,
    };
    assert_eq!(store.family(name, 1).unwrap(), Some(first));
    assert_eq!(store.family(name, 2).unwrap(), None);
    assert!(store.extend_family(name, 1, "::2", NOW + 90).unwrap());
    assert!(!store.extend_family(name, 1, "::2", NOW + 90).unwrap());
    store.end_family(name).unwrap();
    assert!(!store.extend_family(name, 2, "::2", NOW + 99).unwrap());
    let ended = Family {
        version: 2,
        is_over: true,
        until: NOW + 90,
    };
    assert_eq!(store.family(name, 1).unwrap(), Some(ended));
}

fn newcomer(name: &str, mail: &str, template: i32) -> Newcomer {
    Newcomer {
        name: name.to_owned(),
        mail: mail.to_owned(),
        password: Secret("hash".to_owned()),
        look: "hd-1".to_owned(),
        gender: "F".to_owned(),
        address: "10.0.0.1".to_owned(),
        template,
        at: NOW,
    }
}

#[test]
fn what_there_is_against_an_account_is_found() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let against = |name, mail, most, is_full| {
        let newcomer = newcomer(name, mail, 0);
        store.objection(&newcomer, most, is_full).unwrap()
    };
    let taken = |name, mail| Some(Objection::Taken { name, mail });
    assert_eq!(against("ADA", "x@y.z", 0, false), taken(true, false));
    assert_eq!(
        against("Bo", "ada@example.com", 0, false),
        taken(false, true)
    );
    assert_eq!(
        against("ada", "ada@example.com", 3, false),
        taken(true, true)
    );
    assert_eq!(against("Bo", "x@y.z", 2, false), Some(Objection::TooMany));
    assert_eq!(against("Bo", "x@y.z", 9, true), Some(Objection::TooMany));
    assert_eq!(against("Bo", "x@y.z", 3, false), None);
    assert!(store.is_taken(Trait::Name, "Ada").unwrap());
    assert!(store.is_taken(Trait::Mail, "ada@example.com").unwrap());
    assert!(!store.is_taken(Trait::Name, "Bo").unwrap());

    hotel.run("CREATE TABLE banned_usernames (username VARCHAR(50)); \nINSERT INTO banned_usernames VALUES ('bO')");
    assert_eq!(against("Bo", "x@y.z", 9, true), Some(Objection::Forbidden));
}

#[test]
fn a_new_account_has_all_that_everybody_begins_with() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let welcome = Welcome {
        credits: 5,
        duckets: 6,
        ..ReceptionCare::default().welcome
    };
    let user = hotel
        .store
        .join(&newcomer("Bo", "bo@y.z", 3), &welcome)
        .unwrap();
    let of = |what: &str| {
        hotel.ask(&format!(
            "SELECT CONCAT_WS('|', {what}) FROM users WHERE id = {user}"
        ))
    };
    assert_eq!(
        of("username, mail, look, gender, credits, `rank`"),
        "Bo|bo@y.z|hd-1|F|5|1"
    );
    assert_eq!(
        of("motto, password, ip_register, account_created"),
        "I love Habbo!|hash|10.0.0.1|1800000000"
    );
    let money = format!(
        "SELECT GROUP_CONCAT(type, ':', amount) FROM users_currency WHERE user_id = {user}"
    );
    assert_eq!(hotel.ask(&money), "0:6");
    let set_up = format!(
        "SELECT CAST(completed AS CHAR) FROM users_first_login_setup WHERE user_id = {user}"
    );
    assert_eq!(hotel.ask(&set_up), "1");

    let room = of("home_room");
    let made = format!(
        "SELECT CONCAT_WS('|', owner_id = {user}, owner_name, name, description, model = 'custom_{room}', users_max) FROM rooms WHERE id = {room}"
    );
    assert_eq!(hotel.ask(&made), "1|Bo|My loft|Mine|1|30");
    let shape = format!(
        "SELECT CONCAT_WS('|', heightmap, door_x, door_y, door_dir) FROM room_models_custom WHERE id = {room}"
    );
    assert_eq!(hotel.ask(&shape), "xxx|1|2|4");
    let inside = format!(
        "SELECT GROUP_CONCAT(item_id, '|', x, '|', y, '|', rot, '|', extra_data, '|', user_id = {user}) FROM items WHERE room_id = {room}"
    );
    assert_eq!(hotel.ask(&inside), "20|1|2|4|1|1");

    // The room of a newcomer is called after them, if the one it is made like has a place for that.
    hotel.run(
        "UPDATE room_templates SET name = '%username%s flat', room_description = 'By %username%' \
         WHERE template_id = 4",
    );
    let user = hotel
        .store
        .join(&newcomer("Di", "di@y.z", 4), &welcome)
        .unwrap();
    let called =
        format!("SELECT CONCAT(name, '|', description) FROM rooms WHERE owner_id = {user}");
    assert_eq!(hotel.ask(&called), "Dis flat|By Di");

    // A room that is not to be had is no reason to turn somebody away.
    let other = hotel
        .store
        .join(&newcomer("Cy", "cy@y.z", 5), &welcome)
        .unwrap();
    let home = format!("SELECT CAST(home_room AS CHAR) FROM users WHERE id = {other}");
    assert_eq!(hotel.ask(&home), "0");
}

#[test]
fn news_and_rooms_come_in_their_order() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let templates = hotel.store.templates().unwrap();
    let ids: Vec<i32> = templates.iter().map(|template| template.id).collect();
    assert_eq!(ids, [4, 3]);
    assert_eq!(templates[1].thumbnail, "loft.png");
    let news = hotel.store.news(2).unwrap();
    let ids: Vec<i32> = news.iter().map(|story| story.id).collect();
    assert_eq!(ids, [2, 1]);
    assert_eq!(
        (news[0].image.as_deref(), &*news[0].link_url),
        (Some("pic"), "/go")
    );
    assert_eq!(news[1].image, None);
}

#[test]
fn a_link_for_a_forgotten_password_is_good_once() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    assert_eq!(store.holder_at("ada@example.com").unwrap().unwrap().user, 1);
    assert_eq!(store.holder_at("bo@example.com").unwrap(), None);
    assert_eq!(store.last_reset(1).unwrap(), None);

    let (first, last) = ("Aaaaaaaaaaaaaaaaaaaa", "Bbbbbbbbbbbbbbbbbbbb");
    store.keep_reset(1, first, NOW, "10.0.0.1").unwrap();
    store.keep_reset(1, last, NOW + 5, "10.0.0.1").unwrap();
    assert_eq!(store.last_reset(1).unwrap(), Some(NOW + 5));
    assert_eq!(store.reset(first).unwrap(), None);
    assert_eq!(store.reset(&last.to_lowercase()).unwrap(), None);
    let reset = Reset {
        user: 1,
        until: NOW + 5,
    };
    assert_eq!(store.reset(last).unwrap(), Some(reset));

    let times = (NOW, NOW + 100);
    store.begin_family("family", 1, "10.0.0.1", times).unwrap();
    let new = |token: Option<&str>| NewPassword {
        user: 1,
        password: Secret("b-hash".to_owned()),
        reset: token.map(str::to_owned),
    };
    assert!(!store.renew_password(&new(Some(first))).unwrap());
    assert_eq!(&*store.holder(1).unwrap().unwrap().password.0, "a-hash");
    assert!(store.renew_password(&new(Some(last))).unwrap());
    assert!(!store.renew_password(&new(Some(last))).unwrap());
    let ada = store.holder(1).unwrap().unwrap();
    assert_eq!((&*ada.password.0, ada.version), ("b-hash", 5));
    assert!(store.family("family", 1).unwrap().unwrap().is_over);
    assert_eq!(store.ticket_holder("A-ticket").unwrap(), None);
    let link = |token| store.keep_reset(1, token, NOW, "10.0.0.1").unwrap();
    link(first);
    assert!(store.renew_password(&new(None)).unwrap());
    assert_eq!(store.holder(1).unwrap().unwrap().version, 6);
    assert_eq!(
        store.reset(first).unwrap(),
        None,
        "another password ends it"
    );
    link(last);
    store.set_mail(1, "ida@example.com").unwrap();
    assert_eq!(
        store.reset(last).unwrap(),
        None,
        "and so does another address"
    );
    assert_eq!(store.holder(1).unwrap().unwrap().mail, "ida@example.com");
    link(first);
    store.keep_reset(2, last, NOW, "10.0.0.1").unwrap();
    assert!(store.set_password(1, "c-hash").unwrap());
    assert_eq!(store.reset(first).unwrap(), None, "and one from the staff");
    assert!(store.reset(last).unwrap().is_some(), "but not of others");
}

#[test]
fn another_name_goes_on_their_rooms_and_not_twice_in_a_row() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run("INSERT INTO rooms (id, owner_id, owner_name) VALUES (5, 1, 'Ada'), (6, 2, 'Zoe')");
    let store = &hotel.store;
    let family = store.begin_family("family", 1, "10.0.0.1", (NOW, NOW + 100));
    family.unwrap();
    let rename = |name, now| store.rename(1, name, now, 100, 0).unwrap();
    assert_eq!(rename("Zoe", NOW), Renaming::Taken);
    assert_eq!(rename("Eve", NOW), Renaming::Done);
    assert_eq!(rename("Ida", NOW + 99), Renaming::TooSoon);

    let eve = store.holder(1).unwrap().unwrap();
    assert_eq!((&*eve.name, eve.renamed_at, eve.version), ("Eve", NOW, 5));
    assert_eq!(eve.mail, "ada@example.com");
    assert!(store.family("family", 1).unwrap().unwrap().is_over);
    let owners = hotel.ask("SELECT GROUP_CONCAT(owner_name ORDER BY id) FROM rooms");
    assert_eq!(owners, "Eve,Zoe");
    assert_eq!(rename("Ida", NOW + 100), Renaming::Done);
}

#[test]
fn a_name_and_a_mail_can_be_of_another() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let is_of_another = |what, value, user| store.is_of_another(what, value, user).unwrap();
    assert!(is_of_another(Trait::Name, "ADA", 2) && !is_of_another(Trait::Name, "ADA", 1));
    let mail = "ada@example.com";
    assert!(is_of_another(Trait::Mail, mail, 2) && !is_of_another(Trait::Mail, mail, 1));
    assert!(!store.is_forbidden("Ada").unwrap());
    store.set_mail(2, "zoe@example.com").unwrap();
    let zoe = store.holder(2).unwrap().unwrap();
    assert_eq!((&*zoe.mail, zoe.renamed_at), ("zoe@example.com", 0));
}

#[test]
fn a_name_that_is_kept_for_somebody_is_not_free() {
    if Fixture::is_old() {
        return;
    }
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let rename = |user, name, now| store.rename(user, name, now, 0, 1).unwrap();
    assert_eq!(rename(1, "Eve", NOW), Renaming::Done);
    assert!(store.is_taken(Trait::Name, "ada").unwrap());
    assert!(store.is_of_another(Trait::Name, "ada", 2).unwrap());
    assert!(!store.is_of_another(Trait::Name, "ada", 1).unwrap());
    let newcomer = newcomer("ADA", "new@example.com", 0);
    assert_eq!(
        store.objection(&newcomer, 0, false).unwrap(),
        Some(Objection::Taken {
            name: true,
            mail: false
        })
    );
    assert_eq!(rename(1, "Ida", NOW + 1), Renaming::Full);
    assert_eq!(rename(1, "Ada", NOW + 1), Renaming::Done, "it is theirs");
    let kept = "SELECT GROUP_CONCAT(name) FROM users_reserved_names";
    assert_eq!(hotel.ask(kept), "Eve");
}
