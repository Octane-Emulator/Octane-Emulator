//! People clicking people.
//!
//! A client tells of a click on somebody twice: once for every such click, and once more where the room has boxes that a
//! click is something to, before it opens its own menu. Only the first of both sets anything off, and the other is
//! answered by what came of that.

use super::event::{Cause, Event, Who};
use super::menu::Row;
use super::packet as wired_packet;
use crate::furniture::wired::Tap;
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How many pulses there may be between the two.
const BOTH_WITHIN: u64 = 20;

/// For how many pulses somebody does not turn to whom they have clicked.
const KEEPS_STILL_FOR: u64 = 10;

/// What a client does not do after a click.
const NO_MENU: &str = "avatar-info/block-menu";
const NO_TURN: &str = "avatar-info/block-rotate";

/// Which of the two ways a client tells of a click in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Telling {
    /// It does so of every click.
    Always,
    /// It wants to know what menu there is to open.
    ForMenu,
}

/// What has come of the last click of somebody on somebody.
#[derive(Debug, Clone, Copy)]
struct Tapped {
    whom: Who,
    at: u64,
    told: Telling,
    blocks_menu: bool,
    /// Whether the client has told of it in the other way as well.
    is_told_twice: bool,
}

/// What is known of the clicks of somebody on others.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::room) struct Taps {
    last: Option<Tapped>,
    /// Whether a box has kept the menu shut for the click that is just seen to.
    blocks_menu: bool,
    /// Up to which pulse they do not turn to whom they have clicked.
    still_until: Option<u64>,
}

impl Taps {
    /// What has come of a click already that is told of once more, if this is it.
    fn once_more(&mut self, whom: Who, told: Telling, now: u64) -> Option<bool> {
        let last = self.last.as_mut()?;
        let is_it = !last.is_told_twice
            && last.told != told
            && last.whom == whom
            && (last.at..=last.at + BOTH_WITHIN).contains(&now);
        is_it.then(|| {
            last.is_told_twice = true;
            last.blocks_menu
        })
    }

    /// They have clicked somebody anew.
    fn begin(&mut self) {
        self.blocks_menu = false;
        self.still_until = None;
    }

    /// That is seen to. Says whether the menu stays shut.
    fn end(&mut self, whom: Who, told: Telling, now: u64) -> bool {
        self.last = Some(Tapped {
            whom,
            at: now,
            told,
            blocks_menu: self.blocks_menu,
            is_told_twice: false,
        });
        self.blocks_menu
    }

    fn settle(&mut self, tap: Tap, now: u64) {
        self.blocks_menu |= tap.blocks_menu;
        if tap.keeps_still {
            self.still_until = Some(now + KEEPS_STILL_FOR);
        }
    }

    /// Whether they do not turn to whom they have clicked.
    fn keeps_still(self, now: u64) -> bool {
        self.still_until.is_some_and(|until| now <= until)
    }

    /// The same as they are about to turn, which only comes to nothing once.
    pub(in crate::room) fn swallows_look(&mut self, now: u64) -> bool {
        self.still_until.take().is_some_and(|until| now <= until)
    }
}

impl<C: Client> Room<C> {
    /// Somebody has clicked whoever goes by a number.
    pub(super) fn tap(&mut self, visit: VisitId, unit: i32, told: Telling) {
        if self.visitor(visit).is_none() {
            return;
        }
        let mut everybody = self.everybody();
        let clicked = everybody.find(|(_, other)| other.id() == unit);
        let clicked = clicked.map(|(who, _)| who);
        drop(everybody);
        match told {
            Telling::Always => {
                if let Some(who) = clicked.filter(|who| !matches!(who, Who::Pet(_))) {
                    self.have_tapped(visit, who);
                }
            }
            Telling::ForMenu => {
                let blocks_menu = match clicked {
                    Some(who @ Who::Visitor(_)) => self.click_somebody(visit, who, told),
                    // Of others the client tells first in the other way, or nothing comes of it.
                    Some(who) => self.click_once_more(visit, who, told).unwrap_or_default(),
                    None => false,
                };
                let rows = clicked.map(|who| self.rows_about(visit, who));
                let rows: Vec<Row> = rows.unwrap_or_default();
                self.tell_one(visit, wired_packet::menu(unit, !blocks_menu, &rows));
            }
        }
    }

