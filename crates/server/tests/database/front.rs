//! What people see who are in no room, and what everybody works for, in the database.

use std::collections::HashMap;
use std::fmt::Write as _;

use jiff::civil::DateTime;
use polaris_protocol::{Header, Packet};
use polaris_server::front::records::{Ballot, FrontRecords as _};
use polaris_server::front::{
    COMPETITION, Choices, FrontCare, PLACES, Scene, View, Winner, clocks, config, current, packet,
    seconds_until,
};
use polaris_server::goal::records::GoalRecords as _;
use polaris_server::goal::{CROWD, CrowdState, Goal, GoalCare, Share, packet as goal_packet};
use polaris_server::pet::Fauna;
use polaris_server::session::{FrontRequest, Request};

use super::Fixture;

fn hex(packet: &Packet) -> String {
    let hex = packet.frame().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    });
    if hex.len() <= 300 || std::env::var("POLARIS_FRONT_WHOLE").is_ok() {
        return hex;
    }
    let digest = hex.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("#{digest:016x}")
}

fn bytes(field: &str) -> Vec<u8> {
    let digits = field.strip_prefix('.').unwrap().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    digits.chunks(2).map(byte).collect()
}

fn text(field: &str) -> String {
    String::from_utf8(bytes(field)).unwrap()
}

