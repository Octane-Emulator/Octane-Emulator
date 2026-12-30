//! What a website can have the hotel do, and how that is read from what it sends.
//!
//! What is asked for is checked here as far as that can be done without knowing who is in the hotel.

use octane_game::Scenario;
use serde_json::Value;

use super::care::plain;
use super::data::Data;
use super::gift::{self, Gift};
use super::reading::Reading;
use super::{Errand, RconCare, Reply};
use crate::event::{Hosting, LASTS, LONGEST_FROM_SITE, MOST_TIMES};
use crate::knowledge::Subject;
use crate::moderation::records::Reach;
use crate::navigator::trim;
use crate::purse::{Booking, Currency, Name};
use crate::soundboard::folder::{is_blank, strip};
use crate::stress::{Profile, StressLimits};

/// The most signs in a longer text.
const LONG: usize = 4096;

/// Something for the hotel to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Read something again.
    ReadAgain(Reading),
    /// Do something the staff do from their own window.
    KeepHouse(Errand),
    /// Have somebody type a command.
    Type {
        /// Who.
        user: i32,
        /// What, with the colon in front.
        line: String,
    },
    /// Fill a room, to see how it does.
    Fill(Scenario),
    /// Say how a room does that was filled.
    TellOfFilled(i32),
    /// Empty it again.
    EmptyFilled(i32),
    /// Let somebody who is on the website watch the livecam.
    Film(i32),
    /// Tell somebody something.
    Alert {
        /// Whom.
        user: i32,
        /// What.
        text: String,
    },
    /// Tell everybody something.
    AlertAll {
        /// What.
        text: String,
        /// Where there is more to read, or nothing.
        link: String,
    },
    /// Tell the staff something.
    AlertStaff(String),
    /// Show a message at the side, to somebody or to everybody.
    Bubble(Option<i32>, Bubble),
    /// Show a picture large.
    Popup {
        /// To whom, or 0 for everybody.
        user: i32,
        /// Where it is.
        picture: String,
    },
    /// Show somebody out of the hotel.
    ShowOut(Whom),
    /// Bring somebody to a room.
    Forward {
        /// Whom.
        user: i32,
        /// Where.
        room: i32,
    },
    /// Bring somebody to where somebody else is.
    Follow {
        /// Whom.
        user: i32,
        /// Whom they follow.
        other: i32,
    },
    /// Have somebody say something.
    Say {
        /// Who.
        user: i32,
        /// How.
        voice: String,
        /// In which bubble, unless it is their own.
        bubble: Option<i32>,
        /// What.
        text: String,
    },
    /// Give somebody something else.
    Give {
        /// Whom.
        user: i32,
        /// What.
        gift: Gift,
    },
    /// Give somebody money, or take it.
    Pay(Booking),
    /// Have somebody say something else about themselves.
    SetMotto {
        /// Who.
        user: i32,
        /// What.
        motto: String,
    },
    /// Mute somebody for so many seconds, or no longer.
    Silence {
        /// Whom.
        user: i32,
        /// For how long.
        seconds: i32,
    },
    /// Let somebody change their name, or no longer.
    AllowNaming {
        /// Whom.
        user: i32,
        /// Whether they may.
        is_allowed: bool,
    },
    /// Have somebody ask somebody else to be their friend.
    Befriend {
        /// Who asks.
        user: i32,
        /// Whom.
        other: i32,
    },
    /// Have somebody hear nothing more of somebody else.
    Ignore {
        /// Who.
        user: i32,
        /// Of whom.
        other: i32,
    },
    /// Give somebody rights in a room.
    GiveRights {
        /// Whom.
        user: i32,
        /// Where.
        room: i32,
    },
    /// Have there be an event in a room.
    Host(Box<Hosting>),
    /// Give somebody the room that a page of the shop stands for.
    SendRoom {
        /// Whom.
        user: i32,
        /// The page.
        page: i32,
    },
    /// Give somebody a room of their own that is like another.
    CopyRoom {
        /// Whom.
        user: i32,
        /// Which other.
        room: i32,
    },
    /// Have a wired box give somebody a prize.
    Raffle {
        /// Whom.
        user: i32,
        /// Which.
        item: i32,
    },
    /// Have somebody be in a guild.
    Admit {
        /// Whom.
        user: i32,
        /// In which.
        guild: i32,
        /// Whether they are to run it.
        runs_it: bool,
    },
    /// Have a room be somebody else's.
    HandOver {
        /// Which.
        room: i32,
        /// Whose.
        user: i32,
    },
    /// Call for help in somebody's name.
    Report(Report),
    /// Ban somebody.
    Ban {
        /// Whom.
        user: i32,
        /// For how many seconds.
        seconds: i32,
        /// Why.
        reason: String,
        /// How far it reaches.
        reach: Reach,
    },
    /// Lift the bans of somebody.
    Pardon(i32),
    /// Give somebody a rank.
    SetRank {
        /// Whom.
        user: i32,
        /// Which.
        rank: i32,
    },
    /// Add to somebody's respects.
    Respect {
        /// Whose.
        user: i32,
        /// By how much.
        by: Respects,
    },
    /// Change several things about somebody.
    Update {
        /// About whom.
        user: i32,
        /// What.
        to: Update,
    },
}

