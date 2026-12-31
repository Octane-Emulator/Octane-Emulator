//! What somebody finds in the navigator, held to what the emulator's own handlers answer.
//!
//! `navigator.txt` holds made-up hotels, and after each what is told to somebody in it who opens the
//! navigator, asks what rooms can be put under, and looks into every tab and for a good many texts.

use std::convert::Infallible;

use octane_server::navigator::{
    Browser, Category, Directory, Event, EventCategory, Lifted, ListMode, ListedGroup, Listing,
    NavigatorCare, Personal, PublicCategory, Saved, Shelf, Shown, Window, browse, packet,
};
use octane_server::room::Access;
use serde_json::Value;

use super::hex;

const GOLDEN: &str = include_str!("../golden/navigator.txt");

fn text(of: &Value, field: &str) -> String {
    of[field].as_str().unwrap().to_owned()
}

fn number(of: &Value, field: &str) -> i32 {
    of[field].as_i64().unwrap().try_into().unwrap()
}

fn flag(of: &Value, field: &str) -> bool {
    of[field].as_bool().unwrap()
}

fn numbers(of: &Value) -> Vec<i32> {
    let of = of.as_array().unwrap().iter();
    of.map(|n| n.as_i64().unwrap().try_into().unwrap())
        .collect()
}

fn all<T>(of: &Value, read: impl FnMut(&Value) -> T) -> Vec<T> {
    of.as_array().unwrap().iter().map(read).collect()
}

fn mode(has_pictures: bool) -> ListMode {
    if has_pictures {
        ListMode::Thumbnails
    } else {
        ListMode::List
    }
}

/// A made-up hotel, and somebody in it.
struct World {
    of: Value,
    now: i64,
    rooms: Vec<Listing>,
    directory: Directory,
    care: NavigatorCare,
    browser: Browser,
}

impl World {
    fn new(json: &str) -> Self {
        let of: Value = serde_json::from_str(json).unwrap();
        let has_pictures = |category: &Value| flag(category, "thumbnails");
        let directory = Directory {
            plans: Vec::new(),
            categories: all(&of["categories"], |category| Category {
                id: number(category, "id"),
                min_rank: number(category, "minRank"),
                caption: text(category, "caption"),
                saved_as: text(category, "saved"),
                max_users: number(category, "max"),
                order: number(category, "order"),
            }),
            publics: all(&of["publics"], |category| PublicCategory {
                id: number(category, "id"),
                name: text(category, "name"),
                mode: mode(has_pictures(category)),
                order: number(category, "order"),
                rooms: numbers(&category["rooms"]),
            }),
            lifted: all(&of["lifted"], |lifted| Lifted {
                room: numbers(lifted)[0],
                area: numbers(lifted)[1],
                image: "teaser.png".to_owned(),
                caption: format!("Up {}", numbers(lifted)[0]),
            }),
            picks: Vec::new(),
        };
        let count = |field| usize::try_from(number(&of, field)).unwrap();
        let window = numbers(&of["window"]);
        let personal = Personal {
            lacks_first: false,
            window: Window {
                x: window[0],
                y: window[1],
                width: window[2],
                height: window[3],
                shows_searches: flag(&of, "openSearches"),
            },
            blocks: all(&of["modes"], |block| {
                let shown = Shown {
                    mode: mode(has_pictures(block)),
                    is_closed: flag(block, "collapsed"),
                };
                (text(block, "category"), shown)
            })
            .into_iter()
            .collect(),
            searches: all(&of["searches"], |search| Saved {
                id: search[0].as_str().unwrap().parse().unwrap(),
                view: search[1].as_str().unwrap().to_owned(),
                text: search[2].as_str().unwrap().to_owned(),
            }),
        };
        Self {
            now: of["now"].as_i64().unwrap(),
            rooms: all(&of["rooms"], room),
            directory,
            care: NavigatorCare {
                popular: count("popular"),
                popular_publics: flag(&of, "popularPublics"),
                popular_mode: ListMode::from_number(number(&of, "listType")),
                per_category: count("perCategory"),
                results: count("results"),
                staff_picks: 0,
                events: EventCategory::parse_all(&text(&of, "events")),
                lobby: 0,
            },
            browser: Browser {
                rank: number(&of, "rank"),
                sees_hidden: flag(&of, "entersAny") || flag(&of, "ownsAny"),
                personal,
            },
            of,
        }
    }

