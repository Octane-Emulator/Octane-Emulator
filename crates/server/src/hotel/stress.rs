//! Having rooms filled for a program that wants to know how they do. See [`stress`](crate::stress).

use std::collections::HashMap;
use std::sync::Arc;

use polaris_game::furniture::{Kind, Mount, Nature};
use polaris_game::{Command, furniture::wired::BoxKind};
use polaris_game::{Definition, Fitting, LoadCommand, LoadTally, Scenario, Stress};

use super::entrance::key;
use super::{Hotel, Moment};
use crate::furniture::Catalogue;
use crate::gauges;
use crate::rcon::{Outcome, Reply, json};
use crate::stress::{Report, Told};

/// Why a program hears nothing of a room.
const NO_RUN: &str = "room has no stress run";

/// The behaviour of a roller, and of the two boxes that are used if a hotel has them.
const ROLLER: &str = "roller";
const TRIGGER: &str = "wf_trg_game_starts";
const EFFECT: &str = "wf_act_log";

/// A room that is filled, or was.
#[derive(Debug)]
struct Kept {
    id: String,
    /// What the room is called, once that is known.
    name: String,
    scenario: Scenario,
    began: i64,
    tally: Arc<LoadTally>,
}

/// The rooms that programs have had filled, each as it was the last time.
#[derive(Debug, Default)]
pub(super) struct StressRuns(HashMap<i32, Kept>);

impl StressRuns {
    /// Whether a room is filled, or is about to be.
    pub(super) fn hold(&self, room: i32) -> bool {
        let kept = self.0.get(&room);
        kept.is_some_and(|kept| kept.tally.phase().is_running())
    }
}

/// A number that nobody else has, as Java writes one.
fn new_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    let number = u128::from_be_bytes(bytes);
    // It says of itself that it is made by chance.
    let number = number & !(0xf << 76) | 4 << 76;
    let number = number & !(3 << 62) | 2 << 62;
    let digits = format!("{number:032x}");
    let mut id = String::with_capacity(36);
    for (at, digit) in digits.chars().enumerate() {
        if matches!(at, 8 | 12 | 16 | 20) {
            id.push('-');
        }
        id.push(digit);
    }
    Ok(id)
}

/// The furniture of a hotel that a room is filled with.
fn fitting(catalogue: &Catalogue, item: i32, id: &str) -> Fitting {
    let behaves = |behaviour: &str, piece: &Definition| {
        let kind = Kind::of(behaviour, "", "");
        kind.nature == piece.kind.nature
    };
    // Whatever it is in this hotel, here it does what it is there for.
    let becomes = |piece: &Arc<Definition>, behaviour: &str| {
        let kind = Kind::of(behaviour, "", "");
        Arc::new(Definition {
            kind,
            ..(**piece).clone()
        })
    };
    let one = |behaviour: &str, or: fn(&Nature) -> bool, none: &'static str| {
        let exact = catalogue.first_on_floor(|piece| behaves(behaviour, piece));
        let piece = exact.or_else(|| catalogue.first_on_floor(|piece| or(&piece.kind.nature)));
        piece.map(|piece| becomes(piece, behaviour)).ok_or(none)
    };
    let item = if item > 0 {
        match catalogue.article(item) {
            None => Err("item base not found"),
            Some(piece) if piece.definition.mount != Mount::Floor => {
                Err("selected item must be floor furniture")
            }
            Some(piece) => Ok(&piece.definition),
        }
    } else {
        catalogue
            .first_on_floor(|piece| piece.width == 1 && piece.length == 1)
            .ok_or("hotel has no suitable floor furniture")
    };
    Fitting {
        item: item.map(|piece| becomes(piece, "")),
        roller: one(
            ROLLER,
            |nature| *nature == Nature::Roller,
            "hotel has no roller furniture definition",
        ),
        trigger: one(
            TRIGGER,
            |nature| matches!(nature, Nature::Wired(Some(BoxKind::Trigger(_)))),
            "hotel has no wired trigger furniture definition",
        ),
        effect: one(
            EFFECT,
            |nature| matches!(nature, Nature::Wired(Some(BoxKind::Effect(_)))),
            "hotel has no wired effect furniture definition",
        ),
        tag: id.chars().take(8).collect(),
    }
}

impl Hotel {
    /// A program wants a room filled.
    pub(super) fn fill_room(&mut self, scenario: Scenario, now: Moment) -> Reply {
        let room = scenario.room;
        if self.stress.hold(room) {
            return Reply::refused("room already has an active stress run");
        }
        let Ok(id) = new_id() else {
            return Reply::new(Outcome::Failed, "failed to start stress run");
        };
        let fitting = fitting(&self.catalogue, scenario.item, &id);
        let tally = Arc::new(LoadTally::default());
        let kept = Kept {
            id,
            name: String::new(),
            scenario,
            began: now.millis,
            tally: Arc::clone(&tally),
        };
        self.stress.0.insert(room, kept);
        let reply = self.tell_of_filled(room);
        let fill = LoadCommand::Fill(Box::new(Stress {
            scenario,
            fitting,
            tally: Arc::clone(&tally),
        }));
        let open = self.open.get(&room).map(|open| open.record.clone());
        if let Some(record) = open.filter(|_| !self.deleted.contains(&room)) {
            self.name_filled(room, &record.name);
            self.open_for(record, Command::Load(fill), now);
            return reply;
        }
        self.ask_then(
            key(room),
            move |store| store.room(room, 0, now.seconds()),
            move |hotel, found, now| {
                let found = found.unwrap_or_else(|error| {
                    tracing::error!(room, %error, "it could not be looked up to be filled");
                    None
                });
                let found = found.filter(|_| !hotel.deleted.contains(&room));
                if let Some((record, _)) = found {
                    hotel.name_filled(room, &record.name);
                    hotel.open_for(record, Command::Load(fill), now);
                } else {
                    tally.fail("room not found");
                }
            },
        );
        reply
    }

    fn name_filled(&mut self, room: i32, name: &str) {
        if let Some(kept) = self.stress.0.get_mut(&room) {
            name.clone_into(&mut kept.name);
        }
    }

    /// How a room does that is filled, or did.
    pub(super) fn tell_of_filled(&self, room: i32) -> Reply {
        let Some(kept) = self.stress.0.get(&room) else {
            return Reply::refused(NO_RUN);
        };
        let told = Told {
            id: &kept.id,
            room: &kept.name,
            began: kept.began,
            memory: gauges::memory(),
        };
        let figures = kept.tally.figures();
        let report = Report::new(&told, &kept.scenario, &figures);
        Reply::new(Outcome::Done, json(&report))
    }

    /// A program has seen enough of a room.
    pub(super) fn empty_filled(&self, room: i32) -> Reply {
        if let Some(kept) = self.stress.0.get(&room) {
            kept.tally.ask_to_stop();
        }
        let reply = self.tell_of_filled(room);
        if self.stress.hold(room) {
            self.tell_room(room, Command::Load(LoadCommand::Clear));
        }
        reply
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::new_id;

    #[test]
    fn a_number_made_by_chance_says_so() {
        let id = new_id().unwrap();
        let lengths: Vec<_> = id.split('-').map(str::len).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12]);
        assert_eq!(id.chars().nth(14), Some('4'));
        assert!(matches!(id.chars().nth(19), Some('8' | '9' | 'a' | 'b')));
    }
}
