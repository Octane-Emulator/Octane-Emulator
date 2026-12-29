//! What a form goes by that is not on it.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;

use super::{Fault, FormLimits, Holdings};
use crate::furniture::wired::enrolling::OwnGuild;
use crate::furniture::wired::gift::Bounty;
use crate::furniture::wired::media::SoundPack;
use crate::furniture::wired::menu::Button;
use crate::furniture::wired::setup::{Extra, Setup, Trigger};
use crate::furniture::wired::shared::{Neighbour, Reference, SharedId};
use crate::furniture::wired::style::Tailor;
use crate::furniture::wired::table::Layout;
use crate::furniture::wired::variable::{Described, Holder, Maker, Naming, Subject, Variable};
use crate::furniture::{Articles, ItemId};

/// Looks up the variable that something of some sort has by a number, if there is one.
type Lookup<'a> = &'a dyn Fn(ItemId, Holder) -> Option<Described<'a>>;

/// The variables there are in a room, each of which is worked out when somebody asks for it.
#[derive(Clone, Copy, Default)]
struct Known<'a>(Option<Lookup<'a>>);

impl fmt::Debug for Known<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Known").field(&self.0.is_some()).finish()
    }
}

/// What holds for somebody who sets a box in a room.
#[derive(Debug, Clone, Default)]
pub struct Terms<'a> {
    /// How far people may go.
    pub(super) limits: FormLimits,
    /// Whether they may say who has rights in the room.
    may_give_rights: bool,
    /// What they may have boxes give people.
    pub(super) bounty: Bounty,
    /// What they may have people wear.
    pub(super) tailor: Tailor<'a>,
    /// The box, whose it is, and who sets it.
    pub(super) own: Option<ItemId>,
    pub(super) owner: i32,
    pub(super) asker: i32,
    /// The groups they have. They are only known for forms that go by that.
    pub(super) guilds: &'a [OwnGuild],
    /// The other boxes that make variables, and what those are.
    makers: Vec<&'a Maker>,
    /// What the variables of all other boxes are called, whoever makes them.
    names: Vec<&'a str>,
    /// Those that have a variable of another room be one of this.
    references: Vec<&'a Reference>,
    /// Those that have a variable go by one more name, and those that stand for whichever is called for. The box itself is
    /// among them if it is one.
    echoes: BTreeSet<ItemId>,
    pointers: BTreeSet<ItemId>,
    /// What the other rooms of the owner offer. It is only known for forms that go by that.
    pub(super) neighbours: &'a [Neighbour],
    /// The variables there are in the room.
    known: Known<'a>,
    /// The boxes that lie on the same square.
    stacked: Vec<&'a Setup>,
    /// The buttons that the other boxes of the room are.
    buttons: Vec<&'a Button>,
    /// What there is of the variable the box makes, if it makes one.
    pub(super) holdings: Holdings,
    /// The furniture there is in the hotel.
    pub(super) articles: Articles,
    /// The packs of sounds that the songs in the jukebox of the room are made of.
    pub(super) packs: BTreeSet<SoundPack>,
}

impl<'a> Terms<'a> {
    /// What holds where people may go this far, for somebody who may say who has rights in the room or may not.
    #[must_use]
    pub fn new(limits: FormLimits, may_give_rights: bool) -> Self {
        Self {
            limits,
            may_give_rights,
            bounty: Bounty::Nothing,
            tailor: Tailor {
                wardrobe: None,
                reserved: None,
                rank: 0,
            },
            own: None,
            owner: 0,
            asker: 0,
            guilds: &[],
            makers: Vec::new(),
            names: Vec::new(),
            references: Vec::new(),
            echoes: BTreeSet::new(),
            pointers: BTreeSet::new(),
            neighbours: &[],
            known: Known::default(),
            stacked: Vec::new(),
            buttons: Vec::new(),
            holdings: Holdings::NONE,
            articles: Articles::default(),
            packs: BTreeSet::new(),
        }
    }

    /// The same where there is this furniture in the hotel.
    #[must_use]
    pub fn furnished_from(self, articles: Articles) -> Self {
        Self { articles, ..self }
    }

    /// The same where the songs in the jukebox are made of these packs of sounds.
    #[must_use]
    pub fn hearing(self, packs: BTreeSet<SoundPack>) -> Self {
        Self { packs, ..self }
    }

    /// Whether a number goes with a variable that furniture can have, if it can be given to any.
    pub(super) fn can_be_had_by_furniture(&self, variable: ItemId) -> Option<bool> {
        let known = self.described(Holder::Furni, &Variable::Made(variable))?;
        (!known.is_fixed()).then(|| known.has_number())
    }

    /// The same for somebody who may have boxes give people this.
    #[must_use]
    pub fn giving(self, bounty: Bounty) -> Self {
        Self { bounty, ..self }
    }

