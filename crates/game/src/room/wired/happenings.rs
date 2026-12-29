//! What people do, and what is done with them, that some triggers wait for.

use super::environment::Environment;
use super::event::{Cause, Detail, Event, Who};
use crate::furniture::ItemId;
use crate::furniture::Nature;
use crate::furniture::wired::{ButtonChoice, Happening, Keyword};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};

impl<C: Client> Room<C> {
    /// Something has become of somebody, be it by themselves or because wired has had them do it.
    pub(in crate::room) fn befall(&mut self, cause: Cause, who: Who) {
        let event = Event::new(cause, Some(who));
        let is_by_wired = self.wired.is_at_work();
        self.happen(if is_by_wired { event.by_wired() } else { event });
    }

    /// The room is open, and nobody has done anything in it yet.
    pub(in crate::room) fn begin_wired(&mut self) {
        if self.wired.environment.is_none() {
            self.wired.environment = Some((self.wired.settings, Environment::default()));
            self.happen(Event::new(Cause::Opened, None));
        }
    }

    /// Somebody has pressed a key.
    pub(super) fn press_key(&mut self, visit: VisitId, key: i32) {
        if self.visitor(visit).is_some() {
            let event = Event::new(Cause::Pressed, Some(Who::Visitor(visit)));
            self.happen(event.detailed(Detail::Key(key)));
        }
    }

    /// Somebody has come to be in a group, or is not in it any more.
    pub(super) fn change_group(&mut self, visit: VisitId, group: i32, has_left: bool) {
        if self.visitor(visit).is_some() {
            let event = Event::new(Cause::ChangedGroup, Some(Who::Visitor(visit)));
            self.happen(event.detailed(Detail::Group(group, has_left)));
        }
    }

    /// Whether something is what a trigger waits for that is about what people do. It is of the right sort already.
    pub(super) fn has_happened(&mut self, id: ItemId, what: &Happening, event: &Event) -> bool {
        match what {
            Happening::DozesOff
            | Happening::WakesUp
            | Happening::BeginsDancing
            | Happening::StopsDancing
            | Happening::ClicksSomebody(_)
            | Happening::SkipsScene
            | Happening::RoomOpens => true,
            Happening::EndsWindow(picks) => self.is_clicked(id, picks, event),
            Happening::AnswersWindow(answers) => {
                let is_awaited = match &event.detail {
                    Some(Detail::Input(input)) => answers.inputs.iter().any(|own| **own == **input),
                    _ => false,
                };
                is_awaited && self.is_clicked(id, &answers.picks, event)
            }
            Happening::TakesItem(item) => {
                let held = event.who.map(|who| self.bearing_of(who).holding());
                *item == 0 || held == Some(*item)
            }
            Happening::DiceRests(number) => {
                let dice = event.item.and_then(|id| self.ground.arrangement.item(id));
                dice.is_some_and(|dice| *number == 0 || dice.state.parse() == Ok(*number))
            }
            Happening::PressesKey(key) => *key == 0 || event.detail == Some(Detail::Key(*key)),
            Happening::SaysOwnName(keyword) => self.says_own_name(keyword, event),
            Happening::ClicksTile(picks) => {
                let clicked = event.item.and_then(|id| self.ground.arrangement.item(id));
                clicked.is_some_and(|item| item.definition.kind.nature == Nature::ClickTile)
                    && self.is_clicked(id, picks, event)
            }
            Happening::ChangesGroup(change) => match event.detail {
                Some(Detail::Group(group, has_left)) => {
                    change.is(group, has_left, self.settings.group)
                }
                _ => false,
            },
            Happening::ChoosesButton(ButtonChoice {
                is_for_people: about_people,
                button,
            }) => match &event.detail {
                Some(Detail::Button {
                    is_for_people,
                    name,
                }) => !button.is_empty() && is_for_people == about_people && **name == **button,
                _ => false,
            },
        }
    }

    /// Whether somebody has said their own name, wherever it is in what they have said.
    fn says_own_name(&self, keyword: &Keyword, event: &Event) -> bool {
        let (Some(Who::Visitor(visit)), Some(said)) = (event.who, &event.said) else {
            return false;
        };
        let Some(speaker) = self.visitor(visit) else {
            return false;
        };
        let name = speaker.profile.name.to_lowercase();
        let name = name.trim();
        !name.is_empty()
            && said.to_lowercase().contains(name)
            && (!keyword.by_owner || speaker.profile.id == self.settings.owner.id)
    }
}