/// Somebody, by their number or their name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whom {
    /// By this number.
    Number(i32),
    /// By this name.
    Name(String),
}

/// A message at the side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    /// What sort of message it is.
    pub key: String,
    /// What is in it, by name. `None` when something is said to be nothing at all, which cannot be shown.
    pub details: Option<Vec<(&'static str, String)>>,
}

/// A call for help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Who makes it, and what they are called.
    pub sender: (i32, String),
    /// Whom it is about.
    pub reported: (i32, String),
    /// The room it is about, or 0.
    pub room: i32,
    /// What it says.
    pub text: String,
}

/// So many respects more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Respects {
    /// They have given.
    pub given: i32,
    /// They have received.
    pub received: i32,
    /// They have left to give today.
    pub left: i32,
}

/// What changes about somebody. What is `None` stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Update {
    /// How many achievement points they get.
    pub score: i32,
    /// Whether nobody may follow them.
    pub blocks_following: Option<bool>,
    /// Whether nobody may ask to be their friend.
    pub blocks_requests: Option<bool>,
    /// Whether nobody may ask them to a room.
    pub blocks_invites: Option<bool>,
    /// Whether chat is drawn the old way for them.
    pub old_chat: Option<bool>,
    /// Whether the room stays put when they walk.
    pub still_camera: Option<bool>,
    /// What they look like.
    pub figure: Option<String>,
}

/// Whether there is nothing in a text but letters, digits and these.
pub(super) fn is_plain(text: &str, more: &[char]) -> bool {
    text.chars()
        .all(|sign| sign.is_ascii_alphanumeric() || more.contains(&sign))
}

/// Whether something can be given that often.
pub(super) fn granted(amount: i32, least: i32, what: &str, most: i32) -> Result<(), Reply> {
    if amount < least {
        Err(Reply::refused(format!("invalid {what}")))
    } else if amount > most {
        Err(Reply::refused(format!("{what} exceeds rcon grant ceiling")))
    } else {
        Ok(())
    }
}

/// Something of which somebody gets more or less.
#[derive(Clone, Copy)]
enum Sort {
    Credits,
    Pixels,
    Points,
}

fn pay(data: &mut Data<'_>, sort: Sort, is_taken: bool, care: &RconCare) -> Result<Order, Reply> {
    let (field, fault) = match sort {
        Sort::Credits => ("credits", "invalid credits"),
        Sort::Pixels => ("pixels", "invalid pixels"),
        Sort::Points => ("points", "invalid points"),
    };
    let user = data.user();
    let amount = data.positive(field, fault);
    let currency = match sort {
        Sort::Credits => Currency::CREDITS,
        Sort::Pixels => Currency::DUCKETS,
        Sort::Points => {
            let kind = data.number("type", 0);
            data.insist(kind >= 0, "type", "invalid currency type");
            Currency::new(kind)
        }
    };
    data.verdict()?;
    granted(amount, 1, field, care.most_given)?;

    let kind = currency.get();
    let (reason, name) = match (sort, is_taken) {
        (Sort::Credits, false) => ("rcon.givecredits", format!("rcon:credits:{user}")),
        (Sort::Pixels, false) => ("rcon.givepixels", format!("rcon:pixels:{user}")),
        (Sort::Points, false) => ("rcon.givepoints", format!("rcon:currency:{user}:{kind}")),
        (Sort::Credits, true) => ("rcon.takecredits", format!("rcon:takecredits:{user}")),
        (_, true) => ("rcon.takepoints", format!("rcon:takepoints:{user}:{kind}")),
    };
    let signed = if is_taken {
        amount.saturating_neg()
    } else {
        amount
    };
    let grant = Booking::grant(user, currency, signed, reason);
    Ok(Order::Pay(Booking {
        name: Name::New(name, String::new()),
        // Nobody of the hotel's.
        by: None,
        what: match (sort, is_taken) {
            (_, false) => grant.what,
            (Sort::Credits, true) => "rcon_credit_take",
            (_, true) => "rcon_currency_take",
        },
        ..grant
    }))
}

