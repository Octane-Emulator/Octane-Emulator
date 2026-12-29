//! Who may do what whatever their rank says, in the database.

use polaris_server::account::Grant;
use polaris_server::permission::Own;
use polaris_server::permission::records::{OwnChange, PermissionRecords as _};

use crate::fixture::Fixture;

const NOW: i64 = 1000;

fn change(user: i32, key: &str, own: Option<(Grant, i64)>) -> OwnChange {
    OwnChange {
        user,
        key: key.to_owned(),
        own: own.map(|(grant, until)| Own {
            key: key.to_owned(),
            grant,
            until,
            reason: "for tonight".to_owned(),
            by: "Bo".to_owned(),
        }),
        by: (2, "Bo".to_owned()),
        via: "perm 7d".to_owned(),
        at: NOW,
    }
}

#[test]
fn what_people_have_of_their_own_is_kept_as_long_as_it_lasts() {
    let Some(hotel) = Fixture::new() else { return };
    let store = &hotel.store;
    let have = |users: &[i32], now| {
        let own = store.own_permissions(users, now).unwrap();
        let own = own.into_iter();
        own.map(|(user, own)| (user, own.key, own.grant, own.by))
            .collect::<Vec<_>>()
    };
    let set = |user, key, grant, until| {
        let change = change(user, key, Some((grant, until)));
        assert!(store.change_own_permission(&change).unwrap());
    };
    set(1, "acc_trade", Grant::Denied, NOW + 5);
    set(1, "acc_event", Grant::Held, 0);
    set(3, "acc_event", Grant::InOwnRooms, 0);
    let bo = || "Bo".to_owned();
    let event = |user, grant| (user, "acc_event".to_owned(), grant, bo());
    let trade = (1, "acc_trade".to_owned(), Grant::Denied, bo());
    assert_eq!(have(&[1], NOW), [event(1, Grant::Held), trade]);
    assert_eq!(have(&[1], NOW + 5), [event(1, Grant::Held)]);
    let both = have(&[1, 3], NOW + 5);
    assert_eq!(both.len(), 2);
    assert_eq!(have(&[], NOW), []);

    set(1, "acc_event", Grant::Denied, 0);
    let gone = change(1, "acc_event", None);
    assert!(store.change_own_permission(&gone).unwrap());
    assert!(!store.change_own_permission(&gone).unwrap());

    let deeds = store.permission_deeds(Some(1), 15).unwrap();
    let deeds: Vec<_> = deeds
        .iter()
        .map(|deed| format!("{} {} {}", deed.subject, deed.before, deed.after))
        .collect();
    let all = [
        "acc_event 0 -",
        "acc_event 1 0",
        "acc_event - 1",
        "acc_trade - 0",
    ];
    assert_eq!(deeds, all);
    assert_eq!(store.permission_deeds(None, 2).unwrap().len(), 2);
    let removed = "SELECT action FROM permission_audit ORDER BY id DESC LIMIT 1";
    assert_eq!(hotel.ask(removed), "override_removed");
}

#[test]
fn a_rank_for_a_while_is_found() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO user_temporary_ranks (user_id, rank_id, previous_rank_id, expires_at, set_by_name, reason) \
         VALUES (1, 5, 2, 90, 'Bo', 'why');",
    );
    let loan = hotel.store.rank_on_loan(1).unwrap().unwrap();
    assert_eq!((loan.rank, loan.then, loan.until), (5, 2, 90));
    assert_eq!(loan.reason, "why");
    assert_eq!(hotel.store.rank_on_loan(2).unwrap(), None);
}
