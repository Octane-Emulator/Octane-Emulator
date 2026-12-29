//! What there is to know of people, bots and pets.

use super::setting::{HABBICON, WIRED_EFFECT};
use super::{packed, rounded};
use crate::room::Ongoing;
use crate::room::Room;
use crate::room::bot::Resident;
use crate::room::pet::{Companion, LIVES_FOR, Looks, MonsterPlant, TOP_LEVEL};
use crate::room::profile::{Gender, GroupRole};
use crate::room::rights::Rights;
use crate::room::visitor::{Client, Entrance, Visitor};
use crate::room::wired::event::Who;
use crate::walking::Status;
use crate::wall_clock::now;

/// The scores from which people are at the next level, beginning with the first.
const LEVELS: [i32; 20] = [
    0, 50, 150, 300, 500, 800, 1_200, 1_700, 2_300, 3_000, 4_000, 5_000, 6_500, 8_000, 10_000,
    12_500, 15_000, 20_000, 25_000, 30_000,
];

/// The number for having come in by the door.
const BY_THE_DOOR: i32 = 1;

/// The number for having come in by a teleporter, or anything else that takes people from room to room.
const BY_A_TELEPORTER: i32 = 2;
const BY_A_LINK: i32 = 3;

/// How happy a pet can be.
const HAPPIEST: i32 = 100;

/// The species that is a plant and not a pet.
const PLANT: i32 = 16;

/// Somebody in the room, as far as they are one of these.
struct Somebody<'a, C> {
    visitor: Option<&'a Visitor<C>>,
    resident: Option<&'a Resident>,
    companion: Option<&'a Companion>,
}

/// The team an effect is of and the game that has it, by the client's numbers.
fn team(effect: i32) -> Option<(i32, i32)> {
    match effect {
        223..=226 => Some((effect - 222, 0)),
        33..=36 => Some((effect - 32, 1)),
        40..=43 => Some((effect - 39, 2)),
        _ => None,
    }
}

const fn number_of(gender: Gender) -> i32 {
    match gender {
        Gender::Male => 0,
        Gender::Female => 1,
    }
}

fn level(score: i32) -> i32 {
    let reached = LEVELS.iter().take_while(|&&from| score >= from).count();
    i32::try_from(reached).unwrap_or(i32::MAX)
}

impl<C> Visitor<C> {
    /// The level they have got to by what they have achieved.
    pub(in crate::room::wired) fn level(&self) -> i32 {
        level(self.profile.achievement_score)
    }

    /// Whether they may say nothing in this room. Nobody with rights in it is ever kept from it.
    const fn is_mute(&self, now: i32) -> bool {
        matches!(self.rights, Rights::None) && self.muted_until > now as i64
    }

    const fn runs_group(&self) -> bool {
        matches!(self.profile.group_role, GroupRole::Admin | GroupRole::Owner)
    }
}

