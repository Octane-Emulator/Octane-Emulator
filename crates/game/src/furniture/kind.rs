//! How a piece of furniture behaves.
//!
//! A hotel's catalogue names a behaviour for each piece, some six hundred of them. What a room has
//! to know of every one is the same few things: whether it can be walked on, who is offered to use
//! it, what of its state is shown, and what using it does. [`Kind`] is those things.
//!
//! Most of the names stand for games, wired and other machinery that is not here yet. Such a piece
//! stands in the room as it should, can be placed, moved and picked up, and does nothing when it is
//! used; one with a wire format of its own ([`Shown::Special`]) is shown in its first state.

use super::Dial;
use super::chest::Keeps;
use super::details::{Details, Values};
use super::totem::Totem;
use super::window::WindowKind;
use super::wired::BoxKind;

/// Whether a piece of furniture can be walked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Footing {
    /// When its definition says so.
    AsDefined,
    /// Always.
    Always,
    /// Never.
    Never,
    /// While it is open, which is when its state is `1`.
    WhenOpen,
    /// Once it has been blown to pieces, which is when its state is anything but nothing or `0`.
    WhenBroken,
    /// While the game it leads into is not being played. The room says so by its [stage](super::Stage::Open).
    BetweenGames,
}

/// Whom the client offers to use a piece of furniture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    /// Whoever has rights, if it has more than one state.
    ByStates,
    /// Whoever has rights.
    Rights,
    /// Everybody.
    Everybody,
    /// Nobody.
    Nobody,
}

impl Usage {
    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Nobody | Self::ByStates => 0,
            Self::Rights => 1,
            Self::Everybody => 2,
        }
    }
}

/// What of its state the clients are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// All of it.
    AsSaved,
    /// Nothing: the state is for the server, and the client is told `0`.
    Nothing,
    /// What comes before a tab, if that is a number, and `0` if it is not: the time on a clock.
    BeforeTab,
    /// What comes before a semicolon.
    BeforeSemicolon,
    /// Whether it is lit, and in which colour: a state from `1` up to `9`, and `0` if it is anything else.
    Lamp,
    /// The card on a gift.
    Gift,
    /// How often it has been struck, and how often it takes for it to break.
    Cracks,
    /// Something more, in a way of its own.
    Details(Details),
    /// Something in a format of its own, which is not written yet.
    Special,
}

/// What using a piece of furniture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conduct {
    /// Nothing.
    Idle,
    /// It goes on to its next state.
    Switch,
    /// It goes on or off, however many states it has.
    Flip,
    /// A board for the best scores. It shows them, or does not.
    Show,
    /// It goes on to its next speed, at which the rollers of the room go from then on.
    SetPace,
    /// It opens or closes, unless somebody stands in it.
    Gate,
    /// It goes to its next height, unless something stands on it.
    Lift,
    /// A bowl of food. It goes on to its next state, as long as there is something in it.
    Feed,
    /// A bowl of water. Whoever uses it walks up to it and fills it.
    Fill,
    /// A dice, which whoever stands beside it rolls or puts back.
    Roll,
    /// A wheel on a wall that comes to rest somewhere.
    Spin,
    /// A machine. Whoever uses it walks up to it, and gets something after a while.
    Vend(Goods, Reach),
    /// It gives something to whoever is beside it.
    Serve(Goods),
    /// It goes on to its next state for whoever is in the club.
    SwitchForTheClub,
    /// It goes on to its next state for whoever is beside it. Others walk up to it.
    Press,
    /// It goes off for whoever is beside it or has rights, and is loaded again after a while. Others walk up to it.
    Explode,
    /// It goes on to its next state for anybody, and once more for whoever has rights.
    PressFromAfar,
    /// It goes on to its next state, up to the last, for whoever wears the effect it asks for.
    PressInCostume,
    /// It lets whoever stands before it through to the other side.
    LetThrough,
    /// It breaks once it has been struck often enough, and something comes out of it.
    Crack(Crackable),
}

/// Something that people strike until it breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crackable {
    /// Its owner breaks it, and what is in it comes to stand in its place.
    Plain,
    /// Anybody breaks it, and has what is in it. Then it is whole again.
    Master,
    /// Its owner breaks it, and has what is in it. In a public room anybody does, what is in it stands in its place,
    /// and it is whole again somewhere else. It gets over blows after a while.
    Monster,
    /// Its owner breaks it from anywhere, and is in a club.
    Membership,
}

impl Crackable {
    /// Whether anybody may strike it, in a room like this.
    #[must_use]
    pub const fn is_for_anybody(self, is_public: bool) -> bool {
        matches!(self, Self::Master) || (matches!(self, Self::Monster) && is_public)
    }

    /// Whether it is whole again after it breaks.
    #[must_use]
    pub const fn is_mended(self, is_public: bool) -> bool {
        self.is_for_anybody(is_public)
    }

    /// Whether what is in it comes to stand in the room.
    #[must_use]
    pub const fn opens_in_the_room(self, is_public: bool) -> bool {
        match self {
            Self::Plain | Self::Membership => true,
            Self::Master => false,
            Self::Monster => is_public,
        }
    }
}

/// What furniture gives people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goods {
    /// Something to hold.
    Held,
    /// An effect.
    Effect,
}

/// From where a machine can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// From the square before it.
    Front,
    /// From every side.
    Around,
}

/// What a piece of furniture does when somebody steps onto it or off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tread {
    /// Nothing of its own. It may still have an effect on them.
    Plain,
    /// It is down while somebody is on it, or while there is somebody on each of its squares.
    Plate {
        /// Whether it takes somebody on each.
        needs_all: bool,
    },
    /// It is down while somebody is on it, and has them wear its effect until they get another.
    Costume,
    /// It is a gate, which opens for some people and turns the others away.
    Gate(Gate),
    /// Its state is how many are on it.
    Count,
    /// It gives something to whoever stays for a while.
    Serve,
    /// It holds whoever steps onto it for a while, unless its state is `0`.
    Trap,
    /// Whoever is on it is on a snowboard.
    Slope,
    /// People work out on it, facing as it does.
    Exercise,
    /// It gives the effect that is set in it, or takes that away.
    Provide,
}

/// Whom a gate opens for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Whoever is in the club.
    Club,
    /// Whoever is in the group it belongs to.
    Guild,
    /// Whoever wears one of some effects.
    Costume,
}