fn bubble(data: &mut Data<'_>, user: Option<i32>) -> Result<Order, Reply> {
    let key = "bubble_key";
    let signs = ['_', '.', '-'];
    let name = data.short(key, Some(""), 64, "invalid bubble");
    let name = name.unwrap_or_default();
    data.insist(
        !name.is_empty() && is_plain(&name, &signs),
        key,
        "invalid bubble",
    );
    let text = data.short("message", Some(""), LONG, "invalid message");
    let link = data.link("url", "invalid url");
    let link_text = data.short("url_message", Some(""), 256, "invalid url title");
    let title = data.short("title", Some(""), 256, "invalid title");
    let display = data.short("display_type", Some(""), 32, "invalid display");
    let is_right = display.as_deref().is_none_or(|it| is_plain(it, &signs));
    data.insist(is_right, "display_type", "invalid display");
    let image = data.short("image", Some(""), 2048, "invalid image");
    data.verdict()?;

    // The order in which the emulator comes to write them.
    let details = [
        ("linkTitle", link_text),
        ("image", image),
        ("display", display),
        ("linkUrl", link),
        ("message", text),
        ("title", title),
    ];
    let details = details
        .into_iter()
        .map(|(name, detail)| Some((name, detail?)))
        .collect::<Option<Vec<_>>>();
    let details = details.map(|mut details| {
        details.retain(|(_, detail)| !detail.is_empty());
        details
    });
    Ok(Order::Bubble(user, Bubble { key: name, details }))
}

/// Where a picture is that is to be shown large. `None` when that is no picture.
#[must_use]
pub fn picture(named: &str, folder: &str) -> Option<String> {
    const LONGEST: usize = 512;
    let name = trim(named);
    if name.is_empty() || name.encode_utf16().count() > LONGEST {
        return None;
    }
    let address = name
        .strip_prefix("http://")
        .or_else(|| name.strip_prefix("https://"));
    let is_odd = |sign: char| {
        matches!(
            sign,
            ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '"' | '\'' | '<' | '>'
        )
    };
    let is_address = address.is_some_and(|rest| !rest.is_empty() && !rest.contains(is_odd));
    let variable = name
        .strip_prefix("${")
        .and_then(|rest| rest.split_once('}'));
    let is_variable = variable.is_some_and(|(variable, rest)| {
        !variable.is_empty()
            && is_plain(variable, &['_', '.'])
            && is_plain(rest, &['_', '.', '/', '%', '-'])
    });
    if is_address || is_variable {
        return Some(name.to_owned());
    }
    let begins_well = !name.starts_with(['.', '/', '-']);
    if !begins_well || !is_plain(name, &['_', '.', '/', '-']) || name.contains("..") {
        return None;
    }
    let folder = trim(folder);
    let slash = if folder.is_empty() || folder.ends_with('/') {
        ""
    } else {
        "/"
    };
    let file = name.rsplit('/').next().unwrap_or(name);
    let ending = if file.contains('.') { "" } else { ".png" };
    Some(format!(
        "${{image.library.url}}{folder}{slash}{name}{ending}"
    ))
}

fn popup(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let user = data.number("user_id", 0);
    data.insist(user >= 0, "user_id", "invalid user");
    let named = data.words("image", 512, "invalid image");
    data.verdict()?;
    let picture = picture(&named, &care.popup_folder);
    let picture = picture.ok_or_else(|| Reply::refused("invalid image"))?;
    Ok(Order::Popup { user, picture })
}

