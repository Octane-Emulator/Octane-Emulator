//! Boards that say who has the most of a variable.
//!
//! An [extra](crate::furniture::wired::Leaderboard) that lies with boxes for variables has everybody shown one. A client that
//! comes in asks which boards there are, and then for the rows it shows, some at a time. From then on it is told whenever
//! any of that is not as it was: the room looks once in a cycle, and works out rows only if something may have changed.
//!
//! Who has a variable for good is on a board whether they are there or not. The room knows what they have, and asks the hotel
//! [who they are](super::variables::Face); rows are told once that is known.

mod packet;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use polaris_protocol::Packet;

use super::Wired;
use super::variables::Keeper;
use crate::furniture::ItemId;
use crate::furniture::wired::sheet::{RankedHere, rankable};
use crate::furniture::wired::{
    BoardFilter, Extra, Head, Held, Holder, Leaderboard, Maker, RankedBy, Setup, Variable, Wanted,
    box_of, setups_beside,
};
use crate::room::Room;
use crate::room::profile::Profile;
use crate::room::visitor::{Client, VisitId};

/// How many boards a room shows, and how many variables there are to choose from on one.
const MOST_BOARDS: usize = 4;
const MOST_CHOICES: usize = 10;

/// How many rows are told at once, and how many such parts of a board a client can look at.
const ROWS_AT_ONCE: usize = 50;
const PARTS_AT_ONCE: usize = 2;

/// How many people are looked at for a board that not everybody is on. Nobody after them is.
const MOST_FILTERED: usize = 5_000;

/// What stands for no variable.
const NONE: &str = "0";

/// How many cycles go by until rows are worked out again though no variable has changed: somebody may look otherwise, or be
/// called something else.
const REFRESHED_AFTER: u64 = 20;

/// Something a client wants with the boards of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardWish {
    /// To know which there are.
    Hello,
    /// To be shown some of the rows of one, and whatever becomes of them.
    Follow {
        /// The number of the board.
        board: i32,
        /// Which sense it was in, as far as the client knows.
        revision: i32,
        /// The variable it is to go by, by the client's name for it.
        variable: String,
        /// Which parts of it, counted from nothing.
        parts: Vec<i32>,
    },
}

/// A board as clients are told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Panel {
    /// Another number whenever its rows are no longer about the same.
    revision: i32,
    board: Box<Leaderboard>,
    /// The variables there are to choose from, and what they are called on it.
    choices: Vec<(ItemId, String)>,
}

/// What the rows of a board are about.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Meaning {
    order: (RankedBy, bool),
    filter: Option<BoardFilter>,
    choices: Vec<ItemId>,
}

/// What a client looks at of one board.
#[derive(Debug)]
struct Follower {
    revision: i32,
    variable: ItemId,
    /// What the client calls that. It is answered by the same name.
    name: String,
    /// The parts, and what was told of each last.
    parts: Vec<(usize, Option<Packet>)>,
}

/// The boards of a room.
#[derive(Debug, Default)]
pub(super) struct Rankings {
    /// The boxes that are set.
    boxes: BTreeSet<ItemId>,
    /// The boards that are shown.
    panels: Vec<Panel>,
    /// Those everybody was told of last.
    told: Vec<Panel>,
    /// The sense each was in last: whose board it was, and what that was about.
    senses: BTreeMap<usize, (ItemId, Meaning, i32)>,
    /// How many times any has got another sense. The first is counted as the second.
    revisions: i32,
    followers: BTreeMap<VisitId, BTreeMap<usize, Follower>>,
    /// What the numbers of the room were when rows were worked out last, by how often any has changed, and the cycle.
    worked_out_at: (u64, u64),
    /// Whether the hotel has said who somebody is since.
    knows_more: bool,
}

/// A row of a board.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    place: usize,
    user: i32,
    name: String,
    figure: String,
    held: Held,
    level: Option<i32>,
    caption: Option<String>,
}

/// What is told of boards, worked out once for everybody who looks at the same.
struct Telling<'a> {
    /// Who is there, by their numbers.
    present: BTreeMap<i32, &'a Profile>,
    orders: BTreeMap<(usize, ItemId), Vec<(i32, Held)>>,
    parts: BTreeMap<(usize, ItemId, usize), Part>,
}