/// A tile that builders lay to set how high things are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Helper {
    /// Things are placed at its height.
    Stack,
    /// Things are placed and people walk at its height, which is kept in its state.
    StackAndWalk,
    /// Things are placed and people walk at its height.
    Walk,
}

impl Helper {
    /// Whether people on its squares stand at its height.
    #[must_use]
    pub const fn carries_people(self) -> bool {
        matches!(self, Self::StackAndWalk | Self::Walk)
    }
}

/// What a piece of furniture is, where that makes a difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nature {
    /// Nothing out of the ordinary.
    Ordinary,
    /// Water, in which nobody can sit or lie down.
    Water,
    /// A note that somebody has left. It stays when a room is cleared of everything else.
    Note,
    /// What lets everybody who comes by leave a note.
    StickyPole,
    /// A photo, which can be torn off the wall like a note.
    Photo,
    /// What sets the light in the room.
    Dimmer,
    /// What plays the discs in it.
    Jukebox,
    /// It gives whoever uses it something to water plants with.
    WateringCan,
    /// It leads to another like it.
    Teleporter(Teleporter),
    /// A statue with what somebody has promised to achieve. Its state is that promise.
    Promise,
    /// Something pets have a use for.
    ForPets(PetFixture),
    /// A monster plant grows from it.
    Seed,
    /// A switch that keeps the pets of the room from strolling about while it is on.
    PetStop,
    /// Something that can be put in one of its states by chance.
    Shuffled,
    /// A switch that keeps everybody from rolling the dice of the room while it is on.
    DiceStop,
    /// A switch that decides something for the whole room while it is on.
    Ruling(Rule),
    /// What opens the window in which people make a room.
    RoomMaker,
    /// An antenna, which signals come to.
    Antenna,
    /// A tile that is there to be clicked, and that nobody sees.
    ClickTile,
    /// A hole in the floor.
    BlackHole,
    /// A Link, which wired sends things through to others in the same room or elsewhere.
    Link,
    /// A chest that coins or furniture is kept in.
    Chest(Keeps),
    /// It has a window that wired opens for people.
    Window(WindowKind),
    /// A piece of a totem.
    Totem(Totem),
    /// It opens and shuts by itself as long as nobody is in it.
    Pyramid,
    /// It has an effect for its owner in it.
    EffectBox,
    /// It keeps what is said in it.
    Tent,
    /// Horses jump over it, and nobody else can.
    Fence,
    /// It has something to say when somebody says something near it.
    Talker,
    /// Whoever wears a helmet of a viking, and owns it, hews at it.
    Runestone,
    /// Two people open it together.
    MysteryBox,
    /// A space that people rent to build in.
    Space,
    /// The other of them has this.
    MysteryKey,
    /// Something is written on it.
    Trophy,
    /// People push it about.
    PuzzleBox,
    /// It blows people out of the room.
    Cannon,
    /// It takes along whatever is on it.
    Roller,
    /// It counts the seconds of a game, and starts it.
    Clock(Clock),
    /// It gives points to whoever plays a game and walks over it.
    Blob,
    /// It shows the best scores of what is played in the room.
    HighScores,
    /// Battle Banzai is played with it or on it.
    Banzai(Banzai),
    /// Freeze is played with it or on it.
    Freeze(Freeze),
    /// Football is played with it.
    Football(Football),
    /// Tag is played on it.
    Tag(Tag),
    /// A wired box, or `None` for one whose name nobody knows, which does nothing.
    Wired(Option<BoxKind>),
}

/// Which way a clock counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    /// Down, from what it is set to.
    Down,
    /// Up, from nothing.
    Up,
}

/// The colour of a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TeamColour {
    /// Red.
    Red,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Yellow.
    Yellow,
}

impl TeamColour {
    /// Its number, which is what the emulator writes down of it.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Red => 1,
            Self::Green => 2,
            Self::Blue => 3,
            Self::Yellow => 4,
        }
    }

    /// The colour a piece of furniture has in its name.
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "red" => Self::Red,
            "green" => Self::Green,
            "blue" => Self::Blue,
            "yellow" => Self::Yellow,
            _ => return None,
        })
    }
}

/// A piece of furniture of Battle Banzai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Banzai {
    /// A tile of the field, which teams colour by walking over it.
    Tile,
    /// Whoever steps onto it is in a team, or in none any more.
    Gate(TeamColour),
    /// It shows the score of a team.
    Counter(TeamColour),
    /// It shows who is ahead.
    Sphere,
    /// It takes whoever steps onto it to another like it.
    Teleporter,
    /// It rolls away from whoever runs into it, and colours tiles for them.
    Puck,
}

impl Banzai {
    /// What a behaviour stands for, without what they all begin with.
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "tile" => Self::Tile,
            "sphere" => Self::Sphere,
            "random_teleport" => Self::Teleporter,
            "puck" => Self::Puck,
            name => {
                let (what, colour) = name.split_once('_')?;
                let colour = TeamColour::named(colour)?;
                match what {
                    "gate" => Self::Gate(colour),
                    "counter" => Self::Counter(colour),
                    _ => return None,
                }
            }
        })
    }
}

/// A piece of furniture of football.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Football {
    /// A ball, which people kick.
    Ball,
    /// A ball that goes along with whoever walks into it.
    Dribbled,
    /// What goes into it counts for a team.
    Goal(TeamColour),
    /// It counts what goes into the goals of a team.
    Board(TeamColour),
    /// Whoever walks through it wears the clothes of a team.
    Gate,
}

impl Football {
    /// What a behaviour stands for.
    fn named(behaviour: &str) -> Option<Self> {
        Some(match behaviour {
            "football" => Self::Ball,
            "rebug_football" => Self::Dribbled,
            "football_gate" => Self::Gate,
            name => {
                let (what, colour) = name.strip_prefix("football_")?.split_once('_')?;
                let colour = TeamColour::named(colour)?;
                match what {
                    "goal" => Self::Goal(colour),
                    "counter" => Self::Board(colour),
                    _ => return None,
                }
            }
        })
    }

    /// Whether what it shows is of the moment, and not kept.
    const fn begins_anew(self) -> bool {
        matches!(self, Self::Ball | Self::Dribbled | Self::Board(_))
    }
}

/// What tag is played on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rink {
    /// Grass, where whoever is it has the ears of a bunny.
    Grass,
    /// Ice.
    Ice,
    /// A floor for roller skates.
    Rollers,
}

/// A piece of furniture of tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    /// Whoever is on it plays.
    Field(Rink),
    /// There is somebody who is it for each of them.
    Pole(Rink),
}

