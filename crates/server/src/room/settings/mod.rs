//! What the owner of a room may set about it: what they send, whether it can be so, and what the room
//! is like after that.

pub mod packet;

pub(crate) mod table;

use super::{Access, Chat, Idling, Moderation, RoomRecord};
use crate::account::Account;
use crate::navigator::{Directory, trim};
use crate::room::estate::find_category;

/// How long the name of a room is at the most, once it is there. A new one has to do with less.
const NAME_LENGTH: usize = 60;
/// How long what is said of it is at the most.
const DESCRIPTION_LENGTH: usize = 255;
/// How long its password is at the most.
const PASSWORD_LENGTH: usize = 30;
/// How many people a room may be for. A new one may be for more.
const MAX_USERS: std::ops::RangeInclusive<i32> = 1..=200;
/// How many tags a room has at the most.
pub(crate) const MOST_TAGS: i32 = 2;
/// How long a tag is at the most.
const TAG_LENGTH: usize = 15;
/// How thick walls and floors are.
const THICKNESS: std::ops::RangeInclusive<i32> = -2..=1;
/// How far one may be heard.
const HEARING: std::ops::RangeInclusive<i32> = 1..=99;
/// What most choices are between.
const CHOICES: std::ops::RangeInclusive<i32> = 0..=2;
/// Who may mute, show out or ban, among the admins of the group of a room: they alone, or whoever has
/// rights as well.
const GROUP_CHOICES: std::ops::RangeInclusive<i32> = 4..=5;
/// How many seconds it takes to fall asleep.
const SLEEPS_AFTER: std::ops::RangeInclusive<i32> = 30..=3_600;
/// How many seconds it takes to be sent out.
const LEAVES_AFTER: std::ops::RangeInclusive<i32> = 60..=36_000;
/// How many seconds somebody sleeps at the least before they are sent out.
const LEAST_SLEEP: i32 = 30;

/// How somebody wants a room to be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    /// Which room.
    pub room: i32,
    /// What it is to be called.
    pub name: String,
    /// What they say of it.
    pub description: String,
    /// Whom it is to be open to, as the client numbers it.
    pub access: i32,
    /// A new password, or nothing to keep the one there is.
    pub password: String,
    /// How many people are to fit in.
    pub max_users: i32,
    /// What it is to be listed under.
    pub category: i32,
    /// What it is to be found by. `None` when there are more than a room can have: what comes after
    /// them has not been read then.
    pub tags: Option<Vec<String>>,
    /// All that every client sends besides.
    pub options: Options,
    /// Whether people may walk under what is high enough, from a client that knows of it.
    pub allows_underpass: Option<bool>,
    /// What only newer clients send.
    pub extras: Option<Extras>,
}

/// The switches and choices every client sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are that many switches in the room settings"
)]
pub struct Options {
    /// Who may trade.
    pub trade_mode: i32,
    /// Whether others may bring pets.
    pub allows_pets: bool,
    /// Whether the pets of others may eat what there is.
    pub feeds_pets: bool,
    /// Whether people walk through each other.
    pub allows_walkthrough: bool,
    /// Whether the walls are not drawn.
    pub hides_walls: bool,
    /// How thick the walls are.
    pub wall_thickness: i32,
    /// How thick the floor is.
    pub floor_thickness: i32,
    /// Who may do what to whom.
    pub moderation: Moderation,
    /// How chat works.
    pub chat: Chat,
}

/// What only newer clients send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extras {
    /// Whether no pet says anything.
    pub silences_pets: bool,
    /// Whether stepping onto the door leaves.
    pub leaves_by_door: bool,
    /// How long people may do nothing.
    pub idling: Idling,
}

/// What somebody is told is wrong with what they want.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Complaint {
    /// The room takes a password, and there is none.
    NoPassword,
    /// It has no name, or one that is too long.
    Name,
    /// The hotel does not want to read its name.
    UnwantedName,
    /// The hotel does not want to read what is said of it.
    UnwantedDescription,
    /// The hotel does not want to read one of its tags.
    UnwantedTag,
    /// One of its tags is not for everybody.
    ReservedTag,
    /// One of its tags is too long.
    LongTag,
    /// A time is too short or too long.
    Time,
}