/// A part of a board.
struct Part {
    rows: Vec<Row>,
    /// Who of those on it is not there.
    absent: Vec<i32>,
    /// Whether it is known who all of those are.
    is_known: bool,
    /// It in packets, by the sense the board is in and what a client calls the variable.
    packets: BTreeMap<(i32, String), Option<Packet>>,
}

impl Rankings {
    /// A box is set to something.
    pub(super) fn note(&mut self, id: ItemId, setup: &Setup) {
        if matches!(setup, Setup::Extra(Extra::Leaderboard(Some(_)))) {
            self.boxes.insert(id);
        } else {
            self.forget(id);
        }
    }

    /// One is gone.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.boxes.remove(&id);
    }

    /// Whether there are no boards, and were none.
    fn is_idle(&self) -> bool {
        self.boxes.is_empty() && self.panels.is_empty() && self.told.is_empty()
    }

    /// The number of the sense a board is in now.
    fn revision(&mut self, place: usize, id: ItemId, meaning: Meaning) -> i32 {
        if let Some((whose, before, revision)) = self.senses.get(&place)
            && *whose == id
            && *before == meaning
        {
            return *revision;
        }
        self.revisions = self.revisions.max(1).saturating_add(1);
        let sense = (id, meaning, self.revisions);
        self.senses.insert(place, sense);
        self.revisions
    }

    /// The place among those that are shown of a board by its number, in the sense a client knows, with the variable it means.
    fn sought(&self, number: i32, revision: i32, name: &str) -> Option<(usize, ItemId)> {
        let place = usize::try_from(number).ok()?.checked_sub(1)?;
        let panel = self.panels.get(place);
        let panel = panel.filter(|panel| panel.revision == revision)?;
        let variable = box_of(Holder::User, name)?;
        panel.offers(variable).then_some((place, variable))
    }

    /// Lets go of what nobody looks at any more.
    fn drop_stale(&mut self, is_here: impl Fn(VisitId) -> bool) {
        let panels = &self.panels;
        self.followers.retain(|&visit, followed| {
            followed.retain(|&place, follower| {
                panels.get(place).is_some_and(|panel| {
                    panel.revision == follower.revision && panel.offers(follower.variable)
                })
            });
            is_here(visit) && !followed.is_empty()
        });
    }
}

impl Panel {
    fn offers(&self, variable: ItemId) -> bool {
        self.choices.iter().any(|(id, _)| *id == variable)
    }
}

/// Whether some parts of a board can be looked at: one or two, one after the other.
fn are_parts(parts: &[i32]) -> bool {
    let most = i32::try_from(MOST_FILTERED).unwrap_or(i32::MAX);
    (1..=PARTS_AT_ONCE).contains(&parts.len())
        && parts.iter().all(|part| (0..=most).contains(part))
        && parts.is_sorted_by(|one, next| one < next)
}

/// Which of two comes first where the order goes up. Somebody without a number has less than everybody else.
fn compare(by: RankedBy, one: &(i32, Held), other: &(i32, Held)) -> Ordering {
    let of = |held: &Held| match by {
        RankedBy::Number => (held.number, 0),
        RankedBy::Got => (None, held.since),
        RankedBy::Changed => (None, held.changed),
    };
    let ((one, held), (other, others)) = (one, other);
    of(held).cmp(&of(others)).then(one.cmp(other))
}

impl Wired {
    fn board(&self, id: ItemId) -> Option<&Leaderboard> {
        match &**self.setup(id)? {
            Setup::Extra(Extra::Leaderboard(board)) => board.as_deref(),
            _ => None,
        }
    }
}

impl<C: Client> Room<C> {
    /// The variables that lie with a board, from the floor up.
    fn ranked_beside(&self, id: ItemId) -> Vec<(ItemId, &Maker)> {
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(id) else {
            return Vec::new();
        };
        let setup = |id| self.wired.setup(id).map(|setup| &**setup);
        let beside = setups_beside(lies, arrangement, setup).into_iter();
        beside
            .filter_map(|(id, setup)| Some((id, rankable(setup)?)))
            .collect()
    }

    /// What there is to say on the form of a board of what lies with it.
    pub(super) fn ranked_here(&self, id: ItemId) -> RankedHere {
        let boxes = self.wired.rankings.boxes.iter().take(MOST_BOARDS);
        let place = boxes.zip(1..).find(|(other, _)| **other == id);
        let number = place.map_or(0, |(_, place)| place);
        let (arrangement, offers) = (&self.ground.arrangement, &self.wired.commons.offers);
        RankedHere::beside((id, number), arrangement, offers, |id| {
            self.wired.setup_of(id)
        })
    }

