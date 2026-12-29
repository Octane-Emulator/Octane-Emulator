//! Changing the shop, in a real database.

use polaris_server::studio::records::StudioRecords as _;
use polaris_server::studio::{Actor, Answer, Envelope, Job, Patch, Query, Side, Task};

use super::Fixture;

/// A page, and the count of changes that the emulator's own migration begins.
const PAGE: &str = "INSERT INTO catalog_pages (id, parent_id, caption_save, caption, page_layout, \
     page_text1, page_text2, page_special, includes) \
     VALUES (3, -1, 'three', 'Three', 'default_3x3', 'a', 'b', 'c', ''); \
     INSERT INTO catalog_manager_state (singleton_id, revision) VALUES (1, 0);";

fn anybody() -> Actor {
    Actor {
        id: 1,
        name: "one".to_owned(),
    }
}

#[test]
fn a_page_without_texts_can_be_changed_as_well() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PAGE);
    // Where a column may not be without anything it is left empty.
    hotel.run("UPDATE IGNORE catalog_pages SET page_text2 = NULL, page_special = NULL;");
    let store = &hotel.store;

    let icon = Job::Task(
        Task::Patch(Side::Normal, 3, Patch::Icon(9)),
        Envelope {
            draft: 1,
            revision: 0,
            summary: "An icon".to_owned(),
            operation: "icon-1".to_owned(),
        },
    );
    let done = store.see_to_shop(&anybody(), &icon).unwrap();
    assert!(
        matches!(&done.answer, Answer::Told(true, ..)),
        "{:?}",
        done.answer
    );
    let query = Job::Query(Query::Page(Side::Normal, 3));
    let Answer::Page(page) = store.see_to_shop(&anybody(), &query).unwrap().answer else {
        panic!("no page");
    };
    assert_eq!((page.id, page.draft.icon), (3, 9));
    assert_eq!(page.draft.second_text.unwrap_or_default(), "");

    let counted = hotel.rows("SELECT revision FROM catalog_manager_state");
    assert_eq!(counted, [["1"]]);
    let written = hotel.rows("SELECT operation_id, summary FROM catalog_manager_history");
    assert_eq!(written, [["icon-1", "An icon"]]);
}

#[test]
fn of_two_at_the_same_time_one_is_told_to_look_again() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(PAGE);
    let ask = &|icon: i32| {
        let envelope = Envelope {
            draft: 1,
            revision: 0,
            summary: String::new(),
            operation: format!("icon-{icon}"),
        };
        let task = Task::Patch(Side::Normal, 3, Patch::Icon(icon));
        let answer = hotel
            .store
            .see_to_shop(&anybody(), &Job::Task(task, envelope));
        matches!(answer.unwrap().answer, Answer::Told(true, ..))
    };
    let all = std::thread::scope(|scope| {
        let four = [1, 2, 3, 4].map(|icon| scope.spawn(move || ask(icon)));
        four.map(|one| one.join().unwrap())
    });
    assert_eq!(all.iter().filter(|done| **done).count(), 1, "{all:?}");
    let counted = hotel.rows("SELECT revision FROM catalog_manager_state");
    assert_eq!(counted, [["1"]]);
}