impl Tag {
    /// What a behaviour stands for.
    fn named(behaviour: &str) -> Option<Self> {
        Some(match behaviour {
            "bunnyrun_field" => Self::Field(Rink::Grass),
            "bunnyrun_pole" => Self::Pole(Rink::Grass),
            "icetag_field" => Self::Field(Rink::Ice),
            "icetag_pole" => Self::Pole(Rink::Ice),
            "rollerskate_field" => Self::Field(Rink::Rollers),
            _ => return None,
        })
    }
}

/// A piece of furniture of Freeze.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freeze {
    /// A tile of the field, which people throw snowballs onto.
    Tile,
    /// It is in the way until a snowball breaks it, and may have something in it that helps.
    Block,
    /// Where people are taken who are out.
    Exit,
    /// Whoever steps onto it is in a team, or in none any more.
    Gate(TeamColour),
    /// It shows the score of a team.
    Counter(TeamColour),
}

impl Freeze {
    /// What a behaviour stands for, without what they all begin with.
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "tile" => Self::Tile,
            "block" => Self::Block,
            "exit" => Self::Exit,
            name => {
                let (what, colour) = name.split_once('_')?;
                let colour = TeamColour::named(colour)?;
                match what {
                    "gate" => Self::Gate(colour),
                    "counter" => Self::Counter(colour),
                    _ => return None,
                }
            }
        })
    }
}

/// What a switch decides for a whole room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The list of who is here is only for those with rights.
    Chooser,
    /// Nobody takes photos.
    Camera,
    /// Nobody hands anybody anything, or puts it away.
    HandItems,
    /// Furniture that is there to be out of sight is not seen.
    Unseen,
    /// Nobody leaves by stepping onto the door.
    DoorStop,
    /// Whoever comes in is not shown the wired boxes.
    HiddenWired,
    /// Everybody may show everybody else out.
    KickWars,
    /// Wired does nothing.
    WiredStop,
}

impl Rule {
    fn of(behaviour: &str) -> Option<Self> {
        let name = behaviour.strip_prefix("wf_").unwrap_or(behaviour);
        Some(match name {
            "conf_chooser_disable" => Self::Chooser,
            "conf_camera_disable" => Self::Camera,
            "conf_handitem_block" => Self::HandItems,
            "conf_invis_control" => Self::Unseen,
            "conf_doorkick_disable" => Self::DoorStop,
            "conf_hidewired" => Self::HiddenWired,
            "conf_kickwars_enable" => Self::KickWars,
            "conf_wired_disable" => Self::WiredStop,
            _ => return None,
        })
    }
}

/// What takes people somewhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Teleporter {
    /// A booth with a door, which one steps into.
    Booth,
    /// A tile that takes whoever steps onto it.
    Tile,
    /// The same for whoever is in the club.
    ClubTile,
    /// An arrow that takes whoever walks no further.
    Arrow,
    /// What wired goes by to send people to another room. It takes nobody by itself.
    Linker,
    /// A box that takes whoever uses it to any other like it.
    Hopper,
    /// The same for whoever is in the club.
    ClubHopper,
    /// The same for whoever wears an effect.
    CostumeHopper,
}

impl Teleporter {
    /// Whether it leads to any other of its kind, rather than to one of its own.
    #[must_use]
    pub const fn is_hopper(self) -> bool {
        matches!(self, Self::Hopper | Self::ClubHopper | Self::CostumeHopper)
    }
}

/// What pets use a piece of furniture for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetFixture {
    /// They sleep in it.
    Nest,
    /// They eat from it. Its state is how much of what was in it is gone.
    Food,
    /// They drink from it. Its state is how much is left in it.
    Drink,
    /// They play with it. Its state is whether one does.
    Toy,
    /// Dragons hang from it. Its state is whether one does.
    Tree,
    /// They jump on it. Its state is whether one does.
    Trampoline,
    /// Two of a kind have young in it. Its state is whether their owners are asked for a name, or it is on its way.
    Breeding,
}

impl PetFixture {
    /// Whether its state only says whether a pet is busy with it, and is worth nothing once the room
    /// is closed or it is somewhere else.
    #[must_use]
    pub const fn is_plaything(self) -> bool {
        matches!(
            self,
            Self::Toy | Self::Tree | Self::Trampoline | Self::Breeding
        )
    }
}

impl Nature {
    /// Whether this is a teleporter that leads to one of its own, and not to any other of its kind.
    pub(crate) const fn leads_to_its_own(self) -> bool {
        matches!(self, Self::Teleporter(which) if !which.is_hopper())
    }

    /// Whether it puts whoever walks onto it in a team, or in the clothes of one.
    pub(crate) const fn is_team_gate(self) -> bool {
        matches!(
            self,
            Self::Banzai(Banzai::Gate(_))
                | Self::Freeze(Freeze::Gate(_))
                | Self::Football(Football::Gate)
        )
    }