    /// Looks anew which boards there are.
    fn look_at_boards(&mut self) {
        let boxes = self.wired.rankings.boxes.iter().take(MOST_BOARDS);
        let boards = boxes.filter_map(|&id| {
            let board = self.wired.board(id)?;
            let ranked = self.ranked_beside(id).into_iter().take(MOST_CHOICES);
            let choices = ranked.map(|(variable, made)| {
                let name = Variable::Made(variable).on_the_wire(Holder::User);
                let given = board.names.get(&name).cloned();
                let name = given.unwrap_or_else(|| Leaderboard::suggested(&made.name));
                (variable, name)
            });
            Some((id, Box::new(board.clone()), choices.collect::<Vec<_>>()))
        });
        let boards: Vec<_> = boards.collect();
        let rankings = &mut self.wired.rankings;
        let panels = boards.into_iter().enumerate();
        let panels = panels.map(|(place, (id, board, choices))| {
            let meaning = Meaning {
                order: board.order,
                filter: board.filter.clone(),
                choices: choices.iter().map(|(variable, _)| *variable).collect(),
            };
            Panel {
                revision: rankings.revision(place, id, meaning),
                board,
                choices,
            }
        });
        rankings.panels = panels.collect();
    }

    /// Does what a client wants with the boards.
    pub(super) fn see_to_boards(&mut self, visit: VisitId, wish: BoardWish) {
        if self.visitor(visit).is_none() {
            return;
        }
        match wish {
            BoardWish::Hello => {
                // Whoever else has not been told of them yet will be in the next cycle.
                self.look_at_boards();
                self.wired.rankings.followers.remove(&visit);
                self.tell_one(visit, packet::boards(&self.wired.rankings.panels));
            }
            BoardWish::Follow {
                board,
                revision,
                variable,
                parts,
            } => self.follow_board(visit, (board, revision), variable, &parts),
        }
    }

    fn follow_board(
        &mut self,
        visit: VisitId,
        (number, revision): (i32, i32),
        name: String,
        parts: &[i32],
    ) {
        let rankings = &mut self.wired.rankings;
        let sought = rankings.sought(number, revision, &name);
        let Some((place, variable)) = sought.filter(|_| are_parts(parts)) else {
            return;
        };
        let parts = parts.iter().filter_map(|&part| usize::try_from(part).ok());
        let parts: Vec<usize> = parts.collect();
        let theirs = rankings.followers.entry(visit).or_default();
        if theirs.get(&place).is_some_and(|before| {
            let known = before.parts.iter().map(|(part, _)| part);
            before.revision == revision && before.name == name && known.eq(&parts)
        }) {
            return;
        }
        let follower = Follower {
            revision,
            variable,
            name,
            parts: parts.into_iter().map(|part| (part, None)).collect(),
        };
        theirs.insert(place, follower);
        self.tell_of_rows(Some(visit));
    }

    /// Tells clients which boards there are now, if those are others, and of the rows they look at that are.
    pub(super) fn show_rankings(&mut self) {
        if self.wired.rankings.is_idle() {
            return;
        }
        self.look_at_boards();
        let rankings = &mut self.wired.rankings;
        let is_news = rankings.panels != rankings.told;
        if is_news {
            rankings.told.clone_from(&rankings.panels);
            self.tell(packet::boards(&self.wired.rankings.panels));
        }
        let mut rankings = std::mem::take(&mut self.wired.rankings);
        rankings.drop_stale(|visit| self.visitor(visit).is_some());
        if rankings.panels.is_empty() {
            // Whatever comes next is counted from the beginning.
            rankings = Rankings::default();
        }
        self.wired.rankings = rankings;

        let (changes, cycle) = (self.wired.values.changes(), self.wired.clock.cycle());
        let rankings = &mut self.wired.rankings;
        let (known, at) = rankings.worked_out_at;
        let is_old = cycle >= at.saturating_add(REFRESHED_AFTER);
        if is_news || known != changes || is_old || rankings.knows_more {
            rankings.knows_more = false;
            // What has become of names is only looked up anew every few seconds, whatever else goes on.
            let at = if is_old { cycle } else { at };
            rankings.worked_out_at = (changes, at);
            self.tell_of_rows(None);
        }
    }

