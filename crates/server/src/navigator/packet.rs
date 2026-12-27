//! What a client is told for its navigator.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::{Block, Category, EventCategory, Lifted, Listing, More, Results, Saved, Window};

const WINDOW: Header = Header::new(518);
const MEETING_PLACE: Header = Header::new(1210);
const PEOPLE: Header = Header::new(1455);
const FOLDED: Header = Header::new(1543);
const CATEGORIES: Header = Header::new(1562);
const RESULTS: Header = Header::new(2690);
const TABS: Header = Header::new(3052);
const LIFTED: Header = Header::new(3104);
const EVENTS: Header = Header::new(3244);
const SEARCHES: Header = Header::new(3984);

/// The tabs there are.
const TAB_NAMES: [&str; 4] = [
    "official_view",
    "hotel_view",
    "roomads_view",
    "myworld_view",
];

/// The blocks that can be folded up. The client expects this very list, with what is in it twice.
const FOLDING: [&str; 46] = [
    "new_ads",
    "friend_finding",
    "staffpicks",
    "with_friends",
    "with_rights",
    "query",
    "recommended",
    "my_groups",
    "favorites",
    "history",
    "top_promotions",
    "campaign_target",
    "friends_rooms",
    "groups",
    "metadata",
    "history_freq",
    "highest_score",
    "competition",
    "category__Agencies",
    "category__Role Playing",
    "category__Global Chat & Discussi",
    "category__GLOBAL BUILDING AND DE",
    "category__global party",
    "category__global games",
    "category__global fansite",
    "category__global help",
    "category__Trading",
    "category__global personal space",
    "category__Habbo Life",
    "category__TRADING",
    "category__global official",
    "category__global trade",
    "category__global reviews",
    "category__global bc",
    "category__global personal space",
    "eventcategory__Hottest Events",
    "eventcategory__Parties & Music",
    "eventcategory__Role Play",
    "eventcategory__Help Desk",
    "eventcategory__Trading",
    "eventcategory__Games",
    "eventcategory__Debates & Discuss",
    "eventcategory__Grand Openings",
    "eventcategory__Friending",
    "eventcategory__Jobs",
    "eventcategory__Group Events",
];

fn count(of: usize) -> i32 {
    i32::try_from(of).unwrap_or(i32::MAX)
}

/// Where the window is.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn window(window: &Window) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WINDOW);
    packet.write_i32(window.x);
    packet.write_i32(window.y);
    packet.write_i32(window.width);
    packet.write_i32(window.height);
    packet.write_bool(window.shows_searches);
    packet.write_i32(0);
    Packet::seal(packet)
}

/// Which tabs there are.
///
/// # Errors
///
/// None that can happen: the packet is always the same.
pub fn tabs() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(TABS);
    packet.write_i32(count(TAB_NAMES.len()));
    for tab in TAB_NAMES {
        packet.write_string(tab)?;
        // The searches kept for it, which are told apart.
        packet.write_i32(0);
    }
    Packet::seal(packet)
}

/// What is shown above everything.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn lifted(rooms: &[Lifted]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(LIFTED);
    packet.write_i32(count(rooms.len()));
    for room in rooms {
        packet.write_i32(room.room);
        packet.write_i32(room.area);
        packet.write_string(&room.image)?;
        packet.write_string(&room.caption)?;
    }
    Packet::seal(packet)
}

/// Which blocks can be folded up.
///
/// # Errors
///
/// None that can happen: the packet is always the same.
pub fn folding() -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(FOLDED);
    packet.write_i32(count(FOLDING.len()));
    for block in FOLDING {
        packet.write_string(block)?;
    }
    Packet::seal(packet)
}

/// The searches somebody keeps.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn searches(searches: &[Saved]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(SEARCHES);
    packet.write_i32(count(searches.len()));
    for search in searches {
        packet.write_i32(search.id);
        packet.write_string(&search.view)?;
        packet.write_string(&search.text)?;
        packet.write_string("")?;
    }
    Packet::seal(packet)
}

/// The kinds of events there are.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn events(events: &[EventCategory]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(EVENTS);
    packet.write_i32(count(events.len()));
    for event in events {
        packet.write_i32(event.id);
        packet.write_string(&event.caption)?;
        packet.write_bool(event.is_visible);
    }
    Packet::seal(packet)
}