/// Why a room cannot be set like that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Something their client would not have let them send. They are not told.
    Forged,
    /// They are told, with the tag or the name of the field it is about, if it is about one.
    Told(Complaint, String),
}

/// What a room is to be like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revised {
    /// The room.
    pub room: RoomRecord,
    /// Whether it is still listed under what it was, and its owner is to choose something else.
    pub has_to_choose: bool,
}

/// What the hotel has to say about how rooms are set.
#[derive(Debug, Clone, Copy)]
pub struct Bylaws<'a> {
    /// What rooms can be listed under.
    pub directory: &'a Directory,
    /// What is in no tag.
    pub reserved_tags: &'a [String],
    /// The time, in seconds since 1970.
    pub now: i64,
}

impl SettingsForm {
    /// What a room is like once it is set like this by its owner, or somebody who may do what they do.
    /// `censor` takes out what the hotel does not want to read.
    ///
    /// # Errors
    ///
    /// The first [`Fault`] there is.
    pub fn apply(
        &self,
        room: &RoomRecord,
        by: &Account,
        bylaws: Bylaws<'_>,
        censor: impl Fn(&str) -> String,
    ) -> Result<Revised, Fault> {
        self.check_texts(&censor)?;
        let access = Access::from_number(self.access).ok_or(Fault::Forged)?;
        if length(&self.password) > PASSWORD_LENGTH {
            return Err(Fault::Forged);
        }
        if access == Access::Password && self.password.is_empty() && room.password.is_empty() {
            return Err(told(Complaint::NoPassword));
        }
        if !MAX_USERS.contains(&self.max_users) {
            return Err(Fault::Forged);
        }
        let tags = self.check_tags(bylaws.reserved_tags, &censor)?;
        if !self.options.are_possible() {
            return Err(Fault::Forged);
        }
        let is_in_club = by.is_in_club(bylaws.now);
        if is_in_club && let Some(extras) = &self.extras {
            check_times(extras.idling)?;
        }

        let mut room = room.clone();
        room.name.clone_from(&self.name);
        room.description.clone_from(&self.description);
        room.access = access;
        if !self.password.is_empty() {
            room.password.clone_from(&self.password);
        }
        room.max_users = self.max_users;
        let is_theirs = find_category(bylaws.directory, self.category, by.rank.id).is_some();
        if is_theirs {
            room.category = self.category;
        }
        room.tags = tags;
        self.options.set(&mut room, is_in_club);
        if let Some(allows_underpass) = self.allows_underpass {
            room.allows_underpass = allows_underpass;
        }
        if let Some(extras) = &self.extras {
            extras.set(&mut room, is_in_club);
        }
        Ok(Revised {
            room,
            has_to_choose: !is_theirs,
        })
    }

    fn check_texts(&self, censor: impl Fn(&str) -> String) -> Result<(), Fault> {
        if trim(&self.name).is_empty() || length(&self.name) > NAME_LENGTH {
            return Err(told(Complaint::Name));
        }
        if censor(&self.name) != self.name {
            return Err(told(Complaint::UnwantedName));
        }
        if length(&self.description) > DESCRIPTION_LENGTH {
            return Err(Fault::Forged);
        }
        if censor(&self.description) != self.description {
            return Err(told(Complaint::UnwantedDescription));
        }
        Ok(())
    }

    /// The tags, each once and without what the client shows in front of them.
    fn check_tags(
        &self,
        reserved: &[String],
        censor: impl Fn(&str) -> String,
    ) -> Result<Vec<String>, Fault> {
        let mut tags: Vec<String> = Vec::new();
        for tag in self.tags.as_ref().ok_or(Fault::Forged)? {
            let tag = tag.strip_prefix('#').unwrap_or(tag);
            if length(tag) > TAG_LENGTH {
                return Err(Fault::Told(Complaint::LongTag, tag.to_owned()));
            }
            // They are kept in one text, with this between them.
            if tag.contains(|c: char| c == ';' || c.is_control()) {
                return Err(Fault::Told(Complaint::ReservedTag, tag.to_owned()));
            }
            if !tag.is_empty() && !tags.iter().any(|other| other == tag) {
                tags.push(tag.to_owned());
            }
        }

        let about = |complaint, offends: &dyn Fn(&str) -> bool| {
            let tag = tags.iter().find(|tag| offends(tag));
            Fault::Told(complaint, tag.cloned().unwrap_or_default())
        };
        // Something may only be wrong with them one after the other, and then no tag is named.
        let joined = table::joined(&tags);
        if censor(&joined) != joined {
            return Err(about(Complaint::UnwantedTag, &|tag| censor(tag) != tag));
        }
        for word in reserved {
            if tags.iter().any(|tag| tag.contains(word)) {
                return Err(about(Complaint::ReservedTag, &|tag| tag.contains(word)));
            }
        }
        Ok(tags)
    }
}