fn say(data: &mut Data<'_>) -> Result<Order, Reply> {
    let voice = data.words("type", 16, "invalid type").to_lowercase();
    let user = data.user();
    let bubble = data.number("bubble_id", -1);
    let text = data.words("message", 512, "invalid message");
    data.verdict()?;
    let bubble = (bubble != -1).then_some(bubble);
    Ok(Order::Say {
        user,
        voice,
        bubble,
        text,
    })
}

fn type_line(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let user = data.user();
    let line = data.words("command", 512, "invalid command");
    data.verdict()?;
    let line = trim(&line);
    if !line.starts_with(':') || line.encode_utf16().count() > care.typing.longest {
        return Err(Reply::refused("invalid command"));
    }
    let line = line.to_owned();
    Ok(Order::Type { user, line })
}

fn silence(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let user = data.user();
    let seconds = data.number("duration", 0);
    data.insist(seconds >= 0, "duration", "invalid duration");
    data.verdict()?;
    if seconds > care.longest_mute {
        let most = care.longest_mute;
        return Err(Reply::refused(format!(
            "duration must be between 0 and {most} seconds"
        )));
    }
    Ok(Order::Silence { user, seconds })
}

fn report(data: &mut Data<'_>) -> Result<Order, Reply> {
    let sender = data.positive("sender_id", "invalid sender");
    let sender_name = data.words("sender_username", 64, "invalid sender username");
    let reported = data.positive("reported_id", "invalid reported user");
    let name = "reported_username";
    let reported_name = data.words(name, 64, "invalid reported username");
    let room = data.number("reported_room_id", 0);
    data.insist(room >= 0, "reported_room_id", "invalid room");
    let text = data.words("message", LONG, "invalid message");
    data.verdict()?;
    Ok(Order::Report(Report {
        sender: (sender, sender_name),
        reported: (reported, reported_name),
        room,
        text,
    }))
}

fn ban(data: &mut Data<'_>) -> Result<Order, Reply> {
    let user = data.user();
    let fault = "duration must be a positive number of seconds";
    let seconds = data.positive("duration", fault);
    let fault = "reason must be at most 200 characters";
    let reason = data.short("reason", None, 200, fault).unwrap_or_default();
    let reach = data.text("type", None).unwrap_or_default();
    data.verdict()?;
    let reach = match trim(&reach).to_lowercase().as_str() {
        "" | "account" => Reach::Account,
        "ip" => Reach::Address,
        "machine" => Reach::Machine,
        "super" => Reach::Everything,
        _ => {
            return Err(Reply::refused(
                "type must be one of: account, ip, machine, super",
            ));
        }
    };
    Ok(Order::Ban {
        user,
        seconds,
        reason: trim(&reason).to_owned(),
        reach,
    })
}

fn set_rank(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let user = data.user();
    let rank = data.positive("rank", "invalid rank");
    data.verdict()?;
    if rank > care.highest_rank {
        return Err(Reply::refused("rank exceeds rcon ceiling"));
    }
    Ok(Order::SetRank { user, rank })
}

fn respect(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let user = data.number("user_id", 0);
    let by = Respects {
        given: data.number("respect_given", 0),
        received: data.number("respect_received", 0),
        left: data.number("daily_respects", 0),
    };
    data.verdict()?;
    if user <= 0 {
        return Err(Reply::refused("invalid user"));
    }
    granted(by.given, 0, "respect_given", care.most_given)?;
    granted(by.received, 0, "respect_received", care.most_given)?;
    granted(by.left, 0, "daily_respects", care.most_given)?;
    if by == Respects::default() {
        return Err(Reply::refused("no respect grant provided"));
    }
    Ok(Order::Respect { user, by })
}

