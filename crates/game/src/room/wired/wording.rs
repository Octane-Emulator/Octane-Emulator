//! Writing things into messages, and catching what somebody says.
//!
//! The extras beside a message say what [stands](Insert) for some names in it: what people or furniture are
//! called, or what a variable is. A stack that has others go off gives them all of that along, as it is then.
//! Others [catch](Catching) parts of what somebody says and have them be variables of the stack.

use std::sync::Arc;

use super::event::Who;
use super::packet as wired_packet;
use super::stack::{self, Laid, Scene, Stack};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Deed, Directive, Draft, Extra, FurniSource, Insert, Keyword, Notice, SAID, Setup, Written,
    catch, place,
};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

/// How many texts of the whole room are looked at.
const MOST_NOTICES: usize = 64;

/// What every place in a message begins with.
const PLACE: &str = "$(";

/// How many names a stack gives along to others.
const MOST_ALONG: usize = 50;

/// What stands for some names in the messages of a stack because of what had it go off.
pub(super) type Glossary = Arc<[(String, String)]>;

/// What has been caught of a line: the number of each variable, and the extras that have caught them.
#[derive(Debug, Default)]
pub(super) struct Caught(Vec<(ItemId, ItemId, i32)>);

/// An extra that catches something.
#[derive(Debug)]
pub(super) struct Catching {
    /// The name of its place, in small letters.
    place: String,
    extra: ItemId,
    variable: Option<ItemId>,
    in_words: bool,
}

/// What some extras write into messages, from the floor up.
fn inserts(extras: &[Laid]) -> impl Iterator<Item = &Insert> {
    extras.iter().filter_map(|(_, setup)| match &**setup {
        Setup::Extra(Extra::Insert(insert)) => Some(insert),
        _ => None,
    })
}

impl<C: Client> Room<C> {
    /// Tells whoever has come in if there are messages that repeat what is said.
    pub(in crate::room) fn warn_of_repeats(&self, visit: VisitId) {
        let said = place(SAID);
        let repeats = |setup: &Setup| match stack::effect(setup).map(|effect| &effect.deed) {
            Some(Deed::Say { message, .. }) => message.text.contains(&said),
            Some(Deed::Message(letter)) => letter.text.contains(&said),
            Some(Deed::Film(film)) => film.shot.text().contains(&said),
            Some(Deed::Direct(directive)) => {
                matches!(&**directive, Directive::Alert(message) if message.text.contains(&said))
            }
            _ => false,
        };
        let mut boxes = self.wired.boxes.values();
        if boxes.any(|placed| repeats(&placed.setup)) {
            self.tell_one(visit, wired_packet::repeats_words());
        }
    }

    /// The extras beside a trigger as it lies now.
    fn extras_beside(&self, trigger: ItemId) -> Vec<Laid> {
        let arrangement = &self.ground.arrangement;
        let lies = arrangement.floor_item(trigger);
        lies.map_or_else(Vec::new, |lies| {
            Stack::at(lies.position, arrangement, &self.wired).extras
        })
    }

    /// A message with all that stands for something written into it. What the stack itself has goes before what
    /// was given to it.
    pub(super) fn worded(&mut self, text: String, scene: &Scene) -> String {
        if text.is_empty() {
            return text;
        }
        let mut draft = Draft::new(text);
        let said = place(SAID);
        if draft.has(&said) {
            draft.write(&said, scene.event.said.as_deref().unwrap_or_default());
        }
        if let Some(arrival) = &scene.event.arrival {
            for (name, words) in &arrival.written {
                let place = place(name);
                if draft.has(&place) {
                    draft.write(&place, words);
                }
                if draft.is_full() {
                    break;
                }
            }
        }
        let extras = self.extras_beside(scene.trigger);
        let glossary = &scene.event.glossary;
        // Those of the whole room are only looked for if there is any place left.
        let is_whole = !draft.has(PLACE);
        let has_notices = || !is_whole && self.notices().next().is_some();
        if extras.is_empty() && glossary.is_empty() && !has_notices() {
            return draft.into_text();
        }
        for insert in inserts(&extras) {
            let Some(place) = insert.place() else {
                continue;
            };
            if draft.has(&place) {
                if let Some(words) = self.words_of(insert, scene) {
                    draft.write(&place, &words);
                }
                draft.count();
            }
            if draft.is_full() {
                return draft.into_spaced_text();
            }
        }
        for (place, words) in glossary.iter() {
            if draft.is_full() {
                break;
            }
            if draft.has(place) {
                draft.write(place, words);
                draft.count();
            }
        }
        for notice in self.notices().filter(|_| !is_whole) {
            if draft.is_full() {
                break;
            }
            let place = place(&notice.name);
            if draft.has(&place) {
                let words = self.wired.commons.offers.words(&notice.words);
                draft.write(&place, words);
                draft.count();
            }
        }
        draft.into_spaced_text()
    }