    /// What the furniture of some behaviour is, if the behaviour says any more than its kind does.
    fn of(behaviour: &str) -> Option<Self> {
        if let Some(name) = behaviour.strip_prefix("battlebanzai_") {
            return Banzai::named(name).map(Self::Banzai);
        }
        if let Some(name) = behaviour.strip_prefix("freeze_") {
            return Freeze::named(name).map(Self::Freeze);
        }
        if let Some(football) = Football::named(behaviour) {
            return Some(Self::Football(football));
        }
        if let Some(tag) = Tag::named(behaviour) {
            return Some(Self::Tag(tag));
        }
        Some(match behaviour {
            "game_timer" => Self::Clock(Clock::Down),
            "game_upcounter" => Self::Clock(Clock::Up),
            "water" | "water_item" => Self::Water,
            "postit" => Self::Note,
            "puzzle_box" => Self::PuzzleBox,
            "mystery_box" => Self::MysteryBox,
            "mystery_key" => Self::MysteryKey,
            "trophy" => Self::Trophy,
            "cannon" => Self::Cannon,
            "jukebox" => Self::Jukebox,
            "water_can" => Self::WateringCan,
            "sticky_pole" => Self::StickyPole,
            "external_image" => Self::Photo,
            "dimmer" => Self::Dimmer,
            "teleport" => Self::Teleporter(Teleporter::Booth),
            "teleporttile" => Self::Teleporter(Teleporter::Tile),
            "club_teleporttile" => Self::Teleporter(Teleporter::ClubTile),
            "arrow" => Self::Teleporter(Teleporter::Arrow),
            "wf_room_linker" => Self::Teleporter(Teleporter::Linker),
            "hopper" => Self::Teleporter(Teleporter::Hopper),
            "club_hopper" => Self::Teleporter(Teleporter::ClubHopper),
            "costume_hopper" => Self::Teleporter(Teleporter::CostumeHopper),
            "random_state" => Self::Shuffled,
            "conf_dice_disable" | "wf_conf_dice_disable" => Self::DiceStop,
            "room_o_matic" => Self::RoomMaker,
            "antenna" => Self::Antenna,
            "blackhole" => Self::BlackHole,
            "wf_label" => Self::Wired(BoxKind::named(behaviour)),
            "wf_link" => Self::Link,
            "wf_storage_coins1" | "wf_storage_coins2" => Self::Chest(Keeps::Coins),
            "wf_storage_furni1" | "wf_storage_furni2" | "wf_storage_furni_starter" => {
                Self::Chest(Keeps::Furniture)
            }
            "totem_head" => Self::Totem(Totem::Head),
            "totem_leg" => Self::Totem(Totem::Legs),
            "totem_planet" => Self::Totem(Totem::Planet),
            "pyramid" => Self::Pyramid,
            "fx_box" => Self::EffectBox,
            "tent" => Self::Tent,
            "obstacle" => Self::Fence,
            "talking_furni" => Self::Talker,
            "viking_cotie" => Self::Runestone,
            "achievement_resolution" => Self::Promise,
            "room_invisible_click_tile" => Self::ClickTile,
            "nest" => Self::ForPets(PetFixture::Nest),
            "breeding_nest" => Self::ForPets(PetFixture::Breeding),
            "monsterplant_seed" => Self::Seed,
            "pet_food" => Self::ForPets(PetFixture::Food),
            "pet_drink" => Self::ForPets(PetFixture::Drink),
            "pet_toy" => Self::ForPets(PetFixture::Toy),
            "pet_tree" => Self::ForPets(PetFixture::Tree),
            "pet_trampoline" => Self::ForPets(PetFixture::Trampoline),
            "conf_pet_movement_disable" | "wf_conf_pet_movement_disable" => Self::PetStop,
            behaviour => {
                let window = WindowKind::named(behaviour).map(Self::Window);
                return window.or_else(|| Rule::of(behaviour).map(Self::Ruling));
            }
        })
    }
}

/// How a piece of furniture behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    /// What it is.
    pub nature: Nature,
    /// Whether it can be walked on.
    pub footing: Footing,
    /// Whom the client offers to use it.
    pub usage: Usage,
    /// What of its state the clients are shown.
    pub shown: Shown,
    /// What using it does.
    pub conduct: Conduct,
    /// What stepping onto it does, or off it.
    pub tread: Tread,
    /// Whether its state chooses among the heights its definition lists.
    pub has_heights: bool,
    /// Whether it sets how high things are placed.
    pub helper: Option<Helper>,
    /// Whether the client is always told a height of one.
    pub is_one_high: bool,
    /// A number the client is told of when the piece is put down. Hardly any kind has another than
    /// one.
    pub extra: i32,
    /// What wired may do with its state.
    pub yields: Yields,
    /// What wired notices of people on it.
    pub noticed: Noticed,
    /// Whether it stays with those who have rights in the room, where others may build a little.
    pub needs_rights: bool,
}

/// What wired may do with the state of furniture, which may stand for something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yields {
    /// Whether it may put it in another state.
    pub to_change: bool,
    /// Whether it may put it back in a state it was in.
    pub to_restoring: bool,
}

impl Yields {
    const ALL: Self = Self {
        to_change: true,
        to_restoring: true,
    };
    const NOTHING: Self = Self {
        to_change: false,
        to_restoring: false,
    };
}

/// What wired notices of people who are on furniture, apart from their walking onto it and off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noticed {
    /// Whether anybody ever walks onto it, as far as wired knows.
    pub begins: bool,
    /// Whether people have walked off it once it is moved from under them.
    pub ends_when_moved: bool,
    /// Whether everybody who takes a step on it, or is moved on it, has walked onto it once more.
    pub begins_again: bool,
}

/// What most furniture is: walked on when its definition allows it, and used to change its look.
const PLAIN: Kind = Kind {
    nature: Nature::Ordinary,
    footing: Footing::AsDefined,
    usage: Usage::ByStates,
    shown: Shown::AsSaved,
    conduct: Conduct::Switch,
    tread: Tread::Plain,
    has_heights: false,
    helper: None,
    is_one_high: false,
    extra: 1,
    yields: Yields::ALL,
    noticed: Noticed {
        begins: true,
        ends_when_moved: true,
        begins_again: false,
    },
    needs_rights: false,
};

/// Furniture that does something of its own when it is used, which it does not do yet.
const IDLE: Kind = Kind {
    conduct: Conduct::Idle,
    ..PLAIN
};

/// Furniture nobody can walk on.
const SOLID: Kind = Kind {
    footing: Footing::Never,
    ..IDLE
};

/// Furniture anybody can walk on, whatever its definition says.
const FLAT: Kind = Kind {
    footing: Footing::Always,
    ..IDLE
};

/// A wired box.
const WIRED: Kind = Kind {
    nature: Nature::Wired(None),
    usage: Usage::Rights,
    shown: Shown::Lamp,
    yields: Yields::NOTHING,
    ..FLAT
};

/// A tile that sets how high things are placed.
const fn helper(helper: Helper, extra: i32) -> Kind {
    Kind {
        usage: Usage::Rights,
        shown: Shown::BeforeSemicolon,
        helper: Some(helper),
        extra,
        ..SOLID
    }
}

const fn hidden(kind: Kind) -> Kind {
    Kind {
        shown: Shown::Nothing,
        ..kind
    }
}

const fn special(kind: Kind) -> Kind {
    Kind {
        shown: Shown::Special,
        ..kind
    }
}

const fn showing(details: Details, kind: Kind) -> Kind {
    Kind {
        shown: Shown::Details(details),
        ..kind
    }
}

const fn used_by(usage: Usage, kind: Kind) -> Kind {
    Kind { usage, ..kind }
}

const fn doing(conduct: Conduct, kind: Kind) -> Kind {
    Kind { conduct, ..kind }
}

/// Furniture that is at work or not, which clients see.
const fn working(conduct: Conduct, kind: Kind) -> Kind {
    Kind {
        conduct,
        shown: Shown::Lamp,
        ..kind
    }
}

