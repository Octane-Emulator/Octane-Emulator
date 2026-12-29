//! Boxes writing something down for whoever builds with them.

use super::event::Who;
use super::stack::Scene;
use crate::furniture::ItemId;
use crate::furniture::wired::Note;
use crate::room::Room;
use crate::room::visitor::Client;
use crate::walking::unit::Unit;

/// How many people are named after a line. Of the others it is only said how many they are.
const NAMED: usize = 10;

impl<C: Client> Room<C> {
    /// Writes a line into the log of the room, with everything that messages have written into them, and names whom it is
    /// about. It is only read by those who may look into boxes.
    pub(super) fn write_down_note(&mut self, scene: &Scene, id: ItemId, note: &Note) {
        let line = self.worded(note.text.clone(), scene);
        let people = self.people_for(note.users, scene);
        let line = if people.is_empty() {
            line
        } else {
            let named = people.iter().take(NAMED).map(|&who| self.label_of(who));
            let named: Vec<String> = named.collect();
            let others = match people.len().saturating_sub(NAMED) {
                0 => String::new(),
                others => format!(" +{others}"),
            };
            format!("{line} [{}{others}]", named.join(", "))
        };
        let about = self.about(id);
        self.wired.write_log(note.level, &Note::line(&line), about);
    }

    /// What somebody is called in a line: people by their name, and all others by their number in the room.
    fn label_of(&self, who: Who) -> String {
        if let Who::Visitor(visit) = who
            && let Some(visitor) = self.visitor(visit)
        {
            return visitor.profile.name.clone();
        }
        let unit = self.unit_of(who).map(Unit::id);
        format!("#{}", unit.unwrap_or_default())
    }
}
