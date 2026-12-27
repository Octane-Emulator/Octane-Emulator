//! The hotel's side of its wired boxes: what they are set to as the database has it, and who may look
//! into them and set them.
//!
//! What a box does is the room's: see `room::wired` in `polaris-game`.

pub mod form;
pub mod stored;

pub(crate) mod table;

mod access;

pub use access::{Access, Masks};

use std::collections::HashMap;

use polaris_game::furniture::Nature;
use polaris_game::furniture::wired::{Form, FormLimits, Message, Setup};
use polaris_game::{Arrangement, Held, ItemId, Keeper, LinkRules, Rights, Sway, WiredPass};

use crate::account::Account;
use crate::chat::{Editor, shorten};
use crate::furniture::StoredItem;
use crate::room::{RoomRecord, Standing};

/// Whoever holds this may have boxes say anything.
const ANY_WORD: &str = "acc_superwired";

/// Whoever holds this is shown out by nobody, boxes included.
const UNKICKABLE: &str = "acc_unkickable";

/// The first number of the bubbles that are for whoever draws them to give out.
const FREE_BUBBLES: i32 = 200;

/// Something in a room that has a variable for good, the box that makes it, and what it is.
pub type Remembered = (Keeper, ItemId, Held);

/// What holds for boxes.
#[derive(Debug, Clone)]
pub struct WiredCare {
    /// How far people may go in setting them.
    pub limits: FormLimits,
    /// How long what somebody is told may be who is shown out.
    pub farewell_length: usize,
    /// How long a message may be.
    pub message_length: usize,
    /// How many lines it may have.
    pub message_lines: usize,
    /// How much may go through the Links of a room.
    pub links: LinkRules,
    /// How many networks of Links somebody may have.
    pub networks: usize,
    /// Whether whoever runs the group of a room may set its boxes, where the owner has not said who
    /// may.
    pub group_admins: bool,
}

impl WiredCare {
    /// What somebody has to do with the boxes in a room.
    #[must_use]
    pub fn pass(&self, room: &RoomRecord, standing: Standing, account: &Account) -> WiredPass {
        let masks = room.wired.unwrap_or(Masks::unsaid(self.group_admins));
        let is_owner = standing.rights(room, &account.rank) == Rights::Owner;
        let access = masks.access(standing, is_owner);
        WiredPass {
            may_look: access.inspect,
            may_set: match (access.modify, is_owner) {
                (false, _) => Sway::Nothing,
                (true, false) => Sway::Most,
                (true, true) => Sway::Everything,
            },
            is_unkickable: account.rank.holds(UNKICKABLE),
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
            if author.rank.holds(ANY_WORD) {
                text.to_owned()
            } else {
                editor.censor(text)
            }
        };
        form.message = self.clamp(&censor(&form.text));
        form.farewell = censor(shorten(&form.text, self.farewell_length));
        form.captions = censor(&form.text);
        form.keyword = shorten(&form.text, keyword_length).to_owned();

        let bubble = form.numbers.get(1).copied();
        form.bubble = bubble
            .filter(|&bubble| bubble >= FREE_BUBBLES || editor.bubbles.may_use(bubble, author, now))
            .unwrap_or(Message::USUAL_BUBBLE);
    }

    /// As much of a message as there may be of it.
    fn clamp(&self, text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<&str> = text.split('\n').take(self.message_lines).collect();
        let text = lines.join("\n");
        shorten(&text, self.message_length).to_owned()
    }
}

/// What there is in the database about the boxes among some furniture.
pub(crate) fn texts(stored: &[StoredItem]) -> HashMap<ItemId, String> {
    let set = stored.iter().filter(|item| !item.setup.is_empty());
    set.map(|item| (ItemId::new(item.id), item.setup.clone()))
        .collect()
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