    /// The hotel has said who some people are, so that rows can be told that waited for that.
    pub(super) fn rank_known_people(&mut self) {
        self.wired.rankings.knows_more = true;
        let followers = &self.wired.rankings.followers;
        let waits = |followed: &BTreeMap<usize, Follower>| {
            let mut parts = followed.values().flat_map(|follower| &follower.parts);
            parts.any(|(_, told)| told.is_none())
        };
        let waiting = followers.iter().filter(|(_, followed)| waits(followed));
        let waiting: Vec<VisitId> = waiting.map(|(&visit, _)| visit).collect();
        for visit in waiting {
            self.tell_of_rows(Some(visit));
        }
    }

    /// Tells everybody, or one of them, of the rows they look at that are not what they were told.
    fn tell_of_rows(&mut self, only: Option<VisitId>) {
        let mut followers = std::mem::take(&mut self.wired.rankings.followers);
        let mut telling = self.telling();
        for (&visit, followed) in &mut followers {
            if only.is_some_and(|only| only != visit) {
                continue;
            }
            for (&place, follower) in followed {
                let Some(panel) = self.wired.rankings.panels.get(place) else {
                    continue;
                };
                for packet in self.news_of(&mut telling, (place, panel), follower) {
                    self.tell_one(visit, Ok(packet));
                }
            }
        }
        let parts = telling.parts.into_values();
        let absent: BTreeSet<i32> = parts.flat_map(|part| part.absent).collect();
        self.wired.rankings.followers = followers;
        self.ask_for_faces(absent);
    }

