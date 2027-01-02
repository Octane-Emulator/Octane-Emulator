//! The house rules: what the hotel's settings say.
//!
//! They are the reference implementation's, in the same table under the same names and with the same
//! defaults, so a hotel keeps the ones it has.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::placing::Limits as FurnitureLimits;
use octane_game::furniture::wired::{
    AdvertLimits, FormLimits, GiftLimits, Lastings, TableLimits, Wardrobe,
};
use octane_game::room::bot::Serving;
use octane_game::room::pet::Temper;
use octane_game::{
    AlertLooks, BanzaiRules, FeatRules, FreezeRules, GravityRules, IdleChoice, IdleRules,
    LinkRules, LookLimits, MonitorRules, MusicRules, PlantRules, Rests, Tells, mystery_colour,
};
use octane_net::{Origins, Proxies, RateLimitConfig};
use octane_photo::{Limits as SceneLimits, Places};
use octane_session::{Limits, release};

use crate::bot::{BotCare, PatterLimits};
use crate::calendar::CalendarCare;
use crate::camera::darkroom::DarkroomCare;
use crate::camera::fetch::FetchCare;
use crate::camera::{CameraCare, Mode};
use crate::chat::{Etiquette, FloodRules, OnFlood};
use crate::chest::ChestCare;
use crate::club::ClubCare;
use crate::club::payday::Payday;
use crate::collectible::CollectorCare;
use crate::composer::ComposerCare;
use crate::date::DateFormat;
use crate::earnings::EarningsCare;
use crate::event::EventCare;
use crate::friend::FriendCare;
use crate::front::FrontCare;
use crate::furniture::drawing::Drawings;
use crate::gamedata::{GamedataCare, Usual};
use crate::guide::GuideCare;
use crate::guild::GuildCare;
use crate::guild::painter::PainterCare;
use crate::habits::Habits;
use crate::housekeeping::maintenance::{Maintenance, USUAL_MESSAGE};
use crate::likeness::AlbumCare;
use crate::livecam::LivecamCare;
use crate::looks::LooksCare;
use crate::market::{CollectibleCare, MarketCare};
use crate::mention::MentionCare;
use crate::moderation::WatchCare;
use crate::naming::NamingCare;
use crate::navigator::{EventCategory, ListMode, NavigatorCare, trim};
use crate::newcomer::NewcomerCare;
use crate::pet::PetCare;
use crate::profile::ProfileCare;
use crate::purse::{Currency, MoneyCare, Payout, Source};
use crate::raid::RaidCare;
use crate::rcon::RconCare;
use crate::reception::ReceptionCare;
use crate::reception::care::Secret;
use crate::recycler::RecyclerCare;
use crate::reporting::Reports;
use crate::respect::RespectCare;
use crate::returning::ReturnCare;
use crate::room::RoomRecord;
use crate::room::drawing::Bounds;
use crate::room::estate::EstateCare;
use crate::shop::{Discount, ShopCare};
use crate::soundboard::{FolderCare, LONGEST_PAUSE};
use crate::sundry::SundryCare;
use crate::trade::TradeCare;
use crate::translation::TranslationCare;
use crate::video::YouTube;
use crate::website::WebsiteCare;
use crate::wheel::WheelCare;
use crate::wired::WiredCare;
use crate::wired::progress::Policy;

/// The settings, by their names. One that is missing or cannot be read has its default.
#[derive(Debug, Clone, Default)]
pub struct Settings(HashMap<String, String>);

impl Settings {
    /// These settings.
    #[must_use]
    pub const fn new(settings: HashMap<String, String>) -> Self {
        Self(settings)
    }

    /// The address to listen on.
    #[must_use]
    pub fn bind(&self) -> String {
        let host = self.text("ws.host", "0.0.0.0");
        format!("{host}:{}", self.number::<u16>("ws.port", 2096))
    }

    pub(crate) fn text(&self, name: &str, default: &str) -> String {
        self.0.get(name).map_or(default, String::as_str).to_owned()
    }

    pub(crate) fn number<T: FromStr>(&self, name: &str, default: T) -> T {
        self.read(name, default, |text| text.parse().ok())
    }

    pub(crate) fn flag(&self, name: &str, default: bool) -> bool {
        self.read(name, default, |text| {
            match text.to_ascii_lowercase().as_str() {
                "1" | "true" => Some(true),
                "0" | "false" => Some(false),
                _ => None,
            }
        })
    }

    /// The settings that begin with this, each with the name that comes after it.
    pub(crate) fn named<'a>(&'a self, start: &'a str) -> impl Iterator<Item = (String, &'a str)> {
        let names = self.0.keys();
        names.filter_map(move |setting| {
            let name = setting.strip_prefix(start)?;
            Some((name.to_owned(), setting.as_str()))
        })
    }

    /// Numbers with a `;` between each and the next. What is no number is left out.
    pub(crate) fn numbers(&self, name: &str, default: &str) -> Vec<i32> {
        self.text(name, default)
            .split(';')
            .filter_map(|number| number.trim().parse().ok())
            .collect()
    }

    pub(crate) fn read<T>(&self, name: &str, default: T, read: impl Fn(&str) -> Option<T>) -> T {
        let Some(text) = self.0.get(name).map(|text| text.trim()) else {
            return default;
        };
        read(text).unwrap_or_else(|| {
            tracing::warn!(name, text, "a setting cannot be read, and has its default");
            default
        })
    }
}

/// The most Links something may come through because of what was sent through the first, whatever is set.
const MOST_HOPS: u32 = 10;

/// The most that may go through the Links of a room in a second.
const MOST_PARCELS: u32 = 1_000;

/// What may be put up behind rooms.
#[derive(Debug, Clone, Default)]
pub struct AdvertCare {
    /// The hosts pictures may come from, with a comma between each and the next. Nothing is any.
    pub hosts: String,
    /// Whether addresses stay `https`, rather than being made `http`.
    pub keeps_https: bool,
}

/// How a sort of furniture talks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkManner {
    /// The number of its last line. The first is number 0.
    pub lines: i32,
    /// The bubble it talks in.
    pub bubble: i32,
}

/// How high anything in a room may stand.
const HIGHEST: i32 = 80;

/// What may be written on the notes on the walls.
#[derive(Debug, Clone, Default)]
pub struct NoteCare {
    /// How long it may be.
    pub longest: usize,
    /// What stands above it on one that is left at a pole, or nothing: `%username%` and `%timestamp%` are filled in, and
    /// `\\r` begins a new line.
    pub heading: String,
}

