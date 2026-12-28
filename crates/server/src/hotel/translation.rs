//! Having a line translated. See [`translation`](crate::translation).

use polaris_net::ConnectionId;

use super::Hotel;
use super::housekeeping::later;
use crate::session::TranslationRequest;
use crate::translation::packet;

impl Hotel {
    /// A client asks something of it.
    pub(super) fn attend_translation(&mut self, id: ConnectionId, asked: TranslationRequest) {
        match asked {
            TranslationRequest::Languages => self.tell(id, packet::languages()),
            TranslationRequest::Translate { number, text, to } => {
                let inbox = self.inbox.clone();
                self.translator.translate(text, &to, move |translation| {
                    // The hotel may have closed since.
                    drop(inbox.send(later(move |hotel, _| {
                        hotel.tell(id, packet::translated(number, &translation));
                    })));
                });
            }
        }
    }
}
