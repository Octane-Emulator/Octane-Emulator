//! The hotel's side of its wired boxes: what they are set to as the database has it, and who may look
//! into them and set them.
//!
//! What a box does is the room's: see `room::wired` in `octane-game`.

pub mod api;
pub mod blueprint;
pub mod form;
pub mod packet;
pub mod progress;
pub mod stored;

pub(crate) mod table;

mod access;

pub use access::{Access, Masks, place_of};
use progress::Policy;

use std::collections::HashMap;
use std::sync::Arc;

use octane_game::furniture::Nature;
use octane_game::furniture::wired::{
    Advert, Bounty, FilmSpeech, Form, FormLimits, Leaderboard, Message, Mute, Notice, Payout,
    Quality, Setup, Speech, StoredRows, Wardrobe, Zone,
};
use octane_game::{
    AlertLooks, Arrangement, GravityRules, Held, ItemId, Keeper, LinkRules, LookLimits,
    MonitorRules, Rests, Rights, Sway, WiredPass,
};

use crate::account::Account;
use crate::chat::{Editor, shorten};
use crate::date;
use crate::furniture::StoredItem;
use crate::navigator::EventCategory;
use crate::room::{RoomRecord, Standing};

/// Whoever holds this may have boxes say anything, and give people whatever there is.
pub(crate) const SUPERWIRED: &str = "acc_superwired";

/// Whoever holds this has every room, and every box in one.
const OWNS_ANY_ROOM: &str = "acc_anyroomowner";

/// Whoever holds this is shown out by nobody, boxes included.
const UNKICKABLE: &str = "acc_unkickable";

/// The first number of the bubbles that are for whoever draws them to give out.
const FREE_BUBBLES: i32 = 200;

/// Something in a room that has a variable for good, the box that makes it, and what it is.
pub type Remembered = (Keeper, ItemId, Held);

/// The same with a variable that is a table, and what is in it.
pub type RememberedTable = (Keeper, ItemId, StoredRows);

/// What holds for boxes.
#[derive(Debug, Clone)]
pub struct WiredCare {
    /// How far people may go in setting them.
    pub limits: FormLimits,
    /// How long what somebody is told may be who is shown out.
    pub farewell_length: usize,
    /// How long what a bot is made to say may be.
    pub line_length: usize,
    /// How long a message may be.
    pub message_length: usize,
    /// How many lines it may have.
    pub message_lines: usize,
    /// How much may go through the Links of a room.
    pub links: LinkRules,
    /// How many networks of Links somebody may have.
    pub networks: usize,
    /// How many boxes of a room may show what variables are beside whoever has them.
    pub gauges: usize,
    /// Of how much a room remembers that it looks otherwise than it is.
    pub looks: LookLimits,
    /// How furniture falls that wired has fall.
    pub gravity: GravityRules,
    /// For whom an effect rests.
    pub rests: Rests,
    /// Whether people deal by contracts only with chests of whoever has the box that has them do so.
    pub own_chests_only: bool,
    /// The effects that boxes can have people wear.
    pub wardrobe: Arc<Wardrobe>,
    /// What the windows look like in which boxes tell people something.
    pub alerts: AlertLooks,
    /// Whether anybody may have boxes give people something, and not only whoever holds a right to.
    pub anybody_gives: bool,
    /// Which achievements it may get people further with.
    pub achievements: Policy,
    /// On which reward tracks it may, or with which of their tasks.
    pub tracks: Policy,
    /// Whether whoever runs the group of a room may set its boxes, where the owner has not said who
    /// may.
    pub group_admins: bool,
    /// What rooms can be listed under in which something is on.
    pub events: Vec<EventCategory>,
    /// How much wired may do in a room, and from when on that is too much.
    pub monitor: MonitorRules,
    /// How many variables a person or a piece of furniture can have.
    pub held: usize,
}

