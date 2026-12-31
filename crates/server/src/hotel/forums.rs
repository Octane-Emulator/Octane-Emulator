//! The forums of groups.

use octane_net::ConnectionId;

use super::entrance::key;
use super::{Hotel, Moment, guilds};
use crate::guild::forum::affairs::{self, Asker, FAILED, Told};
use crate::guild::forum::packet;
use crate::navigator::trimmed;
use crate::session::ForumRequest;
use crate::store::{Store, StoreError};

/// Whoever holds this may do everything in every forum.
const STAFF: &str = "acc_modtool_ticket_q";

type Answer = Result<Vec<Told>, StoreError>;

/// What somebody is told, which is that it went wrong when it did.
fn told(answer: Answer) -> guilds::News {
    guilds::News::Forum(answer.unwrap_or_else(|error| {
        tracing::error!(%error, "a forum could not be seen to");
        vec![Told::Fault(FAILED)]
    }))
}

impl Hotel {
    /// A client asks something about a forum.
    pub(super) fn see_to_forums(&mut self, id: ConnectionId, request: ForumRequest, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        let by = Asker {
            user: guest.account.id,
            is_staff: guest.account.rank.holds(STAFF),
        };
        let now = now.seconds();
        match request {
            ForumRequest::Open(guild) => {
                self.read_forum(id, by.user, move |store| {
                    affairs::open(store, guild, by, now)
                });
            }
            ForumRequest::List(kind, from) => {
                self.read_forum(id, by.user, move |store| {
                    affairs::list(store, kind, from, by, now)
                });
            }
            ForumRequest::Threads(guild, from) => {
                self.read_forum(id, by.user, move |store| {
                    affairs::threads(store, guild, from, by)
                });
            }
            ForumRequest::Thread((guild, thread)) => {
                self.read_forum(id, by.user, move |store| {
                    affairs::thread(store, guild, thread, by)
                });
            }
            ForumRequest::Posts { thread, from, most } => {
                self.read_forum(id, by.user, move |store| {
                    affairs::posts(store, thread, from, most, by)
                });
            }
            ForumRequest::Write {
                thread,
                subject,
                text,
            } => {
                let subject = self.cleaned(id, trimmed(&subject));
                let text = self.cleaned(id, trimmed(&text));
                self.ask_forum(id, move |store| {
                    affairs::write(store, thread, &subject, &text, by, now)
                });
            }
            ForumRequest::ModeratePost {
                thread,
                post,
                wanted,
            } => self.ask_forum(id, move |store| {
                affairs::moderate_post(store, thread, post, wanted, by)
            }),
            ForumRequest::ModerateThread(thread, wanted) => {
                self.ask_forum(id, move |store| {
                    affairs::moderate_thread(store, thread, wanted, by)
                });
            }
            ForumRequest::Arrange {
                thread,
                is_pinned,
                is_locked,
            } => self.ask_forum(id, move |store| {
                affairs::arrange(store, thread, is_pinned, is_locked, by)
            }),
            ForumRequest::SetRules(guild, rules) => {
                self.ask_forum(id, move |store| affairs::set_rules(store, guild, rules, by));
            }
            ForumRequest::MarkRead(read) => {
                self.read_forum(id, by.user, move |store| {
                    affairs::mark_read(store, &read, by, now)
                });
            }
            ForumRequest::Unread => {
                self.read_forum(id, by.user, move |store| affairs::unread(store, by));
            }
        }
    }

    /// Has something done about a forum that others see too, after all else that is done about groups.
    fn ask_forum(&self, id: ConnectionId, ask: impl FnOnce(&dyn Store) -> Answer + Send + 'static) {
        self.at_guilds(id, move |store| Ok(Some(told(ask(store)))));
    }

    /// Looks up something that only concerns whoever asks, or writes down how far they have read. A large forum takes a
    /// while to look through, and nobody else waits for it.
    fn read_forum(
        &self,
        id: ConnectionId,
        user: i32,
        ask: impl FnOnce(&dyn Store) -> Answer + Send + 'static,
    ) {
        self.at_guilds_by(key(user), id, move |store| Ok(Some(told(ask(store)))));
    }

    /// Something has come of what somebody asked about a forum.
    pub(super) fn forum_moved(&self, id: ConnectionId, told: &[Told], now: Moment) {
        for told in told {
            if let Told::ToOwner(guild) = told {
                let owner = self.connections.get(&guild.room_owner);
                if let Some(&owner) = owner.filter(|&&owner| owner != id) {
                    self.tell(owner, packet::written(guild));
                }
            } else {
                self.tell(id, told.packet(now.seconds()));
            }
        }
    }
}