/// What the hotel's settings come to.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and named after what it does"
)]
pub struct House {
    /// The client releases it is open to; see [`release`].
    pub releases: String,
    /// The web pages it is open to.
    pub origins: Origins,
    /// The proxies in front of it.
    pub proxies: Proxies,
    /// How much one visitor may ask of it.
    pub limits: Limits,
    /// From how long on it is reported that a room takes long over a cycle.
    pub slow_cycle: Duration,
    /// How long a connection may be silent that is not the game's yet.
    pub web_patience: Duration,
    /// How many of those one address may have, or 0 for as many as it likes.
    pub web_per_address: usize,
    /// How much a client may ask for in a second.
    pub pace: RateLimitConfig,
    /// Whether it is closed for maintenance when it opens, and what goes with that.
    pub maintenance: Maintenance,
    /// Whether nobody but those of the highest rank may use the staff's own window.
    pub is_locked_down: bool,
    /// Whether teleporters lead into rooms that are locked.
    pub teleporters_pass_locks: bool,
    /// Whether a dimmer may be set to colours the client does not have.
    pub lights_in_any_colour: bool,
    /// What may be written on notes.
    pub notes: NoteCare,
    /// What is reported to whoever runs it.
    pub reports: Reports,
    /// Whether those who look after the hotel can send packets of their own making to themselves.
    pub is_debugging: bool,
    /// Whether a crowd that does not exist can be brought into a room.
    pub brings_crowds: bool,
    /// Whether tickets stay good after they have been used.
    pub keeps_tickets: bool,
    /// The room somebody without one of their own starts in, or 0.
    pub home_room: i32,
    /// Whether people start in a room, rather than in front of the hotel.
    pub starts_in_a_room: bool,
    /// Whether the client shows its little notices.
    pub notices: bool,
    /// How many seconds people have to keep what they promise on a statue.
    pub promises_last: i32,
    /// Whether people become citizens and helpers in it.
    pub has_talents: bool,
    /// Whether trading has to be earned.
    pub trading_is_earned: bool,
    /// What is settled about respect.
    pub respect: RespectCare,
    /// How large the floor plans are that people draw.
    pub drawing: Bounds,
    /// What is settled about what people look like.
    pub looks: LooksCare,
    /// Which parts the window about somebody has.
    pub profiles: ProfileCare,
    /// The pictures people put on theirs.
    pub album: AlbumCare,
    /// What another name costs.
    pub naming: NamingCare,
    /// What is settled about people who are new.
    pub newcomers: NewcomerCare,
    /// What is settled about naming people in what is said.
    pub mentions: MentionCare,
    /// What people see who are in no room, and what everybody works for.
    pub front: Box<FrontCare>,
    /// The window in which people collect what they have earned.
    pub earnings: Arc<EarningsCare>,
    /// How lines of chat are translated.
    pub translation: TranslationCare,
    /// How rooms look out for raids.
    pub raids: RaidCare,
    /// What is settled about people making songs.
    pub composer: ComposerCare,
    /// What is settled about guardians.
    pub guides: GuideCare,
    /// Small things that have little to do with each other.
    pub sundry: SundryCare,
    /// The calendar with doors.
    pub calendar: CalendarCare,
    /// The livecam.
    pub livecam: LivecamCare,
    /// What clients are told of how things are here when they come in.
    pub customs: Customs,
    /// How much furniture fits in a room.
    pub furniture: FurnitureLimits,
    /// How many people a roller takes along at a time.
    pub rollers_carry: usize,
    /// How many seconds a pyramid stays as it is at most.
    pub pyramids_wait: usize,
    /// The colours of the box and the key that clients show somebody to look for. `None` is none.
    pub mystery_colours: [Option<&'static str>; 2],
    /// What there is to know of `YouTube`, for the screens in rooms.
    pub youtube: YouTube,
    /// What is settled about plants.
    pub plants: PlantRules,
    /// What tiles are worth in Battle Banzai.
    pub banzai: BanzaiRules,
    /// What is settled about Freeze.
    pub freeze: FreezeRules,
    /// Whether people keep on what the gate of a football team has nothing in place of.
    pub kits_keep_clothes: bool,
    /// What is settled about jukeboxes.
    pub music: MusicRules,
    /// For how many days somebody rents a space in a room.
    pub rent_days: i32,
    /// How long traps hold people, by their names and in milliseconds.
    pub traps: BTreeMap<String, u32>,
    /// How furniture talks that has something to say, by its name.
    pub talkers: BTreeMap<String, TalkManner>,
    /// How many squares away such furniture hears people.
    pub furniture_hears: i32,
    /// What is settled about what counts for people in rooms.
    pub feats: FeatRules,
    /// What is settled about the camera.
    pub camera: CameraCare,
    /// What is settled about the marketplace.
    pub market: MarketCare,
    /// What is settled about collectibles.
    pub collectibles: CollectorCare,
    /// For how many seconds the prizes of a reward track can be taken after its end.
    pub tracks_grace: i64,
    /// What it counts for to be in the club.
    pub club_achievement: String,
    /// The equipment to work out on, by name, on which one faces whichever way one likes.
    pub turns_freely: BTreeSet<String>,
    /// How many cycles somebody may have rollers rest between two turns.
    pub slowest_rollers: i32,
    /// What may be put up behind rooms.
    pub adverts: AdvertCare,
    /// From how far under the floor to how far above it people may pick a height to build at.
    pub building: (i32, i32),
    /// Where its drawings are.
    pub drawings: Drawings,
    /// How it deals with what clients know of furniture.
    pub gamedata: GamedataCare,
    /// Whether people can look for treasure.
    pub hides_treasure: bool,
    /// How it deals with people whose line drops.
    pub returning: ReturnCare,
    /// Small choices about how it treats people.
    pub habits: Habits,
    /// Whether people fall asleep and are sent out in rooms whose owner has not chosen that.
    pub minds_idlers: bool,
    /// Whether people leave public rooms by the door.
    pub opens_public_doors: bool,
    /// What clients are told of how high things stand.
    pub tells: Tells,
    /// Where the hotel is, for the time of day.
    pub timezone: String,
    /// How long people may do nothing in a room.
    pub idling: IdleRules,
    /// How high a step may be.
    pub max_step_height: f64,
    /// Whether people may step down further than they may climb.
    pub allows_falling: bool,
    /// Whether people may cut a corner between two squares that are both walled off.
    pub allows_tight_corners: bool,
    /// Whether somebody sent to a square that is taken walks up to it.
    pub approaches_the_taken: bool,
    /// For how many seconds people hold what they were given, or 0 for as long as they stay.
    pub hold_for: u32,
    /// How long a place in a full room is kept for whoever was next in line. No setting changes it.
    pub holds_places_for: Duration,
    /// How long a room is kept open that nobody has come into since it was opened for a program. It has to be less than
    /// the half a minute after which rooms close by themselves. No setting changes it.
    pub stays_open_for: Duration,
    /// The lowest rank that counts as staff.
    pub staff_from: i32,
    /// Whether people may know how the hotel is doing.
    pub shows_statistics: bool,
    /// What holds for chat.
    pub chat: Etiquette,
    /// What holds for bots.
    pub bots: BotCare,
    /// What holds for pets.
    pub pets: PetCare,
    /// What holds for wired boxes.
    pub wired: Box<WiredCare>,
    /// What holds for chests.
    pub chests: ChestCare,
    /// What holds for the navigator.
    pub navigator: NavigatorCare,
    /// How many rooms somebody may have.
    pub estate: EstateCare,
    /// What holds for friends.
    pub friends: FriendCare,
    /// What holds for money.
    pub money: MoneyCare,
    /// How its shop is run.
    pub shop: ShopCare,
    /// How events in rooms are gone about.
    pub events: EventCare,
    /// How the wheel of fortune is run.
    pub wheel: WheelCare,
    /// How the recycler is run.
    pub recycler: RecyclerCare,
    /// Where sounds for the soundboard are found.
    pub sounds: FolderCare,
    /// How groups are gone about.
    pub guilds: GuildCare,
    /// How it is looked after.
    pub watch: WatchCare,
    /// How the club is run.
    pub club: ClubCare,
    /// When and how the club pays people.
    pub payday: Payday,
    /// How people trade.
    pub trading: TradeCare,
    /// How web pages are received that somebody logs in on.
    pub reception: ReceptionCare,
    /// What the hotel's own website may have done.
    pub rcon: Box<RconCare>,
    /// The same over HTTP.
    pub website: WebsiteCare,
    /// What only the hotel has in the tags of a room.
    pub reserved_tags: Vec<String>,
}

/// What clients are told of how things are here when they come in, beside the words of [`MentionCare`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Customs {
    /// Where photos are found.
    pub photos: String,
    /// How long a line may be.
    pub line: i32,
    /// How long a motto.
    pub motto: i32,
    /// How long the name of a bot.
    pub bot: i32,
    /// And that of a pet.
    pub pet: i32,
}

impl Customs {
    fn read(settings: &Settings) -> Self {
        Self {
            photos: settings.text("camera.url", ""),
            line: settings.number("hotel.chat.max.length", 100),
            motto: settings.number("motto.max_length", 38),
            bot: settings.number("hotel.bot.max.namelength", 15),
            pet: settings.number("hotel.pets.name.length.max", 15),
        }
    }
}

fn estate(settings: &Settings) -> EstateCare {
    EstateCare {
        rooms: settings.number("hotel.users.max.rooms", 50),
        rooms_in_club: settings.number("hotel.users.max.rooms.hc", 75),
        favourites: settings.number("hotel.rooms.max.favorite", 30),
    }
}

impl House {
    /// The rules these settings make.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "it is a list of what is set, with a line for each"
    )]
    pub fn new(settings: &Settings) -> Self {
        Self {
            releases: settings.text("client.release.allowed", release::DEFAULT_ALLOWED),
            origins: Origins::parse(&settings.text("ws.whitelist", "localhost")),
            proxies: proxies(settings),
            limits: limits(settings),
            slow_cycle: Duration::from_millis(settings.number("room.cycle.slow_ms", 250).max(1)),
            web_patience: web_patience(settings),
            web_per_address: settings.number("ws.http.connections.per_ip", 32),
            pace: pace(settings),
            maintenance: maintenance(settings),
            is_locked_down: settings.text("housekeeping.lockdown", "0") == "1",
            reports: Reports::read(settings),
            is_debugging: settings.flag("debug.mode", false),
            brings_crowds: settings.flag("debug_load", false),
            keeps_tickets: settings.flag("debug_sso", false),
            home_room: settings.number("hotel.home.room", 0),
            starts_in_a_room: settings.flag("retro.style.homeroom", false),
            notices: settings.flag("bubblealerts.enabled", true),
            promises_last: promises_last(settings),
            has_talents: settings.flag("hotel.talenttrack.enabled", false),
            trading_is_earned: trading_is_earned(settings),
            shop: shop(settings),
            events: events(settings),
            wheel: wheel(settings),
            recycler: recycler(settings),
            sounds: sounds(settings),
            guilds: guilds(settings),
            watch: watch(settings),
            club: club(settings),
            payday: payday(settings),
            reception: ReceptionCare::new(settings),
            rcon: Box::new(RconCare::new(settings)),
            website: WebsiteCare::new(settings),
            trading: trading(settings),
            respect: RespectCare::read(settings),
            drawing: Bounds::read(settings),
            looks: LooksCare::read(settings),
            profiles: ProfileCare::read(settings),
            album: AlbumCare::read(settings),
            naming: NamingCare::read(settings),
            newcomers: NewcomerCare::read(settings),
            mentions: MentionCare::read(settings),
            front: Box::new(FrontCare::read(settings)),
            earnings: Arc::new(EarningsCare::read(settings)),
            raids: RaidCare::read(settings),
            composer: ComposerCare::read(settings),
            guides: GuideCare::read(settings),
            translation: TranslationCare::read(settings),
            sundry: SundryCare::read(settings),
            calendar: CalendarCare::read(settings),
            livecam: LivecamCare::read(settings),
            hides_treasure: settings.flag("hotel.treasurehunt.enabled", true),
            returning: ReturnCare::new(settings),
            habits: Habits::read(settings),
            minds_idlers: settings.flag("hotel.rooms.auto.idle", true),
            opens_public_doors: settings.flag("hotel.room.public.doortile.kick", false),
            tells: tells(settings),
            customs: Customs::read(settings),
            furniture: furniture_limits(settings),
            rollers_carry: settings.number("hotel.room.rollers.roll_avatars.max", 1),
            mystery_colours: mystery_colours(settings),
            youtube: YouTube::new(Secret(settings.text("youtube.apikey", ""))),
            plants: plants(settings),
            banzai: banzai(settings),
            freeze: freeze(settings),
            kits_keep_clothes: settings.flag("hotel.footballgate.keep.clothes.enabled", false),
            music: music(settings),
            rent_days: settings.number("hotel.rentablespace.days", 7),
            pyramids_wait: settings.number("pyramids.max.delay", 18),
            traps: traps(settings),
            talkers: talkers(settings),
            furniture_hears: settings.number("furniture.talking.range", 0),
            feats: feats(settings),
            club_achievement: settings.text("subscriptions.hc.achievement", "VipHC"),
            turns_freely: turns_freely(settings),
            slowest_rollers: settings.number("hotel.rollers.speed.maximum", 100),
            adverts: adverts(settings),
            building: building(settings),
            timezone: settings.text("hotel.timezone", "UTC"),
            idling: idling(settings),
            max_step_height: settings.number("pathfinder.step.maximum.height", 1.1),
            teleporters_pass_locks: settings.flag("hotel.teleport.locked.allowed", true),
            notes: notes(settings),
            lights_in_any_colour: !settings.flag("moodlight.color_check.enabled", true),
            allows_falling: settings.flag("pathfinder.step.allow.falling", true),
            allows_tight_corners: settings.flag("pathfinder.retro-style.diagonals", false),
            approaches_the_taken: settings.flag("pathfinder.occupied_goal.walk_adjacent", true),
            hold_for: settings.number("hotel.rooms.handitem.time", 10),
            holds_places_for: Duration::from_secs(30),
            stays_open_for: Duration::from_secs(25),
            staff_from: settings.number("commands.cmd_staffonline.min_rank", 2),
            shows_statistics: settings.flag("info.shown", true),
            chat: etiquette(settings),
            bots: bot_care(settings),
            pets: pet_care(settings),
            wired: Box::new(wired_care(settings)),
            chests: chest_care(settings),
            drawings: drawings(settings),
            gamedata: GamedataCare::read(settings),
            navigator: navigator_care(settings),
            money: money_care(settings),
            reserved_tags: reserved_tags(settings),
            estate: estate(settings),
            friends: friends(settings),
            tracks_grace: tracks_grace(settings),
            camera: camera(settings),
            market: market(settings),
            collectibles: collectibles(settings),
        }
    }
}