/// How many people there are in the rooms of each category.
///
/// # Errors
///
/// [`WriteError`] when there are more than fit in a packet.
pub fn people(
    categories: &[&Category],
    people_in: impl Fn(i32) -> i32,
) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PEOPLE);
    packet.write_i32(count(categories.len()));
    for category in categories {
        packet.write_i32(category.id);
        packet.write_i32(people_in(category.id));
        packet.write_i32(category.max_users);
    }
    Packet::seal(packet)
}

/// What people can put their rooms under.
///
/// # Errors
///
/// [`WriteError`] when a name is too long to send.
pub fn categories(categories: &[&Category]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CATEGORIES);
    packet.write_i32(count(categories.len()));
    for category in categories {
        let caption = category.caption.as_str();
        packet.write_i32(category.id);
        packet.write_string(caption)?;
        // It is there, and nobody is cut off for choosing it.
        packet.write_bool(true);
        packet.write_bool(false);
        packet.write_string(caption)?;
        // A caption that is the name of a text is for the client to look up.
        let is_name = caption.starts_with("${");
        packet.write_string(if is_name { "" } else { caption })?;
        packet.write_bool(false);
    }
    Packet::seal(packet)
}

/// What there is in a tab. `now` is seconds since 1970.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send, or there is more than fits in a packet.
pub fn results(results: &Results, now: i64) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULTS);
    packet.write_string(&results.view)?;
    packet.write_string(&results.text)?;
    packet.write_i32(count(results.blocks.len()));
    for block in &results.blocks {
        write_block(&mut packet, block, now)?;
    }
    Packet::seal(packet)
}

fn write_block(packet: &mut PacketWriter, block: &Block, now: i64) -> Result<(), WriteError> {
    packet.write_string(&block.code)?;
    packet.write_string(&block.caption)?;
    packet.write_i32(match block.more {
        More::None => 0,
        More::More => 1,
        More::Back => 2,
    });
    packet.write_bool(block.is_closed);
    packet.write_i32(block.mode.number());
    packet.write_i32(count(block.rooms.len()));
    for room in &block.rooms {
        write_listing(packet, room, now)?;
    }
    Ok(())
}

/// Writes a room as every list of rooms has it.
fn write_listing(packet: &mut PacketWriter, room: &Listing, now: i64) -> Result<(), WriteError> {
    const HAS_GROUP: i32 = 2;
    const HAS_EVENT: i32 = 4;
    const HAS_OWNER: i32 = 8;
    const SECONDS_IN_A_MINUTE: i64 = 60;
    let flag = |is_set: bool, flag: i32| if is_set { flag } else { 0 };

    packet.write_i32(room.id);
    packet.write_string(&room.name)?;
    if room.is_public {
        packet.write_i32(0);
        packet.write_string("")?;
    } else {
        packet.write_i32(room.owner_id);
        packet.write_string(&room.owner_name)?;
    }
    packet.write_i32(room.access.number());
    packet.write_i32(room.people);
    packet.write_i32(room.max_users);
    packet.write_string(&room.description)?;
    packet.write_i32(0);
    packet.write_i32(room.score);
    packet.write_i32(0);
    packet.write_i32(room.category);
    let tags = || room.tags.iter().filter(|tag| !tag.is_empty());
    packet.write_i32(count(tags().count()));
    for tag in tags() {
        packet.write_string(tag)?;
    }
    packet.write_i32(
        flag(room.group.is_some(), HAS_GROUP)
            | flag(room.event.is_some(), HAS_EVENT)
            | flag(!room.is_public, HAS_OWNER),
    );
    if let Some(group) = &room.group {
        packet.write_i32(group.id);
        packet.write_string(&group.name)?;
        packet.write_string(&group.badge)?;
    }
    if let Some(event) = &room.event {
        packet.write_string(&event.title)?;
        packet.write_string(&event.description)?;
        let minutes = event
            .until
            .saturating_sub(now)
            .checked_div(SECONDS_IN_A_MINUTE);
        packet.write_i32(i32::try_from(minutes.unwrap_or(0)).unwrap_or(i32::MAX));
    }
    Ok(())
}

/// Whether there is a room to meet people in.
///
/// # Errors
///
/// None that can happen: the packet is a few bytes long.
pub fn meeting_place(is_found: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(MEETING_PLACE);
    packet.write_bool(is_found);
    Packet::seal(packet)
}
