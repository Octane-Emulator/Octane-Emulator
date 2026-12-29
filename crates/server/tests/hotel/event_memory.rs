//! Events in rooms as they are kept without a database.

use polaris_server::event::records::EventRecords;
use polaris_server::event::{Hosted, Hosting, RoomEvent};
use polaris_server::purse::{Booked, Currency};
use polaris_server::shop::NewBadge;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl EventRecords for Memory {
    fn host(&self, hosting: &Hosting, now: i64) -> Result<Hosted, StoreError> {
        let mut tables = self.tables()?;
        tables.hosted.push(hosting.clone());
        if hosting.credits > 100 {
            return Ok(Hosted::TooPoor);
        }
        let room = tables.rooms.get_mut(&hosting.room).unwrap();
        let before = room.event.clone().filter(|event| event.is_on(now));
        let is_new = before.is_none();
        let mut event = before.unwrap_or_else(|| RoomEvent {
            title: hosting.title.clone(),
            text: hosting.text.clone(),
            since: now,
            until: now,
            category: hosting.category,
        });
        event.until += hosting.lasts;
        room.event = Some(event.clone());
        let after = 100 - hosting.credits;
        let badge = hosting.badge.clone().filter(|_| is_new);
        Ok(Hosted::Done {
            event,
            is_new,
            paid: vec![(
                Currency::CREDITS,
                -hosting.credits,
                Booked { after, line: 1 },
            )],
            badge: badge.map(|code| NewBadge {
                id: 3,
                code,
                owners: 1,
            }),
        })
    }

    fn advertise(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables.book.push(format!("room {room} is advertised"));
        tables.rooms.get_mut(&room).unwrap().event = Some(event.clone());
        Ok(())
    }

    fn change_event(&self, room: i32, event: &RoomEvent) -> Result<(), StoreError> {
        self.tables()?.rooms.get_mut(&room).unwrap().event = Some(event.clone());
        Ok(())
    }

    fn mark_event_over(&self, room: i32) -> Result<(), StoreError> {
        self.tables()?.events_over.push(room);
        Ok(())
    }

    fn places_for_events(&self, user: i32) -> Result<Vec<(i32, String)>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.rooms.values().filter(|room| room.owner_id == user);
        let mut places: Vec<_> = theirs.map(|room| (room.id, room.name.clone())).collect();
        places.sort_unstable();
        Ok(places)
    }
}