fn trading(settings: &Settings) -> TradeCare {
    TradeCare {
        is_open: settings.flag("hotel.trading.enabled", false),
        is_logged: settings.flag("hotel.log.trades", false),
        pays_out_credits: settings.flag("redeem.currency.trade", false),
        minds_blocks: settings.flag("hotel.blocked.users.refuse.contact.enabled", false),
        ..TradeCare::default()
    }
}

fn collectibles(settings: &Settings) -> CollectorCare {
    let flag = |name, otherwise| settings.flag(name, otherwise);
    CollectorCare {
        is_on: flag("hotel.collectibles.enabled", false),
        emeralds: Currency::new(settings.number("hotel.collectibles.currency.emerald", 1001)),
        silver: Currency::new(settings.number("hotel.collectibles.currency.silver", 1000)),
        delivers: flag("hotel.collectibles.deliver_items", true),
        step: settings.number("hotel.collectibles.level.xp_per_level", 1000),
        fee: settings
            .number("hotel.collectibles.transfer.fee_silver", 10)
            .max(0),
        mints: flag("hotel.collectibles.minting.enabled", true),
        redeems_emeralds: flag("hotel.collectibles.emerald_credit.enabled", true),
        has_outfits: flag("hotel.collectibles.avatars.enabled", true),
    }
}

fn market(settings: &Settings) -> MarketCare {
    let currency = settings.number("hotel.marketplace.currency", 0);
    MarketCare {
        is_open: settings.flag("hotel.marketplace.enabled", false),
        currency: if currency > 0 {
            Currency::new(currency)
        } else {
            Currency::CREDITS
        },
        takes_tokens: settings.flag("marketplace.tokens.enabled", false),
        token_price: settings.number("marketplace.tokens.price", 1).max(0),
        token_batch: settings.number("marketplace.tokens.amount", 5).max(1),
        has_private_offers: settings.flag("hotel.marketplace.private.enabled", false),
        only_to_friends: settings.flag("hotel.marketplace.private.friends_only", true),
        collectibles: CollectibleCare::new(
            settings.flag("hotel.marketplace.nft.enabled", false),
            (
                settings.number("hotel.marketplace.nft.price.min", 1),
                settings.number("hotel.marketplace.nft.price.max", 100_000),
            ),
            settings.number("hotel.marketplace.nft.offer.minutes", 10_080),
            settings.number("hotel.marketplace.nft.offers.max", 25),
            (
                settings.number("hotel.marketplace.nft.fee.percent", 5),
                settings.number("hotel.marketplace.nft.halftax.limit", 0),
            ),
            Currency::new(settings.number("hotel.collectibles.currency.emerald", 1001)),
        ),
    }
}

fn camera(settings: &Settings) -> CameraCare {
    // Below nothing, a setting is as good as missing.
    let or = |value: i32, otherwise: i32| if value < 0 { otherwise } else { value };
    CameraCare {
        mode: Mode::parse(&settings.text("camera.render.mode", "server")),
        credits: or(settings.number("camera.price.credits", 2), 2),
        points: or(settings.number("camera.price.points", 0), 0),
        currency: Currency::new(or(settings.number("camera.price.points.type", 5), 5)),
        publish_points: or(settings.number("camera.price.points.publish", 1), 1),
        publish_currency: Currency::new(or(
            settings.number("camera.price.points.publish.type", 5),
            5,
        )),
        publish_pause: i64::from(or(settings.number("camera.publish.delay", 180), 180)),
        pause: i64::from(or(settings.number("camera.render.delay", 15), 15)),
        article: settings.number("camera.item_id", 0),
        data: settings.text("camera.extradata", ""),
        address: settings.text("camera.url", "http://localhost/camera/"),
        photos: settings.text("imager.location.output.camera", "/public/camera/"),
        thumbnails: settings.text(
            "imager.location.output.thumbnail",
            "/public/camera/thumbnails/",
        ),
        entries: settings.number("camera.competition.daily.limit", 3).max(1),
        darkroom: darkroom(settings),
        painter: painter(settings),
    }
}

/// How the hotel makes photos itself. Nothing of it is taken further than is good for the hotel.
fn painter(settings: &Settings) -> PainterCare {
    let usual = PainterCare::default();
    PainterCare {
        is_on: settings.flag("imager.internal.enabled", false),
        parts: settings.text("imager.location.badgeparts", ""),
        folder: settings.text("imager.location.output.badges", ""),
        queue: settings.number("imager.badges.queue.size", usual.queue),
        fills_in: settings.flag("imager.badges.backfill", usual.fills_in),
    }
}

fn darkroom(settings: &Settings) -> DarkroomCare {
    const MEGABYTE: u64 = 1 << 20;
    let milliseconds = Duration::from_millis;
    let texture = settings.number("camera.render.limits.plane_texture_pixels", 4_194_304_i64);
    DarkroomCare {
        workers: settings
            .number("camera.render.workers", 2_usize)
            .clamp(1, 16),
        queue: settings
            .number("camera.render.queue", 16_usize)
            .clamp(1, 1024),
        patience: milliseconds(
            settings
                .number("camera.render.timeout_ms", 5000_u64)
                .clamp(250, 60_000),
        ),
        longest: settings
            .number("camera.render.limits.compressed_bytes", 65_536_usize)
            .clamp(1024, 2 << 20),
        longest_unpacked: settings
            .number("camera.render.limits.inflated_bytes", MEGABYTE)
            .clamp(4096, 16 * MEGABYTE),
        limits: SceneLimits {
            planes: settings
                .number("camera.render.limits.planes", 512_usize)
                .clamp(1, 1024),
            sprites: settings
                .number("camera.render.limits.sprites", 2048_usize)
                .clamp(1, 8192),
            filters: settings
                .number("camera.render.limits.filters", 16_usize)
                .min(64),
        },
        largest_texture: texture.clamp(1024, 16_000_000),
        checks_seal: settings.flag("camera.render.verify_checksum", true),
        most_skew: settings
            .number("camera.render.max_clock_skew_seconds", 0_i64)
            .max(0),
        places: places(settings),
        badge_parts: settings.text("imager.location.badgeparts", ""),
        fetching: settings
            .flag("camera.render.fetch.enabled", true)
            .then(|| fetching(settings)),
    }
}

/// Where the drawings are that photos are made of.
fn places(settings: &Settings) -> Places {
    let place = |place: String| {
        let place = place.trim();
        (!place.is_empty()).then(|| PathBuf::from(place))
    };
    let kept = settings.number("camera.render.cache_mb", 128_usize);
    let longest = settings.number("camera.render.assets.max_bundle_mb", 64_u64);
    Places {
        sprites: place(settings.text("camera.render.assets.sprites_dir", "")),
        overlays: place(settings.text("camera.render.assets.effects_dir", "")),
        furniture: place(settings.text("camera.render.assets.furniture_dir", "")),
        figures: place(settings.text("camera.render.assets.figure_dir", "")),
        figure_map: place(settings.text("camera.render.assets.figuremap", "")),
        effects: place(settings.text("camera.render.assets.effect_dir", "")),
        effect_map: place(settings.text("camera.render.assets.effectmap", "")),
        pets: place(settings.text("camera.render.assets.pet_dir", "")),
        room: place(settings.text("camera.render.assets.room_library", "")),
        wall_colours: place(settings.text("camera.render.assets.wall_colors", "")),
        kept: kept.clamp(8, 4096) << 20,
        longest: longest.clamp(1, 1024) << 20,
    }
}

