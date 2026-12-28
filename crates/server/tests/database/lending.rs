//! What people have on loan from the builders' club, in the database.

use polaris_server::club::{Club, Joined, Joining, Plan, Sort};
use polaris_server::lending::records::LoanRecords as _;
use polaris_server::lending::{Allotment, Loan, Turn};
use polaris_server::purse::Currency;
use polaris_server::room::Access;
use polaris_server::store::Store as _;

use super::Fixture;

const NOW: i64 = 1_700_000_000;
const DAY: i64 = 86_400;

const SETTING: &str = "
    INSERT INTO users (id, username, real_name, `password`, account_created, last_login, motto, look, gender,
        `rank`, credits, auth_ticket, ip_register, ip_current, machine_id)
    VALUES (1, 'Ann', '', '', 0, 0, '', '', 'M', 1, 100, '', '', '', ''),
           (2, 'Ben', '', '', 0, 0, '', '', 'M', 1, 100, '', '', '', '');
    INSERT INTO users_settings (user_id) VALUES (1), (2);
    INSERT INTO rooms (id, owner_id, owner_name, name, model, state) VALUES
        (1, 1, 'Ann', 'one', 'model_a', 'locked'), (2, 2, 'Ben', 'two', 'model_a', 'open');
    INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items, club_only)
        VALUES ('model_a', 0, 1, 2, 'x000', '', '0');
    INSERT INTO items_base (id, sprite_id, public_name, item_name, type, width, length, stack_height,
        interaction_type, interaction_modes_count)
    VALUES (1, 11, 'Chair', 'chair', 's', 1, 1, 1, 'default', 2);
    INSERT INTO guilds (id, user_id, name, description, room_id, badge, date_created)
        VALUES (3, 2, 'g', '', 1, '', 0);
";

fn loan(borrower: i32, room: i32) -> Loan {
    Loan {
        borrower,
        room,
        article: 1,
        state: "1".to_owned(),
    }
}

#[test]
fn what_is_lent_is_kept_and_forgotten() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(SETTING);
    let store = &hotel.store;
    let item = store.lend(&loan(1, 1)).unwrap().unwrap();
    assert_eq!((item.borrower, item.article), (Some(1), 1));
    assert_eq!(item.state, "1");
    assert_eq!(store.builder(1, NOW).unwrap().placed, 1);
    assert!(!store.builder(1, NOW).unwrap().is_member);
    assert_eq!(store.head_of_guild(3).unwrap(), Some(2));
    assert_eq!(store.head_of_guild(4).unwrap(), None);
    assert!(store.has_loans_in_rooms_of(1).unwrap());
    assert!(!store.has_loans_in_rooms_of(2).unwrap());

    assert_eq!(store.end_loan(item.id).unwrap(), Some(1));
    assert_eq!(store.end_loan(item.id).unwrap(), None, "it is gone");
    assert_eq!(store.builder(1, NOW).unwrap().placed, 0);
}

#[test]
fn a_room_is_as_open_as_it_was_once_nothing_is_on_loan_in_it() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(SETTING);
    let store = &hotel.store;
    let look = || store.look_over(1, NOW).unwrap().unwrap();
    assert_eq!(look().turn, Turn::None);
    let item = store.lend(&loan(1, 1)).unwrap().unwrap();
    let hidden = look();
    assert_eq!((hidden.owner, hidden.turn), (1, Turn::Hidden));
    assert_eq!(hidden.front.access, Access::Invisible);
    assert_eq!(look().turn, Turn::None, "it is hidden already");
    let (room, _) = store.room(1, 1, NOW).unwrap().unwrap();
    assert_eq!(room.access, Access::Invisible);
    assert!(room.is_locked_for_loans);
    store.end_loan(item.id).unwrap();
    let shown = store.look_over_rooms_of(1, NOW).unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].turn, Turn::Shown);
    let (room, _) = store.room(1, 1, NOW).unwrap().unwrap();
    assert_eq!(room.access, Access::Doorbell, "as it was");
    assert!(!room.is_locked_for_loans);
    assert_eq!(store.look_over(9, NOW).unwrap(), None);
}

fn joining(sort: Sort, days: i32, amount: i32, allotment: Allotment) -> Joining {
    let plan = Plan {
        id: 1,
        days,
        credits: 1,
        sort,
        ..Plan::default()
    };
    Joining {
        user: 1,
        payer: 1,
        club: Club::Builders,
        bill: plan.times(amount).unwrap(),
        is_spared: (false, false),
        limits: None,
        allotment,
        counts_from: 0,
        now: NOW,
    }
}

#[test]
fn whoever_pays_may_have_more_and_keeps_that() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(SETTING);
    let store = &hotel.store;
    let more = joining(
        Sort::MoreFurniture,
        30,
        3,
        Allotment {
            longest: 0,
            bonus: 90,
        },
    );
    let Joined::Done { paid, .. } = store.join_club(&more).unwrap() else {
        panic!("they have enough");
    };
    assert_eq!((paid[0].0, paid[0].2.after), (Currency::CREDITS, 97));
    let builder = store.builder(1, NOW).unwrap();
    assert!(!builder.is_member, "it is no time in the club");
    assert_eq!(builder.allotment.bonus, 90);

    let days = Allotment::for_days(31);
    let time = joining(Sort::Builders, 31, 1, days);
    let Joined::Done {
        membership, is_new, ..
    } = store.join_club(&time).unwrap()
    else {
        panic!("they have enough");
    };
    assert!(is_new);
    assert_eq!(membership.until, NOW + 31 * DAY);
    let builder = store.builder(1, NOW).unwrap();
    assert!(builder.is_member);
    assert_eq!(builder.allotment, Allotment { bonus: 90, ..days });
    assert!(!store.builder(1, NOW + 32 * DAY).unwrap().is_member);

    // What is on loan hides no room of theirs until they are out of the club.
    store.lend(&loan(1, 1)).unwrap().unwrap();
    assert_eq!(store.look_over(1, NOW).unwrap().unwrap().turn, Turn::None);
    store.leave_builders(1, NOW + 32 * DAY).unwrap();
    let late = store.look_over(1, NOW + 32 * DAY).unwrap().unwrap();
    assert_eq!(late.turn, Turn::Hidden);
}
