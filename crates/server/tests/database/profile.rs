//! What is known of people, in the database.

use octane_game::room::profile::Backdrop;
use octane_server::account::{Preferences, Privacy, Volumes};
use octane_server::friend::Whom;
use octane_server::profile::records::ProfileRecords as _;
use octane_server::profile::{Chooser, Flourish, Part, Setting, stood};
use octane_server::store::{Caller, Login, Store as _};

use crate::fixture::Fixture;

#[test]
fn somebody_is_told_of_in_full() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, last_online, ip_register, ip_current, \
                 background_id, profile_avatar_direction, profile_avatar_offset_x, profile_background_style) \
             VALUES (1, 'Ada', '', 5, 9, '', '', 12, 44, -40, '#ffffff'), (2, 'Bo', '', 0, 0, '', '', 0, 2, 0, '');\n \
         INSERT INTO users_settings (user_id, achievement_score, hide_profile) VALUES (1, 60, '1');\n \
         INSERT INTO messenger_friendships (user_one_id, user_two_id, relation) VALUES (1, 2, 3), (1, 7, 0);\n \
         INSERT INTO messenger_friendrequests (user_to_id, user_from_id) VALUES (1, 2);\n \
         INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (1, 0, 'A'), (1, 1, 'B');\n \
         INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (4, 1, 'Ada', 'Four'), (5, 1, 'Ada', 'Five');\n \
         INSERT INTO guilds (id, user_id, name, description, room_id, color_one, color_two, badge, date_created) \
             VALUES (30, 1, 'Late', '', 4, 1, 1, 'b1', 0), (31, 1, 'Early', '', 5, 1, 1, 'b2', 0);\n \
         INSERT INTO guilds_members (guild_id, user_id, level_id, member_since) VALUES (30, 1, 2, 9), (31, 1, 0, 3);",
    );
    let store = &hotel.store;
    let ada = store
        .person_in_full(&Whom::Called("Ada".to_owned()), 2)
        .unwrap()
        .unwrap();
    assert_eq!(
        (ada.id, ada.joined, ada.last_here, ada.score),
        (1, 5, 9, 60)
    );
    assert_eq!((ada.friends, ada.badges), (2, 2));
    assert!(ada.is_hidden && ada.is_asked);
    assert_eq!(
        (ada.setting.backdrop.background, ada.setting.pose),
        (12, stood([2, -16, 0]))
    );
    assert_eq!(ada.mixture, "#ffffff");
    let guilds: Vec<i32> = ada.guilds.iter().map(|guild| guild.id).collect();
    assert_eq!(guilds, [31, 30]);
    let bo = store.person_in_full(&Whom::User(2), 1).unwrap().unwrap();
    assert!(!bo.is_hidden && !bo.is_asked);
    assert!(store.person_in_full(&Whom::User(3), 1).unwrap().is_none());

    let (is_hidden, bonds) = store.bonds(1).unwrap();
    assert!(is_hidden);
    assert_eq!(bonds.len(), 1);
    assert_eq!(
        (bonds[0].relation, bonds[0].friend, bonds[0].name.as_str()),
        (3, 2, "Bo")
    );
}

#[test]
fn what_somebody_picks_and_likes_is_kept() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current) \
             VALUES (1, 'Ada', '', 0, '', '');\n \
         INSERT INTO users_settings (user_id) VALUES (1);\n \
         DELETE FROM infostand_backgrounds;\n \
         INSERT INTO infostand_backgrounds (id, category, min_rank, is_hc_only) VALUES (3, 'card', 2, 0);",
    );
    let store = &hotel.store;
    let gallery = store.gallery().unwrap();
    let staff = Chooser {
        rank: 2,
        ..Chooser::default()
    };
    assert!(gallery.allows(staff, Part::Card, 3));
    assert!(!gallery.allows(Chooser::default(), Part::Card, 3));
    assert!(!gallery.allows(staff, Part::Border, 3));

    let setting = Setting {
        backdrop: Backdrop {
            background: 1,
            stand: 2,
            overlay: 3,
            card: 4,
            border: 5,
        },
        flourish: Flourish {
            banner: 6,
            accent: 0x1FF_00AA,
        },
        pose: stood([7, -3, 16]),
    };
    store.keep_setting(1, setting).unwrap();
    let kept = store
        .person_in_full(&Whom::User(1), 1)
        .unwrap()
        .unwrap()
        .setting;
    assert_eq!(kept, setting);

    store.block(1, 5, true).unwrap();
    store.block(1, 5, true).unwrap();
    store.block(1, 6, true).unwrap();
    store.block(1, 5, false).unwrap();
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(target_id) FROM users_blocked"),
        "6"
    );

    let likes = Preferences {
        volumes: Volumes {
            system: 1,
            furniture: 2,
            music: 3,
            soundboard: 4,
            wired: 5,
        },
        privacy: Privacy {
            hides_online: true,
            ..Privacy::default()
        },
        ui_flags: 65_535,
        chat_mode: 1,
        chat_width: 2,
        online_notices: 2,
        wired_menu: "1,0,1,0,illumina".to_owned(),
        ..Preferences::default()
    };
    store.keep_preferences(1, &likes).unwrap();
    let is_kept = "SELECT COUNT(*) FROM users_settings WHERE volume_wired = 5 AND volume_trax = 3 AND hide_online = '1' \
         AND block_following = '0' AND ui_flags = 65535 AND chat_mode = 1 AND chat_bubble_width = 2 \
         AND online_indicator_preference = 2 AND wired_menu_preferences = '1,0,1,0,illumina'";
    assert_eq!(hotel.ask(is_kept), "1");
}

#[test]
fn whoever_tried_rooms_out_the_last_time_does_not_when_they_come_in() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands) \
             VALUES (1, 'User', 1, '', '', '', '0');\n \
         INSERT INTO users (id, username, password, account_created, ip_register, ip_current, auth_ticket) \
             VALUES (1, 'Ada', '', 0, '', '', 'a-ticket-for-ada');\n \
         INSERT INTO users_settings (user_id, wired_menu_preferences) VALUES (1, '0,0,1,0,');",
    );
    let ticket = octane_session::ticket::validate("a-ticket-for-ada").unwrap();
    let caller = Caller {
        address: "203.0.113.7".parse().unwrap(),
        machine: String::new(),
    };
    let login = hotel.store.redeem(&ticket, &caller, 100).unwrap();
    let Login::Known(account) = login else {
        panic!("they are let in");
    };
    let likes = account.preferences;
    assert_eq!(likes.wired_menu, "0,0,1,0,", "their client has it back");
    assert!(!likes.tries_rooms);
}