impl<C: Client> Room<C> {
    fn somebody(&self, who: Who) -> Somebody<'_, C> {
        let (mut visitor, mut resident, mut companion) = (None, None, None);
        match who {
            Who::Visitor(visit) => visitor = self.visitor(visit),
            Who::Bot(id) => resident = self.residents.iter().find(|r| r.bot.id == id),
            Who::Pet(id) => companion = self.companions.iter().find(|c| c.pet.id == id),
        }
        Somebody {
            visitor,
            resident,
            companion,
        }
    }

    /// Whether something is so of somebody, or they have it.
    pub(in crate::room::wired::variables) fn has_somebody_fact(
        &self,
        who: Who,
        name: &str,
    ) -> bool {
        let number = || self.fact_of_somebody(who, name);
        match name {
            "@index" | "@type" | "@level" | "@achievement_score" | "@position_x"
            | "@position_y" | "@position" | "@direction" | "@altitude" => true,
            "@gender" | WIRED_EFFECT => !matches!(who, Who::Pet(_)),
            "@is_hc"
            | "@has_rights"
            | "@is_group_admin"
            | "@is_owner"
            | "@is_muted"
            | "@is_trading"
            | "@is_frozen"
            | "@is_camera_controlled"
            | "@is_idle"
            | "@transaction.in_trade"
            | "@transaction.can_accept" => number() == Some(1),
            "@effect_id" | "@dance" | "@handitem_id" | HABBICON | "@favourite_group_id" => {
                number().is_some_and(|number| number > 0)
            }
            "@team_score" => team(self.bearing_of(who).effect()).is_some(),
            "@sign" => {
                let unit = self.unit_of(who);
                unit.is_some_and(|unit| unit.status(Status::Sign).is_some())
            }
            _ => number().is_some(),
        }
    }

    /// The number of something about somebody.
    pub(super) fn fact_of_somebody(&self, who: Who, name: &str) -> Option<i32> {
        let unit = self.unit_of(who)?;
        let bearing = self.bearing_of(who);
        let person = self.somebody(who);
        let visitor = person.visitor;
        let is_so = |of: &dyn Fn(&Visitor<C>) -> bool| Some(visitor.is_some_and(of).into());
        match name {
            "@index" => Some(unit.id()),
            "@type" => Some(match who {
                Who::Visitor(_) => 1,
                Who::Pet(_) => 2,
                Who::Bot(_) => 4,
            }),
            "@gender" => {
                let gender = visitor.map(|visitor| visitor.profile.gender);
                let gender = gender.or_else(|| person.resident.map(|r| r.bot.gender));
                Some(gender.map_or(-1, number_of))
            }
            "@level" => Some(visitor.map_or(0, Visitor::level)),
            "@achievement_score" => visitor.map(|visitor| visitor.profile.achievement_score),
            "@is_hc" => is_so(&|visitor| visitor.keys.is_in_club),
            "@has_rights" => is_so(&|visitor| visitor.rights > Rights::None),
            "@is_group_admin" => is_so(&Visitor::runs_group),
            "@is_owner" => is_so(&|visitor| visitor.rights == Rights::Owner),
            "@is_muted" => {
                let now = self.wired.seconds();
                let is_silent = person.companion.is_some_and(|pet| pet.is_silent);
                Some((is_silent || visitor.is_some_and(|v| v.is_mute(now))).into())
            }
            "@is_trading" => is_so(&|visitor| visitor.is_trading),
            "@is_camera_controlled" => is_so(&|visitor| visitor.view.is_guided()),
            "@is_frozen" => Some(visitor.is_some_and(|v| self.is_frozen(v.visit)).into()),
            "@is_idle" => is_so(&|visitor| visitor.idleness.is_asleep()),
            "@effect_id" => Some(bearing.effect()),
            WIRED_EFFECT => (!matches!(who, Who::Pet(_))).then(|| bearing.worn_by_box()),
            "@team_score" => {
                let team = visitor.and_then(|visitor| self.team_of(visitor.visit))?;
                Some(self.standing(visitor.map(|visitor| visitor.visit), team).0)
            }
            "@player_score" => self.score_of(visitor?.visit),
            "@team_color" => team(bearing.effect()).map(|(colour, _)| colour),
            "@team_type" => team(bearing.effect()).map(|(_, game)| game),
            "@sign" => Some(
                unit.status(Status::Sign)
                    .and_then(|sign| sign.trim().parse().ok())
                    .unwrap_or_default(),
            ),
            "@dance" => Some(bearing.dancing()),
            "@handitem_id" => Some(bearing.holding()),
            HABBICON => (!matches!(who, Who::Pet(_))).then(|| bearing.habbicon(self.wired.now())),
            "@position_x" => Some(unit.position().x.into()),
            "@position_y" => Some(unit.position().y.into()),
            "@position" => Some(packed(unit.position())),
            "@direction" => Some(unit.body().rotation().into()),
            "@altitude" => Some(rounded(unit.height())),
            "@favourite_group_id" => visitor.map(|visitor| {
                let group = visitor.profile.favourite_group.as_ref();
                group.map_or(0, |group| group.id)
            }),
            "@room_entry.method" => visitor.map(|v| match v.by {
                Entrance::Teleporter(_) => BY_A_TELEPORTER,
                Entrance::Link => BY_A_LINK,
                Entrance::Door => BY_THE_DOOR,
            }),
            "@room_entry.teleport_id" => match visitor?.by {
                Entrance::Teleporter(teleporter) => Some(teleporter.get()),
                Entrance::Door | Entrance::Link => None,
            },
            "@user_id" => visitor.map(|visitor| visitor.profile.id),
            "@bot_id" => person.resident.map(|resident| resident.bot.id.get()),
            "@pet_id" => person.companion.map(|companion| companion.pet.id.get()),
            "@pet_owner_id" => person.companion.map(|companion| companion.pet.owner.id),
            "~horse.controller_user_id" => {
                let horse = person.companion.filter(|pet| pet.horse().is_some())?;
                let rider = horse.rider.and_then(|visit| self.visitor(visit));
                Some(rider.map_or(0, |rider| rider.profile.id))
            }
            _ => match name.strip_prefix("@transaction.") {
                Some(name) => fact_of_deal(visitor?.pocket.deal(), name),
                None => person.companion.and_then(|pet| fact_of_pet(pet, name)),
            },
        }
    }
}