    /// The same for somebody who may have people wear this.
    #[must_use]
    pub fn dressing(self, tailor: Tailor<'a>) -> Self {
        Self { tailor, ..self }
    }

    /// The same where the box is this user's.
    #[must_use]
    pub fn owned_by(self, owner: i32) -> Self {
        Self { owner, ..self }
    }

    /// The same where this user sets it.
    #[must_use]
    pub fn asked_by(self, asker: i32) -> Self {
        Self { asker, ..self }
    }

    /// The same where whoever has the box has these groups.
    #[must_use]
    pub fn with_guilds(self, guilds: &'a [OwnGuild]) -> Self {
        Self { guilds, ..self }
    }

    /// The same with what the boxes of the room are set to, `own` being the one that is to be set.
    #[must_use]
    pub fn beside(
        mut self,
        own: ItemId,
        boxes: impl IntoIterator<Item = (ItemId, &'a Setup)>,
    ) -> Self {
        self.own = Some(own);
        for (id, setup) in boxes {
            match setup {
                Setup::Echo(_) => {
                    self.echoes.insert(id);
                }
                Setup::Pointer(_) => {
                    self.pointers.insert(id);
                }
                _ => {}
            }
            if id == own {
                continue;
            }
            self.names
                .extend(setup.made().map(|made| made.name.as_str()));
            match setup {
                Setup::Maker(maker) => self.makers.push(maker),
                Setup::Reference(reference) => self.references.push(reference),
                Setup::Extra(Extra::Button(button)) => self.buttons.push(button),
                _ => {}
            }
        }
        self
    }

    /// Whether a box has a variable go by one more name.
    pub(super) fn is_echo(&self, id: ItemId) -> bool {
        self.echoes.contains(&id)
    }

    /// Whether it stands for whichever variable is called for, and for none out of a stack that goes off.
    pub(super) fn is_pointer(&self, id: ItemId) -> bool {
        self.pointers.contains(&id)
    }

    /// What has the variable of a box, if there is one.
    pub(super) fn holder_of(&self, id: ItemId) -> Option<Holder> {
        let holders = [Holder::User, Holder::Furni, Holder::Room, Holder::Context];
        let mut holders = holders.into_iter();
        holders.find(|&holder| self.described(holder, &Variable::Made(id)).is_some())
    }

    /// What a variable is called that is a number, if there is such a one.
    pub(super) fn called<'b>(&'b self, of: Holder, variable: &'b Variable) -> Option<Cow<'b, str>> {
        match variable {
            Variable::BuiltIn(name) => of.can_be_asked_for(name).then_some(name.into()),
            Variable::Made(_) => {
                let known = self.described(of, variable);
                known
                    .filter(Described::has_number)
                    .map(Described::into_name)
            }
        }
    }

    /// Whether something lies on the square of the box that says what numbers are called.
    pub(super) fn has_captions(&self) -> bool {
        let captions = self.stacked.iter().filter_map(|setup| match setup {
            Setup::Extra(Extra::Captions(captions)) => Some(captions),
            _ => None,
        });
        Naming::of(captions).is_there()
    }

    /// The same with what the other rooms of the owner offer.
    #[must_use]
    pub fn among(self, neighbours: &'a [Neighbour]) -> Self {
        Self { neighbours, ..self }
    }

    /// Whether whoever sets the box may write to variables of other rooms.
    pub(super) const fn may_write_elsewhere(&self) -> bool {
        self.may_give_rights
    }

    /// Whether a trigger on the same square waits for a bot to get to somebody.
    pub(super) fn has_met(&self) -> bool {
        let mut stacked = self.stacked.iter();
        stacked.any(|setup| matches!(setup, Setup::Trigger(Trigger::BotMeets(_))))
    }

    /// Whether a trigger on the same square waits for somebody to be clicked.
    pub(super) fn has_somebody_clicked(&self) -> bool {
        let mut stacked = self.stacked.iter();
        stacked.any(|setup| {
            matches!(setup, Setup::Trigger(Trigger::Happens(happening)) if happening.has_somebody_clicked())
        })
    }

    /// The buttons that the other boxes of the room are.
    pub(super) fn buttons(&self) -> impl Iterator<Item = &Button> {
        self.buttons.iter().copied()
    }

    /// Whether another box has this variable be one of the room.
    pub(super) fn refers_to(&self, id: SharedId) -> bool {
        self.references.iter().any(|reference| reference.of == id)
    }

    /// The same where the variables there are, whichever box makes them, are looked up like this.
    #[must_use]
    pub fn knowing(self, lookup: &'a dyn Fn(ItemId, Holder) -> Option<Described<'a>>) -> Self {
        let known = Known(Some(lookup));
        Self { known, ..self }
    }

    /// The same with what the others on the square of the box are set to.
    #[must_use]
    pub fn stacked_with(self, stacked: impl IntoIterator<Item = &'a Setup>) -> Self {
        let stacked = stacked.into_iter().collect();
        Self { stacked, ..self }
    }

    /// The same with what there is of the variable the box makes.
    #[must_use]
    pub fn holding(self, holdings: Holdings) -> Self {
        Self { holdings, ..self }
    }

    /// Whether any table that is made on the same square has a column with this number.
    pub(super) fn has_column(&self, column: i32) -> bool {
        let mut made = self.stacked.iter().filter_map(|setup| setup.made());
        made.any(|made| made.table.as_ref().is_some_and(|table| table.has(column)))
    }

    /// Whether another box on the same square marks a row with a variable of the same name.
    pub(super) fn marks_already(&self, variable: ItemId) -> bool {
        let name = |variable: ItemId| {
            let known = self.described(Holder::Context, &Variable::Made(variable));
            known.map(|known| known.name().to_lowercase())
        };
        let own = name(variable);
        let mut marks = self.stacked.iter().filter_map(|setup| match setup {
            Setup::Extra(Extra::Bookmark(mark)) => mark.name.map(name),
            _ => None,
        });
        marks.any(|other| other == own)
    }

    /// How a variable that something of some sort has is laid out, if it is a table.
    pub(super) fn table(&self, of: Holder, variable: &Variable) -> Option<&'a Layout> {
        self.described(of, variable)?.table()
    }

