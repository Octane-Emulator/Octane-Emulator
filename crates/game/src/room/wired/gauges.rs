//! Showing people what variables are beside whoever has them.
//!
//! Extras say [how](crate::furniture::wired::Gauge), and clients draw it. Nobody tells a client when anything about it
//! changes: what each should see is worked out anew in every cycle, held against what it has been told, and it is told of
//! what is not the same. So there is nothing to keep in step when a box is set, somebody leaves or a number changes.
//!
//! What comes of what people do between two cycles is told at once, but only once until the next.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::variables::Keeper;
use super::{Who, Wired};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Audience, Bound, Extra, Face, Gauge, Holder, Reading, Setup, Shown, Trimmings, gauge_packet,
    setups_beside,
};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How much one client is shown at most.
const MOST_READINGS: usize = 500;

/// How many extras a room shows things by unless the hotel says otherwise.
pub(super) const USUAL_MOST: usize = 25;

/// Who is shown something.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Viewers {
    Everybody,
    Only(Option<VisitId>),
    These(Arc<BTreeSet<VisitId>>),
}

impl Viewers {
    fn has(&self, visit: VisitId) -> bool {
        match self {
            Self::Everybody => true,
            Self::Only(only) => *only == Some(visit),
            Self::These(these) => these.contains(&visit),
        }
    }
}

/// Something that is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    shown: Shown,
    reading: Arc<Reading>,
    to: Viewers,
}

/// What somebody's client has been told.
#[derive(Debug, Default)]
struct Viewer {
    readings: BTreeMap<Shown, Arc<Reading>>,
    /// Those it was shown something of, people or not and by their number.
    holders: BTreeSet<(bool, i32)>,
    /// Whether it has been told of anything yet, even if that was nothing.
    is_told: bool,
}

/// What a client is to be told next.
#[derive(Debug, Default)]
struct News {
    is_anew: bool,
    gone: Vec<Shown>,
    readings: Vec<(Shown, Arc<Reading>, bool)>,
}

impl Viewer {
    /// What is not the same between what the client has been told and what it is to be shown now. All of an extra that it has
    /// just been told of again is new to it, and so is all of whoever it was shown nothing of.
    fn catch_up<'a>(
        &mut self,
        now: impl Iterator<Item = &'a Entry>,
        faces: &BTreeSet<ItemId>,
    ) -> News {
        let now: BTreeMap<Shown, Arc<Reading>> = now
            .map(|entry| (entry.shown, Arc::clone(&entry.reading)))
            .collect();
        let holders = now.keys().map(|shown| (shown.is_of_people, shown.of));
        let holders: BTreeSet<_> = holders.collect();
        let mut news = News {
            // Clients forget all they show by that, so it is not said when an extra is set again.
            is_anew: !self.is_told,
            ..News::default()
        };
        let gone = self
            .readings
            .keys()
            .filter(|shown| !now.contains_key(shown));
        news.gone.extend(gone.copied());
        for (shown, reading) in &now {
            let is_told_again = faces.contains(&shown.gauge);
            if !is_told_again && self.readings.get(shown) == Some(reading) {
                continue;
            }
            let is_known = self.holders.contains(&(shown.is_of_people, shown.of));
            let is_new = !self.is_told || is_told_again || !is_known;
            news.readings.push((*shown, Arc::clone(reading), is_new));
        }
        *self = Self {
            readings: now,
            holders,
            is_told: true,
        };
        news
    }
}

/// What is shown in a room.
#[derive(Debug, Default)]
pub(super) struct Gauges {
    /// The extras that show something, and those that have what other rooms show count here.
    own: BTreeSet<ItemId>,
    /// How many of them are too many to be shown.
    left_out: usize,
    imports: BTreeSet<ItemId>,
    /// What everybody's client has been told of each.
    faces: BTreeMap<ItemId, Face>,
    viewers: BTreeMap<VisitId, Viewer>,
    /// What was shown last.
    entries: Vec<Entry>,
    /// What the numbers of the room were then, by how often any has changed.
    told_at: u64,
    /// Whether anything was told between this cycle and the next.
    was_early: bool,
}