impl Options {
    fn are_possible(&self) -> bool {
        let Self {
            moderation, chat, ..
        } = self;
        let may_be = |choice| CHOICES.contains(&choice) || GROUP_CHOICES.contains(&choice);
        CHOICES.contains(&self.trade_mode)
            && THICKNESS.contains(&self.wall_thickness)
            && THICKNESS.contains(&self.floor_thickness)
            && [moderation.mute, moderation.kick, moderation.ban]
                .into_iter()
                .all(may_be)
            && [chat.mode, chat.weight, chat.speed, chat.protection]
                .iter()
                .all(|choice| CHOICES.contains(choice))
            && HEARING.contains(&chat.distance)
    }

    /// Sets a room like this. Without the club it keeps the look it has, or goes back to the usual one.
    fn set(&self, room: &mut RoomRecord, is_in_club: bool) {
        room.trade_mode = self.trade_mode;
        room.allows_pets = self.allows_pets;
        room.feeds_pets = self.feeds_pets;
        room.allows_walkthrough = self.allows_walkthrough;
        if is_in_club || !self.hides_walls {
            room.hides_walls = self.hides_walls;
        }
        if is_in_club || self.wall_thickness == 0 {
            room.wall_thickness = self.wall_thickness;
        }
        if is_in_club || self.floor_thickness == 0 {
            room.floor_thickness = self.floor_thickness;
        }
        // Without a group there are no admins of it: it is the same choice without them.
        let has_group = room.group.is_some();
        let choice = |choice: i32| match choice {
            4 if !has_group => 0,
            5 if !has_group => 1,
            choice => choice,
        };
        room.moderation = Moderation {
            mute: choice(self.moderation.mute),
            kick: choice(self.moderation.kick),
            ban: choice(self.moderation.ban),
        };
        room.chat = self.chat;
    }
}

impl Extras {
    /// Sets a room like this. All but the pets is for those in the club.
    fn set(&self, room: &mut RoomRecord, is_in_club: bool) {
        room.silences_pets = self.silences_pets;
        if !is_in_club {
            return;
        }
        room.leaves_by_door = self.leaves_by_door;
        // What is switched off keeps its time, for when it is switched on again.
        let idling = &mut room.idling;
        idling.sleeps = self.idling.sleeps;
        if self.idling.sleeps {
            idling.sleeps_after = self.idling.sleeps_after;
        }
        idling.leaves = self.idling.leaves;
        if self.idling.leaves {
            idling.leaves_after = self.idling.leaves_after;
        }
    }
}

fn check_times(idling: Idling) -> Result<(), Fault> {
    let wrong = |field: &str| Err(Fault::Told(Complaint::Time, field.to_owned()));
    if idling.sleeps && !SLEEPS_AFTER.contains(&idling.sleeps_after) {
        return wrong("idleSleepTimeoutSeconds");
    }
    let is_too_soon =
        idling.sleeps && idling.leaves_after < idling.sleeps_after.saturating_add(LEAST_SLEEP);
    if idling.leaves && (!LEAVES_AFTER.contains(&idling.leaves_after) || is_too_soon) {
        return wrong("idleAutokickTimeoutSeconds");
    }
    Ok(())
}

const fn told(complaint: Complaint) -> Fault {
    Fault::Told(complaint, String::new())
}