fn update(data: &mut Data<'_>, care: &RconCare) -> Result<Order, Reply> {
    let mut switch = |name: &'static str, fault: &'static str| {
        let to = data.number(name, -1);
        data.insist((-1..=1).contains(&to), name, fault);
        (to != -1).then_some(to == 1)
    };
    let blocks_following = switch("block_following", "invalid block_following");
    let blocks_requests = switch("block_friendrequests", "invalid block_friendrequests");
    let blocks_invites = switch("block_roominvites", "invalid block_roominvites");
    let old_chat = switch("old_chat", "invalid old_chat");
    let still_camera = switch("block_camera_follow", "invalid block_camera_follow");
    let user = data.user();
    let score = data.number("achievement_score", 0);
    data.insist(score >= 0, "achievement_score", "invalid achievement score");
    let figure = data.short("look", Some(""), 256, "invalid look");
    let is_right = figure.as_deref().is_none_or(|it| is_plain(it, &['.', '-']));
    data.insist(is_right, "look", "invalid look");
    // It is read, but nothing comes of it.
    data.flag("strip_unredeemed_clothing");
    data.verdict()?;
    if score > care.most_score {
        return Err(Reply::refused("invalid achievement score"));
    }
    let figure = figure.ok_or_else(Reply::failed)?;
    let to = Update {
        score,
        blocks_following,
        blocks_requests,
        blocks_invites,
        old_chat,
        still_camera,
        figure: (!figure.is_empty()).then_some(figure),
    };
    Ok(Order::Update { user, to })
}

/// What two people have to do with each other.
fn pair(data: &mut Data<'_>, other: &'static str) -> Result<(i32, i32), Reply> {
    let user = data.user();
    let other = data.positive(other, "invalid target");
    data.verdict()?;
    Ok((user, other))
}

/// Somebody and a room.
fn in_room(data: &mut Data<'_>) -> Result<(i32, i32), Reply> {
    let user = data.user();
    let room = data.positive("room_id", "invalid room");
    data.verdict()?;
    Ok((user, room))
}

/// An event in a room. Of what is wrong with it the emulator says another thing first when a text is far too long.
fn event(data: &mut Data<'_>) -> Result<Hosting, Reply> {
    const LONG_FROM_SITE: usize = 256;
    let user = data.user();
    let room = data.positive("room_id", "invalid room");
    let title = data.short("title", None, LONG_FROM_SITE, "invalid title");
    let text = data.short(
        "description",
        Some(""),
        LONG_FROM_SITE,
        "invalid description",
    );
    let category = data.number("category_id", 1);
    let times = data.number("amount", 1);
    data.verdict()?;
    let fits = |text: &str| text.encode_utf16().count() <= LONGEST_FROM_SITE;
    let title = strip(title.as_deref().unwrap_or_default()).to_owned();
    if title.is_empty() || !fits(&title) {
        return Err(Reply::refused("invalid title"));
    }
    let text = strip(text.as_deref().unwrap_or_default()).to_owned();
    if !fits(&text) {
        return Err(Reply::refused("invalid description"));
    }
    if times <= 0 {
        return Err(Reply::refused("invalid amount"));
    }
    if times > MOST_TIMES {
        return Err(Reply::refused("amount exceeds rcon grant ceiling"));
    }
    Ok(Hosting {
        user,
        room,
        title,
        text,
        category,
        lasts: LASTS.saturating_mul(times.into()),
        credits: 0,
        points: 0,
        currency: Currency::CREDITS,
        badge: None,
    })
}