/// Furniture that is down or not, which clients see.
const fn trodden(tread: Tread) -> Kind {
    Kind {
        tread,
        shown: Shown::Lamp,
        ..FLAT
    }
}

/// The beginnings of the names of wired boxes.
const WIRED_NAMES: [&str; 7] = [
    "wf_act_",
    "wf_cnd_",
    "wf_contract_",
    "wf_slc_",
    "wf_trg_",
    "wf_var_",
    "wf_xtra_",
];

/// A behaviour, and whether an item name is one of those that have it.
type NamedKind = (&'static str, fn(&str) -> bool);

/// The behaviours some furniture has because of what it is called, whatever the catalogue says: old
/// catalogues list all of these as `default`.
const BY_ITEM_NAME: [NamedKind; 11] = [
    ("pet_food", |name| {
        name.starts_with("petfood")
            || name.starts_with("goodie")
            || matches!(name, "pet_food_corn" | "horse_hay")
    }),
    ("pet_drink", |name| {
        name.starts_with("waterbowl") || matches!(name, "pet_waterbottle" | "horse_trough")
    }),
    ("pet_toy", |name| {
        name.starts_with("toy1")
            || name.starts_with("pet_toy_")
            || matches!(name, "toy2" | "pet_puppy_toy" | "pet_ufo_toy")
    }),
    ("nest", |name| {
        (name == "nest" || name.starts_with("nest_")) && !name.starts_with("nest_with_")
            || name.starts_with("pet_basket_")
            || name.starts_with("pet_blanket_")
            || name == "horse_hayfloor"
    }),
    ("breeding_nest", |name| name.starts_with("pet_breeding_")),
    ("monsterplant_seed", |name| name.starts_with("mnstr_seed")),
    ("badge_display", |name| name.starts_with("badge_display")),
    ("achievement_resolution", |name| {
        name.contains("_resolution") || matches!(name, "ny2013_res" | "ny2013_extrares")
    }),
    ("wf_trg_at_given_time", |name| {
        name == "wf_proto_trg_at_given_time"
    }),
    ("wf_cnd_trggrer_on_frn", |name| {
        name == "wf_proto_cnd_trggrer_on_frn"
    }),
    ("wf_act_toggle_state", |name| {
        name == "wf_ltdproto_act_toggle_state"
    }),
];

/// Boxes that are listed with the behaviour of another, by their item name, and that behaviour.
const VARIANTS: [(&str, &str); 1] = [("wf_act_move_group_step", "wf_act_move_furni_as_group")];

impl Kind {
    /// The kind of a piece of furniture, by the name of its behaviour and what it is called itself.
    ///
    /// A piece that is listed as `default` may be known by its public name, for wired, or by either of its names.
    #[must_use]
    pub fn of(behaviour: &str, public_name: &str, item_name: &str) -> Self {
        match Self::behaviour(behaviour, public_name, item_name).as_str() {
            "" | "default" => PLAIN,
            behaviour => Self::named(behaviour),
        }
    }

    /// The name of the behaviour that a piece has, whatever it is listed with. See [`of`](Self::of).
    #[must_use]
    pub fn behaviour(behaviour: &str, public_name: &str, item_name: &str) -> String {
        let mut behaviour = behaviour.trim().to_ascii_lowercase();
        let item_name = item_name.trim().to_ascii_lowercase();
        if VARIANTS.contains(&(item_name.as_str(), behaviour.as_str())) {
            behaviour.clone_from(&item_name);
        }
        if !matches!(behaviour.as_str(), "" | "default") {
            return behaviour;
        }

        let public_name = public_name.trim().to_ascii_lowercase();
        if public_name.starts_with("wf_") && Self::named(&public_name) != PLAIN {
            return public_name;
        }

        let with_and_without_colour = |name: &'_ str| {
            [
                name.to_owned(),
                name.split('*').next().unwrap_or_default().to_owned(),
            ]
        };
        [&item_name, &public_name]
            .into_iter()
            .flat_map(|name| with_and_without_colour(name))
            .flat_map(|name| BY_ITEM_NAME.iter().filter(move |(_, is_it)| is_it(&name)))
            .map(|&(behaviour, _)| behaviour.to_owned())
            .next()
            .unwrap_or(behaviour)
    }

    /// Whether its state only says what it is busy with, or who is on it, and is worth nothing once the
    /// room is closed or it is somewhere else.
    #[must_use]
    pub const fn forgets_its_state(&self) -> bool {
        let is_busy = matches!(
            self.conduct,
            Conduct::Vend(..) | Conduct::Serve(Goods::Effect) | Conduct::LetThrough
        );
        let is_plaything =
            matches!(self.nature, Nature::ForPets(fixture) if fixture.is_plaything());
        is_busy
            || is_plaything
            || matches!(self.nature, Nature::Cannon)
            || matches!(
                self.tread,
                Tread::Plate { .. } | Tread::Costume | Tread::Exercise
            )
    }

    /// The state a piece begins in that has been saved in this one: a lamp is out, however it was left,
    /// and a gate is shut.
    #[must_use]
    pub fn begins_in(self, saved: String) -> String {
        if self.shown == Shown::Lamp || matches!(self.tread, Tread::Gate(_)) {
            return "0".to_owned();
        }
        match self.nature {
            Nature::Banzai(_) | Nature::Freeze(_) => "0".to_owned(),
            Nature::Football(football) if football.begins_anew() => "0".to_owned(),
            Nature::Clock(clock) => Dial::begun(clock, &saved).text(),
            _ => saved,
        }
    }

    /// The kind a behaviour's name stands for. A name nobody knows is plain furniture.
    #[must_use]
    pub fn named(behaviour: &str) -> Self {
        if WIRED_NAMES.iter().any(|start| behaviour.starts_with(start)) {
            return Self {
                nature: Nature::Wired(BoxKind::named(behaviour)),
                needs_rights: true,
                ..WIRED
            };
        }
        let kind = building(behaviour)
            .or_else(|| controls(behaviour))
            .or_else(|| games(behaviour))
            .or_else(|| special_formats(behaviour))
            .or_else(|| idle(behaviour))
            .unwrap_or(PLAIN);
        let nature = Nature::of(behaviour).unwrap_or(kind.nature);
        Self {
            nature,
            yields: Yields {
                to_change: kind.yields.to_change && !resists_wired(behaviour),
                to_restoring: RESTORABLE.binary_search(&behaviour).is_ok(),
            },
            noticed: Noticed {
                begins: !goes_unnoticed(behaviour),
                ends_when_moved: SLIPS_AWAY.binary_search(&behaviour).is_err(),
                begins_again: matches!(
                    behaviour,
                    "blackhole" | "football_gate" | "gate" | "pyramid"
                ),
            },
            needs_rights: matches!(
                behaviour,
                "ads_bg" | "background_toner" | "cannon" | "puzzle_box" | "roller"
            ) || kind.helper.is_some_and(|helper| helper != Helper::Walk)
                || matches!(nature, Nature::Wired(_) | Nature::Chest(_)),
            ..kind
        }
    }
}