    /// The rooms on a shelf, as a database and the hotel would have them.
    fn fetch(&self, wanted: Shelf) -> Vec<Listing> {
        let at_hand = all(&self.of["rooms"], |room| flag(room, "active"));
        let at_hand: Vec<Listing> = self
            .rooms
            .iter()
            .zip(at_hand)
            .filter(|(_, is_at_hand)| *is_at_hand)
            .map(|(room, _)| room.clone())
            .collect();
        let these = |ids: Vec<i32>| -> Vec<Listing> {
            let rooms = self.rooms.iter().filter(|room| ids.contains(&room.id));
            rooms.cloned().collect()
        };
        let which = |is_there: fn(&Listing) -> bool| -> Vec<Listing> {
            at_hand.iter().filter(|r| is_there(r)).cloned().collect()
        };
        match wanted {
            Shelf::AtHand => at_hand,
            Shelf::Crowded => which(|room| room.people > 0),
            Shelf::Public => which(|room| room.is_public),
            Shelf::WithEvents => which(|room| room.event.is_some()),
            Shelf::Own => {
                let user = number(&self.of, "user");
                at_hand.into_iter().filter(|r| r.owner_id == user).collect()
            }
            Shelf::Favourites => these(numbers(&self.of["favourites"])),
            Shelf::Visited(_) => these(numbers(&self.of["visited"])),
            Shelf::OfGroups => these(numbers(&self.of["groups"])),
            Shelf::WithRights => these(numbers(&self.of["rights"])),
            Shelf::WithFriends => these(numbers(&self.of["friends"])),
            Shelf::BestLiked { .. } => these(numbers(&self.of["liked"])),
            Shelf::These(ids) => these(ids),
            Shelf::OfPeople(_) | Shelf::NewestOf(_) | Shelf::Newest { .. } | Shelf::Called(_) => {
                unreachable!("no tab asks for {wanted:?}")
            }
            Shelf::Found {
                search,
                with_hidden,
                category,
                limit,
            } => {
                let mut rooms = self.rooms.clone();
                rooms.retain(|room| {
                    search.finds(room)
                        && (with_hidden || room.access != Access::Invisible)
                        && category.is_none_or(|category| category == room.category)
                });
                rooms.sort_by_key(|room| (!search.names_owner(room), -room.people, room.id));
                rooms.truncate(limit);
                rooms
            }
        }
    }

    /// Whether the emulator shows hidden rooms to whoever looks here, which are hidden from them in this hotel.
    fn shows_hidden(view: &str, typed: &str) -> bool {
        let by_itself = ["official-root", "popular", "categories", "highest_score"];
        by_itself.contains(&view)
            || (["official_view", "roomads_view"].contains(&view) && !typed.is_empty())
    }

    /// Whether a hidden room takes the place of another in the emulator, or leaves a heading with nothing under it, and
    /// in this hotel does not.
    fn wastes_places(&self, view: &str, typed: &str) -> bool {
        let is_hotel = ["hotel_view", "query", "groups"].contains(&view) && typed.is_empty();
        if !is_hotel || self.browser.sees_hidden {
            return false;
        }
        let is_hidden = |room: &Listing| room.access == Access::Invisible;
        let at_hand = self.fetch(Shelf::AtHand);
        let popular = at_hand.iter().filter(|room| room.people > 0);
        let is_full = popular.count() > self.care.popular
            || self.directory.categories.iter().any(|category| {
                let rooms = at_hand.iter().filter(|room| room.category == category.id);
                rooms.count() > self.care.per_category
            });
        let is_empty = |category: &Category| {
            let mut rooms = at_hand.iter();
            let is_in_it = |room: &&Listing| !room.is_public && room.category == category.id;
            let hides = rooms.clone().filter(is_in_it).any(is_hidden);
            hides && rooms.all(|room| !is_in_it(&room) || is_hidden(room))
        };
        is_full && at_hand.iter().any(is_hidden) || self.directory.categories.iter().any(is_empty)
    }