    /// Nothing worked out yet.
    fn telling(&self) -> Telling<'_> {
        let mut present = BTreeMap::new();
        for visitor in &self.visitors {
            let profile = &visitor.profile;
            present.entry(profile.id).or_insert(profile);
        }
        Telling {
            present,
            orders: BTreeMap::new(),
            parts: BTreeMap::new(),
        }
    }

    /// The parts of a board that are not what somebody was told. They count as told from now on.
    fn news_of(
        &self,
        telling: &mut Telling<'_>,
        (place, panel): (usize, &Panel),
        follower: &mut Follower,
    ) -> Vec<Packet> {
        let (board, variable) = (&*panel.board, follower.variable);
        let order = telling.orders.entry((place, variable));
        let order = &*order.or_insert_with(|| self.ranking(board, variable));
        // Rows wait until it is known who all those before them are.
        let mut waits = false;
        let mut news = Vec::new();
        for (number, told) in &mut follower.parts {
            let part = telling.parts.entry((place, variable, *number));
            let part = part.or_insert_with(|| {
                let first = *number * ROWS_AT_ONCE;
                let (rows, absent) = self.rows(&telling.present, board, variable, (order, first));
                let is_known = |&user: &i32| self.wired.faces.of(user).is_some();
                Part {
                    is_known: absent.iter().all(is_known),
                    rows,
                    absent,
                    packets: BTreeMap::new(),
                }
            });
            waits |= !part.is_known;
            if waits {
                continue;
            }
            let packet = part
                .packets
                .entry((follower.revision, follower.name.clone()));
            let packet = packet.or_insert_with(|| {
                let shown = packet::Shown {
                    number: place + 1,
                    revision: follower.revision,
                    variable: &follower.name,
                    part: *number,
                    all: order.len(),
                };
                self.sound(packet::rows(shown, board, &part.rows))
            });
            if packet.is_some() && packet != told {
                told.clone_from(packet);
                news.extend(packet.clone());
            }
        }
        news
    }

    /// Everybody who has a variable, with what it is for them: whoever is there, and all others who have it for good.
    fn people_with(&self, id: ItemId) -> Vec<(i32, Held)> {
        let here = self.visitors.iter().filter_map(|visitor| {
            let user = visitor.profile.id;
            let held = self.number_or_nothing((Keeper::Somebody(user), id))?;
            (user > 0).then_some((user, held))
        });
        let mut people: BTreeMap<i32, Held> = here.collect();
        let is_kept = self.wired.setup(id).is_some_and(|setup| {
            let is_kept = |made: &Maker| made.of == Holder::User && made.lasts.is_kept();
            rankable(setup).is_some_and(is_kept)
        });
        if is_kept {
            let present: BTreeSet<i32> = self.visitors.iter().map(|v| v.profile.id).collect();
            for (keeper, _) in self.wired.values.of(id) {
                if let Keeper::Somebody(user @ 1..) = keeper
                    && !present.contains(&user)
                    && let Some(held) = self.kept_today((keeper, id))
                {
                    people.insert(user, held);
                }
            }
        }
        people.into_iter().collect()
    }

    /// Everybody on a board by some variable, in its order.
    fn ranking(&self, board: &Leaderboard, variable: ItemId) -> Vec<(i32, Held)> {
        let mut people = self.people_with(variable);
        let (by, is_falling) = board.order;
        people.sort_by(|one, other| {
            let order = compare(by, one, other);
            // Those who have as much are the other way round as well.
            if is_falling { order.reverse() } else { order }
        });
        let Some(filter) = &board.filter else {
            return people;
        };
        people.truncate(MOST_FILTERED);
        let Some(wanted) = self.wanted_by(filter) else {
            return Vec::new();
        };
        let others = box_of(Holder::User, &filter.variable);
        let others = others.map(|id| self.people_with(id)).unwrap_or_default();
        let others: BTreeMap<i32, Held> = others.into_iter().take(MOST_FILTERED).collect();
        people.retain(|(user, _)| {
            let own = others.get(user);
            own.is_some_and(|own| match wanted {
                Wanted::Number(wanted) => own.number.map(i64::from) == Some(wanted),
                Wanted::Anything | Wanted::Global(_) => true,
            })
        });
        people
    }

    /// What somebody has to have to be on a board: anything, or some number. There is no saying if it is that of a variable
    /// the room does not have.
    fn wanted_by(&self, filter: &BoardFilter) -> Option<Wanted> {
        let Wanted::Global(name) = &filter.wanted else {
            return Some(filter.wanted.clone());
        };
        let id = box_of(Holder::Room, name)?;
        let number = self.number_kept((Keeper::Room, id))?;
        Some(Wanted::Number(number.into()))
    }

    /// Some rows of a board, from one on, and who of those on them is not there.
    fn rows(
        &self,
        present: &BTreeMap<i32, &Profile>,
        board: &Leaderboard,
        variable: ItemId,
        (order, first): (&[(i32, Held)], usize),
    ) -> (Vec<Row>, Vec<i32>) {
        let trimmings = self.trimmings(variable);
        let mut absent = Vec::new();
        let shown = order.iter().enumerate().skip(first).take(ROWS_AT_ONCE);
        let rows = shown.map(|(index, &(user, held))| {
            let (name, figure) = match (present.get(&user), self.wired.faces.of(user)) {
                (Some(profile), _) => (profile.name.clone(), profile.figure.clone()),
                (None, face) => {
                    absent.push(user);
                    let face = face.cloned().unwrap_or_default();
                    (face.name, face.figure)
                }
            };
            let level = held.number.filter(|_| board.has(Head::Level));
            let caption = held.number.filter(|_| board.has(Head::Caption));
            Row {
                place: index + 1,
                user,
                name,
                figure,
                held,
                level: level.and_then(|number| Some(trimmings.standing(number)?.level)),
                caption: caption.and_then(|number| trimmings.naming.label(number)),
            }
        });
        let rows = rows.collect();
        (rows, absent)
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, Ordering, RankedBy, are_parts, compare};

    #[test]
    fn whoever_has_no_number_has_less_than_everybody() {
        let held = |number| Held {
            number,
            ..Held::default()
        };
        let by = |one, other| compare(RankedBy::Number, &(1, held(one)), &(2, held(other)));
        assert_eq!(by(None, Some(-5)), Ordering::Less);
        assert_eq!(by(Some(3), Some(3)), Ordering::Less, "the numbers decide");
        assert_eq!(by(Some(4), Some(3)), Ordering::Greater);
    }

    #[test]
    fn one_or_two_parts_can_be_looked_at() {
        for parts in [&[0][..], &[0, 1], &[4, 5_000]] {
            assert!(are_parts(parts), "{parts:?}");
        }
        for parts in [&[][..], &[1, 1], &[1, 0], &[-1], &[5_001], &[0, 1, 2]] {
            assert!(!are_parts(parts), "{parts:?}");
        }
    }
}
