//! Taking photos, and what people do with them.

use octane_game::furniture::Nature;
use octane_game::{Goal, Step};
use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Message, Moment};
use crate::camera::darkroom::{Negative, NotDeveloped};
use crate::camera::packet::{self, Published};
use crate::camera::picture::{
    MOST_THUMBNAIL, PHOTO, Picture, PictureError, keep_photo, keep_thumbnail,
};
use crate::camera::{Exposure, Payload, Photo, Purchase, Purpose};
use crate::purse::{Booked, Booking, Currency};
use crate::session::CameraRequest;
use crate::shop::{Receipt, notice};
use crate::store::StoreError;

/// Whoever holds this may use the camera.
const TAKES: &str = "acc_camera";

const TOO_MANY: &str = "too-many-submits";
const FAILED: &str = "error";

/// A photo somebody takes.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    /// What for.
    pub purpose: Purpose,
    /// Who.
    pub user: i32,
    /// In which room.
    pub room: i32,
    /// When, in seconds since 1970.
    pub taken: i64,
    /// Whether the hotel makes it.
    pub is_drawn: bool,
}

/// Why nothing has become of a photo.
#[derive(Debug, thiserror::Error)]
pub enum NotKept {
    /// What was sent is no picture, or cannot be put where it belongs.
    #[error(transparent)]
    Picture(#[from] PictureError),
    /// It cannot be made.
    #[error(transparent)]
    Drawing(#[from] NotDeveloped),
    /// Whoever puts it there has failed.
    #[error(transparent)]
    Clerk(#[from] StoreError),
}

/// Something has become of a photo.
#[derive(Debug)]
pub enum News {
    /// It is where web pages find it, or is not. The name of its file is empty for the picture of a room.
    Kept(Shot, Result<String, NotKept>),
    /// Somebody has theirs, or cannot pay for it.
    Bought(Result<Option<Receipt>, StoreError>),
    /// Everybody can see it, or whoever took it cannot pay for that.
    Published {
        /// When they published one before, in seconds since 1970.
        before: i64,
        /// Which one it is.
        photo: Exposure,
        /// What was paid.
        paid: Result<Option<Vec<Booked>>, StoreError>,
    },
    /// It is in the competition, or they have entered as many as they may.
    Entered(Result<bool, StoreError>),
}

impl Shot {
    /// What the file of it is called, but for its ending.
    fn name(self) -> String {
        format!("{}_{}", self.user, self.taken)
    }

    /// Puts a picture that a client has made where web pages find it.
    fn keep(self, sent: &[u8], folder: &str) -> Result<String, PictureError> {
        match self.purpose {
            Purpose::Photo => {
                let photo = Picture::read(sent, |width, height| (width, height) == (PHOTO, PHOTO))?;
                keep_photo((&photo, &photo.halved()), folder, &self.name())
            }
            Purpose::Thumbnail => {
                let fits = |side: u32| (1..=MOST_THUMBNAIL).contains(&side);
                let picture = Picture::read(sent, |width, height| fits(width) && fits(height))?;
                keep_thumbnail(&picture, folder, self.room)?;
                Ok(String::new())
            }
        }
    }
}

impl Hotel {
    /// A client asks something about the camera.
    pub(super) fn use_camera(&mut self, id: ConnectionId, request: CameraRequest, now: Moment) {
        match request {
            CameraRequest::Prices => self.tell(id, packet::prices(&self.house.camera)),
            CameraRequest::Take(purpose, sent) => self.take(id, purpose, sent, now.seconds()),
            CameraRequest::Buy => {
                if self.buy_photo(id).is_none() {
                    self.tell(id, packet::bought(false));
                }
            }
            CameraRequest::Publish => {
                if self.publish_photo(id, now.seconds()).is_none() {
                    self.tell(id, packet::published(Published::Failed));
                }
            }
            CameraRequest::Enter => self.enter_photo(id, now.seconds()),
        }
    }

    /// Something has become of a photo.
    pub(super) fn camera_moved(&mut self, id: ConnectionId, news: News, now: Moment) {
        match news {
            News::Kept(shot, file) => {
                if shot.is_drawn {
                    self.takes.entry(shot.user).or_default().is_drawing = false;
                }
                match file {
                    Ok(file) => self.photo_kept(id, shot, &file),
                    Err(error) => self.photo_failed(id, shot.purpose, &error.to_string()),
                }
            }
            News::Bought(receipt) => self.photo_bought(id, receipt, now),
            News::Published {
                before,
                photo,
                paid,
            } => self.photo_published(id, before, &photo, paid, now),
            News::Entered(is_in) => {
                let refusal = match is_in {
                    Ok(true) => None,
                    Ok(false) => Some(TOO_MANY),
                    Err(error) => {
                        tracing::error!(%error, "a photo is not in the competition");
                        Some(FAILED)
                    }
                };
                self.tell(id, packet::entered(refusal));
            }
        }
    }

    /// Tells somebody why there is no photo, and their client that none comes.
    fn no_photo(&self, id: ConnectionId, purpose: Purpose, why: &str) {
        self.put_before(id, why);
        self.tell(
            id,
            match purpose {
                Purpose::Photo => packet::photo(""),
                Purpose::Thumbnail => packet::thumbnail(false),
            },
        );
    }

    /// What somebody is told when a photo does not come out.
    fn camera_error(&self) -> String {
        let text = "Failed to create your picture. *sadpanda*";
        self.texts.say("camera.error.creation", text)
    }

    /// Something went wrong with a photo.
    fn photo_failed(&self, id: ConnectionId, purpose: Purpose, why: &str) {
        let user = self.user_on(id);
        tracing::warn!(user, ?purpose, why, "a photo does not come out");
        self.no_photo(id, purpose, &self.camera_error());
    }

    /// Somebody takes a photo, or the picture of their room for the navigator.
    fn take(&mut self, id: ConnectionId, purpose: Purpose, sent: Option<Vec<u8>>, now: i64) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let user = guest.account.id;
        if !guest.account.rank.holds(TAKES) {
            let text = "You don't have permission to use the camera!";
            let text = self.texts.say("camera.permission", text);
            return self.no_photo(id, purpose, &text);
        }
        let stay = guest.stay().map(|stay| (stay.room, stay.standing.is_owner));
        if purpose == Purpose::Thumbnail && stay.is_none_or(|(_, is_owner)| !is_owner) {
            return self.tell(id, packet::thumbnail(false));
        }
        let takes = self.takes.get(&user).copied().unwrap_or_default();
        if let Some(wait) = takes.wait(purpose, now, self.house.camera.pause) {
            let text = "Please wait %seconds% seconds before making another picture.";
            let text = self.texts.say("camera.wait", text);
            return self.no_photo(id, purpose, &text.replace("%seconds%", &wait.to_string()));
        }
        if purpose == Purpose::Photo && takes.has_enough(now) {
            let text = "You have reached the daily photo limit. Try again tomorrow.";
            let text = self.texts.say("camera.daily.limit", text);
            return self.no_photo(id, purpose, &text);
        }
        let Some((room, _)) = stay else {
            return self.photo_failed(id, purpose, "they are in no room");
        };
        let is_off = |room| self.open.get(&room).is_some_and(|open| open.forbids_photos);
        if purpose == Purpose::Photo && is_off(room) {
            let text = "The camera is turned off in this room.";
            let text = self.texts.say("camera.disabled.room", text);
            return self.no_photo(id, purpose, &text);
        }
        self.takes.entry(user).or_default().note(purpose, now);
        let Some(sent) = sent else {
            return self.photo_failed(id, purpose, "it has no size it can have");
        };
        let mode = self.house.camera.mode;
        let mut shot = Shot {
            purpose,
            user,
            room,
            taken: now,
            is_drawn: false,
        };
        let nothing = match mode.leaves_drawing(Payload::of(&sent), self.darkroom.is_open()) {
            Ok(false) => return self.keep_picture(id, shot, sent),
            Ok(true) => {
                shot.is_drawn = true;
                match self.make_picture(id, shot, sent) {
                    Ok(()) => return,
                    Err(nothing) => nothing,
                }
            }
            Err(refused) => Some(refused.to_string()),
        };
        if purpose == Purpose::Photo {
            self.takes.entry(user).or_default().forgive();
        }
        if let Some(why) = nothing {
            return self.photo_failed(id, purpose, &why);
        }
        let text = "The camera is busy right now. Please try again in a moment.";
        let text = self.texts.say("camera.render.busy", text);
        self.no_photo(id, purpose, &text);
    }

    /// Has the hotel draw what a client says there is to see. Nothing comes of it for the reason that is given, or because
    /// there is too much to do.
    fn make_picture(
        &mut self,
        id: ConnectionId,
        shot: Shot,
        sent: Vec<u8>,
    ) -> Result<(), Option<String>> {
        let care = &self.house.camera;
        if sent.len() > care.darkroom.longest {
            return Err(Some(NotDeveloped::TooLong(sent.len()).to_string()));
        }
        let takes = self.takes.entry(shot.user).or_default();
        if takes.is_drawing {
            return Err(None);
        }
        let open = self.open.get(&shot.room);
        let negative = Negative {
            purpose: shot.purpose,
            sent,
            room: shot.room,
            background: open.map(|open| open.background).unwrap_or_default(),
            wallpaper: open.map_or_else(String::new, |open| open.record.papers.wall.clone()),
            folder: care.folder(shot.purpose).to_owned(),
            name: shot.name(),
        };
        let inbox = self.inbox.clone();
        let is_in = self.darkroom.hand_in(negative, move |file| {
            let news = News::Kept(shot, file.map_err(NotKept::from));
            // Nobody is left to hear it when the hotel has closed.
            drop(inbox.send(Message::Camera(id, Box::new(news))));
        });
        if !is_in {
            return Err(None);
        }
        takes.is_drawing = true;
        if shot.purpose == Purpose::Photo {
            takes.count(shot.taken);
        }
        Ok(())
    }

    /// Puts what a client has drawn where web pages find it.
    fn keep_picture(&self, id: ConnectionId, shot: Shot, sent: Vec<u8>) {
        let folder = self.house.camera.folder(shot.purpose).to_owned();
        self.desk.ask(
            key(shot.user),
            move |_| Ok(shot.keep(&sent, &folder)),
            move |file| {
                let file = file.map_err(NotKept::from);
                let news = News::Kept(shot, file.and_then(|file| Ok(file?)));
                Message::Camera(id, Box::new(news))
            },
        );
    }

    /// A photo is where web pages find it.
    fn photo_kept(&mut self, id: ConnectionId, shot: Shot, file: &str) {
        let (room, taken) = (shot.room, shot.taken);
        if shot.purpose == Purpose::Thumbnail {
            return self.tell(id, packet::thumbnail(true));
        }
        if !shot.is_drawn {
            self.takes.entry(shot.user).or_default().count(taken);
        }
        let Some(session) = self.sessions.get_mut(&id) else {
            return;
        };
        let Some(guest) = session.guest() else {
            return;
        };
        let by = (guest.account.id, &*guest.account.name);
        let photo = Photo::new(&self.house.camera, by, room, taken, file);
        // They may have taken another one since.
        let last = guest.album.photo.as_ref();
        if last.is_none_or(|last| last.taken <= taken) {
            guest.album.photo = Some(photo);
            self.tell(id, packet::photo(file));
        }
    }

    /// The photo somebody has taken, if they can do something with it.
    fn photo_of(&self, id: ConnectionId) -> Option<Photo> {
        let photo = self.guest(id)?.album.photo.as_ref();
        photo.filter(|photo| photo.is_sound()).cloned()
    }

    /// Whether somebody is where they took a photo.
    fn is_where_taken(&self, id: ConnectionId, photo: &Photo) -> bool {
        self.whereabouts(id)
            .is_some_and(|(room, _)| room == photo.room)
    }

    /// Tells somebody that they cannot pay for something.
    fn cannot_pay(&self, id: ConnectionId, currency: Currency) {
        let name = if currency == Currency::CREDITS {
            "credits".to_owned()
        } else {
            let name = format!("seasonal.name.{}", currency.get());
            self.texts.say(&name, "currency")
        };
        self.put_before(id, &format!("You don't have enough {name}!"));
        self.tell(id, short_of(currency));
    }

    /// Somebody buys the photo they have taken. `None` when they do not.
    fn buy_photo(&mut self, id: ConnectionId) -> Option<()> {
        let care = &self.house.camera;
        let account = &self.guest(id)?.account;
        let user = account.id;
        if account.purse.amount(Currency::CREDITS) < care.credits {
            self.cannot_pay(id, Currency::CREDITS);
            return None;
        }
        if account.purse.amount(care.currency) < care.points {
            self.cannot_pay(id, care.currency);
            return None;
        }
        let photo = self.photo_of(id)?;
        self.whereabouts(id)?;
        if !self.is_where_taken(id, &photo) {
            let text = "You can only buy a photo in the room where you took it.";
            self.put_before(id, text);
            return None;
        }
        let article = self.catalogue.article(care.article);
        if article.is_none_or(|article| article.definition.kind.nature != Nature::Photo) {
            tracing::warn!(article = care.article, "camera.item_id is no photo");
            self.put_before(id, &self.camera_error());
            return None;
        }
        if self.guest(id)?.album.is_buying {
            return None;
        }
        let price = [
            (Currency::CREDITS, care.credits, "economy.api.credits"),
            (care.currency, care.points, "economy.api.currency"),
        ];
        let price = price.into_iter().filter(|&(_, amount, _)| amount > 0);
        let price: Vec<Booking> = price
            .map(|(currency, amount, reason)| {
                Booking::grant(user, currency, amount.saturating_neg(), reason)
            })
            .collect();
        if account.is_safety_locked && !price.is_empty() {
            self.photo_refused(id);
            return None;
        }
        let purchase = Purchase {
            user,
            article: care.article,
            data: photo.data,
            price,
        };
        self.guest_mut(id)?.album.is_buying = true;
        self.desk.ask(
            key(user),
            move |store| store.buy_photo(&purchase),
            move |receipt| Message::Camera(id, Box::new(News::Bought(receipt))),
        );
        Some(())
    }

    fn photo_refused(&self, id: ConnectionId) {
        let text = "The purchase was refused. Nothing was charged.";
        let text = self.texts.say("camera.purchase.refused", text);
        self.put_before(id, &text);
    }

    /// Somebody has their photo, or has not.
    fn photo_bought(
        &mut self,
        id: ConnectionId,
        receipt: Result<Option<Receipt>, StoreError>,
        now: Moment,
    ) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        guest.album.is_buying = false;
        let user = guest.account.id;
        let mut receipt = match receipt {
            Ok(Some(receipt)) => receipt,
            Ok(None) => {
                self.photo_refused(id);
                return self.tell(id, packet::bought(false));
            }
            Err(error) => {
                tracing::error!(user, %error, "nobody has the photo they wanted");
                self.put_before(id, &self.camera_error());
                return self.tell(id, packet::bought(false));
            }
        };
        let paid = std::mem::take(&mut receipt.paid);
        for (currency, _, line) in &paid {
            guest.account.purse.settle(*currency, line);
        }
        for (currency, amount, _) in paid {
            self.tell_price(id, currency, amount);
        }
        self.tell(id, packet::bought(true));
        self.hand_present(id, receipt, now);
        self.achieve(user, "CameraPhotoCount", Step::By(1));
    }

    /// Somebody wants everybody to see the photo they have taken. `None` when nobody does.
    fn publish_photo(&mut self, id: ConnectionId, now: i64) -> Option<()> {
        let care = &self.house.camera;
        let (points, currency, pause) = (
            care.publish_points,
            care.publish_currency,
            care.publish_pause,
        );
        let guest = self.guest(id)?;
        let user = guest.account.id;
        if guest.account.purse.amount(currency) < points {
            self.cannot_pay(id, currency);
            return None;
        }
        let photo = self.photo_of(id)?;
        if !self.is_where_taken(id, &photo) {
            return None;
        }
        let before = self.takes.get(&user).map_or(0, |takes| takes.published_at);
        let since = now.saturating_sub(before);
        if since < pause {
            let wait = Published::Wait(pause.saturating_sub(since), &photo.address);
            self.tell(id, packet::published(wait));
            return Some(());
        }
        if points > 0 && guest.account.is_safety_locked {
            self.tell(id, short_of(currency));
            return None;
        }
        let reason = "economy.api.currency";
        let price: Vec<Booking> = (points > 0)
            .then(|| Booking::grant(user, currency, points.saturating_neg(), reason))
            .into_iter()
            .collect();
        let photo = Exposure {
            user,
            room: photo.room,
            address: photo.address,
            now,
        };
        self.takes.entry(user).or_default().published_at = now;
        let shown = photo.clone();
        self.desk.ask(
            key(user),
            move |store| store.publish_photo(&shown, &price),
            move |paid| {
                let news = News::Published {
                    before,
                    photo,
                    paid,
                };
                Message::Camera(id, Box::new(news))
            },
        );
        Some(())
    }

    /// Everybody can see a photo, or cannot.
    fn photo_published(
        &mut self,
        id: ConnectionId,
        before: i64,
        photo: &Exposure,
        paid: Result<Option<Vec<Booked>>, StoreError>,
        now: Moment,
    ) {
        let care = &self.house.camera;
        let (points, currency) = (care.publish_points, care.publish_currency);
        if !matches!(paid, Ok(Some(_))) {
            // Whether they are still here or not: nothing came of it.
            self.takes.entry(photo.user).or_default().published_at = before;
        }
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        if let Ok(Some(lines)) = paid {
            for line in &lines {
                guest.account.purse.settle(currency, line);
            }
            if !lines.is_empty() {
                self.tell_price(id, currency, points.saturating_neg());
            }
            self.strive(photo.user, Goal::PublishPicture, now);
            self.tell(id, packet::published(Published::Done(&photo.address)));
            return;
        }
        match paid {
            Err(error) => {
                tracing::error!(user = photo.user, %error, "nobody can see a photo");
            }
            Ok(_) => self.tell(id, short_of(currency)),
        }
        self.tell(id, packet::published(Published::Failed));
    }

    /// Somebody wants to win something with the photo they have taken.
    fn enter_photo(&self, id: ConnectionId, now: i64) {
        let photo = self.photo_of(id);
        let photo = photo.filter(|photo| self.is_where_taken(id, photo));
        let (Some(photo), Some(user)) = (photo, self.user_on(id)) else {
            return self.tell(id, packet::entered(Some(FAILED)));
        };
        let most = self.house.camera.entries;
        let photo = Exposure {
            user,
            room: photo.room,
            address: photo.address,
            now,
        };
        self.desk.ask(
            key(user),
            move |store| store.enter_photo(&photo, most),
            move |is_in| Message::Camera(id, Box::new(News::Entered(is_in))),
        );
    }
}

/// Somebody has too little of this.
fn short_of(currency: Currency) -> Result<octane_protocol::Packet, octane_protocol::WriteError> {
    if currency == Currency::CREDITS {
        notice::too_poor(true, false, 0)
    } else {
        notice::too_poor(false, true, currency.get())
    }
}