    fn browse(&self, view: &str, typed: &str) -> String {
        let browser = Browser {
            sees_hidden: self.browser.sees_hidden || Self::shows_hidden(view, typed),
            ..self.browser.clone()
        };
        let results = browse(
            &browser,
            &self.directory,
            &self.care,
            view,
            typed,
            |shelf| Ok::<_, Infallible>(self.fetch(shelf)),
        );
        let Ok(results) = results;
        results.map_or_else(String::new, |results| {
            hex(&packet::results(&results, self.now).unwrap())
        })
    }

    fn opened(&self) -> String {
        let personal = &self.browser.personal;
        let categories = self.directory.categories_for(self.browser.rank);
        let people = |category| {
            let rooms = self.rooms.iter();
            let rooms = rooms.filter(|room| room.category == category);
            rooms.map(|room| room.people).sum()
        };
        [
            packet::window(&personal.window),
            packet::tabs(),
            packet::lifted(&self.directory.lifted),
            packet::folding(),
            packet::searches(&personal.searches),
            packet::events(&self.care.events),
            packet::people(&categories, people),
        ]
        .map(|packet| hex(&packet.unwrap()))
        .join(",")
    }
}

fn room(of: &Value) -> Listing {
    let group = number(of, "group");
    let has_group = !text(of, "groupName").is_empty();
    Listing {
        id: number(of, "id"),
        name: text(of, "name"),
        description: text(of, "description"),
        owner_id: number(of, "owner"),
        owner_name: text(of, "ownerName"),
        access: Access::from_name(&text(of, "state")).unwrap(),
        people: number(of, "people"),
        max_users: number(of, "max"),
        score: number(of, "score"),
        category: number(of, "category"),
        tags: text(of, "tags").split(';').map(str::to_owned).collect(),
        is_public: flag(of, "isPublic"),
        group: (group > 0).then(|| ListedGroup {
            id: if has_group { group } else { 0 },
            name: text(of, "groupName"),
            badge: text(of, "badge"),
        }),
        event: of.get("eventTitle").map(|title| Event {
            title: title.as_str().unwrap().to_owned(),
            description: text(of, "eventText"),
            until: of["eventUntil"].as_i64().unwrap(),
        }),
    }
}

#[test]
fn the_navigator_shows_and_finds_what_it_does_there() {
    let mut world = None;
    let (mut compared, mut passed_over) = (0, 0);
    for line in GOLDEN.lines().filter(|line| !line.starts_with('#')) {
        let (kind, rest) = line.split_once('\t').unwrap();
        if kind == "world" {
            world = Some(World::new(rest));
            continue;
        }
        let world = world.as_ref().expect("a hotel first");
        let (asked, told) = rest.split_once('\t').unwrap();
        let ours = match kind {
            "data" => world.opened(),
            "categories" => {
                let categories = world.directory.categories_for(world.browser.rank);
                hex(&packet::categories(&categories).unwrap())
            }
            "rooms" => {
                let asked: [String; 2] = serde_json::from_str(asked).unwrap();
                if world.wastes_places(&asked[0], &asked[1]) {
                    passed_over += 1;
                    continue;
                }
                world.browse(&asked[0], &asked[1])
            }
            kind => panic!("what is {kind}?"),
        };
        assert_eq!(ours, told, "{kind} {asked} in {}", world.of);
        compared += 1;
    }
    assert!(compared > 800, "only {compared} compared");
    assert!(passed_over < 40, "{passed_over} are not compared");
}