/// Whether furniture with some behaviour never says that somebody has walked onto it.
fn goes_unnoticed(behaviour: &str) -> bool {
    const FIELDS: [&str; 6] = [
        "breeding_nest",
        "bunnyrun_field",
        "colorwheel",
        "icetag_field",
        "mannequin",
        "rollerskate_field",
    ];
    FIELDS.contains(&behaviour)
        || behaviour.starts_with("crackable")
        || behaviour.starts_with("football_counter_")
}

/// The behaviours of furniture that can be moved from under people without anything noticing that they are off
/// it, in the order of the alphabet.
const SLIPS_AWAY: [&str; 101] = [
    "ads_bg",
    "arrow",
    "background_toner",
    "badge_display",
    "battlebanzai_counter_blue",
    "battlebanzai_counter_green",
    "battlebanzai_counter_red",
    "battlebanzai_counter_yellow",
    "battlebanzai_gate_blue",
    "battlebanzai_gate_green",
    "battlebanzai_gate_red",
    "battlebanzai_gate_yellow",
    "battlebanzai_random_teleport",
    "battlebanzai_sphere",
    "battlebanzai_tile",
    "blackhole",
    "breeding_nest",
    "buildarea",
    "bunnyrun_field",
    "bunnyrun_pole",
    "cannon",
    "clothing",
    "club_hopper",
    "club_teleporttile",
    "colorwheel",
    "conf_area_hide",
    "costume_hopper",
    "crackable",
    "crackable_master",
    "crackable_monster",
    "crackable_subscription_box",
    "dice",
    "dimmer",
    "effect_vendingmachine",
    "effect_vendingmachine_no_sides",
    "external_image",
    "football_counter_blue",
    "football_counter_green",
    "football_counter_red",
    "football_counter_yellow",
    "football_gate",
    "football_goal_blue",
    "football_goal_green",
    "football_goal_red",
    "football_goal_yellow",
    "freeze_block",
    "freeze_counter_blue",
    "freeze_counter_green",
    "freeze_counter_red",
    "freeze_counter_yellow",
    "freeze_exit",
    "freeze_gate_blue",
    "freeze_gate_green",
    "freeze_gate_red",
    "freeze_gate_yellow",
    "freeze_tile",
    "game_timer",
    "game_upcounter",
    "gate",
    "gift",
    "guild_gate",
    "hopper",
    "icetag_field",
    "icetag_pole",
    "information_terminal",
    "jukebox",
    "love_lock",
    "mannequin",
    "monsterplant_seed",
    "multiheight",
    "musicdisc",
    "mutearea",
    "nest",
    "obstacle",
    "onewaygate",
    "pet_toy",
    "pet_trampoline",
    "pet_tree",
    "postit",
    "puzzle_box",
    "pyramid",
    "rentable_space",
    "roller",
    "rollerskate_field",
    "snowboard_slope",
    "stack_helper",
    "stack_walk_helper",
    "step_link",
    "teleport",
    "teleporttile",
    "tile_fxprovider_nfs",
    "tile_walkmagic",
    "vendingmachine",
    "vendingmachine_no_sides",
    "vimeo",
    "vote_counter",
    "water_item",
    "wf_conf_area_hide",
    "wf_highscore",
    "wf_room_linker",
    "youtube",
];

/// The behaviours of furniture that wired may put back in a state it was in, in the order of the alphabet.
/// A state it can toggle is not always one of these: a teleport's says who is in it.
const RESTORABLE: [&str; 64] = [
    "achievement_resolution",
    "antenna",
    "battlebanzai_puck",
    "blackhole",
    "club_gate",
    "colorplate",
    "conf_area_hide",
    "conf_camera_disable",
    "conf_chooser_disable",
    "conf_dice_disable",
    "conf_doorkick_disable",
    "conf_handitem_block",
    "conf_hidewired",
    "conf_invis_control",
    "conf_kickwars_enable",
    "conf_pet_movement_disable",
    "conf_queue_speed",
    "conf_wired_disable",
    "default",
    "effect_gate",
    "effect_giver",
    "effect_tile",
    "effect_tile_group",
    "effect_toggle",
    "football",
    "fx_box",
    "game_timer",
    "game_upcounter",
    "gate",
    "guild_furni",
    "guild_gate",
    "gym_equipment",
    "handitem",
    "handitem_tile",
    "multiheight",
    "plants",
    "pressureplate",
    "pressureplate_group",
    "pyramid",
    "random_state",
    "rebug_football",
    "recolorable",
    "room_invisible_click_tile",
    "room_o_matic",
    "snowboard_slope",
    "sticky_pole",
    "switch",
    "switch_remote_control",
    "talking_furni",
    "tent",
    "totem_head",
    "totem_leg",
    "totem_planet",
    "trap",
    "water_can",
    "wf_blob",
    "wf_conf_area_hide",
    "wf_conf_dice_disable",
    "wf_conf_doorkick_disable",
    "wf_conf_handitem_block",
    "wf_conf_hidewired",
    "wf_conf_invis_control",
    "wf_conf_queue_speed",
    "wf_conf_wired_disable",
];

/// Whether the state of furniture with some behaviour stands for something that wired is not to touch: a
/// score, what is in it, or whom it belongs to.
fn resists_wired(behaviour: &str) -> bool {
    const KINDS: [&str; 7] = [
        "battlebanzai_counter_",
        "battlebanzai_gate_",
        "crackable",
        "football_counter_",
        "freeze_counter_",
        "freeze_gate_",
        "wf_storage_",
    ];
    KINDS.iter().any(|start| behaviour.starts_with(start))
        || is_machinery(behaviour)
        || is_playing_field(behaviour)
}