/// How pictures from elsewhere are got for photos.
fn fetching(settings: &Settings) -> FetchCare {
    let milliseconds = Duration::from_millis;
    let connect = settings.number("camera.render.fetch.connect_timeout_ms", 1500_u64);
    let read = settings.number("camera.render.fetch.read_timeout_ms", 2000_u64);
    let trusted = settings.text("camera.render.fetch.allowed_hosts", "");
    let trusted = trusted.split(',').map(|name| name.trim().to_lowercase());
    FetchCare {
        most: settings
            .number("camera.render.fetch.max_per_render", 30_u32)
            .min(100),
        patience: milliseconds(
            settings
                .number("camera.render.fetch.budget_ms", 3000_u64)
                .min(60_000),
        ),
        patience_to_connect: milliseconds(connect.clamp(100, 30_000)),
        patience_to_read: milliseconds(read.clamp(100, 30_000)),
        longest: settings
            .number("camera.render.fetch.max_bytes", 2_097_152_u64)
            .clamp(1024, 16 << 20),
        largest: settings
            .number("camera.render.fetch.max_pixels", 4_000_000_u64)
            .clamp(1024, 16_000_000),
        trusted: trusted.filter(|name| !name.is_empty()).collect(),
    }
}

fn tracks_grace(settings: &Settings) -> i64 {
    let days: i32 = settings.number("hotel.rewardtrack.claim.grace.days", 7);
    i64::from(days.max(0)).saturating_mul(86_400)
}

fn friends(settings: &Settings) -> FriendCare {
    let tells = settings.flag("hotel.friendbar.activity.enabled", true);
    FriendCare {
        most: settings.number("hotel.users.max.friends", 300),
        most_in_club: settings.number("hotel.users.max.friends.hc", 1100),
        results: settings.number("hotel.messenger.search.maxresults", 0),
        filters: settings.flag("hotel.wordfilter.messenger", false),
        keeps_log: settings.flag("save.private.chats", false),
        tells_achievements: tells && settings.flag("hotel.friendbar.activity.achievements", true),
        tells_quests: tells && settings.flag("hotel.friendbar.activity.quests", true),
    }
}

fn pace(settings: &Settings) -> RateLimitConfig {
    let usual = RateLimitConfig::default();
    RateLimitConfig {
        global: settings.number("packet.global.rate.limit", usual.global),
        disconnect_after: settings
            .number("packet.rate.limit.disconnect_after", usual.disconnect_after),
        ..usual
    }
}

fn web_patience(settings: &Settings) -> Duration {
    match settings.number("ws.http.read_timeout_sec", 30) {
        0 => Duration::MAX,
        seconds => Duration::from_secs(seconds),
    }
}

fn limits(settings: &Settings) -> Limits {
    let seconds = |name, default| Duration::from_secs(settings.number(name, default));
    Limits {
        max_connections: settings.number("ws.connections.per_ip", 20),
        max_failures: settings.number("login.sso.max_failures", 10),
        failure_window: seconds("login.sso.failure_window_sec", 300),
        block: seconds("login.sso.block_sec", 600),
    }
}

impl House {
    /// How long people may do nothing in a room, or `None` for as long as they like.
    pub(crate) fn idling_in(&self, room: &RoomRecord) -> Option<IdleRules> {
        let choice = room.idling.choice();
        let is_minded = self.minds_idlers || choice != IdleChoice::default();
        is_minded.then(|| self.idling.with_choice(choice))
    }

    /// Whether people leave a room who step onto the square in front of its door.
    pub(crate) const fn lets_out_by_door(&self, room: &RoomRecord) -> bool {
        room.leaves_by_door && (!room.is_public || self.opens_public_doors)
    }
}

fn tells(settings: &Settings) -> Tells {
    if settings.flag("custom.stacking.enabled", false) {
        Tells::Floor
    } else {
        Tells::Stacks
    }
}

fn adverts(settings: &Settings) -> AdvertCare {
    AdvertCare {
        hosts: settings.text("room.background.allowed_hosts", ""),
        keeps_https: settings.flag("camera.use.https", false),
    }
}

fn idling(settings: &Settings) -> IdleRules {
    IdleRules {
        sleep_after: settings.number("hotel.roomuser.idle.cycles", 240),
        leave_after: settings.number("hotel.roomuser.idle.cycles.kick", 480),
    }
}

fn notes(settings: &Settings) -> NoteCare {
    NoteCare {
        longest: settings.number("postit.charlimit", 366),
        heading: settings.text("hotel.room.stickypole.prefix", ""),
    }
}

fn talkers(settings: &Settings) -> BTreeMap<String, TalkManner> {
    let names = settings.0.keys();
    let names = names.filter_map(|setting| setting.strip_suffix(".message.count"));
    let talkers = names.filter_map(|name| {
        let manner = TalkManner {
            lines: settings.number(&format!("{name}.message.count"), 0),
            bubble: settings.number(&format!("{name}.message.bubble"), 28),
        };
        (manner.lines > 0).then(|| (name.to_owned(), manner))
    });
    talkers.collect()
}

fn sounds(settings: &Settings) -> FolderCare {
    FolderCare {
        sounds: trim(&settings.text("soundboard.sync.sounds.path", "")).to_owned(),
        manifest: trim(&settings.text("soundboard.sync.manifest.path", "")).to_owned(),
        category: settings.text("soundboard.sync.category", ""),
        rank: settings.number("soundboard.sync.min_rank", 1).max(1),
        pause: settings
            .number("soundboard.sync.cooldown.seconds", 0)
            .clamp(0, LONGEST_PAUSE),
    }
}

fn events(settings: &Settings) -> EventCare {
    let tells = settings.flag("hotel.friendbar.activity.enabled", true);
    EventCare {
        badge: settings.text("room.promotion.badge", "RADZZ"),
        tells_friends: tells && settings.flag("hotel.friendbar.activity.room_events", true),
    }
}

fn wheel(settings: &Settings) -> WheelCare {
    WheelCare {
        is_on: settings.flag("wheel.enabled", true),
        free: settings.number("wheel.free_spins_per_day", 1),
        costs: settings.number("wheel.spin_cost", 50),
        currency: Currency::new(settings.number("wheel.spin_cost_type", 5)),
    }
}

fn recycler(settings: &Settings) -> RecyclerCare {
    let chances = settings.named("hotel.ecotron.rarity.chance.");
    let chances = chances.filter_map(|(level, setting)| {
        let level = level.parse().ok()?;
        Some((level, settings.number(setting, 0)))
    });
    RecyclerCare::new(
        settings.flag("hotel.catalog.recycler.enabled", false),
        &settings.text("hotel.ecotron.box", ""),
        settings.number("recycler.ducket_cost", 0),
        settings.number("recycler.timeout_seconds", 0),
        chances.collect(),
    )
}

fn traps(settings: &Settings) -> BTreeMap<String, u32> {
    let traps = settings.named("hotel.item.trap.");
    let traps = traps.map(|(name, setting)| (name, settings.number(setting, 3000)));
    traps.collect()
}

fn mystery_colours(settings: &Settings) -> [Option<&'static str>; 2] {
    [
        settings.text("mysterybox.tracker.box.colour", ""),
        settings.text("mysterybox.tracker.key.colour", ""),
    ]
    .map(|colour| {
        // A name that ends with a colour is none.
        mystery_colour(colour.trim()).filter(|_| !colour.contains('_'))
    })
}

/// What tiles are worth in Battle Banzai.
fn banzai(settings: &Settings) -> BanzaiRules {
    BanzaiRules {
        taking: settings.number("hotel.banzai.points.tile.steal", 0),
        filling: settings.number("hotel.banzai.points.tile.fill", 0),
        locking: settings.number("hotel.banzai.points.tile.lock", 1),
    }
}

/// What is settled about Freeze.
fn freeze(settings: &Settings) -> FreezeRules {
    FreezeRules {
        for_finding: settings.number("hotel.freeze.points.effect", 3),
        for_block: settings.number("hotel.freeze.points.block", 1),
        for_hit: settings.number("hotel.freeze.points.freeze", 10),
        finds_in: settings.number("hotel.freeze.powerup.chance", 33),
        shielded_for: settings.number("hotel.freeze.powerup.protection.time", 10),
        shields_add_up: settings.flag("hotel.freeze.powerup.protection.stack", true),
        frozen_for: settings.number("hotel.freeze.onfreeze.time.frozen", 5),
        loses_snowballs: settings.number("hotel.freeze.onfreeze.loose.snowballs", 5),
        loses_reach: settings.number("hotel.freeze.onfreeze.loose.explosionboost", 3),
        most_lives: settings.number("hotel.freeze.powerup.max.lives", 3),
        most_snowballs: settings.number("hotel.freeze.powerup.max.snowballs", 5),
    }
}

/// What is settled about plants.
fn plants(settings: &Settings) -> PlantRules {
    let hours: i64 = settings.number("plant_water_deathtime_hour", 24);
    PlantRules {
        thirsty_after: settings.number("plant_water_secconds", 30 * 60),
        dies_after: hours.saturating_mul(60 * 60),
    }
}