impl WiredCare {
    /// Whom the owner of a room lets at its boxes, or the hotel does where they have not said.
    #[must_use]
    pub fn masks(&self, room: &RoomRecord) -> Masks {
        room.wired.unwrap_or(Masks::unsaid(self.group_admins))
    }

    /// What somebody may do with the boxes in a room who is this to it and has these rights, and whether they say who may.
    #[must_use]
    pub fn access(&self, room: &RoomRecord, standing: Standing, rights: Rights) -> (Access, bool) {
        let is_owner = rights == Rights::Owner;
        (self.masks(room).access(standing, is_owner), is_owner)
    }

    /// What somebody has to do with the boxes in a room.
    #[must_use]
    pub fn pass(&self, room: &RoomRecord, standing: Standing, account: &Account) -> WiredPass {
        let rights = standing.rights(room, &account.rank);
        let (access, is_owner) = self.access(room, standing, rights);
        WiredPass {
            may_look: access.inspect,
            may_set: match (access.modify, is_owner) {
                (false, _) => Sway::Nothing,
                (true, false) => Sway::Most,
                (true, true) => Sway::Everything,
            },
            is_unkickable: account.rank.holds(UNKICKABLE),
            bounty: if account.rank.holds(SUPERWIRED) {
                Bounty::Everything
            } else if self.anybody_gives {
                Bounty::Gifts
            } else {
                Bounty::Nothing
            },
            is_testing: account.builds_nothing(),
            tries_out: account.preferences.tries_rooms,
            owns_all: account.rank.holds(OWNS_ANY_ROOM),
        }
    }

    /// Makes what somebody has typed on a form fit to be said by a box.
    pub fn word(
        &self,
        form: &mut Form,
        author: &Account,
        editor: &Editor,
        keyword_length: usize,
        now: i64,
    ) {
        let censor = |text: &str| {
            if author.rank.holds(SUPERWIRED) {
                text.to_owned()
            } else {
                editor.censor(text)
            }
        };
        // Most of what follows is all of it, which can be long and need not be looked through each time.
        let whole = censor(&form.text);
        let censor = |text: &str| {
            if text == form.text {
                whole.clone()
            } else {
                censor(text)
            }
        };
        form.message = self.clamp(&censor(&form.text));
        form.farewell = censor(shorten(&form.text, self.farewell_length));
        form.captions = censor(&form.text);
        form.praise = censor(&Payout::text(&form.text));
        form.tag = Quality::tag(&censor(&form.text));
        form.notice = censor(&Notice::words_on_form(&form.text));
        let line = Speech::on_form(&form.text).1;
        form.line = censor(shorten(line, self.line_length));
        form.board = Leaderboard::worded(&form.text, censor);
        form.advert = self.advert(&form.text, form.numbers.first().copied(), editor);
        // Nor does anybody on the view of others. The room takes no more than this.
        let lines = shorten(&form.text, FilmSpeech::LONGEST)
            .split('\n')
            .map(|line| editor.censor(line));
        form.script = lines.collect::<Vec<String>>().join("\n");
        form.keyword = shorten(&form.text, keyword_length).to_owned();
        form.hush = censor(&Mute::typed(&form.text));
        // Everybody reads what is on a button, and so nobody writes there whatever they like.
        let label = form.text.split_once('\t').map(|(_, label)| label);
        form.label = editor.censor(label.unwrap_or_default());
        form.zone = zone(&form.text);

        let bubble = form.numbers.get(1).copied();
        let is_theirs = |bubble: &i32| editor.bubbles.may_use(*bubble, author, now);
        form.own_bubble = bubble.filter(is_theirs).unwrap_or(Message::USUAL_BUBBLE);
        form.bubble = bubble
            .filter(|bubble| *bubble >= FREE_BUBBLES || is_theirs(bubble))
            .unwrap_or(Message::USUAL_BUBBLE);
    }