/// What takes people somewhere, gives them something or belongs to somebody.
fn is_machinery(behaviour: &str) -> bool {
    matches!(
        behaviour,
        "arrow"
            | "badge_display"
            | "breeding_nest"
            | "clothing"
            | "club_hopper"
            | "club_teleporttile"
            | "costume_hopper"
            | "effect_tile"
            | "effect_tile_group"
            | "effect_vendingmachine"
            | "effect_vendingmachine_no_sides"
            | "gift"
            | "gym_equipment"
            | "hopper"
            | "mannequin"
            | "monsterplant_seed"
            | "obstacle"
            | "onewaygate"
            | "pet_drink"
            | "pet_food"
            | "pet_toy"
            | "pressureplate"
            | "pressureplate_group"
            | "puzzle_box"
            | "roller"
            | "switch"
            | "teleport"
            | "teleporttile"
            | "tent"
            | "trap"
            | "trophy"
            | "vendingmachine"
            | "vendingmachine_no_sides"
            | "water"
            | "wf_room_linker"
    )
}

/// What games are played with and on.
fn is_playing_field(behaviour: &str) -> bool {
    matches!(
        behaviour,
        "battlebanzai_puck"
            | "battlebanzai_random_teleport"
            | "battlebanzai_tile"
            | "bunnyrun_field"
            | "bunnyrun_pole"
            | "football"
            | "freeze_block"
            | "freeze_exit"
            | "freeze_tile"
            | "icetag_field"
            | "icetag_pole"
            | "rollerskate_field"
    )
}

/// Gates, lifts and the builders' tiles: what a room is built with.
fn building(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "gate" | "blackhole" => Kind {
            footing: Footing::WhenOpen,
            usage: Usage::Rights,
            conduct: Conduct::Gate,
            ..PLAIN
        },
        "snowboard_slope" => Kind {
            tread: Tread::Slope,
            conduct: Conduct::Lift,
            has_heights: true,
            ..PLAIN
        },
        "multiheight" => Kind {
            conduct: Conduct::Lift,
            has_heights: true,
            ..PLAIN
        },
        "water_item" => Kind {
            has_heights: true,
            ..IDLE
        },
        "stack_helper" => helper(Helper::Stack, 1),
        "stack_walk_helper" => helper(Helper::StackAndWalk, 2_147_483_001),
        "tile_walkmagic" => helper(Helper::Walk, 0),
        "pyramid" => Kind {
            footing: Footing::WhenOpen,
            usage: Usage::Nobody,
            ..IDLE
        },
        "trophy" => Kind {
            is_one_high: true,
            ..PLAIN
        },
        "guild_furni" => used_by(Usage::Rights, PLAIN),
        "random_state" => used_by(Usage::Everybody, PLAIN),
        _ => return None,
    })
}

/// What moves people, gives them something, or sets something in the room.
fn controls(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "arrow" | "club_teleporttile" | "teleporttile" => used_by(Usage::Everybody, hidden(FLAT)),
        "teleport" => used_by(Usage::Everybody, hidden(IDLE)),
        "vendingmachine"
        | "vendingmachine_no_sides"
        | "effect_vendingmachine"
        | "effect_vendingmachine_no_sides" => {
            let goods = if behaviour.starts_with("effect") {
                Goods::Effect
            } else {
                Goods::Held
            };
            let reach = if behaviour.ends_with("no_sides") {
                Reach::Around
            } else {
                Reach::Front
            };
            used_by(Usage::Everybody, working(Conduct::Vend(goods, reach), IDLE))
        }
        "switch" => used_by(Usage::Everybody, doing(Conduct::Press, IDLE)),
        "switch_remote_control" => used_by(Usage::Everybody, doing(Conduct::PressFromAfar, IDLE)),
        "postit" | "puzzle_box" => used_by(Usage::Everybody, SOLID),
        "dice" => used_by(Usage::Rights, doing(Conduct::Roll, SOLID)),
        "dimmer" => used_by(Usage::Rights, SOLID),
        "cannon" => used_by(Usage::Rights, hidden(SOLID)),
        "onewaygate" => doing(Conduct::LetThrough, hidden(SOLID)),
        "club_hopper" | "costume_hopper" | "hopper" => hidden(SOLID),
        "pressureplate" => trodden(Tread::Plate { needs_all: false }),
        "pressureplate_group" => trodden(Tread::Plate { needs_all: true }),
        "club_gate" => Kind {
            tread: Tread::Gate(Gate::Club),
            ..doing(Conduct::SwitchForTheClub, FLAT)
        },
        "effect_gate" => Kind {
            tread: Tread::Gate(Gate::Costume),
            ..doing(Conduct::Switch, FLAT)
        },
        "obstacle" => hidden(FLAT),
        "effect_tile" | "effect_tile_group" => used_by(Usage::Nobody, trodden(Tread::Costume)),
        "roller" => Kind {
            nature: Nature::Roller,
            ..used_by(Usage::Nobody, hidden(FLAT))
        },
        "gym_equipment" => used_by(
            Usage::Nobody,
            Kind {
                tread: Tread::Exercise,
                ..hidden(FLAT)
            },
        ),
        "wf_room_linker" => used_by(Usage::Nobody, hidden(FLAT)),
        "conf_pet_movement_disable" | "wf_conf_pet_movement_disable" => {
            used_by(Usage::Rights, doing(Conduct::Flip, PLAIN))
        }
        "wf_label" => WIRED,
        "guild_gate" => Kind {
            tread: Tread::Gate(Gate::Guild),
            ..used_by(Usage::Nobody, IDLE)
        },
        "effect_giver" => working(Conduct::Serve(Goods::Effect), IDLE),
        "pet_toy" | "pet_trampoline" | "pet_tree" => hidden(IDLE),
        "conf_queue_speed" | "wf_conf_queue_speed" => {
            used_by(Usage::Rights, doing(Conduct::SetPace, IDLE))
        }
        name if is_room_control(name) => used_by(Usage::Rights, doing(Conduct::Flip, IDLE)),
        _ => return None,
    })
}

/// Whether a behaviour is one of the switches that turn something off for a whole room.
fn is_room_control(behaviour: &str) -> bool {
    let name = behaviour.strip_prefix("wf_").unwrap_or(behaviour);
    matches!(
        name,
        "conf_camera_disable"
            | "conf_chooser_disable"
            | "conf_dice_disable"
            | "conf_doorkick_disable"
            | "conf_handitem_block"
            | "conf_hidewired"
            | "conf_invis_control"
            | "conf_kickwars_enable"
            | "conf_wired_disable"
    )
}

