//! Boxes that have a room heard and seen: sounds, videos and what it is advertised with.

use super::event::Who;
use super::provisions::Provision;
use super::stack::Scene;
use crate::furniture::wired::{Jingle, Media, SoundPack};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::packet;
use crate::room::visitor::Client;

/// The key of what clients say when nothing in the room has the sounds that a box is to play.
pub(super) const NO_PACK: &str = "trax_pack_not_in_room";

impl<C: Client> Room<C> {
    /// Does what a box does that has the room heard or seen.
    pub(super) fn broadcast_media(&mut self, scene: &Scene, media: &Media) {
        match media {
            Media::Jingle(jingle) => self.play_jingle(scene, jingle),
            Media::Broadcast(broadcast) => {
                let video = broadcast.shown().map(str::to_owned);
                let provision = Provision::Broadcast(video);
                self.ledger.enter(Entry::Provided(provision));
            }
            Media::Advert(advert) if advert.says_anything() => {
                let provision = Provision::Advertise(advert.clone());
                self.ledger.enter(Entry::Provided(provision));
            }
            Media::Advert(_) => {}
        }
    }

    fn play_jingle(&mut self, scene: &Scene, jingle: &Jingle) {
        let pack = if jingle.is_by_furniture {
            let arrangement = &self.ground.arrangement;
            let packs = self.furniture_for(&jingle.packs, scene).into_iter();
            let packs = packs.filter_map(|id| {
                let item = arrangement.item(id)?;
                SoundPack::of_furniture(&item.definition)
            });
            let packs: Vec<SoundPack> = packs.collect();
            self.chance.pick(&packs).copied()
        } else {
            let pack = SoundPack::of(jingle.pack).filter(|&pack| self.has_pack(pack));
            if pack.is_none() {
                self.fail(NO_PACK);
            }
            pack
        };
        let Some(pack) = pack else {
            return;
        };
        let place = if jingle.number.is_variable {
            let numbers = self.numbers_by(&jingle.number.what, scene);
            self.chance.pick(&numbers).copied()
        } else {
            Some(jingle.number.number)
        };
        let Some(sound) = place.and_then(|place| pack.sound(place)) else {
            return;
        };
        let heard = packet::sound(self.id.get(), sound);
        if !jingle.is_for_some {
            self.tell(heard);
            return;
        }
        let Some(heard) = self.sound(heard) else {
            return;
        };
        let mut told = Vec::new();
        for who in self.people_for(jingle.listeners, scene) {
            if let Who::Visitor(visit) = who
                && !told.contains(&visit)
                && let Some(visitor) = self.visitor(visit)
            {
                visitor.client.send(&heard);
                told.push(visit);
            }
        }
    }

    /// Whether anything in the room has these sounds: a piece of furniture, or a song in the jukebox.
    fn has_pack(&self, pack: SoundPack) -> bool {
        pack.is_in(&self.ground.arrangement) || self.music.has_sounds_of(pack)
    }
}
