//! What pets say, and how a room hears it.

use super::PetId;
use crate::room::chat::{Emotion, Line, Voice};
use crate::room::profile::NameStyle;
use crate::room::visitor::Client;
use crate::room::{Room, packet};

/// The bubble pets talk in.
const BUBBLE: i32 = 0;

/// Writes out what there is to say as one table: the name a hotel lists it under, and what an animal
/// says that has no words of its own.
macro_rules! vocals {
    ($($(#[$doc:meta])+ $name:ident = $key:literal, $common:literal;)+) => {
        /// Something a pet has to say.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Vocal {
            $($(#[$doc])+ $name,)+
        }

        impl Vocal {
            /// Everything there is to say.
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// The name a hotel lists it under.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)+
                }
            }

            /// What an animal says that has no words of its own.
            pub(super) const fn common(self) -> &'static str {
                match self {
                    $(Self::$name => $common,)+
                }
            }
        }
    };
}

vocals! {
    /// That it is happy.
    Happy = "GENERIC_HAPPY", "*wags tail happily*";
    /// That it is sad.
    Sad = "GENERIC_SAD", "*whimpers*";
    /// Nothing much.
    Neutral = "GENERIC_NEUTRAL", "*looks around*";
    /// That it is hungry.
    Hungry = "HUNGRY", "*stomach growls*";
    /// That it is thirsty.
    Thirsty = "THIRSTY", "*pants*";
    /// That it is tired.
    Tired = "TIRED", "*yawns*";
    /// That it is asleep.
    Sleeping = "SLEEPING", "*snores softly*";
    /// That it is having fun.
    Playful = "PLAYFUL", "*bounces excitedly*";
    /// That it will not.
    Disobeying = "DISOBEY", "*ignores command*";
    /// That it is eating.
    Eating = "EATING", "*munches happily*";
    /// That it is drinking.
    Drinking = "DRINKING", "*laps up water*";
    /// That it has come to its next level.
    Growing = "LEVEL_UP", "*jumps with joy*";
    /// That its owner is here.
    Greeting = "GREET_OWNER", "*perks up excitedly*";
    /// That it will say nothing from now on.
    Muted = "MUTED", "*stays quiet*";
    /// That it has not learnt that yet.
    Puzzled = "UNKNOWN_COMMAND", "*tilts head confused*";
}

impl<C: Client> Room<C> {
    /// Has a pet say something, to everybody who listens to pets.
    pub(super) fn voice(&self, id: PetId, text: String) {
        let Some(pet) = self.companion(id) else {
            return;
        };
        if self.settings.pets.are_silent || text.is_empty() {
            return;
        }
        let line = Line {
            voice: Voice::Talk,
            text,
            emotion: Emotion::None,
            bubble: BUBBLE,
            colour: String::new(),
            stirs: None,
        };
        let packet = packet::line(&line, pet.unit.id(), &NameStyle::default());
        if let Some(packet) = self.sound(packet) {
            for visitor in self.visitors.iter().filter(|v| !v.ears.ignores_pets) {
                visitor.client.send(&packet);
            }
            self.show_outside(&packet);
        }
    }
}
