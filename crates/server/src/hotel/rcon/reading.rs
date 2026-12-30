//! Reading things again because a website has changed them.

use super::super::{Hotel, Moment};
use super::{OPERATOR, ORIGIN};
use crate::hotel::entrance::key;
use crate::housekeeping::{Target, deed};
use crate::knowledge::Subject;
use crate::rcon::reading::{Content, Reading};
use crate::rcon::{Outcome, Reply, Waiting};

const JUST_NOW: &str = "The catalog was reloaded less than 5 seconds ago; try again shortly.";

/// What a website hears when it is not read.
fn broken(name: Option<&str>) -> Reply {
    name.map_or_else(Reply::done, |name| {
        Reply::new(
            Outcome::Failed,
            format!("The {name} could not be reloaded."),
        )
    })
}

impl Hotel {
    /// A website has something read again, and hears once the hotel goes by it.
    pub(in crate::hotel) fn read_for_site(&mut self, by: Waiting, reading: Reading, now: Moment) {
        let Reading { content, name } = reading;
        let subject = match content {
            Content::Of(Subject::Assortment) if name.is_some() && !self.restocks(now) => {
                return by.tell(Reply::refused(JUST_NOW));
            }
            Content::Of(subject) => subject,
            Content::Discounts => Subject::Rules,
            Content::Playlists => {
                self.read_playlists();
                self.note_reading(name, now);
                return by.tell(Reply::done());
            }
        };
        self.ask_then(
            key(OPERATOR.0),
            move |store| subject.learn(store),
            move |hotel, lesson, now| match lesson {
                Ok(lesson) => {
                    let who = (OPERATOR.0, OPERATOR.1.to_owned());
                    hotel.note_ranks(who, "update_permissions", &lesson, now);
                    hotel.go_by(lesson, now);
                    if content == Content::Discounts {
                        hotel.announce_discount();
                    }
                    hotel.note_reading(name, now);
                    by.tell(Reply::done());
                }
                Err(error) => {
                    tracing::error!(?subject, %error, "it could not be read again");
                    by.tell(broken(name));
                }
            },
        );
    }

    /// Writes down that a website has had something read, if it has asked for it by a name.
    fn note_reading(&self, name: Option<&str>, now: Moment) {
        let Some(name) = name else { return };
        let (id, operator) = OPERATOR;
        let action = format!("hotel.reload.{name}");
        let what = (action.as_str(), Target::Hotel(0), "");
        let detail = format!("target={name}");
        let deed = deed(
            (id, operator.to_owned()),
            ORIGIN,
            what,
            &detail,
            now.seconds(),
        );
        self.desk
            .note(key(id), "what the website has done", move |store| {
                store.enter(&deed)
            });
    }
}