fn written(text: &str) -> String {
    text.bytes().fold(".".to_owned(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

const NOW: i64 = 1_700_000_000;

/// The emulator's side of it, which the hotel's thread otherwise has.
struct Desk<'a> {
    hotel: &'a Fixture,
    care: FrontCare,
    question: String,
    view: View,
    winners: Vec<Winner>,
    goal: Option<Goal>,
}

impl<'a> Desk<'a> {
    fn open(hotel: &'a Fixture, row: &[&str]) -> Self {
        hotel.run(&text(row[1]));
        let settings = text(row[2]);
        let settings: HashMap<&str, &str> = settings
            .split(';')
            .map(|setting| setting.split_once('=').unwrap())
            .collect();
        let number = |name: &str| settings[name].parse::<i32>().unwrap();
        let mut care = FrontCare::default();
        care.countdown.is_on = number("hotel.view.ltdcountdown.enabled") == 1;
        care.countdown.at = number("hotel.view.ltdcountdown.timestamp");
        care.countdown.page = number("hotel.view.ltdcountdown.pageid");
        care.countdown.item = number("hotel.view.ltdcountdown.itemid");
        "rare".clone_into(&mut care.countdown.name);
        care.bonus.costs = number("hotelview.promotional.points");
        care.goals = GoalCare {
            crowd: number("hotel.communitygoal.concurrentusers.goal"),
            badge: settings["hotel.communitygoal.concurrentusers.badge"].to_owned(),
            leaders: number("hotel.communitygoal.halloffame.size").clamp(1, 10),
        };
        let question = settings["hotelview.halloffame.query"].to_owned();
        Self {
            view: hotel.store.front_view(&care.countdown).unwrap(),
            winners: hotel.store.winners(&question).unwrap(),
            goal: hotel.store.goal().unwrap(),
            hotel,
            care,
            question,
        }
    }

    /// Everybody sees it anew.
    fn show_all(&mut self, arranges: bool) -> Vec<String> {
        self.view = self.hotel.store.front_view(&self.care.countdown).unwrap();
        let choices = self.hotel.store.front_choices(None).unwrap();
        let show = |user| {
            let nothing = Choices::new();
            let choices = choices.get(&user).unwrap_or(&nothing);
            let packet = packet::landing(&self.view, arranges, choices).unwrap();
            format!("{user}={}", hex(&packet))
        };
        (1..=3).map(show).collect()
    }

    fn crowd(&self, user: i32) -> Packet {
        let crowd = self.care.goals.crowd;
        let state = match crowd {
            0 => CrowdState::Off,
            4.. => CrowdState::Waiting,
            _ if self.hotel.store.has_fetched(CROWD, user).unwrap() => CrowdState::Rewarded,
            _ => CrowdState::There,
        };
        goal_packet::crowd(state, 3, crowd).unwrap()
    }

    fn ask(&mut self, user: i32, arranges: bool, has: i32, request: FrontRequest) -> Vec<String> {
        let store = &self.hotel.store;
        let fauna = Fauna::default();
        let tell = |packet: Packet| format!("{user}={}", hex(&packet));
        match request {
            FrontRequest::Landing => {
                let choices = store.front_choices(Some(user)).unwrap();
                let choices = choices.get(&user).cloned().unwrap_or_default();
                vec![tell(
                    packet::landing(&self.view, arranges, &choices).unwrap(),
                )]
            }
            FrontRequest::ArrangeSlot(slot) => {
                let may = arranges && slot.is_known() && PLACES.contains(&slot.id);
                if may && store.arrange_slot(&slot).unwrap() {
                    return self.show_all(arranges);
                }
                Vec::new()
            }
            FrontRequest::ArrangeScene(scene) => {
                let now = &self.view.scene;
                let scene = Scene {
                    pictures: scene.pictures,
                    places: scene.places,
                    shows_people: scene.shows_people,
                    fame: scene.fame,
                    currency: scene.currency,
                    people: Vec::new(),
                    is_under_bar: scene.is_under_bar.unwrap_or(now.is_under_bar),
                    is_festive: scene.is_festive.unwrap_or(now.is_festive),
                };
                if arranges && store.arrange_scene(&scene).unwrap() {
                    return self.show_all(arranges);
                }
                Vec::new()
            }
            FrontRequest::Choose { slot, option } => {
                let mut slots = self.view.slots.iter();
                let there = slots.find(|one| one.id == slot && one.kind == "communitygoal");
                let there = there.filter(|_| PLACES.contains(&slot) && option >= 1);
                let thanks = there.and_then(|slot| config::thanks(&slot.config, option));
                let Some(thanks) = thanks else {
                    return Vec::new();
                };
                let ballot = Ballot {
                    user,
                    slot,
                    option,
                    goods: Vec::new(),
                    pay: None,
                };
                if store
                    .choose_in_front(&ballot, &fauna, NOW)
                    .unwrap()
                    .is_none()
                {
                    return Vec::new();
                }
                let badge = thanks
                    .badge
                    .map(|badge| format!("badge={}", written(&badge)));
                let piece = thanks.furniture.filter(|piece| [5, 6].contains(piece));
                let piece = piece.map(|piece| format!("item={piece},."));
                let money = thanks
                    .money
                    .map(|(which, much)| format!("money={which},{much}"));
                let given = badge.into_iter().chain(piece).chain(money);
                let mut told: Vec<String> = given.collect();
                told.extend(self.show_all(arranges));
                told
            }
            FrontRequest::ForgetChoices(slot) => {
                let mut slots = self.view.slots.iter();
                let is_there = PLACES.contains(&slot)
                    && slots.any(|one| one.id == slot && one.kind == "communitygoal");
                if !arranges || !is_there {
                    return Vec::new();
                }
                store.forget_choices(slot).unwrap();
                self.show_all(arranges)
            }
            other => self.ask_plainly(user, has, other),
        }
    }

    /// What changes nothing.
    fn ask_plainly(&self, user: i32, has: i32, request: FrontRequest) -> Vec<String> {
        let store = &self.hotel.store;
        let tell = |packet: Packet| format!("{user}={}", hex(&packet));
        match request {
            FrontRequest::GoingOn(schedule) => {
                let now = DateTime::constant(2026, 12, 1, 0, 0, 0, 0);
                let code = current(&schedule, now);
                vec![tell(packet::going_on(&schedule, code).unwrap())]
            }
            FrontRequest::News => vec![
                tell(packet::going_on("2013-05-08 13:0", "gamesmaker").unwrap()),
                tell(packet::best(COMPETITION, &self.winners).unwrap()),
                tell(packet::news(&store.front_news().unwrap()).unwrap()),
            ],
            FrontRequest::Bonus => vec![tell(packet::bonus(&self.care.bonus, has).unwrap())],
            FrontRequest::NextRare => {
                let countdown = &self.care.countdown;
                let is_told = countdown.is_on.then_some(countdown);
                let told = is_told.map(|it| tell(packet::next_rare(it, NOW).unwrap()));
                told.into_iter().collect()
            }
            FrontRequest::SecondsUntil(when) => seconds_until(&when, &clocks("UTC"), NOW)
                .map(|left| tell(packet::seconds_until(&when, left).unwrap()))
                .into_iter()
                .collect(),
            other => self.ask_of_goals(user, other),
        }
    }

    fn ask_of_goals(&self, user: i32, request: FrontRequest) -> Vec<String> {
        let store = &self.hotel.store;
        let fauna = Fauna::default();
        let tell = |packet: Packet| format!("{user}={}", hex(&packet));
        match request {
            FrontRequest::Goal => {
                let goal = self.goal.as_ref();
                let share = goal.map_or_else(Share::default, |goal| {
                    store.goal_share(goal.id, user).unwrap()
                });
                vec![tell(goal_packet::progress(goal, share, NOW).unwrap())]
            }
            FrontRequest::Crowd => vec![tell(self.crowd(user))],
            FrontRequest::CrowdBadge => {
                let is_there = (1..=3).contains(&self.care.goals.crowd);
                let fetched = is_there
                    && store
                        .fetch_prize(CROWD, user, &[], &fauna, NOW)
                        .unwrap()
                        .is_some();
                let badge = &self.care.goals.badge;
                let badge = (fetched && !badge.trim().is_empty())
                    .then(|| format!("badge={}", written(badge)));
                badge.into_iter().chain([tell(self.crowd(user))]).collect()
            }
            FrontRequest::Leaders(code) if code == COMPETITION => {
                vec![tell(packet::best(COMPETITION, &self.winners).unwrap())]
            }
            FrontRequest::Leaders(code) => {
                let own = self.goal.as_ref().map(|goal| goal.code.clone());
                let code = Some(code)
                    .filter(|code| !code.is_empty())
                    .or(own)
                    .unwrap_or_default();
                let leaders = store.goal_leaders(&code, self.care.goals.leaders).unwrap();
                vec![tell(packet::best(&code, &leaders).unwrap())]
            }
            FrontRequest::Prizes => {
                vec![tell(
                    goal_packet::won(&store.goal_prizes(user, NOW).unwrap()).unwrap(),
                )]
            }
            FrontRequest::Fetch(goal) => {
                let prizes = store.goal_prizes(user, NOW).unwrap();
                let prize = prizes.iter().find(|prize| prize.goal == goal && goal > 0);
                let given = prize.and_then(|prize| match prize.reward.as_str() {
                    badge if prize.is_badge => Some(format!("badge={}", written(badge))),
                    "trophy" => Some(format!("item=5,{}", written(&prize.engraving()))),
                    "chair" => Some("item=6,.".to_owned()),
                    _ => None,
                });
                if let Some(prize) = prize.filter(|_| given.is_some()) {
                    let fetched = store.fetch_prize(&prize.code, user, &[], &fauna, NOW);
                    assert!(fetched.unwrap().is_some());
                }
                let left = store.goal_prizes(user, NOW).unwrap();
                let left = tell(goal_packet::won(&left).unwrap());
                given.into_iter().chain([left]).collect()
            }
            FrontRequest::ChooseForGoal(option) => {
                let goal = self.goal.as_ref();
                let goal = goal.filter(|g| g.options.contains(&option) && !g.is_over(NOW));
                let counts = goal.is_some_and(|goal| {
                    store.choose_for_goal(goal.id, (user, option), NOW).unwrap()
                });
                vec![tell(goal_packet::chosen(counts).unwrap())]
            }
            other => unreachable!("{other:?}"),
        }
    }
}

#[test]
#[ignore = "front.txt is made, and is still to be put into tests/golden by hand"]
fn the_front_is_as_in_the_emulator() {
    let Some(hotel) = Fixture::new() else { return };
    let path = std::env::var("POLARIS_FRONT_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/front.txt").to_owned()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut desk = None;
    let mut held = 0;
    for (at, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        if row[0] == "hotel" {
            desk = Some(Desk::open(&hotel, &row));
            continue;
        }
        let number = |at: usize| row[at].parse::<i32>().unwrap();
        let header = Header::new(row[4].parse().unwrap());
        let request = Request::read(header, &bytes(row[5])).unwrap();
        let Some(Request::Front(request)) = request else {
            panic!("line {at}: {request:?}");
        };
        let told = desk
            .as_mut()
            .unwrap()
            .ask(number(1), row[2] == "1", number(3), request.clone());
        assert_eq!(told.join(";"), row[6], "line {at}: {request:?}");
        held += 1;
    }
    assert!(held > 1000, "{held} answers");
    let desk = desk.unwrap();
    assert_eq!(hotel.store.winners(&desk.question).unwrap(), desk.winners);
}

#[test]
fn what_somebody_chooses_is_paid_once() {
    use polaris_server::purse::{Booking, Currency};
    use polaris_server::shop::Good;

    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        "INSERT INTO users (id, username, password, account_created, ip_register, ip_current, mail) \
         VALUES (1, 'one', '', 0, '', '', '');",
    );
    let ballot = Ballot {
        user: 1,
        slot: 2,
        option: 3,
        goods: vec![Good::Badge("ABC".to_owned())],
        pay: Some(Booking::grant(
            1,
            Currency::DIAMONDS,
            10,
            "economy.api.currency",
        )),
    };
    let fauna = Fauna::default();
    let receipt = hotel.store.choose_in_front(&ballot, &fauna, 5).unwrap();
    let receipt = receipt.unwrap();
    assert_eq!((receipt.badges.len(), receipt.paid.len()), (1, 1));
    let again = hotel.store.choose_in_front(&ballot, &fauna, 5).unwrap();
    assert_eq!(again, None);
    let has = "SELECT CONCAT((SELECT amount FROM users_currency WHERE user_id = 1 AND type = 5), ',', \
                    (SELECT COUNT(*) FROM users_badges WHERE user_id = 1))";
    assert_eq!(hotel.ask(has), "10,1");

    let goods = [Good::Badge("DEF".to_owned())];
    let fetched = hotel.store.fetch_prize("goal", 1, &goods, &fauna, 5);
    assert_eq!(fetched.unwrap().unwrap().badges.len(), 1);
    let again = hotel.store.fetch_prize("goal", 1, &goods, &fauna, 5);
    assert_eq!(again.unwrap(), None);
}