    /// What the variables of the other boxes are called.
    pub(super) fn names(&self) -> &[&'a str] {
        &self.names
    }

    /// Whether something of some sort can have a variable, and a number with it if that matters.
    pub(super) fn knows(&self, of: Holder, variable: &Variable, has_number: bool) -> bool {
        match variable {
            Variable::BuiltIn(name) => of.can_be_asked_for(name),
            Variable::Made(_) => self
                .described(of, variable)
                .is_some_and(|known| known.has_number() || !has_number),
        }
    }

    /// Whether the numbers of a variable are called something, or those in some column if it is a table.
    pub(super) fn has_names(&self, of: Holder, variable: &Variable, column: Option<i32>) -> bool {
        if let Variable::BuiltIn(name) = variable {
            return of.has_names(name);
        }
        let known = self.described(of, variable);
        known.is_some_and(|known| match column {
            Some(column) => known.has_names_in(column),
            None => known.has_names(),
        })
    }

    /// Whether something of some sort can be asked for a variable at any time, and not only while a stack goes off, and if so
    /// whether it is a number.
    pub(super) fn is_number_at_any_time(&self, of: Holder, variable: &Variable) -> Option<bool> {
        match variable {
            Variable::BuiltIn(name) => of.can_be_asked_for(name).then_some(true),
            Variable::Made(_) => {
                let known = self.described(of, variable)?;
                let is_lasting = of != Holder::Context && !known.is_pointer();
                is_lasting.then(|| known.has_number() && known.table().is_none())
            }
        }
    }

    /// Whether people can have a variable that a box makes, and its number can be changed.
    pub(super) fn can_be_set_for_people(&self, variable: ItemId) -> bool {
        let known = self.described(Holder::User, &Variable::Made(variable));
        known.is_some_and(|known| known.has_number() && !known.is_fixed())
    }

    /// Whether a box makes this variable for something of some sort, with a number, and it is not just worked out of
    /// one that a box makes, or stands for one.
    pub(super) fn makes(&self, of: Holder, variable: ItemId) -> bool {
        let known = self.described(of, &Variable::Made(variable));
        known.is_some_and(|known| known.has_number() && known.is_its_own())
    }

    fn described(&self, of: Holder, variable: &Variable) -> Option<Described<'a>> {
        let Variable::Made(id) = variable else {
            return None;
        };
        self.known.0?(*id, of)
    }

    /// Whether the room remembers as many variables of some sort for good as it may.
    pub(super) fn is_full(&self, holder: Holder) -> bool {
        let most = match holder {
            Holder::User => self.limits.lasting.users,
            Holder::Furni => self.limits.lasting.furni,
            Holder::Room => self.limits.lasting.room,
            Holder::Context => return false,
        };
        let same = self
            .makers
            .iter()
            .filter(|maker| maker.of == holder && maker.lasts.is_kept());
        same.count() >= most
    }

    /// Makes sure that whoever says something about rights may do so.
    pub(super) fn check_rights(&self, what: &Subject) -> Result<(), Fault> {
        if what.is_rights() && !self.may_give_rights {
            Err(Fault::Rights)
        } else {
            Ok(())
        }
    }
}
