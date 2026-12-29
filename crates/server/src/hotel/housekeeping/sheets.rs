//! The sheets of what there is to know: of somebody, of a room and of the hotel.

use polaris_net::ConnectionId;

use super::super::entrance::key;
use super::super::moderation::WATCH;
use super::super::{Hotel, Moment};
use super::{INVALID, NOT_ALLOWED, Operator};
use crate::housekeeping::records::{HousekeepingRecords, Permission};
use crate::housekeeping::{
    AREA_BANS, AREA_HOTEL, AREA_PERMISSIONS, AREA_PICTURES, AREA_ROOMS, AREA_USERS, SEES_PRIVATE,
    Sheet, Target, hides_mail, masked_address, normal, packet,
};
use crate::store::StoreError;

type Rows = Vec<Vec<String>>;

/// The sheet with what is nobody's business.
const PRIVATE: &str = "user.private";

/// What somebody has to hold to see a sheet.
fn area(name: &str) -> Option<&'static str> {
    if name.starts_with("user.") {
        return Some(AREA_USERS);
    }
    if name.starts_with("room.") {
        return Some(AREA_ROOMS);
    }
    Some(match name {
        "hotel.bans" => AREA_BANS,
        "hotel.guide_tours" => AREA_USERS,
        "hotel.permissions" => AREA_PERMISSIONS,
        "hotel.wordfilter" | "hotel.security" => AREA_HOTEL,
        "hotel.profile_images" => AREA_PICTURES,
        _ => return None,
    })
}

const fn flag(is_so: bool) -> &'static str {
    if is_so { "1" } else { "0" }
}

/// An address as it is shown.
fn shown(address: &str, reveals: bool) -> String {
    if reveals {
        address.to_owned()
    } else {
        masked_address(address)
    }
}

impl Hotel {
    pub(super) fn show_sheet(
        &self,
        id: ConnectionId,
        by: &Operator,
        (name, target): (&str, i32),
        reveals: bool,
        now: Moment,
    ) {
        let name = normal(name);
        let refuse = |why| self.tell(id, packet::no_sheet((name, target), why));
        if area(name).is_some_and(|area| !self.holds(by, area)) {
            return refuse(NOT_ALLOWED);
        }
        let reveals = reveals || name == PRIVATE;
        if reveals {
            if !self.holds(by, SEES_PRIVATE) {
                return refuse(NOT_ALLOWED);
            }
            let whose = if target > 0 {
                Target::User(target)
            } else {
                Target::Hotel(0)
            };
            let what = ("user.view_private", whose, "");
            self.write_act(by, what, &format!("list={name}"), now);
        }
        match name {
            "hotel.security" => {
                let row = [self.office.is_locked_down, self.guard(by).is_highest()];
                let row = row.map(|is_so| flag(is_so).to_owned()).to_vec();
                let columns = ["lockdown", "top_rank"];
                self.tell(id, packet::sheet((name, 0), &columns, &[row]));
            }
            "hotel.online" => self.show_people(id, name, reveals),
            "hotel.rooms" => self.show_rooms(id, name),
            "hotel.permissions" => self.show_permissions(id, by, name),
            _ => match Sheet::named(name) {
                Some(sheet) if !sheet.is_of_one() || target > 0 => {
                    let target = match sheet {
                        Sheet::Pictures => target.max(0),
                        sheet if sheet.is_of_one() => target,
                        _ => 0,
                    };
                    self.read_sheet(id, (name, sheet), target, reveals, now);
                }
                _ => refuse(INVALID),
            },
        }
    }

    fn show_people(&self, id: ConnectionId, name: &str, reveals: bool) {
        let people = self.everybody().into_iter().filter_map(|id| {
            let session = self.sessions.get(&id)?;
            let guest = session.who()?;
            let room = self.whereabouts(id).map(|(room, _)| room);
            let open = room.and_then(|room| self.open.get(&room));
            Some(vec![
                guest.account.id.to_string(),
                guest.account.name.clone(),
                guest.account.rank.name.clone(),
                room.map_or_else(String::new, |room| room.to_string()),
                open.map_or_else(String::new, |open| open.record.name.clone()),
                shown(&session.caller.address.to_string(), reveals),
                guest.came_at.to_string(),
            ])
        });
        let mut rows: Rows = people.collect();
        rows.sort_by_cached_key(|row| row.get(1).map(|name| name.to_lowercase()));
        let columns = ["id", "user", "rank", "room_id", "room", "ip", "since"];
        self.tell(id, packet::sheet((name, 0), &columns, &rows));
    }