/// Balls, goals, scoreboards and the fields they stand on.
fn games(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "battlebanzai_puck" | "football" | "rebug_football" => Kind {
            footing: Footing::Always,
            ..PLAIN
        },
        "battlebanzai_random_teleport"
        | "battlebanzai_sphere"
        | "battlebanzai_tile"
        | "bunnyrun_field"
        | "freeze_exit"
        | "freeze_tile"
        | "icetag_field"
        | "rollerskate_field" => FLAT,
        "bunnyrun_pole" | "icetag_pole" => SOLID,
        "freeze_block" => Kind {
            footing: Footing::WhenBroken,
            ..PLAIN
        },
        "game_timer" | "game_upcounter" => Kind {
            shown: Shown::BeforeTab,
            ..SOLID
        },
        name if ["battlebanzai_gate_", "freeze_gate_"]
            .iter()
            .any(|start| name.starts_with(start)) =>
        {
            Kind {
                footing: Footing::BetweenGames,
                ..IDLE
            }
        }
        name if ["battlebanzai_counter_", "freeze_counter_"]
            .iter()
            .any(|start| name.starts_with(start)) =>
        {
            SOLID
        }
        name if name.starts_with("football_counter_") => SOLID,
        name if name.starts_with("football_goal_") => IDLE,
        _ => return None,
    })
}

/// What tells the client about itself in a format of its own.
const fn cracking(what: Crackable) -> Kind {
    Kind {
        usage: Usage::Nobody,
        shown: Shown::Cracks,
        conduct: Conduct::Crack(what),
        ..SOLID
    }
}

fn special_formats(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "ads_bg" => showing(Details::Values(Values::Advert), FLAT),
        "step_link" => showing(Details::Values(Values::Link), FLAT),
        "tile_fxprovider_nfs" => Kind {
            tread: Tread::Provide,
            ..showing(Details::Values(Values::Effect), FLAT)
        },
        "rentable_space" => Kind {
            nature: Nature::Space,
            ..showing(Details::Tenant, FLAT)
        },
        "football_gate" => showing(Details::Kits, FLAT),
        "wf_highscore" => Kind {
            nature: Nature::HighScores,
            conduct: Conduct::Show,
            ..special(FLAT)
        },
        "badge_display" => showing(Details::Badge, SOLID),
        "buildarea" => showing(Details::Values(Values::BuildArea), SOLID),
        "clothing" => showing(Details::Clothing, SOLID),
        "love_lock" => showing(Details::Lock, SOLID),
        "mannequin" => showing(Details::Mannequin, SOLID),
        "mutearea" => showing(Details::Values(Values::MuteArea), SOLID),
        "vimeo" => showing(Details::Values(Values::Vimeo), SOLID),
        "vote_counter" => showing(Details::Votes, SOLID),
        "youtube" => showing(Details::Video, SOLID),
        "monsterplant_seed" => showing(Details::Rarity, SOLID),
        "conf_area_hide" | "wf_conf_area_hide" => used_by(
            Usage::Rights,
            showing(Details::Values(Values::HiddenArea), SOLID),
        ),
        "crackable_monster" => used_by(Usage::Rights, cracking(Crackable::Monster)),
        "crackable" => Kind {
            is_one_high: true,
            ..cracking(Crackable::Plain)
        },
        "crackable_master" => cracking(Crackable::Master),
        "crackable_subscription_box" => cracking(Crackable::Membership),
        "gift" => Kind {
            shown: Shown::Gift,
            extra: 0,
            ..SOLID
        },
        "information_terminal" => used_by(
            Usage::Everybody,
            showing(Details::Values(Values::Terminal), SOLID),
        ),
        "background_toner" => used_by(Usage::Rights, showing(Details::Toner, IDLE)),
        "achievement_resolution" => showing(Details::Promise, IDLE),
        "plants" => showing(Details::Plant, IDLE),
        "recolorable" => Kind {
            has_heights: true,
            ..showing(Details::Colour, PLAIN)
        },
        name if name.starts_with("wf_storage_") => used_by(Usage::Rights, special(IDLE)),
        _ => return None,
    })
}

/// The rest of what does something of its own when it is used.
fn idle(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "pet_food" => Kind {
            conduct: Conduct::Feed,
            ..IDLE
        },
        "pet_drink" => Kind {
            conduct: Conduct::Fill,
            ..IDLE
        },
        "breeding_nest" => FLAT,
        "colorplate" => Kind {
            tread: Tread::Count,
            ..PLAIN
        },
        "colorwheel" => doing(Conduct::Spin, SOLID),
        "effect_toggle" => doing(Conduct::PressInCostume, IDLE),
        "handitem" => doing(Conduct::Serve(Goods::Held), IDLE),
        "handitem_tile" => Kind {
            tread: Tread::Serve,
            ..doing(Conduct::Serve(Goods::Held), IDLE)
        },
        "external_image" | "jukebox" | "wf_link" => SOLID,
        "musicdisc" => Kind { extra: 0, ..SOLID },
        "antenna" => PLAIN,
        "trap" => Kind {
            tread: Tread::Trap,
            ..PLAIN
        },
        "fireworks" => doing(Conduct::Explode, IDLE),
        "totem_leg" | "totem_planet" => doing(Conduct::Switch, IDLE),
        "fx_box" | "mystery_box" | "mystery_key" | "nest" | "room_o_matic" | "sticky_pole"
        | "tent" | "totem_head" | "viking_cotie" | "water_can" => IDLE,
        "wf_blob" => Kind {
            nature: Nature::Blob,
            ..IDLE
        },
        name if name.starts_with("wf_ui_") => SOLID,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn a_box_listed_with_the_behaviour_of_another_is_known_by_its_name() {
        let listed = |name| Kind::of("wf_act_move_furni_as_group", "", name);
        assert_eq!(
            listed("WF_ACT_MOVE_GROUP_STEP"),
            Kind::named("wf_act_move_group_step")
        );
        assert_eq!(listed("a_box"), Kind::named("wf_act_move_furni_as_group"));
        assert_ne!(listed("a_box"), listed("wf_act_move_group_step"));
    }

    #[test]
    fn what_games_show_is_of_the_moment_and_what_people_wear_for_them_is_kept() {
        let begins = |name| Kind::named(name).begins_in("7".to_owned());
        for name in [
            "football",
            "rebug_football",
            "football_counter_red",
            "freeze_tile",
        ] {
            assert_eq!(begins(name), "0", "{name}");
        }
        for name in ["football_gate", "football_goal_red", "icetag_pole"] {
            assert_eq!(begins(name), "7", "{name}");
        }
    }
}