/// What is settled about jukeboxes.
fn music(settings: &Settings) -> MusicRules {
    MusicRules {
        holds: settings.number("hotel.jukebox.limit.normal", 10),
        large_holds: settings.number("hotel.jukebox.limit.large", 20),
        is_for_owner: settings.flag("hotel.jukebox.owner.only.enabled", false),
    }
}

/// What is settled about what counts for people in rooms.
fn feats(settings: &Settings) -> FeatRules {
    let equipment = settings.named("hotel.furni.gym.achievement.");
    let workouts = equipment.map(|(name, setting)| (name, settings.text(setting, "")));
    FeatRules {
        workouts: workouts.collect(),
        counts_hosting: settings.flag("hotel.rooms.deco_hosting", false),
    }
}

fn turns_freely(settings: &Settings) -> BTreeSet<String> {
    let equipment = settings.named("hotel.furni.gym.forcerot.");
    let is_free = equipment.filter(|(_, setting)| !settings.flag(setting, true));
    is_free.map(|(name, _)| name).collect()
}

fn furniture_limits(settings: &Settings) -> FurnitureLimits {
    FurnitureLimits {
        total: settings.number("hotel.room.furni.max", 8000),
        floor: settings.number("hotel.room.floorfurni.max", 4000),
        walls: settings.number("hotel.room.wallfurni.max", 4000),
        notes: settings.number("hotel.room.stickies.max", 200),
        under_people: settings.flag("wired.place.under", false),
        locks_need_owner: settings.flag("hotel.lovelock.owner.required.enabled", false),
        rollers_are_free: settings.flag("hotel.room.rollers.norules", false),
    }
}

fn etiquette(settings: &Settings) -> Etiquette {
    let drops_floods = settings
        .text("hotel.chat.flood.mode", "mute")
        .trim()
        .eq_ignore_ascii_case("budget");
    Etiquette {
        max_length: settings.number("hotel.chat.max.length", 100).max(1),
        keeps_log: settings.flag("save.room.chats", false),
        flood: FloodRules {
            asks_for_a_pause: settings.flag("room.chat.delay", false),
            on_flood: if drops_floods {
                OnFlood::Drop
            } else {
                OnFlood::Mute(settings.number("hotel.flood.mute.time", 30))
            },
            counts_with_rights: settings.flag("flood.with.rights", false),
        },
        filters_rooms: settings.flag("hotel.wordfilter.enabled", false)
            && settings.flag("hotel.wordfilter.rooms", false),
        sees_through: settings.flag("hotel.wordfilter.normalise", false),
        mute_for_reported: settings.number("hotel.wordfilter.automute", 0),
        mask: settings.text("hotel.wordfilter.replacement", "bobba"),
        mutes_unseen: settings.flag("invisible.prevent.chat", false),
        whispers_pass_silence: settings.flag("room.chat.mutearea.allow_whisper", false),
        rank_format: settings.text(
            "room.chat.prefix.format",
            "[<font color=\"%color%\">%prefix%</font>] ",
        ),
        staff_may_be_ignored: settings.flag("hotel.allow.ignore.staffs", false),
        banned_bubbles: settings.numbers("commands.cmd_chatcolor.banned_numbers", "23;33;34"),
    }
}

fn bot_care(settings: &Settings) -> BotCare {
    /// The most seconds the reference implementation can keep between two lines.
    const LONGEST_WAIT: u32 = 32_767;
    let greetings = settings.text(
        "hotel.bot.placement.messages",
        "Yo!;Hello I'm a real party animal!;Hello!",
    );
    BotCare {
        per_room: settings.number("hotel.max.bots.room", 10),
        per_person: settings.number("hotel.bots.max.inventory", 25),
        name_length: settings.number("hotel.bot.max.namelength", 15),
        motto_length: settings.number("motto.max_length", 38),
        patter: PatterLimits {
            length: settings.number("hotel.bot.max.chatlength", 120),
            least_wait: settings.number("hotel.bot.chat.minimum.interval", 5),
            longest_wait: settings
                .number("hotel.bot.max.chatdelay", 604_800)
                .min(LONGEST_WAIT),
        },
        stroll: settings
            .flag("hotel.bot.limit.walking.distance", true)
            .then(|| settings.number("hotel.bot.limit.walking.distance.radius", 5)),
        reopens_menu: settings.flag("hotel.bots.menu.reopen_after_action", true),
        greetings: greetings
            .split(';')
            .filter(|greeting| !greeting.is_empty())
            .map(str::to_owned)
            .collect(),
        serving: Serving {
            hears: settings.number("hotel.bot.butler.commanddistance", 5),
            hands_over: settings.number("hotel.bot.butler.servedistance", 8),
            reaches: settings.number("hotel.bot.butler.reachdistance", 3),
            ..Serving::default()
        },
        dates: DateFormat::new(settings.text("bots.visitor.dateformat", "yyyy-MM-dd HH:mm")),
    }
}

fn pet_care(settings: &Settings) -> PetCare {
    /// How long a room takes over a cycle.
    const MILLIS_IN_A_CYCLE: u32 = 500;
    let otherwise = Temper::default();
    let cycles = |name, default: u32| {
        settings
            .number(name, default.saturating_mul(MILLIS_IN_A_CYCLE))
            .div_ceil(MILLIS_IN_A_CYCLE)
    };
    PetCare {
        per_room: settings.number("hotel.pets.max.room", 10),
        per_person: settings.number("hotel.pets.max.inventory", 25),
        name_length: settings.number("hotel.pets.name.length.min", 3)
            ..=settings.number("hotel.pets.name.length.max", 15),
        days_until_trusted: settings.number("hotel.pets.respect.minimum_days", 0),
        obey_owner_only: settings.flag("hotel.pets.commands.owner.only.enabled", false),
        temper: Temper {
            pause: cycles("pet.command.cooldown_ms", otherwise.pause),
            repeats: settings.number("pet.command.max_same_spam", otherwise.repeats),
            forgets_after: cycles("pet.command.spam_reset_ms", otherwise.forgets_after),
            energy: settings.number("pet.command.min_energy", otherwise.energy),
            happiness: settings.number("pet.command.min_happiness", otherwise.happiness),
            obeys: settings.number("pet.command.base_obey_chance", otherwise.obeys),
        },
        retirement: settings
            .flag("pets.retirement.enabled", false)
            .then(|| settings.number("pets.retirement.credits", 0).max(0)),
        seeds: [
            settings.number("monsterplant.seed.item_id", 0),
            settings.number("monsterplant.seed_rare.item_id", 0),
        ],
    }
}

/// From where to where people may pick a height to build at. It is never above the floor that it begins, and never
/// below it that it ends.
fn building(settings: &Settings) -> (i32, i32) {
    let least = settings.number("building.cmd_buildheight.min_height", 0);
    let most = settings.number("building.cmd_buildheight.max_height", HIGHEST);
    (least.clamp(-HIGHEST, 0), most.clamp(0, HIGHEST))
}

fn chest_care(settings: &Settings) -> ChestCare {
    let (credits, diamonds) = ChestCare::default().price;
    let credits = settings.number("wired.chests.upgrade_cost_credits", credits);
    let diamonds = settings.number("wired.chests.upgrade_cost_diamonds", diamonds);
    ChestCare {
        is_for_its_owner: settings.flag("wired.chests.withdraw_owner_only", true),
        needs_trading_owner: settings.flag("wired.chests.owner_trade_lock", false),
        price: (credits.max(0), diamonds.max(0)),
    }
}

fn wired_care(settings: &Settings) -> WiredCare {
    let otherwise = FormLimits::default();
    let lasting = |of: &str, otherwise: usize| {
        let name = format!("wired.monitor.permanent.{of}.variables.limit");
        settings.number(&name, otherwise)
    };
    WiredCare {
        limits: FormLimits {
            picks: settings.number("hotel.wired.furni.selection.count", otherwise.picks),
            delay: settings.number("hotel.wired.max_delay", otherwise.delay),
            names: settings.number("hotel.wired.message.max_length", otherwise.names),
            lasting: Lastings {
                furni: lasting("furni", otherwise.lasting.furni),
                users: lasting("user", otherwise.lasting.users),
                room: lasting("global", otherwise.lasting.room),
            },
            tables: table_limits(settings),
            gifts: GiftLimits::of(
                settings.number("hotel.wired.reward.max_amount", otherwise.gifts.amount),
                settings.number("hotel.wired.respect.max_amount", otherwise.gifts.respect),
            ),
            adverts: advert_limits(settings, otherwise.adverts),
            opens_anything: !settings.flag("hotel.wired.link.restrict_namespaces", true),
        },
        farewell_length: settings.number("hotel.wired.message.max_length", 100),
        line_length: settings.number("hotel.wired.bot.message.max_length", 400),
        message_length: settings
            .number("hotel.wired.show_message.max_length", 400)
            .max(1),
        message_lines: settings
            .number("hotel.wired.show_message.max_lines", 8)
            .max(1),
        links: link_rules(settings),
        networks: at_most_networks(settings),
        gauges: at_most_gauges(settings),
        looks: look_limits(settings),
        gravity: gravity_rules(settings),
        rests: if settings.flag("wired.custom.enabled", false) {
            Rests::ForEach
        } else {
            Rests::ForAll
        },
        own_chests_only: settings.flag("wired.chests.own_chests_only", false),
        wardrobe: Arc::new(Wardrobe {
            offered: Wardrobe::listed(&settings.text("wired.user_effect.allowed", "")),
            barred: Wardrobe::listed(&settings.text("wired.user_effect.sandbox_blocked", ""))
                .into_iter()
                .collect(),
        }),
        alerts: if settings.flag("hotel.alert.oldstyle", false) {
            AlertLooks::Old
        } else {
            AlertLooks::Usual
        },
        anybody_gives: !settings.flag("hotel.wired.reward.require_permission", true),
        achievements: Policy::new(
            settings.flag("hotel.wired.achievements.enabled", false),
            &settings.text("hotel.wired.achievements.allowed", ""),
            settings.number("hotel.wired.achievements.max_per_window", 50),
            settings.number("hotel.wired.achievements.window_seconds", 3_600),
        ),
        tracks: Policy::new(
            settings.flag("hotel.wired.reward_tracks.enabled", false),
            &settings.text("hotel.wired.reward_tracks.allowed", ""),
            settings.number("hotel.wired.reward_tracks.max_per_window", 50),
            settings.number("hotel.wired.reward_tracks.window_seconds", 3_600),
        ),
        group_admins: settings.flag("hotel.wired.access.default.group_admins", false),
        monitor: monitor_rules(settings),
        held: at_most_held(settings),
        events: EventCategory::parse_all(&settings.text("navigator.eventcategories", "")),
    }
}