impl Gauges {
    /// A box is set to something.
    pub(super) fn note(&mut self, id: ItemId, setup: &Setup) {
        self.forget(id);
        match setup {
            Setup::Extra(Extra::Gauge(_)) => {
                self.own.insert(id);
            }
            Setup::Extra(Extra::Import(ticks)) if ticks.drawings => {
                self.imports.insert(id);
            }
            _ => {}
        }
    }

    /// One is gone.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.own.remove(&id);
        self.imports.remove(&id);
    }

    /// Has every client be shown all of it once more.
    pub(super) fn show_again(&mut self) {
        self.viewers.clear();
    }

    /// Whether there is nothing to show, and nothing was.
    fn is_idle(&self) -> bool {
        self.own.is_empty() && self.imports.is_empty() && self.faces.is_empty()
    }
}

/// An extra that shows something, and what it shows.
struct Drawn<'a> {
    id: ItemId,
    gauge: &'a Gauge,
    /// The variables that lie with it.
    variables: Vec<ItemId>,
    /// The room it is in, if it is another.
    room: Option<i32>,
}

/// Somebody in the room who can have something beside them.
struct Somebody {
    keeper: Keeper,
    who: Who,
    unit: i32,
}

impl Wired {
    /// Somebody has done something, so it can be told at once what has come of it.
    fn may_tell_early(&self) -> bool {
        !self.gauges.was_early
            && !self.gauges.is_idle()
            && self.gauges.told_at != self.values.changes()
    }
}

impl<C: Client> Room<C> {
    /// Tells everybody's client what has changed of what it shows beside people and furniture.
    pub(super) fn show_gauges(&mut self) {
        self.wired.gauges.was_early = false;
        self.tell_of_gauges();
    }

    /// The same right after somebody has done something, if any number has changed.
    pub(in crate::room) fn show_gauges_early(&mut self) {
        if self.wired.may_tell_early() {
            self.wired.gauges.was_early = true;
            self.tell_of_gauges();
        }
    }

    fn tell_of_gauges(&mut self) {
        self.count_gauges();
        if self.wired.gauges.is_idle() {
            self.wired.gauges.viewers.clear();
            self.wired.gauges.entries.clear();
            return;
        }
        let drawn = self.drawn();
        let faces = drawn
            .iter()
            .map(|drawn| (drawn.id, drawn.gauge.face(drawn.id)));
        let faces: BTreeMap<ItemId, Face> = faces.collect();
        let entries = self.entries(&drawn);
        let mut gauges = std::mem::take(&mut self.wired.gauges);
        gauges.told_at = self.wired.values.changes();
        self.tell_all(&mut gauges, faces, entries);
        self.wired.gauges = gauges;
    }

    /// Notes when more extras of the room are to show something than may, and again when there are more of them.
    fn count_gauges(&mut self) {
        let gauges = &self.wired.gauges;
        let most = self.settings.wired.gauges;
        let (all, left_out) = (gauges.own.len(), gauges.own.len().saturating_sub(most));
        let (was_left_out, first) = (gauges.left_out, gauges.own.iter().nth(most));
        let first = first.map_or(0, |id| id.get());
        self.wired.gauges.left_out = left_out;
        if left_out > was_left_out {
            self.note_gauges(all, most, first);
        }
    }