    fn show_rooms(&self, id: ConnectionId, name: &str) {
        let mut rooms: Vec<_> = self.crowds().collect();
        rooms.sort_unstable_by_key(|&(room, _, people)| (std::cmp::Reverse(people), room));
        let rows = rooms.into_iter().map(|(room, open, people)| {
            vec![
                room.to_string(),
                open.record.name.clone(),
                open.record.owner_name.clone(),
                people.to_string(),
                open.record.max_users.to_string(),
                open.record.access.name().to_owned(),
            ]
        });
        let rows: Rows = rows.collect();
        let columns = ["room_id", "name", "owner", "users", "max", "state"];
        self.tell(id, packet::sheet((name, 0), &columns, &rows));
    }

    fn show_permissions(&self, id: ConnectionId, by: &Operator, name: &str) {
        let (own, guard) = (by.rank, self.guard(by));
        let name = name.to_owned();
        self.ask_then(
            WATCH,
            HousekeepingRecords::permissions,
            move |hotel, all, _| {
                let (ranks, permissions) = match all {
                    Ok(all) => all,
                    Err(error) => {
                        tracing::error!(%error, "who may do what could not be read");
                        let failed = packet::no_sheet((&name, 0), "housekeeping.list.failed");
                        return hotel.tell(id, failed);
                    }
                };
                let mut columns = ["permission", "comment", "max"].map(str::to_owned).to_vec();
                columns.extend(ranks.iter().map(|(rank, called)| {
                    let (editable, is_own) = (flag(guard.may(*rank)), flag(*rank == own));
                    format!("rank:{rank}:{editable}:{is_own}:{called}")
                }));
                let row = |permission: Permission| {
                    let mut row = vec![
                        permission.name,
                        permission.comment,
                        permission.most.to_string(),
                    ];
                    row.extend(ranks.iter().map(|(rank, _)| {
                        let mut values = permission.ranks.iter();
                        let value = values.find(|(other, _)| other == rank);
                        value.map_or(0, |&(_, value)| value).to_string()
                    }));
                    row
                };
                let rows: Rows = permissions.into_iter().map(row).collect();
                hotel.tell(id, packet::sheet((&name, 0), &columns, &rows));
            },
        );
    }

    fn read_sheet(
        &self,
        id: ConnectionId,
        (name, sheet): (&str, Sheet),
        target: i32,
        reveals: bool,
        now: Moment,
    ) {
        if sheet == Sheet::VisitsTo
            && let Some(why) = self.no_room(target)
        {
            return self.tell(id, packet::no_sheet((name, target), why));
        }
        let (name, at) = (name.to_owned(), now.seconds());
        self.ask_then(
            key(target),
            move |store| store.sheet(sheet, target, at),
            move |hotel, rows: Result<Option<Rows>, StoreError>, _| {
                let rows = rows.unwrap_or_else(|error| {
                    tracing::error!(name, %error, "a sheet could not be read");
                    (!sheet.fails()).then(Vec::new)
                });
                let about = (name.as_str(), target);
                let Some(mut rows) = rows else {
                    let why = if sheet.fails() {
                        "housekeeping.list.failed"
                    } else {
                        sheet.missing()
                    };
                    return hotel.tell(id, packet::no_sheet(about, why));
                };
                for row in &mut rows {
                    hotel.fill_in(sheet, target, row, reveals);
                }
                hotel.tell(id, packet::sheet(about, sheet.columns(), &rows));
            },
        );
    }

    /// Puts in a row what the database does not know, and covers what is nobody's business.
    fn fill_in(&self, sheet: Sheet, target: i32, row: &mut [String], reveals: bool) {
        let rank_called = |number: &str| {
            let rank = number.parse().ok().and_then(|rank| self.ranks.find(rank));
            rank.map_or_else(String::new, |rank| rank.name.clone())
        };
        match (sheet, row) {
            (Sheet::Doubles, [_, _, _, address])
            | (Sheet::Bans, [_, _, _, _, _, _, _, address, _]) => {
                *address = shown(address, reveals);
            }
            (Sheet::TemporaryRank, [rank, name, before, before_name, ..]) => {
                *name = rank_called(rank);
                *before_name = rank_called(before);
            }
            (Sheet::Private, [address, _, mail, rank]) => {
                let session = self.connections.get(&target);
                if let Some(session) = session.and_then(|id| self.sessions.get(id)) {
                    *address = session.caller.address.to_string();
                }
                let rank = rank.parse().ok().and_then(|rank| self.ranks.find(rank));
                if rank.is_some_and(hides_mail) {
                    mail.clear();
                }
            }
            _ => {}
        }
    }
}