/// How long the texts may be that boxes advertise rooms with. The database has no room for more than this.
fn advert_limits(settings: &Settings, otherwise: AdvertLimits) -> AdvertLimits {
    const LONGEST: AdvertLimits = AdvertLimits {
        title: 127,
        text: 1_024,
    };
    let title = settings.number(
        "hotel.wired.set_room_ad.caption_max_length",
        otherwise.title,
    );
    let text = settings.number(
        "hotel.wired.set_room_ad.description_max_length",
        otherwise.text,
    );
    AdvertLimits {
        title: title.min(LONGEST.title),
        text: text.min(LONGEST.text),
    }
}

/// How much wired may do in a room, and from when on that is too much. What is below nothing is nothing.
fn monitor_rules(settings: &Settings) -> MonitorRules {
    let least = |number: i32| u32::try_from(number).unwrap_or_default();
    MonitorRules {
        window: least(settings.number("wired.monitor.usage.window.ms", 1_000)),
        work: least(settings.number("wired.monitor.usage.limit", 10_000)),
        waiting: least(settings.number("wired.monitor.delayed.events.limit", 1_000)),
        average: least(settings.number("wired.monitor.overload.average.ms", 50)),
        peak: least(settings.number("wired.monitor.overload.peak.ms", 150)),
        slow_windows: least(settings.number("wired.monitor.overload.consecutive.windows", 2)),
        busy_percent: least(settings.number("wired.monitor.heavy.usage.percent", 70)),
        busy_windows: least(settings.number("wired.monitor.heavy.consecutive.windows", 5)),
        waiting_percent: least(settings.number("wired.monitor.heavy.delayed.percent", 60)),
        depth: least(settings.number("wired.abuse.max.recursion.depth", 10)),
        events: least(settings.number("wired.abuse.max.events.per.window", 1_000)),
        events_window: least(settings.number("wired.abuse.rate.limit.window.ms", 1_000)),
        timers: least(settings.number("wired.timers.per_second", 200)),
        signals: least(settings.number("wired.signals.per_second", 1_000)),
        stops_for: least(settings.number("wired.abuse.ban.duration.ms", 0)),
    }
    .settled()
}

/// How many variables a person or a piece of furniture can have. If it is none there is no end to it.
fn at_most_held(settings: &Settings) -> usize {
    let most = settings.number("wired.variables.holder.max", 200_i32);
    usize::try_from(most)
        .ok()
        .filter(|&most| most > 0)
        .unwrap_or(usize::MAX)
}

/// How much there may be of variables that are whole tables, as far as anybody can say so.
fn table_limits(settings: &Settings) -> TableLimits {
    let rows = settings.number("hotel.wired.arrays.max_entries", 2_048_i64);
    let cells = settings.number(
        "hotel.wired.arrays.max_populated_cells_per_owner",
        4_096_i64,
    );
    let tables = settings.number("hotel.wired.arrays.max_owners_per_execution", 50_i64);
    let whole = |number: i64| usize::try_from(number.max(0)).unwrap_or(usize::MAX);
    TableLimits {
        rows: u16::try_from(rows.max(0)).unwrap_or(u16::MAX),
        cells: whole(cells),
        tables: whole(tables),
    }
    .settled()
}

/// How many networks somebody may have, as far as anybody can say so.
fn at_most_networks(settings: &Settings) -> usize {
    let most = settings.number("wired.link.max_networks", 50_i32);
    usize::try_from(most.clamp(1, 1_000)).unwrap_or(1)
}

/// How many boxes of a room may show what variables are, as far as anybody can say so.
fn at_most_gauges(settings: &Settings) -> usize {
    let most = settings.number("wired.variablefx.max.boxes", 25_i32);
    usize::try_from(most).unwrap_or_default()
}

/// Of how much a room remembers that it looks otherwise than it is, as far as anybody can say so.
fn look_limits(settings: &Settings) -> LookLimits {
    const MOST: i32 = 20_000;
    let or = |usual: usize| i32::try_from(usual).unwrap_or(MOST);
    let usual = LookLimits::default();
    let veils = settings.number("wired.opacity.max_states_per_room", or(usual.veils));
    let others = settings.number("wired.visualization.max_states_per_room", or(usual.others));
    let within = |number: i32| usize::try_from(number.clamp(1, MOST)).unwrap_or(1);
    let veils_at_once = settings.number(
        "wired.opacity.max_updates_per_packet",
        or(usual.veils_at_once),
    );
    let others_at_once = settings.number(
        "wired.visualization.max_entries_per_packet",
        or(usual.others_at_once),
    );
    let at_once = |number: i32| usize::try_from(number.clamp(1, 5_000)).unwrap_or(1);
    LookLimits {
        veils: within(veils),
        others: within(others),
        veils_at_once: at_once(veils_at_once),
        others_at_once: at_once(others_at_once),
    }
}

/// How furniture falls that wired has fall, as far as anybody can say so.
fn gravity_rules(settings: &Settings) -> GravityRules {
    let usual = GravityRules::default();
    let or = |usual: u64| i32::try_from(usual).unwrap_or(1);
    let most = i32::try_from(usual.most).unwrap_or(1);
    let most = settings.number("wired.gravity.max_items_per_room", most);
    let settles = settings.number("wired.gravity.settle_delay_ms", or(usual.settles_after));
    let again = settings.number("wired.gravity.retry_delay_ms", or(usual.looks_again_after));
    let wait = |number: i32| u64::try_from(number.clamp(1, 5_000)).unwrap_or(1);
    GravityRules {
        most: usize::try_from(most.clamp(1, 10_000)).unwrap_or(1),
        settles_after: wait(settles),
        looks_again_after: wait(again),
    }
}

/// How much may go through the Links of a room, as far as anybody can say so.
fn link_rules(settings: &Settings) -> LinkRules {
    // A number that is too large for the emulator is as good as none.
    let or = |usual: u32| i32::try_from(usual).unwrap_or(i32::MAX);
    let usual = LinkRules::default();
    let hops = settings.number("wired.link.max_hops", or(usual.hops));
    let sends = settings.number("wired.link.sends_per_second", or(usual.sends));
    let receives = settings.number("wired.link.receives_per_second", or(usual.receives));
    let within = |number: i32, most| u32::try_from(number.max(1)).unwrap_or(1).min(most);
    LinkRules {
        hops: within(hops, MOST_HOPS),
        sends: within(sends, MOST_PARCELS),
        receives: within(receives, MOST_PARCELS),
    }
}

fn proxies(settings: &Settings) -> Proxies {
    let (proxies, unread) = Proxies::parse(
        &settings.text("ws.ip.header", ""),
        &settings.text("ws.ip.header.trusted", ""),
    );
    if !unread.is_empty() {
        tracing::warn!(entries = ?unread, "ws.ip.header.trusted holds what is no address");
    }
    proxies
}

fn drawings(settings: &Settings) -> Drawings {
    const BYTES_IN_A_MEGABYTE: u64 = 1 << 20;
    let drawings = settings.text("furni.directions.assets_dir", "");
    let pictures = settings.text("camera.render.assets.furniture_dir", "");
    let mut folders = [drawings, pictures].into_iter();
    let folder = folders.find(|folder| !folder.trim().is_empty());
    let longest = settings.number("camera.render.assets.max_bundle_mb", 64_u64);
    Drawings {
        folder: folder
            .filter(|_| settings.flag("furni.directions.enabled", true))
            .map(|folder| PathBuf::from(folder.trim())),
        longest: longest.clamp(1, 1024) * BYTES_IN_A_MEGABYTE,
        usual: Usual::default(),
    }
}

fn navigator_care(settings: &Settings) -> NavigatorCare {
    NavigatorCare {
        popular: settings.number("hotel.navigator.popular.amount", 35),
        popular_publics: settings.flag("hotel.navigator.populartab.publics", false),
        popular_mode: ListMode::from_number(settings.number("hotel.navigator.popular.listtype", 1)),
        per_category: settings.number("hotel.navigator.popular.category.maxresults", 10),
        results: settings.number("hotel.navigator.search.maxresults", 35),
        staff_picks: settings.number("hotel.navigator.staffpicks.categoryid", 1),
        events: EventCategory::parse_all(&settings.text("navigator.eventcategories", "")),
        lobby: settings.number("hotel.room.nooblobby", 0),
    }
}

