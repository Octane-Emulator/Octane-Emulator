//! What there is to be asked, and by which path.

use polaris_game::WebSort;
use polaris_game::furniture::wired::Holder;

use super::json::whole;
use super::refusal::Refusal;

/// Where all of it begins.
const BEGINNING: &str = "/api/public";

/// How many parts a path can have, and how long each can be.
const MOST_PARTS: usize = 12;
const LONGEST_PART: usize = 64;

/// The names of what the list of all that have a variable can be asked by. The last ones are older.
const PAGE: [&str; 7] = [
    "page",
    "size",
    "order_by",
    "order_dir",
    "pageSize",
    "sort",
    "order",
];

/// Which key something takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    /// None.
    Open,
    /// Either.
    Read,
    /// The one for changing things.
    Write,
    /// The same, if it is good for clearing.
    Clear,
}

/// What can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Endpoint {
    /// What all of this is, for programs and for people.
    Document,
    Page,
    /// The names of all variables, and all there is to know of them.
    Names,
    Definitions,
    /// What something has of one.
    Get,
    Put,
    Patch,
    Delete,
    /// All that have one, and how many they are.
    Holders,
    Count,
    /// To take some from everybody.
    Clear,
    /// To do several things with one at once.
    Batch,
    /// What one is for the room.
    GetGlobal,
    PatchGlobal,
    /// All that somebody has, by who they are, and all that something has.
    FindProfile,
    GetProfile,
    PatchProfile,
    DeleteProfile,
    /// All that the room has.
    GetGlobals,
    PatchGlobals,
}

/// A path there is, with a name in braces for what is any part.
#[derive(Debug)]
pub(super) struct Route {
    pub(super) method: &'static str,
    pub(super) path: &'static str,
    pub(super) level: Level,
    pub(super) endpoint: Endpoint,
}

const fn route(
    method: &'static str,
    path: &'static str,
    level: Level,
    endpoint: Endpoint,
) -> Route {
    Route {
        method,
        path,
        level,
        endpoint,
    }
}

const ENTRY: &str = "/rooms/{roomId}/variables/{scope}/{variableName}/{targetKind}/{entityId}";
const GLOBAL: &str = "/rooms/{roomId}/variables/global/{variableName}";
const USER_PROFILE: &str = "/rooms/{roomId}/variables_profile/user/{targetKind}/{entityId}";
const FURNI_PROFILE: &str = "/rooms/{roomId}/variables_profile/furni/{targetKind}/{entityId}";
const GLOBAL_PROFILE: &str = "/rooms/{roomId}/variables_profile/global";

/// All paths there are. Where several fit, the one with the fewest names in braces is meant.
pub(super) const ROUTES: [Route; 22] = [
    route(
        "GET",
        "/rooms/{roomId}/variables",
        Level::Read,
        Endpoint::Names,
    ),
    route(
        "GET",
        "/rooms/{roomId}/variables/definitions",
        Level::Read,
        Endpoint::Definitions,
    ),
    route("GET", ENTRY, Level::Read, Endpoint::Get),
    route("PUT", ENTRY, Level::Write, Endpoint::Put),
    route("PATCH", ENTRY, Level::Write, Endpoint::Patch),
    route("DELETE", ENTRY, Level::Write, Endpoint::Delete),
    route(
        "GET",
        "/rooms/{roomId}/variables/{scope}/{variableName}/{targetKind}",
        Level::Read,
        Endpoint::Holders,
    ),
    route(
        "GET",
        "/rooms/{roomId}/variables/{scope}/{variableName}/{targetKind}/count",
        Level::Read,
        Endpoint::Count,
    ),
    route(
        "POST",
        "/rooms/{roomId}/variables/bulk-delete",
        Level::Clear,
        Endpoint::Clear,
    ),
    // What is wanted there may only be read, which either key is good for.
    route(
        "POST",
        "/rooms/{roomId}/variables/{scope}/{variableName}/batch",
        Level::Read,
        Endpoint::Batch,
    ),
    route("GET", GLOBAL, Level::Read, Endpoint::GetGlobal),
    route("PATCH", GLOBAL, Level::Write, Endpoint::PatchGlobal),
    route(
        "GET",
        "/rooms/{roomId}/variables_profile/user/users",
        Level::Read,
        Endpoint::FindProfile,
    ),
    route("GET", USER_PROFILE, Level::Read, Endpoint::GetProfile),
    route("PATCH", USER_PROFILE, Level::Write, Endpoint::PatchProfile),
    route(
        "DELETE",
        USER_PROFILE,
        Level::Write,
        Endpoint::DeleteProfile,
    ),
    route("GET", FURNI_PROFILE, Level::Read, Endpoint::GetProfile),
    route("PATCH", FURNI_PROFILE, Level::Write, Endpoint::PatchProfile),
    route("GET", GLOBAL_PROFILE, Level::Read, Endpoint::GetGlobals),
    route(
        "PATCH",
        GLOBAL_PROFILE,
        Level::Write,
        Endpoint::PatchGlobals,
    ),
    route("GET", "/api-docs", Level::Open, Endpoint::Document),
    route("GET", "/api-docs/", Level::Open, Endpoint::Page),
];