/// What only says a little.
fn short_order(key: &str, data: &mut Data<'_>) -> Option<Result<Order, Reply>> {
    let read_again = |subject| Ok(Order::ReadAgain(Reading::unasked(subject)));
    let order = match key {
        "updatecatalog" => read_again(Subject::Assortment),
        "updateitems" => read_again(Subject::Furniture),
        "updatesoundboard" => read_again(Subject::Pads),
        "updatewheel" => read_again(Subject::Wheel),
        "updatewordfilter" => read_again(Subject::Words),
        "reloadcontent" => {
            let what = data.words("target", usize::MAX, "target is required");
            let named = data.verdict().and_then(|()| Reading::named(&what));
            named.map(Order::ReadAgain)
        }
        "housekeeping" => Errand::read(data).map(Order::KeepHouse),
        "alertuser" => {
            let user = data.user();
            let text = data.words("message", LONG, "invalid message");
            data.verdict().map(|()| Order::Alert { user, text })
        }
        "staffalert" => {
            let text = data.words("message", LONG, "invalid message");
            data.verdict().map(|()| Order::AlertStaff(text))
        }
        "hotelalert" => {
            let text = data.words("message", LONG, "invalid message");
            let link = data.link("url", "invalid url");
            let link = data.verdict().and_then(|()| link.ok_or_else(Reply::failed));
            link.map(|link| Order::AlertAll { text, link })
        }
        "disconnect" => {
            let user = data.number("user_id", -1);
            let name = data.text("username", None);
            let name = name.filter(|name| !is_blank(name));
            let whom = match (user, name) {
                (1.., _) => Ok(Whom::Number(user)),
                (_, Some(name)) => Ok(Whom::Name(name)),
                _ => Err(Reply::new(super::Outcome::NoUser, "")),
            };
            data.verdict().and(whom).map(Order::ShowOut)
        }
        "forwarduser" => in_room(data).map(|(user, room)| Order::Forward { user, room }),
        "giveroomrights" => in_room(data).map(|(user, room)| Order::GiveRights { user, room }),
        "giveroom" => in_room(data).map(|(user, room)| Order::CopyRoom { user, room }),
        "giveroomad" => event(data).map(|hosting| Order::Host(Box::new(hosting))),
        "sendroombundle" => {
            let page = data.positive("catalog_page", "invalid catalog page");
            let user = data.user();
            data.verdict().map(|()| Order::SendRoom { user, page })
        }
        "givewiredreward" => {
            let user = data.user();
            let item = data.positive("wired_item_id", "invalid wired item");
            data.verdict().map(|()| Order::Raffle { user, item })
        }
        "givegroupmembership" => {
            let runs_it = data.flag("admin");
            let guild = data.positive("group_id", "invalid group");
            let user = data.user();
            data.verdict().map(|()| Order::Admit {
                user,
                guild,
                runs_it,
            })
        }
        "changeroomowner" => {
            // It is read, but the hotel knows better what they are called.
            data.text("username", None);
            in_room(data).map(|(user, room)| Order::HandOver { room, user })
        }
        "stalkuser" => pair(data, "follow_id").map(|(user, other)| Order::Follow { user, other }),
        "friendrequest" => match pair(data, "target_id") {
            Ok((user, other)) if user == other => Err(Reply::refused("cannot friend self")),
            pair => pair.map(|(user, other)| Order::Befriend { user, other }),
        },
        "ignoreuser" => match pair(data, "target_id") {
            Ok((user, other)) if user == other => Err(Reply::refused("cannot ignore self")),
            pair => pair.map(|(user, other)| Order::Ignore { user, other }),
        },
        "setmotto" => {
            let user = data.user();
            let motto = data.short("motto", None, 127, "invalid motto");
            data.insist(motto.is_some(), "motto", "invalid motto");
            let motto = motto.unwrap_or_default();
            data.verdict().map(|()| Order::SetMotto { user, motto })
        }
        "changeusername" => {
            let user = data.user();
            let is_allowed = data.flag("canChange");
            let allow = Order::AllowNaming { user, is_allowed };
            data.verdict().map(|()| allow)
        }
        "unbanuser" => {
            let user = data.user();
            data.verdict().map(|()| Order::Pardon(user))
        }
        _ => return None,
    };
    Some(order)
}

/// Filling a room, or something about one that is filled.
fn stress(key: &str, data: &mut Data<'_>, limits: &StressLimits) -> Result<Order, Reply> {
    let room = data.positive("room_id", "invalid room");
    if key != "stressstart" {
        data.verdict()?;
        return Ok(if key == "stressstop" {
            Order::EmptyFilled(room)
        } else {
            Order::TellOfFilled(room)
        });
    }
    let profile = data.text("profile", None);
    let mut count = |name, fault| {
        let count = data.number(name, 0);
        data.insist(count >= 0, name, fault);
        u32::try_from(count).unwrap_or_default()
    };
    let scenario = Scenario {
        room,
        bots: count("bots", "invalid bot count"),
        items: count("items", "invalid item count"),
        rollers: count("rollers", "invalid roller count"),
        stacks: count("wired_stacks", "invalid wired stack count"),
        events: count("wired_events_per_second", "invalid wired event rate"),
        lines: count("chat_per_second", "invalid chat rate"),
        seconds: count("duration_seconds", "invalid duration"),
        item: i32::try_from(count("item_id", "invalid item id")).unwrap_or_default(),
        seed: data.long("seed"),
        movement: data.flag("movement"),
    };
    data.verdict()?;
    let scenario = match profile.filter(|name| !is_blank(name)) {
        None => scenario,
        Some(name) => Profile::named(&name)
            .ok_or_else(|| Reply::refused("profile must be small, medium, or large"))?
            .fill(scenario),
    };
    limits.admit(&scenario).map_err(Reply::refused)?;
    Ok(Order::Fill(scenario))
}