    fn have_tapped(&mut self, visit: VisitId, who: Who) {
        let blocks_menu = self.click_somebody(visit, who, Telling::Always);
        let now = self.wired.now();
        let keeps_still = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.taps.keeps_still(now));
        for (is_so, what) in [(keeps_still, NO_TURN), (blocks_menu, NO_MENU)] {
            if is_so {
                self.tell_one(visit, wired_packet::open(what));
            }
        }
    }

    fn click_once_more(&mut self, visit: VisitId, who: Who, told: Telling) -> Option<bool> {
        let now = self.wired.now();
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit)?;
        visitor.taps.once_more(who, told, now)
    }

    /// Has boxes go off that wait for a click on somebody, unless they have for this one, and says whether they keep the menu
    /// of the client shut.
    fn click_somebody(&mut self, visit: VisitId, who: Who, told: Telling) -> bool {
        if let Some(blocks_menu) = self.click_once_more(visit, who, told) {
            return blocks_menu;
        }
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.taps.begin();
        }
        self.happen(Event::new(Cause::Tapped, Some(Who::Visitor(visit))).to(who));
        let now = self.wired.now();
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit);
        visitor.is_some_and(|visitor| visitor.taps.end(who, told, now))
    }

    /// A trigger that waited for a click has gone off, and says what does not come of it.
    pub(super) fn settle_tap(&mut self, tap: Tap, event: &Event) {
        let now = self.wired.now();
        if let Some(Who::Visitor(visit)) = event.who
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit)
        {
            visitor.taps.settle(tap, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Tap, Taps, Telling, Who};
    use crate::room::visitor::VisitId;

    const ANNA: Who = Who::Visitor(VisitId::new(1));
    const BOB: Who = Who::Visitor(VisitId::new(2));
    const BLOCKS: Tap = Tap {
        blocks_menu: true,
        keeps_still: false,
    };

    /// Somebody who has clicked Bob, and what a box made of it.
    fn clicked(tap: Tap, told: Telling, at: u64) -> Taps {
        let mut taps = Taps::default();
        taps.begin();
        taps.settle(tap, at);
        taps.end(BOB, told, at);
        taps
    }

    #[test]
    fn a_click_that_is_told_of_twice_is_one_click() {
        for (first, second) in [
            (Telling::Always, Telling::ForMenu),
            (Telling::ForMenu, Telling::Always),
        ] {
            let mut taps = clicked(BLOCKS, first, 100);
            assert_eq!(taps.once_more(BOB, second, 101), Some(true));
            assert_eq!(taps.once_more(BOB, second, 101), None, "it is used up");
        }
    }

    #[test]
    fn whatever_is_told_the_same_way_is_another_click() {
        let mut taps = clicked(BLOCKS, Telling::Always, 100);
        assert_eq!(taps.once_more(BOB, Telling::Always, 100), None);
        assert_eq!(taps.once_more(ANNA, Telling::ForMenu, 100), None);
        assert_eq!(taps.once_more(BOB, Telling::ForMenu, 99), None);
        assert_eq!(taps.once_more(BOB, Telling::ForMenu, 121), None);
        assert_eq!(taps.once_more(BOB, Telling::ForMenu, 120), Some(true));
    }

    #[test]
    fn a_menu_that_nothing_keeps_shut_opens_both_times() {
        let mut taps = clicked(Tap::default(), Telling::Always, 100);
        assert_eq!(taps.once_more(BOB, Telling::ForMenu, 100), Some(false));
    }

    #[test]
    fn one_look_comes_to_nothing_and_only_for_half_a_second() {
        let still = Tap {
            blocks_menu: false,
            keeps_still: true,
        };
        let mut taps = clicked(still, Telling::Always, 100);
        assert!(taps.keeps_still(110));
        assert!(taps.swallows_look(110));
        assert!(!taps.swallows_look(110), "only one does");
        let mut late = clicked(still, Telling::Always, 100);
        assert!(!late.swallows_look(111));
        assert!(!late.swallows_look(105), "and the late one is the one");
    }

    #[test]
    fn any_box_that_keeps_the_menu_shut_does() {
        let mut taps = Taps::default();
        taps.settle(BLOCKS, 1);
        taps.settle(Tap::default(), 1);
        assert!(taps.end(BOB, Telling::Always, 1));
        taps.begin();
        assert!(
            !taps.end(BOB, Telling::Always, 2),
            "the next click is another"
        );
    }
}