impl Route {
    fn parts(&self) -> impl Iterator<Item = &'static str> {
        self.path.split('/').skip(1)
    }

    fn fits(&self, parts: &[&str]) -> bool {
        self.parts().count() == parts.len()
            && self
                .parts()
                .zip(parts)
                .all(|(own, part)| is_any(own) || own == *part)
    }

    /// How many of its parts are always the same.
    fn fixed(&self) -> usize {
        self.parts().filter(|part| !is_any(part)).count()
    }

    /// The names something can be asked by after a `?`.
    pub(super) const fn queries(&self) -> &'static [&'static str] {
        match self.endpoint {
            Endpoint::Holders => &PAGE,
            Endpoint::FindProfile => &["name", "unique_id"],
            _ => &[],
        }
    }
}

fn is_any(part: &str) -> bool {
    part.starts_with('{')
}

/// Whether a path is one of these.
#[must_use]
pub fn handles(path: &str) -> bool {
    let rest = path.strip_prefix(BEGINNING);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The parts of a path, the last of which may be empty.
pub(super) fn parts(path: &str) -> Result<Vec<&str>, Refusal> {
    let rest = path.strip_prefix(BEGINNING).unwrap_or_default();
    let parts: Vec<&str> = rest.split('/').skip(1).collect();
    let last = parts.len().saturating_sub(1);
    let is_fine = |(index, part): (usize, &&str)| {
        let is_there = !part.is_empty() || index == last;
        is_there && part.encode_utf16().count() <= LONGEST_PART
    };
    if parts.len() <= MOST_PARTS && parts.iter().enumerate().all(is_fine) {
        Ok(parts)
    } else {
        Err(Refusal::Nowhere)
    }
}

/// What is meant by a path.
pub(super) fn find(method: &str, parts: &[&str]) -> Result<&'static Route, Refusal> {
    let fitting = || ROUTES.iter().filter(|route| route.fits(parts));
    let best = fitting().map(Route::fixed).max().ok_or(Refusal::Nowhere)?;
    let mut best = fitting().filter(|route| route.fixed() == best);
    let found = best.clone().find(|route| route.method == method);
    found.ok_or_else(|| {
        let mut methods: Vec<&str> = Vec::new();
        for route in &mut best {
            if !methods.contains(&route.method) {
                methods.push(route.method);
            }
        }
        Refusal::Method(methods.join(", "))
    })
}

/// What a path is about, as far as it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subject {
    pub(super) room: i32,
    /// Whose variables they are.
    pub(super) holder: Holder,
    /// The name of one.
    pub(super) variable: String,
    /// What has it. No furniture is ever only lent, so that nothing is of a sort that is.
    pub(super) sort: Option<WebSort>,
    pub(super) number: i32,
}

