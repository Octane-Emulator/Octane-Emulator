//! Setting the wired boxes in a room.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::tz::TimeZone;
use polaris_game::furniture::wired::{Family, Form, WebKey};
use polaris_game::{Command, Face, ItemId, Understanding, WiredCommand, WiredRules};
use polaris_net::ConnectionId;

use super::ledger::MOVABLES;
use super::{Hotel, Message, Moment};
use crate::date;
use crate::room::RoomRecord;
use crate::session::WiredRequest;
use crate::store::StoreError;

/// A key for programs that nobody could guess.
fn new_key() -> Option<WebKey> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).ok()?;
    WebKey::read(&URL_SAFE_NO_PAD.encode(bytes))
}

impl Hotel {
    /// Somebody's client asks something about wired.
    pub(super) fn see_to_wired(&mut self, id: ConnectionId, request: WiredRequest, now: Moment) {
        match request {
            WiredRequest::Open(item) => {
                self.act(id, |visit| WiredCommand::OpenBox(visit, item).into());
            }
            WiredRequest::Set(item, family, form) => self.set_box(id, item, family, form, now),
            WiredRequest::Understand(what) => self.understand(id, what),
            WiredRequest::SumUpVariables => {
                self.act(id, |visit| WiredCommand::SumUpVariables(visit).into());
            }
            WiredRequest::CompareVariables(known) => {
                self.act(id, |visit| {
                    WiredCommand::CompareVariables(visit, known).into()
                });
            }
            WiredRequest::Link(link, wish) => {
                self.act(id, |visit| {
                    WiredCommand::WishForLink(visit, link, wish).into()
                });
            }
            WiredRequest::Contract(contract) => {
                self.act(id, |visit| {
                    WiredCommand::ShowContract(visit, contract).into()
                });
            }
            WiredRequest::SetContract(draft) => {
                self.act(id, |visit| WiredCommand::SetContract(visit, draft).into());
            }
            WiredRequest::PressKey(key) => {
                self.act(id, |visit| WiredCommand::PressKey(visit, key).into());
            }
            WiredRequest::Tap(unit, told) => {
                self.act(id, |visit| WiredCommand::Tap(visit, unit, told).into());
            }
            WiredRequest::Choose(of, button) => {
                self.act(id, |visit| WiredCommand::Choose(visit, of, button).into());
            }
            WiredRequest::ShowRules => self.show_wired_rules(id),
            WiredRequest::SetRules(masks, timezone) => {
                self.set_wired_rules(id, masks, timezone.as_deref());
            }
            WiredRequest::Watch(wish) => {
                self.act(id, |visit| WiredCommand::Watch(visit, wish).into());
            }
            WiredRequest::ApplySnapshot(item) => {
                self.act(id, |visit| WiredCommand::ApplySnapshot(visit, item).into());
            }
            WiredRequest::Reopen { rolls_back } => self.reopen_room(id, rolls_back),
            WiredRequest::ChangeKey { item, reads } => {
                let Some(key) = new_key() else {
                    tracing::error!("there is nothing random to make a key of");
                    return;
                };
                self.act(id, |visit| {
                    WiredCommand::ChangeKey(visit, item, reads, key).into()
                });
            }
            WiredRequest::Board(wish) => {
                self.act(id, |visit| WiredCommand::Board(visit, wish).into());
            }
            WiredRequest::Tool(wish) => {
                self.act(id, |visit| WiredCommand::Tool(visit, wish).into());
            }
            WiredRequest::KeepMenu(menu) => self.keep_menu(id, &menu, now),
        }
    }

    /// Somebody sends in a form for a box, or something that is none.
    fn set_box(
        &self,
        id: ConnectionId,
        item: ItemId,
        family: Family,
        form: Option<Box<Form>>,
        now: Moment,
    ) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let form = form.map(|mut form| {
            let longest = self.house.chat.max_length;
            let care = &self.house.wired;
            care.word(
                &mut form,
                &guest.account,
                &self.editor,
                longest,
                now.seconds(),
            );
            form.commander = self.commander(&guest.account, &form.text);
            form
        });
        self.act(id, |visit| {
            WiredCommand::SetBox(visit, item, family, form).into()
        });
    }

    /// Somebody's client says what it understands of what wired does, in every room they go to.
    fn understand(&mut self, id: ConnectionId, what: Understanding) {
        if let Some(guest) = self.guest_mut(id) {
            guest.understands = what;
            self.act(id, |visit| Command::Understand(visit, what));
        }
    }

    /// A room wants to know who some people are who are not in it.
    pub(super) fn faces_asked(&self, room: i32, users: Vec<i32>) {
        let asked = users.clone();
        self.desk.ask(
            MOVABLES,
            move |store| store.faces(&users),
            move |faces| Message::FacesFound { room, asked, faces },
        );
    }

    /// It has been looked up. Whoever is not in the database has no name, and so has everybody if nobody can say.
    pub(super) fn faces_found(
        &self,
        room: i32,
        asked: &[i32],
        faces: Result<Vec<Face>, StoreError>,
    ) {
        let mut faces = faces.unwrap_or_else(|error| {
            tracing::error!(room, %error, "who some people are is not known");
            Vec::new()
        });
        for &user in asked {
            if faces.iter().all(|face| face.user != user) {
                faces.push(Face {
                    user,
                    ..Face::default()
                });
            }
        }
        self.tell_room(room, WiredCommand::HearFaces(faces).into());
    }

    /// What holds for wired in a room. Boxes that ask what time it is go by the clocks its owner has chosen, or
    /// else by the hotel's.
    pub(super) fn wired_rules(&self, room: &RoomRecord) -> WiredRules {
        let otherwise = WiredRules::default();
        let say = |name, otherwise: &str| self.texts.say(name, otherwise);
        WiredRules {
            limits: self.house.wired.limits,
            unkickable: say(
                "hotel.wired.kickexception.unkickable",
                &otherwise.unkickable,
            ),
            owner_unkickable: say(
                "hotel.wired.kickexception.owner",
                &otherwise.owner_unkickable,
            ),
            zone: self.wired_zone(&room.timezone),
            links: self.house.wired.links,
            gauges: self.house.wired.gauges,
            looks: self.house.wired.looks,
            own_chests_only: self.house.wired.own_chests_only,
            wares: self.catalogue.wares(),
            articles: self.catalogue.articles(),
            hides_boxes: room.hides_wired,
            achievements: Arc::clone(&self.house.wired.achievements.allowed),
            syllabus: Arc::clone(&self.gains.syllabus),
            wardrobe: Arc::clone(&self.house.wired.wardrobe),
            alerts: self.house.wired.alerts,
            monitor: self.house.wired.monitor,
            held: self.house.wired.held,
        }
    }

    /// The clocks of a place, or those of the hotel if it is none.
    pub(super) fn wired_zone(&self, name: &str) -> TimeZone {
        let zone = date::known_zone(name.trim());
        zone.unwrap_or_else(|| date::zone(&self.house.timezone))
    }
}
