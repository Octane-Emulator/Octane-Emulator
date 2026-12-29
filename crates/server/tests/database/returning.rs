//! People who come back, in the database.

use polaris_server::returning::Mark;
use polaris_server::returning::records::ReturnRecords as _;
use polaris_server::store::{Caller, Login, Store as _};
use polaris_session::Ticket;

use super::Fixture;

const PEOPLE: &str = "
    INSERT INTO permission_ranks (id, rank_name, level, badge, prefix, prefix_color, log_commands)
    VALUES (1, 'User', 1, '', '', '', '0');
    INSERT INTO users (id, username, password, account_created, ip_register, ip_current, `rank`, auth_ticket)
    VALUES
    (1, 'one', '', 0, '', '', 1, ''), (2, 'two', '', 0, '', '', 1, 'newer');
";

fn ticket(text: &str) -> Ticket {
    polaris_session::ticket::validate(text).unwrap()
}

fn caller() -> Caller {
    Caller {
        address: "10.0.0.9".parse().unwrap(),
        machine: String::new(),
    }
}

fn who(login: &Login) -> Option<i32> {
    match login {
        Login::Known(account) => Some(account.id),
        _ => None,
    }
}

#[test]
fn a_ticket_is_put_back_and_is_good_no_more() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let store = &hotel.store;
    let earlier = ticket("earlier");
    assert!(store.put_ticket_back(1, &earlier).unwrap());
    assert!(!store.put_ticket_back(1, &ticket("other")).unwrap());
    assert!(!store.put_ticket_back(2, &earlier).unwrap());
    let come = || who(&store.redeem(&earlier, &caller(), 1000).unwrap());
    assert_eq!(come(), Some(1));
    assert_eq!(come(), None);
    store.put_ticket_back(1, &earlier).unwrap();
    store.void_ticket(1, &earlier).unwrap();
    store.void_ticket(2, &earlier).unwrap();
    assert_eq!(come(), None);
    store.calls_from(1, &caller()).unwrap();
    assert_eq!(
        hotel.ask("SELECT ip_current FROM users WHERE id = 1"),
        "10.0.0.9"
    );
    assert_eq!(
        hotel.ask("SELECT auth_ticket FROM users WHERE id = 2"),
        "newer"
    );
}

#[test]
fn a_token_is_good_once_and_only_after_the_hotel_has_closed() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let store = &hotel.store;
    let [first, second, other] = [Mark([1; 32]), Mark([200; 32]), Mark([3; 32])];
    store.keep_token(1, first, 1000).unwrap();
    store.keep_token(1, second, 1001).unwrap();
    store.keep_token(2, other, 1001).unwrap();
    assert_eq!(store.spend_token(second, 1002).unwrap(), None);
    store.honour_tokens(&[1, 9], 1100).unwrap();
    assert_eq!(store.spend_token(first, 1002).unwrap(), None);
    assert_eq!(store.spend_token(other, 1002).unwrap(), None);
    assert_eq!(store.spend_token(second, 1101).unwrap(), None, "too late");
    assert_eq!(store.spend_token(second, 1100).unwrap(), Some(1));
    assert_eq!(store.spend_token(second, 1100).unwrap(), None);
    assert_eq!(
        who(&store.let_back_in(1, &caller(), 1100).unwrap()),
        Some(1)
    );
    store.keep_token(1, first, 1200).unwrap();
    store.honour_tokens(&[1], 1300).unwrap();
    assert_eq!(store.spend_token(first, 1250).unwrap(), Some(1));
}