/// How long the reference implementation finds a text.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{Bylaws, Complaint, Extras, Fault, Options, Revised, SettingsForm};
    use crate::navigator::Directory;
    use crate::room::{Chat, Idling, RoomRecord};
    use crate::sample;

    fn form() -> SettingsForm {
        SettingsForm {
            room: 1,
            name: "A room".to_owned(),
            description: String::new(),
            access: 0,
            password: String::new(),
            max_users: 25,
            category: 0,
            tags: Some(Vec::new()),
            options: Options {
                chat: Chat {
                    distance: 14,
                    ..Chat::default()
                },
                ..Options::default()
            },
            allows_underpass: None,
            extras: None,
        }
    }

    fn apply(form: &SettingsForm, room: &RoomRecord, in_club: bool) -> Result<Revised, Fault> {
        let mut account = sample::account(1);
        account.club_until = i64::from(in_club);
        let bylaws = Bylaws {
            directory: &Directory::default(),
            reserved_tags: &["staff".to_owned()],
            now: 0,
        };
        form.apply(room, &account, bylaws, |text| {
            text.replace("bad", "bobba").replace("ba;d", "bobba")
        })
    }

    #[test]
    fn a_tag_is_named_if_it_is_wrong_by_itself() {
        let tagged = |tags: &[&str]| {
            let form = SettingsForm {
                tags: Some(tags.iter().map(|&tag| tag.to_owned()).collect()),
                ..form()
            };
            apply(&form, &sample::room(1), false).map(|revised| revised.room.tags)
        };
        let told = |complaint, tag: &str| Err(Fault::Told(complaint, tag.to_owned()));
        assert_eq!(tagged(&["#fun", "fun"]), Ok(vec!["fun".to_owned()]));
        assert_eq!(tagged(&["#", ""]), Ok(vec![]));
        assert_eq!(tagged(&["fun", "bad"]), told(Complaint::UnwantedTag, "bad"));
        assert_eq!(tagged(&["ba", "d"]), told(Complaint::UnwantedTag, ""));
        assert_eq!(tagged(&["a;b"]), told(Complaint::ReservedTag, "a;b"));
        assert_eq!(
            tagged(&["mystaff"]),
            told(Complaint::ReservedTag, "mystaff")
        );
        assert_eq!(tagged(&["Staff"]), Ok(vec!["Staff".to_owned()]));
        let long = "x".repeat(16);
        assert_eq!(tagged(&[&long]), told(Complaint::LongTag, &long));
    }

    #[test]
    fn without_the_club_a_room_keeps_its_look_or_goes_back_to_the_usual_one() {
        let before = RoomRecord {
            hides_walls: true,
            wall_thickness: -2,
            floor_thickness: 1,
            ..sample::room(1)
        };
        let mut form = form();
        form.options.hides_walls = true;
        form.options.wall_thickness = 1;
        let look = |in_club| {
            let room = apply(&form, &before, in_club).unwrap().room;
            (room.hides_walls, room.wall_thickness, room.floor_thickness)
        };
        assert_eq!(look(false), (true, -2, 0));
        assert_eq!(look(true), (true, 1, 0));
    }

    #[test]
    fn a_time_that_is_switched_off_is_neither_looked_at_nor_forgotten() {
        let before = RoomRecord {
            idling: Idling {
                sleeps: true,
                sleeps_after: 45,
                leaves: true,
                leaves_after: 75,
            },
            ..sample::room(1)
        };
        let timed = |sleeps, sleeps_after, leaves_after, in_club| {
            let form = SettingsForm {
                extras: Some(Extras {
                    silences_pets: true,
                    leaves_by_door: false,
                    idling: Idling {
                        sleeps,
                        sleeps_after,
                        leaves: true,
                        leaves_after,
                    },
                }),
                ..form()
            };
            apply(&form, &before, in_club).map(|revised| revised.room)
        };
        let room = timed(false, 0, 60, true).unwrap();
        assert_eq!((room.idling.sleeps, room.idling.sleeps_after), (false, 45));
        assert_eq!(room.idling.leaves_after, 60);
        let wrong = |field: &str| Err(Fault::Told(Complaint::Time, field.to_owned()));
        assert_eq!(timed(true, 29, 60, true), wrong("idleSleepTimeoutSeconds"));
        assert_eq!(
            timed(true, 60, 89, true),
            wrong("idleAutokickTimeoutSeconds")
        );

        // It is not theirs to set without the club, and then it does not matter either.
        let room = timed(true, 29, 0, false).unwrap();
        assert_eq!(room.idling, before.idling);
        assert!(room.silences_pets && room.leaves_by_door);
    }
}