fn money_care(settings: &Settings) -> MoneyCare {
    let currency = |name: &str| settings.number(&format!("seasonal.currency.{name}"), -2);
    let names: Vec<(String, i32)> = settings
        .text("seasonal.currency.names", "")
        .split(';')
        .map(|name| trim(name).to_lowercase())
        .filter(|name| !name.is_empty())
        .map(|name| {
            let number = currency(&name);
            (name, number)
        })
        .collect();
    let primary = Currency::new(settings.number("seasonal.primary.type", 0));

    let week = trim(&settings.text("hotel.auto.gotwpoints.name", "")).to_owned();
    let by_name = if week.is_empty() { -2 } else { currency(&week) };
    let week = if by_name >= 0 {
        by_name
    } else {
        settings.number("hotel.auto.gotwpoints.type", -1)
    };
    let sources = [
        ("credits", Source::Credits, Currency::CREDITS),
        ("pixels", Source::Duckets, Currency::DUCKETS),
        ("points", Source::Points, primary),
        ("gotwpoints", Source::Week, Currency::new(week)),
    ];
    let payouts = sources.into_iter().filter_map(|(name, source, currency)| {
        let setting = |what: &str| format!("hotel.auto.{name}.{what}");
        if !settings.flag(&setting("enabled"), false) {
            return None;
        }
        if source == Source::Week && currency.get() < 0 {
            tracing::warn!("nobody gets points for the game of the week: they are of no currency");
            return None;
        }
        Some(Payout {
            source,
            currency,
            every: Duration::from_secs(settings.number(&setting("interval"), 0).max(1)),
            passes_over_the_front: settings.flag(&setting("ignore.hotelview"), false),
            passes_over_the_idle: settings.flag(&setting("ignore.idled"), false),
            in_club: settings.number(&setting("hc_modifier"), 1.0),
        })
    });
    MoneyCare {
        primary,
        diamonds: Currency::new(settings.number("seasonal.currency.diamond", 5)),
        // Nothing behind the last sign is no currency.
        shown: settings
            .text("seasonal.types", "")
            .trim_end_matches(';')
            .split(';')
            .map(str::to_owned)
            .collect(),
        names,
        exchanges_cfc: settings.flag("hotel.furni.cfc.redeemable", true),
        payouts: payouts.collect(),
    }
}

impl Default for House {
    fn default() -> Self {
        Self::new(&Settings::default())
    }
}

/// How the club is run.
fn maintenance(settings: &Settings) -> Maintenance {
    let usual = Maintenance::default();
    let message = settings.text("hotel.maintenance.message", USUAL_MESSAGE);
    Maintenance {
        is_on: settings.flag("hotel.maintenance.enabled", false),
        lowest_rank: settings.number("hotel.maintenance.min_rank", usual.lowest_rank),
        message: if trim(&message).is_empty() {
            usual.message
        } else {
            message
        },
        since: settings.number("hotel.maintenance.since", usual.since),
        expected_minutes: settings
            .number("hotel.maintenance.expected_minutes", usual.expected_minutes),
    }
}

fn payday(settings: &Settings) -> Payday {
    let timezone = settings.text("hotel.timezone", "UTC");
    let next = settings.text("subscriptions.hc.payday.next_date", "");
    let is_held = settings.flag("subscriptions.hc.payday.enabled", false);
    let next = Payday::read(&next, &timezone);
    if is_held && next.is_none() {
        tracing::warn!("the club has a payday, but nobody can read when");
    }
    Payday {
        is_held,
        next,
        every: settings.text("subscriptions.hc.payday.interval", ""),
        question: settings.text("subscriptions.hc.payday.query", ""),
        currency: settings.text("subscriptions.hc.payday.currency", ""),
        percent: settings.number("subscriptions.hc.payday.percentage", 10),
        for_staying: settings
            .text(
                "subscriptions.hc.payday.streak",
                "7=5;30=10;60=15;90=20;180=25;365=30",
            )
            .split(';')
            .filter_map(|step| {
                let (days, much) = step.split_once('=')?;
                Some((days.trim().parse().ok()?, much.trim().parse().ok()?))
            })
            .collect(),
        begins_anew: settings.flag(
            "subscriptions.hc.payday.creditsspent_reset_on_expire",
            false,
        ),
        is_fetched: settings.flag("earnings.enabled", false)
            && settings.flag("earnings.hc_payday.enabled", true)
            && settings.flag("earnings.hc_payday.native.enabled", true),
    }
}

/// The tags of rooms that only staff can use.
fn reserved_tags(settings: &Settings) -> Vec<String> {
    let tags = settings.text("hotel.room.tags.staff", "");
    let tags = tags.split(';').map(trim).filter(|tag| !tag.is_empty());
    tags.map(str::to_owned).collect()
}

/// Whether trading has to be earned, which it can only be where people become something.
fn trading_is_earned(settings: &Settings) -> bool {
    settings.flag("hotel.talenttrack.enabled", false)
        && settings.flag("hotel.trading.requires.perk", false)
}

/// How many seconds people have to keep a promise: at least a day.
fn promises_last(settings: &Settings) -> i32 {
    let days = settings.number("hotel.resolution.days", 7);
    i32::max(days, 1).saturating_mul(86_400)
}

fn club(settings: &Settings) -> ClubCare {
    ClubCare {
        deals_within: settings
            .flag("subscriptions.hc.discount.enabled", false)
            .then(|| settings.number("subscriptions.hc.discount.days_before_end", 7)),
        loyal_currency: settings.number("catalog.club.loyalty.points_type", -1),
        looks_every: settings
            .flag("subscriptions.scheduler.enabled", true)
            .then(|| settings.number("subscriptions.scheduler.interval", 10)),
    }
}

/// How the hotel is looked after.
fn watch(settings: &Settings) -> WatchCare {
    WatchCare {
        has_steps: settings.flag("hotel.sanctions.enabled", false),
        reports_forgery: settings.flag("scripter.modtool.tickets", true),
        rules: settings.text("hotel.habboway.url", ""),
        opens_rules: settings.flag("modtools.caution.opens_habbo_way", false),
        asks_each: settings.flag("modtools.permissions.per_action", false),
        what_people_are: settings.text("hotel.player.name", ""),
    }
}

/// How groups are gone about.
fn guilds(settings: &Settings) -> GuildCare {
    let usual = GuildCare::default();
    GuildCare {
        price: settings.number("catalog.guild.price", usual.price),
        is_for_the_club: settings.flag("catalog.guild.hc_required", usual.is_for_the_club),
        checks_badges: settings.flag("hotel.guilds.badge.validate_parts", usual.checks_badges),
        badge_rests: settings.number(
            "hotel.guilds.badge.change.cooldown.seconds",
            usual.badge_rests,
        ),
    }
}

/// How the shop is run.
fn shop(settings: &Settings) -> ShopCare {
    let usual = ShopCare::default();
    let list = |name: &str, usual: Vec<i32>| {
        settings.read(name, usual, |text| {
            text.split(',').map(|number| number.parse().ok()).collect()
        })
    };
    let most = Discount::default();
    ShopCare {
        sorts_by_position: settings.flag("hotel.catalog.items.display.ordernum", false),
        sold_out_page: settings.number("catalog.ltd.page.soldout", 0),
        shuffles_editions: settings.flag("catalog.ltd.random", true),
        has_recycler: settings.flag("hotel.ecotron.enabled", false),
        has_marketplace: settings.flag("hotel.marketplace.enabled", false),
        announces_the_new: settings.flag("catalog.new_additions.enabled", true),
        pause: settings.number("hotel.catalog.purchase.cooldown", usual.pause),
        most_owned: settings.number("hotel.inventory.max.items", usual.most_owned),
        daily: settings
            .flag("hotel.catalog.ltd.limit.enabled", false)
            .then(|| {
                (
                    settings.number("hotel.purchase.ltd.limit.daily.total", 0),
                    settings.number("hotel.purchase.ltd.limit.daily.item", 0),
                )
            }),
        unlocks_clothing: settings.flag("hotel.catalog.clothing.unlock_on_purchase", false),
        draws_after: settings
            .flag("hotel.catalog.ltd.raffle.enabled", false)
            .then(|| {
                settings
                    .number("hotel.catalog.ltd.raffle.seconds", 10)
                    .max(1)
            }),
        rooms_have_bots: settings.flag("bundle.bots.enabled", usual.rooms_have_bots),
        deal: settings.number("hotel.targetoffer.id", usual.deal),
        longest_card: settings.number("hotel.gifts.length.max", usual.longest_card),
        longest_engraving: settings.number("hotel.trophies.length.max", usual.longest_engraving),
        recycler_slots: settings.number("recycler.value", 8).clamp(1, 12),
        wrapping_costs: settings.number("hotel.gifts.special.price", 2),
        boxes: list("hotel.gifts.box_types", usual.boxes),
        ribbons: list("hotel.gifts.ribbon_types", usual.ribbons),
        discount: Discount {
            most: settings.number("discount.max.allowed.items", most.most),
            batch: settings.number("discount.batch.size", most.batch),
            free_in_batch: settings.number("discount.batch.free.items", most.free_in_batch),
            batches_for_bonus: settings
                .number("discount.bonus.min.discounts", most.batches_for_bonus),
            thresholds: settings.read(
                "discount.additional.thresholds",
                most.thresholds,
                Discount::thresholds,
            ),
        }
        .sound(),
    }
}