    /// The extras of the room that show something, and then those of other rooms that count here. There is an end to how
    /// many do.
    fn drawn(&self) -> Vec<Drawn<'_>> {
        let setup = |id| self.wired.setup(id).map(|setup| &**setup);
        let arrangement = &self.ground.arrangement;
        let own = self.wired.gauges.own.iter().filter_map(|&id| {
            let Some(Setup::Extra(Extra::Gauge(gauge))) = setup(id) else {
                return None;
            };
            let beside = setups_beside(arrangement.floor_item(id)?, arrangement, setup);
            let shown = beside
                .into_iter()
                .filter(|(_, setup)| matches!(setup, Setup::Maker(maker) if maker.of == gauge.of));
            Some(Drawn {
                id,
                gauge,
                variables: shown.map(|(id, _)| id).collect(),
                room: None,
            })
        });
        let mut seen = BTreeSet::new();
        let references = self.wired.commons.referring_to(Holder::User);
        let references = references.filter(|_| !self.wired.gauges.imports.is_empty());
        let borrowed = references.flat_map(|(of, id)| {
            let gauges = self.trimmings(id).gauges.iter();
            gauges.map(move |(gauge_id, gauge)| Drawn {
                id: *gauge_id,
                gauge,
                variables: vec![id],
                room: Some(of.room),
            })
        });
        let borrowed = borrowed.filter(|drawn| seen.insert(drawn.id));
        let most = self.settings.wired.gauges;
        own.chain(borrowed).take(most).collect()
    }

    /// Everybody in the room, by what they keep their variables under.
    fn everybody_shown(&self) -> Vec<Somebody> {
        let people = self.visitors.iter().map(|v| Who::Visitor(v.visit));
        let pets = self.companions.iter().map(|c| Who::Pet(c.pet.id));
        let bots = self.residents.iter().map(|r| Who::Bot(r.bot.id));
        let all = people.chain(pets).chain(bots);
        let all = all.filter_map(|who| {
            Some(Somebody {
                keeper: self.keeper_of(who)?,
                who,
                unit: self.unit_of(who)?.id(),
            })
        });
        all.collect()
    }

    /// All that is shown, extra by extra. It ends where everybody is shown as much as they can be.
    fn entries(&self, drawn: &[Drawn<'_>]) -> Vec<Entry> {
        let everybody = self.everybody_shown();
        let mut entries = Vec::new();
        let mut for_all = 0;
        for drawn in drawn {
            let viewers = self.viewers_of(drawn);
            for &variable in &drawn.variables {
                if for_all >= MOST_READINGS {
                    return entries;
                }
                // Only one kind goes by the levels of the variable, which are looked for on the floor.
                let has_levels = drawn.gauge.goes_by_levels();
                let trimmings = has_levels.then(|| self.trimmings(variable));
                let trimmings = trimmings.as_ref();
                let before = entries.len();
                if drawn.gauge.of == Holder::Furni {
                    let to = viewers.clone().unwrap_or(Viewers::Everybody);
                    let holders = self.wired.values.of(variable);
                    let of = holders.filter_map(|(keeper, _)| match keeper {
                        // Nothing can be drawn beside what hangs on a wall.
                        Keeper::Piece(id) if self.ground.arrangement.floor_item(id).is_some() => {
                            let of = (keeper, id.get());
                            self.entry(drawn, (variable, trimmings), of, to.clone())
                        }
                        _ => None,
                    });
                    // The same people are shown all of these.
                    entries.extend(of.take(MOST_READINGS));
                    if to == Viewers::Everybody {
                        for_all += entries.len() - before;
                    }
                    continue;
                }
                let of = everybody.iter().filter_map(|somebody| {
                    let to = viewers.clone().unwrap_or_else(|| match somebody.who {
                        Who::Visitor(visit) if drawn.gauge.seen_by() == Audience::Team => {
                            self.team_mates(visit)
                        }
                        Who::Visitor(visit) => Viewers::Only(Some(visit)),
                        Who::Bot(_) | Who::Pet(_) => Viewers::Only(None),
                    });
                    let of = (somebody.keeper, somebody.unit);
                    self.entry(drawn, (variable, trimmings), of, to)
                });
                entries.extend(of);
                if viewers == Some(Viewers::Everybody) {
                    for_all += entries.len() - before;
                }
            }
        }
        entries
    }

    /// What is shown of something, if it has the variable. What lies beside that is needed where it goes by levels.
    fn entry(
        &self,
        drawn: &Drawn<'_>,
        (variable, trimmings): (ItemId, Option<&Trimmings<'_>>),
        (keeper, of): (Keeper, i32),
        to: Viewers,
    ) -> Option<Entry> {
        let gauge = drawn.gauge;
        let held = self.kept_today((keeper, variable))?;
        let points = held.number.unwrap_or_default();
        let number = i64::from(points);
        let standing = trimmings.and_then(|trimmings| trimmings.standing(points));
        let team = match self.who_is(keeper) {
            Some(Who::Visitor(visit)) => self.side_of(visit),
            _ => None,
        };
        let bounds = if gauge.has_bounds() {
            let bound = |bound: &Bound| {
                let id = bound.variable.filter(|_| bound.is_variable)?;
                let of = if bound.is_of_room {
                    Keeper::Room
                } else {
                    keeper
                };
                self.number_kept((of, self.local(drawn, id)))
            };
            let (least, most) = (bound(&gauge.least), bound(&gauge.most));
            let usual = gauge.bounds();
            (least.is_some() || most.is_some()).then(|| {
                let least = least.map_or(usual.0, i64::from);
                (least, most.map_or(usual.1, i64::from))
            })
        } else {
            standing.map(|now| {
                let since = number - i64::from(now.since);
                let next = if now.is_highest {
                    since
                } else {
                    number + i64::from(now.missing)
                };
                (since, next)
            })
        };
        Some(Entry {
            shown: Shown {
                gauge: drawn.id,
                variable,
                is_of_people: gauge.of != Holder::Furni,
                of,
            },
            reading: Arc::new(Reading {
                number,
                bounds,
                notes: gauge.notes(standing, team),
            }),
            to,
        })
    }

    /// The box in this room that has a variable of the room an extra is in, or the variable itself.
    fn local(&self, drawn: &Drawn<'_>, id: ItemId) -> ItemId {
        let Some(room) = drawn.room else {
            return id;
        };
        self.wired.commons.reference_to(room, id).unwrap_or(id)
    }

    /// Everybody who is in a team of the same colour as somebody, whatever they play, and they themselves.
    fn team_mates(&self, visit: VisitId) -> Viewers {
        let Some(side) = self.side_of(visit) else {
            return Viewers::Only(Some(visit));
        };
        let visits = self.visitors.iter().map(|visitor| visitor.visit);
        let mates = visits.filter(|&other| self.side_of(other) == Some(side));
        Viewers::These(Arc::new(mates.collect()))
    }

    /// Who is shown all that an extra shows. There is nobody of whom that is so if that is up to whoever has the variable:
    /// if they are shown it themselves and nobody else, or if their team is.
    fn viewers_of(&self, drawn: &Drawn<'_>) -> Option<Viewers> {
        let gauge = drawn.gauge;
        let audience = gauge.seen_by();
        match audience {
            Audience::Oneself | Audience::Team => return None,
            Audience::Everybody => return Some(Viewers::Everybody),
            Audience::Having | Audience::HavingNumber => {}
        }
        let (variable, sought) = gauge.admits;
        let variable = variable.map(|id| self.local(drawn, id));
        let has_it = |visit: VisitId| {
            let number = self.number_kept((self.keeper_of(Who::Visitor(visit))?, variable?))?;
            Some(audience == Audience::Having || number == sought)
        };
        let visits = self.visitors.iter().map(|visitor| visitor.visit);
        let these = visits.filter(|&visit| has_it(visit) == Some(true));
        Some(Viewers::These(Arc::new(these.collect())))
    }

    /// Tells everybody's client of what it has not been told yet.
    fn tell_all(&self, gauges: &mut Gauges, faces: BTreeMap<ItemId, Face>, entries: Vec<Entry>) {
        let gone = gauges.faces.keys().filter(|id| !faces.contains_key(id));
        let gone: Vec<ItemId> = gone.copied().collect();
        let changed = faces
            .iter()
            .filter(|&(id, face)| gauges.faces.get(id) != Some(face));
        let changed: BTreeMap<&ItemId, &Face> = changed.collect();
        let told_again: BTreeSet<ItemId> = changed.keys().map(|id| **id).collect();

        gauges
            .viewers
            .retain(|&visit, _| self.visitor(visit).is_some());
        let is_same = told_again.is_empty() && gone.is_empty() && entries == gauges.entries;
        for visitor in &self.visitors {
            let visit = visitor.visit;
            let is_new = !gauges.viewers.contains_key(&visit);
            if is_same && !is_new {
                continue;
            }
            if is_new && !faces.is_empty() {
                self.tell_one(visit, gauge_packet::faces(faces.values()));
            } else if !is_new {
                if !gone.is_empty() {
                    self.tell_one(visit, gauge_packet::faces_gone(&gone));
                }
                if !changed.is_empty() {
                    self.tell_one(visit, gauge_packet::faces(changed.values().copied()));
                }
            }
            let viewer = gauges.viewers.entry(visit).or_default();
            let now = entries.iter().filter(|entry| entry.to.has(visit));
            let news = viewer.catch_up(now.take(MOST_READINGS), &told_again);
            if !news.gone.is_empty() {
                self.tell_one(visit, gauge_packet::readings_gone(&news.gone));
            }
            if !news.readings.is_empty() {
                let readings = gauge_packet::readings(news.is_anew, &news.readings);
                self.tell_one(visit, readings);
            }
        }
        gauges.faces = faces;
        gauges.entries = entries;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::wired::GaugeKind;

    fn entry(gauge: i32, of: i32, number: i64) -> Entry {
        Entry {
            shown: Shown {
                gauge: ItemId::new(gauge),
                variable: ItemId::new(1),
                is_of_people: true,
                of,
            },
            reading: Arc::new(Reading {
                number,
                bounds: None,
                notes: Gauge::unset(GaugeKind::Health).notes(None, None),
            }),
            to: Viewers::Everybody,
        }
    }

    /// What is told of, each with whether it is new, and how much is gone.
    fn told(viewer: &mut Viewer, now: &[Entry], faces: &[i32]) -> (Vec<(i64, bool)>, usize) {
        let faces = faces.iter().map(|&id| ItemId::new(id)).collect();
        let news = viewer.catch_up(now.iter(), &faces);
        let readings = news.readings.iter();
        let readings = readings.map(|(_, reading, is_new)| (reading.number, *is_new));
        (readings.collect(), news.gone.len())
    }

    #[test]
    fn only_what_is_not_the_same_is_told() {
        let mut viewer = Viewer::default();
        let all = told(&mut viewer, &[entry(7, 1, 5), entry(7, 2, 6)], &[]);
        assert_eq!(all, (vec![(5, true), (6, true)], 0));
        let one = told(&mut viewer, &[entry(7, 1, 5), entry(7, 2, 9)], &[]);
        assert_eq!(one, (vec![(9, false)], 0));
        let none = told(&mut viewer, &[entry(7, 1, 5)], &[]);
        assert_eq!(none, (vec![], 1));
        let again = told(&mut viewer, &[entry(7, 1, 5), entry(7, 2, 9)], &[]);
        assert_eq!(again, (vec![(9, true)], 0));
    }

    #[test]
    fn all_of_an_extra_is_new_that_was_set_again() {
        let mut viewer = Viewer::default();
        let now = [entry(7, 1, 5), entry(8, 1, 5)];
        told(&mut viewer, &now, &[]);
        assert_eq!(told(&mut viewer, &now, &[8]), (vec![(5, true)], 0));
    }
}