    /// What a room may be advertised with, whoever has typed it. It is under a category that there is, or under none.
    fn advert(&self, text: &str, category: Option<i32>, editor: &Editor) -> Advert {
        let advert = Advert::typed(text, category.unwrap_or_default(), self.limits.adverts);
        let mut shown = self.events.iter().filter(|event| event.is_visible);
        let is_there = shown.any(|event| event.id == advert.category);
        Advert {
            title: editor.censor(&advert.title),
            text: editor.censor(&advert.text),
            category: if is_there { advert.category } else { 0 },
        }
    }

    /// As much of a message as there may be of it. It never begins with an empty line.
    fn clamp(&self, text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        // Empty lines before the first with anything on it count, but are left out.
        let lines = text.split('\n').take(self.message_lines);
        let lines: Vec<&str> = lines.skip_while(|line| line.is_empty()).collect();
        let text = lines.join("\n");
        shorten(text.trim_start_matches('\n'), self.message_length).to_owned()
    }
}

/// The clocks somebody has named for a box, if there are any by that name.
fn zone(name: &str) -> Option<Zone> {
    let name = name.trim_matches(|letter| letter <= ' ');
    let clocks = date::known_zone(name)?;
    let name = name.to_owned();
    Some(Zone { name, clocks })
}

/// What there is in the database about the boxes among some furniture.
pub(crate) fn texts(stored: &[StoredItem]) -> HashMap<ItemId, String> {
    let set = stored.iter().filter(|item| !item.setup.is_empty());
    set.map(|item| (ItemId::new(item.id), item.setup.clone()))
        .collect()
}

/// What something has of a variable, where the database does not say when it was got or changed. That counts as having
/// been just now, but for the room, which has always had its own.
#[must_use]
pub fn dated(keeper: Keeper, held: Held, now: i64) -> Held {
    let now = i32::try_from(now).unwrap_or(i32::MAX);
    let or = |time: i32, otherwise| if time > 0 { time } else { otherwise };
    let since = or(held.since, now);
    Held {
        since: if keeper == Keeper::Room { 0 } else { since },
        changed: or(held.changed, since),
        ..held
    }
}

/// What the boxes in a room are set to. It takes all of its furniture to know, for some of them say
/// something about other pieces.
pub(crate) fn setups(
    texts: &HashMap<ItemId, String>,
    arrangement: &Arrangement,
) -> HashMap<ItemId, Setup> {
    let boxes = arrangement.floor_items().filter_map(|item| {
        let Nature::Wired(Some(kind)) = item.item.definition.kind.nature else {
            return None;
        };
        let id = item.item.id;
        Some((id, stored::read(kind, texts.get(&id)?, arrangement)?))
    });
    boxes.collect()
}

#[cfg(test)]
mod tests {
    use octane_game::furniture::wired::{Picks, Setup, Trigger};
    use octane_game::{Arrangement, Held, Keeper};

    use super::{dated, stored};

    #[test]
    fn whether_each_step_counts_is_kept() {
        let back = |trigger: Trigger| {
            let setup = Setup::Trigger(trigger);
            let text = stored::write(&setup);
            let read = stored::read(setup.kind(), &text, &Arrangement::default());
            assert_eq!(read, Some(setup), "{text}");
            text.contains("eachStep")
        };
        assert!(back(Trigger::StepsOn(Picks::default())));
        assert!(
            !back(Trigger::WalksOn(Picks::default())),
            "as the emulator has it"
        );
    }

    #[test]
    fn what_has_no_time_was_got_just_now_but_by_the_room() {
        let held = |since, changed| Held {
            number: Some(1),
            since,
            changed,
        };
        let person = Keeper::Somebody(7);
        assert_eq!(dated(person, held(0, 0), 50), held(50, 50));
        assert_eq!(dated(person, held(20, -1), 50), held(20, 20));
        assert_eq!(dated(person, held(20, 30), 50), held(20, 30));
        assert_eq!(dated(Keeper::Room, held(20, 30), 50), held(0, 30));
        assert_eq!(dated(Keeper::Room, held(0, 0), 50), held(0, 50));
    }
}
