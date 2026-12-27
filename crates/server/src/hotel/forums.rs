//! The forums of groups.

use polaris_net::ConnectionId;

use super::{Hotel, Moment, guilds};
use crate::guild::forum::affairs::{self, Asker, FAILED, Told};
use crate::guild::forum::packet::{self, Scene};
use crate::navigator::trimmed;
use crate::session::ForumRequest;
use crate::store::{Store, StoreError};

/// Whoever holds this may do everything in every forum.
const STAFF: &str = "acc_modtool_ticket_q";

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
                self.ask_forum(id, move |store| affairs::open(store, guild, by, now));
            }
            ForumRequest::List(kind, from) => {
                self.ask_forum(id, move |store| affairs::list(store, kind, from, by, now));
            }
            ForumRequest::Threads(guild, from) => {
                self.ask_forum(id, move |store| affairs::threads(store, guild, from, by));
            }
            ForumRequest::Thread((guild, thread)) => {
                self.ask_forum(id, move |store| affairs::thread(store, guild, thread, by));
            }
            ForumRequest::Posts { thread, from, most } => {
                self.ask_forum(id, move |store| {
                    affairs::posts(store, thread, from, most, by)
                });
            }
            ForumRequest::Write {
                thread,
                subject,
                text,
            } => {
                let account = &guest.account;
                let subject = self.editor.censor_for(trimmed(&subject), account);
                let text = self.editor.censor_for(trimmed(&text), account);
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
            ForumRequest::MarkRead(guilds) => {
                self.ask_forum(id, move |store| affairs::mark_read(store, &guilds, by, now));
            }
            ForumRequest::Unread => self.ask_forum(id, move |store| affairs::unread(store, by)),
        }
    }

    fn ask_forum(
        &self,
        id: ConnectionId,
        ask: impl FnOnce(&dyn Store) -> Result<Vec<Told>, StoreError> + Send + 'static,
    ) {
        self.at_guilds(id, move |store| {
            let told = ask(store).unwrap_or_else(|error| {
                tracing::error!(%error, "a forum could not be seen to");
                vec![Told::Fault(FAILED)]
            });
            Ok(Some(guilds::News::Forum(told)))
        });
    }

    /// Something has come of what somebody asked about a forum.
    pub(super) fn forum_moved(&self, id: ConnectionId, told: &[Told], now: Moment) {
        let scene = Scene {
            now: now.seconds(),
            is_here: &|user| self.connections.contains_key(&user),
        };
        for told in told {
            if let Told::ToOwner(guild) = told {
                let owner = self.connections.get(&guild.room_owner);
                if let Some(&owner) = owner.filter(|&&owner| owner != id) {
                    self.tell(owner, packet::written(guild));
                }
            } else {
                self.tell(id, told.packet(scene));
            }
        }
    }
}