#[cfg(test)]
mod tests {
    use octane_game::MonitorRules;
    use octane_game::room::pet::Temper;

    use super::{House, Settings};
    use crate::chat::OnFlood;

    fn settings_of(settings: &[(&str, &str)]) -> Settings {
        let settings = settings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        Settings::new(settings.collect())
    }

    fn house(settings: &[(&str, &str)]) -> House {
        House::new(&settings_of(settings))
    }

    #[test]
    fn a_photo_has_room_for_what_is_in_large_rooms() {
        let care = house(&[]).camera.darkroom;
        let limits = care.limits;
        assert_eq!(
            (limits.planes, limits.sprites, limits.filters),
            (512, 2048, 16)
        );
        // A floor of 64 by 64 squares, each 32 points wide on a photo.
        let floor = (64 * 32) * (64 * 32);
        assert_eq!(care.largest_texture, floor);
        let chosen = house(&[("camera.render.limits.planes", "9")])
            .camera
            .darkroom;
        assert_eq!(chosen.limits.planes, 9);
    }

    #[test]
    fn rooms_remember_as_many_looks_as_the_hotel_lets_them() {
        let limits = |settings: &[(&str, &str)]| {
            let limits = super::look_limits(&settings_of(settings));
            (limits.veils, limits.others)
        };
        assert_eq!(limits(&[]), (5_000, 5_000));
        let veils = "wired.opacity.max_states_per_room";
        let others = "wired.visualization.max_states_per_room";
        assert_eq!(limits(&[(veils, "0"), (others, "30000")]), (1, 20_000));
        assert_eq!(limits(&[(veils, "7"), (others, "many")]), (7, 5_000));
        let at_once = |settings: &[(&str, &str)]| {
            let limits = super::look_limits(&settings_of(settings));
            (limits.veils_at_once, limits.others_at_once)
        };
        let veils = "wired.opacity.max_updates_per_packet";
        let others = "wired.visualization.max_entries_per_packet";
        assert_eq!(at_once(&[]), (1_000, 1_000));
        assert_eq!(at_once(&[(veils, "0"), (others, "9000")]), (1, 5_000));
    }

    #[test]
    fn furniture_falls_as_the_hotel_says() {
        let rules = |settings: &[(&str, &str)]| {
            let rules = super::gravity_rules(&settings_of(settings));
            (rules.most, rules.settles_after, rules.looks_again_after)
        };
        let most = "wired.gravity.max_items_per_room";
        let settles = "wired.gravity.settle_delay_ms";
        let again = "wired.gravity.retry_delay_ms";
        assert_eq!(rules(&[]), (1_000, 75, 50));
        assert_eq!(
            rules(&[(most, "0"), (settles, "9000"), (again, "7")]),
            (1, 5_000, 7)
        );
        assert_eq!(rules(&[(most, "99999")]).0, 10_000);
    }

    #[test]
    fn a_setting_says_so_in_any_of_the_ways_the_table_has() {
        for yes in ["1", "true", " TRUE "] {
            assert!(
                house(&[("retro.style.homeroom", yes)]).starts_in_a_room,
                "{yes:?}"
            );
        }
        for no in ["0", "false", "", "yes"] {
            assert!(
                !house(&[("retro.style.homeroom", no)]).starts_in_a_room,
                "{no:?}"
            );
        }
    }

    #[test]
    fn one_that_cannot_be_read_has_its_default() {
        let house = house(&[
            ("hotel.room.furni.max", "many"),
            ("login.sso.max_failures", "-1"),
        ]);
        assert_eq!(house.furniture.total, 8000);
        assert_eq!(house.limits.max_failures, 10);
    }

    #[test]
    fn a_list_leaves_out_what_is_no_number() {
        let banned = |list| house(&[("commands.cmd_chatcolor.banned_numbers", list)]).chat;
        assert_eq!(banned("1; 2;;three;4").banned_bubbles, [1, 2, 4]);
        assert_eq!(banned("").banned_bubbles, [0; 0]);
    }

    #[test]
    fn a_hotel_may_have_nothing_shown_of_variables() {
        let most = |most| house(&[("wired.variablefx.max.boxes", most)]).wired.gauges;
        assert_eq!([most("3"), most("0"), most("-1")], [3, 0, 0]);
        assert_eq!(house(&[]).wired.gauges, 25);
    }

    #[test]
    fn what_wired_may_do_is_for_the_hotel_to_say_as_far_as_it_makes_sense() {
        let rules = house(&[]).wired.monitor;
        assert_eq!(rules, MonitorRules::default());
        let rules = house(&[
            ("wired.monitor.usage.window.ms", "10"),
            ("wired.monitor.usage.limit", "-5"),
            ("wired.monitor.overload.average.ms", "200"),
            ("wired.monitor.heavy.usage.percent", "150"),
            ("wired.abuse.ban.duration.ms", "600000"),
            ("wired.timers.per_second", "50000"),
            ("wired.signals.per_second", "-1"),
        ]);
        let rules = rules.wired.monitor;
        assert_eq!((rules.window, rules.work), (250, 1));
        assert_eq!((rules.timers, rules.signals), (50_000, 0));
        assert_eq!((rules.average, rules.peak), (200, 200));
        assert_eq!((rules.busy_percent, rules.stops_for), (100, 600_000));
        let held = |most| house(&[("wired.variables.holder.max", most)]).wired.held;
        assert_eq!(
            [held("7"), held("0"), held("-1")],
            [7, usize::MAX, usize::MAX]
        );
    }

    #[test]
    fn bots_say_hello_in_as_many_ways_as_there_are() {
        let greetings = |list| {
            house(&[("hotel.bot.placement.messages", list)])
                .bots
                .greetings
        };
        assert_eq!(greetings("Yo!;; Hi"), ["Yo!", " Hi"]);
        assert_eq!(greetings(""), [""; 0]);
    }

    #[test]
    fn bots_stroll_anywhere_unless_they_are_kept_near() {
        let near = ("hotel.bot.limit.walking.distance", "1");
        let radius = ("hotel.bot.limit.walking.distance.radius", "3");
        assert_eq!(house(&[near, radius]).bots.stroll, Some(3));
        let anywhere = ("hotel.bot.limit.walking.distance", "0");
        assert_eq!(house(&[anywhere, radius]).bots.stroll, None);
    }

    #[test]
    fn what_pets_take_their_time_over_is_counted_in_cycles() {
        assert_eq!(house(&[]).pets.temper, Temper::default());
        let pause = |millis| {
            house(&[("pet.command.cooldown_ms", millis)])
                .pets
                .temper
                .pause
        };
        assert_eq!(
            [pause("0"), pause("1"), pause("500"), pause("1100")],
            [0, 1, 1, 3]
        );
    }

    #[test]
    fn a_flood_is_muted_unless_lines_are_given_out() {
        let time = ("hotel.flood.mute.time", "5");
        assert_eq!(house(&[time]).chat.flood.on_flood, OnFlood::Mute(5));
        let budget = ("hotel.chat.flood.mode", " Budget ");
        assert_eq!(house(&[time, budget]).chat.flood.on_flood, OnFlood::Drop);
    }

    #[test]
    fn the_hotel_is_closed_only_when_it_says_so() {
        let rank = ("hotel.maintenance.min_rank", "7");
        assert!(house(&[rank]).maintenance.lets_in(1));
        let closed = house(&[rank, ("hotel.maintenance.enabled", "1")]).maintenance;
        assert!(!closed.lets_in(6));
        assert!(closed.lets_in(7));
    }

    #[test]
    fn tables_can_be_no_bigger_than_any_hotel_has_them() {
        let limits = |rows: &str, cells: &str| {
            let house = house(&[
                ("hotel.wired.arrays.max_entries", rows),
                ("hotel.wired.arrays.max_populated_cells_per_owner", cells),
            ]);
            let limits = house.wired.limits.tables;
            (limits.rows, limits.cells, limits.tables)
        };
        assert_eq!(limits("100", "200"), (100, 200, 50));
        assert_eq!(limits("99999", "99999"), (2_048, 16_384, 50));
        assert_eq!(limits("-1", "0"), (1, 1, 50));
        assert_eq!(limits("many", ""), (2_048, 4_096, 50));
    }

    #[test]
    fn a_hotel_says_how_much_may_be_asked_in_a_second() {
        let pace = house(&[
            ("packet.global.rate.limit", "80"),
            ("packet.rate.limit.disconnect_after", "0"),
        ])
        .pace;
        assert_eq!(
            (pace.global, pace.disconnect_after, pace.per_kind),
            (80, 0, 10)
        );
    }

    #[test]
    fn some_rooms_have_no_clock_and_no_way_out() {
        let mut house = House::default();
        let mut room = crate::sample::room(1);
        room.leaves_by_door = true;
        assert_eq!(house.idling_in(&room), Some(house.idling));
        house.minds_idlers = false;
        assert_eq!(house.idling_in(&room), None);
        room.idling.sleeps = true;
        room.idling.sleeps_after = 60;
        let rules = house.idling_in(&room);
        assert_eq!(rules.map(|rules| rules.sleep_after), Some(120));

        assert!(house.lets_out_by_door(&room));
        room.is_public = true;
        assert!(!house.lets_out_by_door(&room));
        house.opens_public_doors = true;
        assert!(house.lets_out_by_door(&room));
    }
}