impl Order {
    /// Every name of something the hotel can be asked to do.
    pub const KEYS: [&'static str; 67] = [
        "alertuser",
        "banuser",
        "changeroomowner",
        "changeusername",
        "disconnect",
        "epicpopup",
        "executecommand",
        "forwarduser",
        "friendrequest",
        "giveachievement",
        "giveachievementscore",
        "givebadge",
        "givebadgedisplay",
        "givebot",
        "givecatalogitem",
        "givechatstyle",
        "givecollectible",
        "givecredits",
        "giveeffect",
        "givefurni",
        "givegroupmembership",
        "givehabbicon",
        "givemarketplacetokens",
        "givenickicon",
        "givepet",
        "givepetitem",
        "givepixels",
        "givepoints",
        "giveprefix",
        "giverecipe",
        "giverespect",
        "giverewardtrackpoints",
        "giveroom",
        "giveroomad",
        "giveroomrights",
        "givetemporaryrank",
        "givetrophy",
        "giveuserclothing",
        "givewheelspins",
        "givewiredreward",
        "hotelalert",
        "housekeeping",
        "ignoreuser",
        "imagealertuser",
        "imagehotelalert",
        "modifysubscription",
        "livecamticket",
        "modticket",
        "muteuser",
        "progressachievement",
        "reloadcontent",
        "sendgift",
        "sendroombundle",
        "setmotto",
        "setrank",
        "staffalert",
        "stalkuser",
        "takecredits",
        "takepoints",
        "talkuser",
        "unbanuser",
        "updatecatalog",
        "updateitems",
        "updatesoundboard",
        "updateuser",
        "updatewheel",
        "updatewordfilter",
    ];

    /// What it can be asked as well, where a hotel has it said that rooms may be [filled](crate::stress).
    pub const STRESS_KEYS: [&'static str; 3] = ["stressstart", "stressstatus", "stressstop"];

    /// All that this hotel can be asked.
    pub fn keys(care: &RconCare) -> impl Iterator<Item = &'static str> {
        let more = care.stress.map(|_| Self::STRESS_KEYS);
        Self::KEYS.into_iter().chain(more.into_iter().flatten())
    }