    /// The texts that hold in all of the room, by the numbers of their boxes, as many as count.
    fn notices(&self) -> impl Iterator<Item = &Notice> {
        let setups = self.wired.boxes.values().map(|placed| &*placed.setup);
        let notices = setups.filter_map(|setup| match setup {
            Setup::Extra(Extra::Notice(notice)) if !notice.name.is_empty() => Some(notice),
            _ => None,
        });
        notices.take(MOST_NOTICES)
    }

    /// All that stands for something in the messages of a stack, for others that it has go off.
    pub(super) fn glossary(&mut self, scene: &Scene) -> Glossary {
        let mut all: Vec<(String, String)> = Vec::new();
        for insert in inserts(&self.extras_beside(scene.trigger)) {
            if all.len() >= MOST_ALONG {
                break;
            }
            let place = insert.place();
            let place = place.filter(|place| all.iter().all(|(other, _)| other != place));
            if let Some(place) = place
                && let Some(words) = self.words_of(insert, scene)
            {
                all.push((place, words));
            }
        }
        for (place, words) in scene.event.glossary.iter() {
            if all.len() >= MOST_ALONG {
                break;
            }
            if all.iter().all(|(other, _)| other != place) {
                all.push((place.clone(), words.clone()));
            }
        }
        all.into()
    }

    /// What an extra writes, or nothing if it leaves the message as it is.
    fn words_of(&mut self, insert: &Insert, scene: &Scene) -> Option<String> {
        let words = match &insert.what {
            Written::People(users) => {
                let people = self.people_for(*users, scene).into_iter();
                let names = people.filter_map(|who| self.name_of(who));
                names.filter(|name| !name.trim().is_empty()).collect()
            }
            Written::Furni(picks) => {
                let pieces = if picks.source == FurniSource::Selector {
                    self.found_anew(scene)
                } else {
                    self.furniture_for(picks, scene)
                };
                let pieces = pieces.into_iter();
                let names = pieces.filter_map(|id| {
                    let definition = &self.ground.arrangement.item(id)?.definition;
                    Some(definition.title().to_owned())
                });
                names.filter(|name| !name.trim().is_empty()).collect()
            }
            Written::Number { what, in_words } => self.numbers_in_words(what, *in_words, scene)?,
        };
        Some(insert.joined(words))
    }

    /// What somebody is called.
    pub(super) fn name_of(&self, who: Who) -> Option<String> {
        match who {
            Who::Visitor(visit) => self.visitor(visit).map(|v| v.profile.name.clone()),
            Who::Bot(bot) => {
                let resident = self.residents.iter().find(|r| r.bot.id == bot);
                resident.map(|resident| resident.bot.name.clone())
            }
            Who::Pet(pet) => {
                let companion = self.companions.iter().find(|c| c.pet.id == pet);
                companion.map(|companion| companion.pet.name.clone())
            }
        }
    }

    /// Whether an effect does nothing if nobody has set the trigger off. One that says something does not if
    /// that has something about them in it.
    pub(super) fn needs_somebody(&self, id: ItemId) -> bool {
        let setup = self.wired.setup(id);
        let Some(effect) = setup.and_then(|setup| stack::effect(setup)) else {
            return false;
        };
        effect.deed.needs_somebody()
            || (effect.deed.is_worded()
                && inserts(&self.extras_beside(id)).any(Insert::needs_somebody))
    }

    /// The extras beside a trigger that catch something, each with the name of its place. Of several for one
    /// place the last counts, where the first would have been.
    pub(super) fn catchers_beside(&self, trigger: ItemId) -> Vec<Catching> {
        let mut catchers: Vec<Catching> = Vec::new();
        for (extra, setup) in self.extras_beside(trigger) {
            let Setup::Extra(Extra::Catch(catcher)) = &*setup else {
                continue;
            };
            let Some(place) = catcher.place() else {
                continue;
            };
            let catching = Catching {
                place,
                extra,
                variable: catcher.variable,
                in_words: catcher.in_words,
            };
            match catchers
                .iter_mut()
                .find(|other| other.place == catching.place)
            {
                Some(other) => *other = catching,
                None => catchers.push(catching),
            }
        }
        catchers
    }

    /// What some extras catch of a line, if it is one that a trigger waits for with these words.
    pub(super) fn caught(
        &self,
        keyword: &Keyword,
        said: &str,
        catchers: &[Catching],
    ) -> Option<Caught> {
        let places: Vec<String> = catchers.iter().map(|own| own.place.clone()).collect();
        let caught = catch(&keyword.key, keyword.matching, said, &places)?;
        let caught = caught.into_iter().map(|(place, words)| {
            let own = catchers.iter().find(|own| own.place == place)?;
            let variable = own.variable?;
            let number = self.number_caught(variable, own.in_words, &words)?;
            Some((own.extra, variable, number))
        });
        caught.collect::<Option<_>>().map(Caught)
    }

    /// Gives a stack that goes off what was caught of the line that has it.
    pub(super) fn keep_caught(&mut self, scene: &Scene, caught: &Caught) {
        for &(_, variable, number) in &caught.0 {
            self.keep_for(scene, variable, number);
        }
        for &(extra, variable, _) in &caught.0 {
            self.flash(extra);
            self.show_as_given(variable);
        }
    }
}