/// A number somebody or something can go by.
pub(super) fn id(text: &str) -> Option<i32> {
    whole(text).filter(|&number| number > 0)
}

/// Whether something can be the name of a variable here.
pub(super) fn is_name(text: &str) -> bool {
    let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || sign == b'_';
    (1..=40).contains(&text.len()) && text.bytes().all(is_sign)
}

/// What a program calls a sort of thing, and whose variables that has. Furniture that is only lent is a sort by itself.
pub(super) fn sort(name: &str) -> Option<(Holder, Option<WebSort>)> {
    let sort = match name {
        "users" => WebSort::Users,
        "pets" => WebSort::Pets,
        "bots" => WebSort::Bots,
        "furni" | "floor" => WebSort::Floor,
        "wall-items" | "wall" => WebSort::Wall,
        "furni-bc" | "wall-items-bc" => return Some((Holder::Furni, None)),
        _ => return None,
    };
    Some((sort.holder(), Some(sort)))
}

impl Subject {
    /// What the parts of a path say.
    pub(super) fn read(route: &Route, parts: &[&str]) -> Result<Self, Refusal> {
        let part = |name: &str| {
            let mut both = route.parts().zip(parts);
            both.find(|(own, _)| *own == name).map(|(_, part)| *part)
        };
        let room = part("{roomId}").and_then(id).ok_or(Refusal::NoRoom)?;
        let number = match part("{entityId}") {
            Some(number) => id(number).ok_or(Refusal::Target)?,
            None => 0,
        };
        let variable = part("{variableName}").unwrap_or_default();
        if part("{variableName}").is_some() && !is_name(variable) {
            return Err(Refusal::NotFound);
        }
        let holder = match part("{scope}") {
            Some("user") => Holder::User,
            Some("furni") => Holder::Furni,
            Some(_) => return Err(Refusal::Target),
            None if route.path == FURNI_PROFILE => Holder::Furni,
            None => Holder::User,
        };
        let sort = match part("{targetKind}").map(sort) {
            Some(Some((of, sort))) if of == holder => sort,
            Some(_) => return Err(Refusal::Target),
            None => Some(WebSort::Users),
        };
        Ok(Self {
            room,
            holder,
            variable: variable.to_owned(),
            sort,
            number,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Endpoint, Refusal, find, handles, parts};

    fn asked(method: &str, path: &str) -> Result<Endpoint, Refusal> {
        find(method, &parts(path)?).map(|route| route.endpoint)
    }

    #[test]
    fn a_path_is_what_most_of_it_says() {
        let ask = |path: &str| asked("GET", &format!("/api/public/rooms/5/{path}"));
        assert_eq!(ask("variables/global/score"), Ok(Endpoint::GetGlobal));
        assert_eq!(ask("variables/user/points/users"), Ok(Endpoint::Holders));
        assert_eq!(
            ask("variables/user/points/users/count"),
            Ok(Endpoint::Count)
        );
        assert_eq!(ask("variables/user/points/users/7"), Ok(Endpoint::Get));
        assert_eq!(
            ask("variables_profile/user/users"),
            Ok(Endpoint::FindProfile)
        );
        assert_eq!(asked("GET", "/api/public/api-docs/"), Ok(Endpoint::Page));
        assert_eq!(ask("variables/"), Err(Refusal::Nowhere));
        assert_eq!(ask("/variables"), Err(Refusal::Nowhere));
        let methods = "GET, PUT, PATCH, DELETE".to_owned();
        let path = "/api/public/rooms/5/variables/user/points/users/7";
        assert_eq!(asked("POST", path), Err(Refusal::Method(methods)));
    }

    #[test]
    fn only_what_begins_like_this_is_for_programs() {
        assert!(handles("/api/public") && handles("/api/public/x"));
        assert!(!handles("/api/publicity") && !handles("/api/health"));
    }
}
