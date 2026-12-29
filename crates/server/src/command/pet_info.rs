use polaris_game::room::pet::Condition;
use polaris_protocol::{Packet, WriteError};

use super::packet::Window;
use crate::knowledge::Texts;

/// The words somebody is told in how a pet is.
#[derive(Debug, Clone)]
pub struct PetInfo {
    title: String,
    id: String,
    name: String,
    age: String,
    days: String,
    level: String,
    stats: String,
    scratches: String,
    energy: String,
    happiness: String,
    thirst: String,
    hunger: String,
    doing: String,
    nothing: String,
    can_walk: String,
    yes: String,
    no: String,
    window: Window,
}

impl PetInfo {
    /// The words of a hotel.
    #[must_use]
    pub fn new(texts: &Texts, window: Window) -> Self {
        Self {
            title: texts.say("commands.generic.cmd_pet_info.title", "<b>Pet Info</b>"),
            id: texts.say("generic.pet.id", "ID"),
            name: texts.say("generic.pet.name", "Name"),
            age: texts.say("generic.pet.age", "Age"),
            days: texts.say("generic.pet.days.alive", "days alive."),
            level: texts.say("generic.pet.level", "Level"),
            stats: texts.say("commands.generic.cmd_pet_info.stats", "<b>Pet Stats:</b>"),
            scratches: texts.say("generic.pet.scratches", "Scratches"),
            energy: texts.say("generic.pet.energy", "Energy"),
            happiness: texts.say("generic.pet.happiness", "Happiness"),
            thirst: texts.say("generic.pet.level.thirst", "Thirst Level"),
            hunger: texts.say("generic.pet.level.hunger", "Hunger Level"),
            doing: texts.say("generic.pet.current_action", "Current action"),
            nothing: texts.say("generic.nothing", "Nothing"),
            can_walk: texts.say("generic.can.walk", "Can walk"),
            yes: texts.say("generic.yes", "Yes"),
            no: texts.say("generic.no", "No"),
            window,
        }
    }

    /// How a pet is.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when the hotel's texts come to more than can be sent.
    pub fn about(&self, condition: &Condition, now: i64) -> Result<Packet, WriteError> {
        let pet = &condition.pet;
        let needs = pet.needs;
        let head = format!(
            "{}: {}\r\n{}: {}\r{}: {}\r{}: {} {}\r{}: {}\r\r{}\r\n",
            self.title,
            pet.name,
            self.id,
            pet.id,
            self.name,
            pet.name,
            self.age,
            pet.days(now),
            self.days,
            self.level,
            pet.level(),
            self.stats,
        );
        let stats = format!(
            "{}: {}\r{}: {}/{}\r{}: {}\r{}: {}\r{}: {}\r{}: {}\r{}: {}",
            self.scratches,
            pet.respect,
            self.energy,
            needs.energy,
            pet.vigour(),
            self.happiness,
            needs.happiness,
            self.thirst,
            needs.thirst,
            self.hunger,
            needs.hunger,
            self.doing,
            condition.doing.unwrap_or(&self.nothing),
            self.can_walk,
            if condition.may_roam {
                &self.yes
            } else {
                &self.no
            },
        );
        self.window.show(&(head + &stats))
    }
}