/// The number of something about what somebody is dealing by.
fn fact_of_deal(deal: Option<Ongoing>, name: &str) -> Option<i32> {
    const OPEN: i32 = 1;
    const AGREED: i32 = 2;
    match name {
        "in_trade" => Some(deal.is_some().into()),
        "can_accept" => Some(deal.is_some_and(|deal| deal.can_agree).into()),
        "start_time" => Some(deal?.since),
        "contract_id" => Some(deal?.contract),
        "state" => Some(if deal?.is_open { OPEN } else { AGREED }),
        "current_multiplier" => Some(deal?.times),
        _ => None,
    }
}

/// The number of something that is only so of pets.
fn fact_of_pet(companion: &Companion, name: &str) -> Option<i32> {
    let pet = &companion.pet;
    if let Looks::Horse(horse) = &pet.looks {
        match name {
            "~horse.has_saddle" => return Some(horse.saddle.is_some().into()),
            "~horse.is_riding" => return Some(companion.rider.is_some().into()),
            _ => {}
        }
    }
    if let Some(plant) = pet.plant() {
        let now = now();
        return fact_of_plant(plant, (now, pet.grows_for(now)), name);
    }
    if pet.species.number == PLANT {
        return None;
    }
    Some(match name {
        "~pet.level" => pet.level(),
        "~pet.experience" => pet.experience,
        "~pet.energy" => pet.needs.energy,
        "~pet.happiness" => pet.needs.happiness,
        "~pet.max_level" => TOP_LEVEL,
        "~pet.experience_required" => pet.goal(),
        "~pet.max_energy" => pet.vigour(),
        "~pet.max_happiness" => HAPPIEST,
        "~pet.scratches" => pet.respect,
        "~pet.owner_id" => pet.owner.id,
        "~pet.creation_time" => i32::try_from(pet.born).unwrap_or(i32::MAX),
        _ => return None,
    })
}

/// The number of something that is only so of monster plants, `now` being the time and `grows_for` how many seconds it is
/// until this one is grown.
fn fact_of_plant(plant: &MonsterPlant, (now, grows_for): (i64, i32), name: &str) -> Option<i32> {
    let is_dead = plant.is_dead(now);
    Some(match name {
        "~plant.rarity_level" => plant.rarity(),
        "~plant.shape" => plant.body.saturating_sub(1).max(0),
        "~plant.color" => plant.hue,
        // It says so of one that is not grown or is dead as well, as long as it has its one time left.
        "~plant.can_breed" => plant.may_breed.into(),
        "~plant.can_harvest" => (plant.is_grown() && !is_dead).into(),
        "~plant.can_revive" | "~plant.is_dead" => is_dead.into(),
        "~plant.is_growing" => (!plant.is_grown()).into(),
        "~plant.remaining_wellbeing_seconds" => plant.left(now),
        "~plant.remaining_growing_seconds" => grows_for,
        "~plant.max_wellbeing_seconds" => i32::try_from(LIVES_FOR).unwrap_or(i32::MAX),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::fact_of_plant;
    use crate::room::pet::{GROWN, LIVES_FOR, MonsterPlant};

    #[test]
    fn boxes_know_how_a_plant_is_doing() {
        let mut plant = MonsterPlant {
            body: 12,
            hue: 4,
            nose: [0; 2],
            eyes: [0; 2],
            mouth: [0; 2],
            dies_at: LIVES_FOR,
            may_breed: true,
            is_public: false,
            has_died: false,
            stage: 3,
        };
        let names = [
            "rarity_level",
            "shape",
            "color",
            "can_breed",
            "can_harvest",
            "can_revive",
            "is_dead",
            "is_growing",
            "remaining_wellbeing_seconds",
            "remaining_growing_seconds",
            "max_wellbeing_seconds",
        ];
        let all = |plant: &MonsterPlant, now, grows_for| {
            names.map(|name| fact_of_plant(plant, (now, grows_for), &format!("~plant.{name}")))
        };
        let lives = 259_200;
        assert_eq!(
            all(&plant, 100, 900),
            [10, 11, 4, 1, 0, 0, 0, 1, lives - 100, 900, lives].map(Some),
            "one that grows may still breed"
        );
        plant.stage = GROWN;
        assert_eq!(all(&plant, 100, 0)[4], Some(1));
        plant.body = 0;
        assert_eq!(
            all(&plant, LIVES_FOR, 0),
            [0, 0, 4, 1, 0, 1, 1, 0, 0, 0, lives].map(Some),
            "it is dead"
        );
        assert_eq!(fact_of_plant(&plant, (0, 0), "~pet.level"), None);
    }
}