    /// What this is that is asked, with what comes with it.
    ///
    /// # Errors
    ///
    /// What to answer, if it is nothing the hotel can do.
    pub fn read(key: &str, data: &Value, care: &RconCare) -> Result<Self, Reply> {
        let key = plain(key);
        if !Self::keys(care).any(|known| known == key) {
            return Err(Reply::refused("unknown command"));
        }
        let fields = match data {
            Value::Object(fields) => fields,
            Value::Null => return Err(Reply::refused("invalid payload")),
            _ => return Err(Reply::failed()),
        };
        let mut data = Data::new(fields);
        if let Some(order) = short_order(&key, &mut data) {
            return order;
        }
        let data = &mut data;
        if let Some(limits) = care
            .stress
            .as_ref()
            .filter(|_| Self::STRESS_KEYS.contains(&key.as_str()))
        {
            return stress(&key, data, limits);
        }
        match key.as_str() {
            "imagehotelalert" => bubble(data, None),
            "imagealertuser" => {
                let user = data.user();
                bubble(data, Some(user))
            }
            "epicpopup" => popup(data, care),
            "talkuser" => say(data),
            "livecamticket" => {
                let user = data.number("user_id", 0);
                data.insist(user > 0, "user_id", "invalid user");
                data.verdict().map(|()| Self::Film(user))
            }
            "executecommand" => type_line(data, care),
            "givecredits" => pay(data, Sort::Credits, false, care),
            "givepixels" => pay(data, Sort::Pixels, false, care),
            "givepoints" => pay(data, Sort::Points, false, care),
            "takecredits" => pay(data, Sort::Credits, true, care),
            "takepoints" => pay(data, Sort::Points, true, care),
            "muteuser" => silence(data, care),
            "modticket" => report(data),
            "banuser" => ban(data),
            "setrank" => set_rank(data, care),
            "giverespect" => respect(data, care),
            "updateuser" => update(data, care),
            key => gift::read(key, data, care)
                .unwrap_or_else(|| Err(Reply::refused("unknown command"))),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use octane_game::Scenario;
    use serde_json::json;

    use super::{Order, picture};
    use crate::house::Settings;
    use crate::rcon::{RconCare, Reply};
    use crate::stress::{Profile, StressLimits};

    #[test]
    fn every_name_is_one_of_something() {
        let care = RconCare::default();
        for key in Order::KEYS {
            let read = Order::read(key, &json!({}), &care);
            assert_ne!(read, Err(Reply::refused("unknown command")), "{key}");
        }
    }

    #[test]
    fn rooms_are_only_filled_where_the_hotel_says_so() {
        let mut care = RconCare::default();
        let ask = |care: &RconCare, data| Order::read("stressstart", &data, care);
        let unknown = Err(Reply::refused("unknown command"));
        assert_eq!(ask(&care, json!({"room_id": 1, "bots": 1})), unknown);

        let settings = [("stress.enabled".to_owned(), "1".to_owned())];
        care.stress = StressLimits::read(&Settings::new(settings.into()));
        let refused = |data| ask(&care, data).unwrap_err();
        for (data, why) in [
            (json!({"bots": -1}), "invalid bot count"),
            (json!({}), "invalid room"),
            (
                json!({"room_id": 1, "wired_stacks": -1}),
                "invalid wired stack count",
            ),
            (
                json!({"room_id": 1, "profile": "huge"}),
                "profile must be small, medium, or large",
            ),
            (
                json!({"room_id": 1, "bots": 5001}),
                "bots must be between 0 and 5000",
            ),
        ] {
            assert_eq!(refused(data), Reply::refused(why));
        }
        let seed = i64::MIN;
        let data = json!({
            "room_id": 1, "profile": " Small ", "bots": 7, "seed": seed, "item_id": 3, "movement": true,
        });
        let wanted = Scenario {
            room: 1,
            item: 3,
            seed,
            movement: true,
            ..Profile::Small.fill(Scenario::default())
        };
        assert_eq!(ask(&care, data), Ok(Order::Fill(wanted)));
        let stop = Order::read("stress_stop", &json!({"room_id": 4}), &care);
        assert_eq!(stop, Ok(Order::EmptyFilled(4)));
        assert_eq!(Order::keys(&care).count(), 70);
    }

    #[test]
    fn of_all_that_is_wrong_the_first_in_the_alphabet_is_said() {
        let care = RconCare::default();
        let read = |data| Order::read("Alert_User", &data, &care);
        assert_eq!(read(json!({})), Err(Reply::refused("invalid message")));
        let text = json!({"user_id": "0", "message": "hi"});
        assert_eq!(read(text), Err(Reply::refused("invalid user")));
        let garbled = json!({"user_id": [], "message": ""});
        assert_eq!(read(garbled), Err(Reply::failed()));
    }

    #[test]
    fn a_picture_is_looked_for_where_pictures_are() {
        let shown = |name| picture(name, "popups");
        let here = |file: &str| Some(format!("${{image.library.url}}popups/{file}"));
        assert_eq!(shown(" cake "), here("cake.png"));
        assert_eq!(shown("a.b/cake"), here("a.b/cake.png"));
        assert_eq!(shown("cake.gif"), here("cake.gif"));
        assert_eq!(shown("https://x/y"), Some("https://x/y".to_owned()));
        assert_eq!(shown("${a.b}c"), Some("${a.b}c".to_owned()));
        for odd in ["../cake", "/cake", "https://", "https://a b", "${}c", "a?b"] {
            assert_eq!(shown(odd), None, "{odd}");
        }
    }
}
