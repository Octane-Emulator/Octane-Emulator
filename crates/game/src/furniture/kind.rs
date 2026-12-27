//! How a piece of furniture behaves.
//!
//! A hotel's catalogue names a behaviour for each piece, some six hundred of them. What a room has
//! to know of every one is the same few things: whether it can be walked on, who is offered to use
//! it, what of its state is shown, and what using it does. [`Kind`] is those things.
//!
//! Most of the names stand for games, wired and other machinery that is not here yet. Such a piece
//! stands in the room as it should, can be placed, moved and picked up, and does nothing when it is
//! used; one with a wire format of its own ([`Shown::Special`]) is shown in its first state.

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
    /// It, if it is a number, and `0` if it is not.
    Number,
    /// What comes before a semicolon.
    BeforeSemicolon,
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
    /// It opens or closes, unless somebody stands in it.
    Gate,
    /// It goes to its next height, unless something stands on it.
    Lift,
    /// A bowl of food. It goes on to its next state, as long as there is something in it.
    Feed,
    /// A bowl of water. Whoever uses it walks up to it and fills it.
    Fill,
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
    /// Something pets have a use for.
    ForPets(PetFixture),
    /// A switch that keeps the pets of the room from strolling about while it is on.
    PetStop,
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
}

impl PetFixture {
    /// Whether its state only says whether a pet is busy with it, and is worth nothing once the room
    /// is closed or it is somewhere else.
    #[must_use]
    pub const fn is_plaything(self) -> bool {
        matches!(self, Self::Toy | Self::Tree | Self::Trampoline)
    }
}

impl Nature {
    fn of(behaviour: &str) -> Self {
        match behaviour {
            "water" | "water_item" => Self::Water,
            "postit" => Self::Note,
            "nest" => Self::ForPets(PetFixture::Nest),
            "pet_food" => Self::ForPets(PetFixture::Food),
            "pet_drink" => Self::ForPets(PetFixture::Drink),
            "pet_toy" => Self::ForPets(PetFixture::Toy),
            "pet_tree" => Self::ForPets(PetFixture::Tree),
            "pet_trampoline" => Self::ForPets(PetFixture::Trampoline),
            "conf_pet_movement_disable" | "wf_conf_pet_movement_disable" => Self::PetStop,
            _ => Self::Ordinary,
        }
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
    /// Whether its state chooses among the heights its definition lists.
    pub has_heights: bool,
    /// Whether it sets how high things are placed.
    pub helper: Option<Helper>,
    /// Whether the client is always told a height of one.
    pub is_one_high: bool,
    /// A number the client is told of when the piece is put down. Hardly any kind has another than
    /// one.
    pub extra: i32,
}

/// What most furniture is: walked on when its definition allows it, and used to change its look.
const PLAIN: Kind = Kind {
    nature: Nature::Ordinary,
    footing: Footing::AsDefined,
    usage: Usage::ByStates,
    shown: Shown::AsSaved,
    conduct: Conduct::Switch,
    has_heights: false,
    helper: None,
    is_one_high: false,
    extra: 1,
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
    usage: Usage::Rights,
    shown: Shown::Nothing,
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

const fn used_by(usage: Usage, kind: Kind) -> Kind {
    Kind { usage, ..kind }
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
const BY_ITEM_NAME: [NamedKind; 10] = [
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

impl Kind {
    /// The kind of a piece of furniture, by the name of its behaviour and what it is called itself.
    ///
    /// A piece that is listed as `default` may be known by its public name, for wired, or by its
    /// item name.
    #[must_use]
    pub fn of(behaviour: &str, public_name: &str, item_name: &str) -> Self {
        let behaviour = behaviour.trim().to_ascii_lowercase();
        if !matches!(behaviour.as_str(), "" | "default") {
            return Self::named(&behaviour);
        }

        let public_name = public_name.trim().to_ascii_lowercase();
        if public_name.starts_with("wf_") {
            let kind = Self::named(&public_name);
            if kind != PLAIN {
                return kind;
            }
        }

        let item_name = item_name.trim().to_ascii_lowercase();
        let without_colour = item_name.split('*').next().unwrap_or_default();
        [item_name.as_str(), without_colour]
            .into_iter()
            .flat_map(|name| BY_ITEM_NAME.iter().filter(move |(_, is_it)| is_it(name)))
            .map(|(behaviour, _)| Self::named(behaviour))
            .next()
            .unwrap_or(PLAIN)
    }

    /// The kind a behaviour's name stands for. A name nobody knows is plain furniture.
    #[must_use]
    pub fn named(behaviour: &str) -> Self {
        if WIRED_NAMES.iter().any(|start| behaviour.starts_with(start)) {
            return WIRED;
        }
        let kind = building(behaviour)
            .or_else(|| controls(behaviour))
            .or_else(|| games(behaviour))
            .or_else(|| special_formats(behaviour))
            .or_else(|| idle(behaviour))
            .unwrap_or(PLAIN);
        Self {
            nature: Nature::of(behaviour),
            ..kind
        }
    }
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
        "multiheight" | "snowboard_slope" => Kind {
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
        "teleport"
        | "vendingmachine"
        | "vendingmachine_no_sides"
        | "effect_vendingmachine"
        | "effect_vendingmachine_no_sides" => used_by(Usage::Everybody, hidden(IDLE)),
        "switch" | "switch_remote_control" => used_by(Usage::Everybody, IDLE),
        "postit" | "puzzle_box" => used_by(Usage::Everybody, SOLID),
        "dice" | "dimmer" => used_by(Usage::Rights, SOLID),
        "cannon" => used_by(Usage::Rights, hidden(SOLID)),
        "club_hopper" | "costume_hopper" | "hopper" | "onewaygate" => hidden(SOLID),
        "club_gate" | "effect_gate" | "obstacle" | "pressureplate" | "pressureplate_group" => {
            hidden(FLAT)
        }
        "effect_tile" | "effect_tile_group" | "gym_equipment" | "roller" | "wf_room_linker" => {
            used_by(Usage::Nobody, hidden(FLAT))
        }
        "conf_pet_movement_disable" | "wf_conf_pet_movement_disable" => {
            used_by(Usage::Rights, PLAIN)
        }
        "wf_label" => WIRED,
        "guild_gate" => used_by(Usage::Nobody, hidden(IDLE)),
        "effect_giver" | "pet_toy" | "pet_trampoline" | "pet_tree" => hidden(IDLE),
        name if is_room_control(name) => used_by(Usage::Rights, IDLE),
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
            | "conf_queue_speed"
            | "conf_wired_disable"
    )
}

/// Balls, goals, scoreboards and the fields they stand on.
fn games(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "battlebanzai_puck"
        | "battlebanzai_random_teleport"
        | "battlebanzai_sphere"
        | "battlebanzai_tile"
        | "football"
        | "freeze_exit"
        | "freeze_tile"
        | "rebug_football" => hidden(FLAT),
        "bunnyrun_field" | "icetag_field" | "rollerskate_field" => FLAT,
        "bunnyrun_pole" | "icetag_pole" => SOLID,
        "freeze_block" | "game_timer" => hidden(SOLID),
        "game_upcounter" => Kind {
            shown: Shown::Number,
            ..SOLID
        },
        name if [
            "battlebanzai_counter_",
            "battlebanzai_gate_",
            "football_counter_",
        ]
        .iter()
        .chain(&["freeze_counter_", "freeze_gate_"])
        .any(|start| name.starts_with(start)) =>
        {
            hidden(SOLID)
        }
        name if name.starts_with("football_goal_") => IDLE,
        _ => return None,
    })
}

/// What tells the client about itself in a format of its own.
fn special_formats(behaviour: &str) -> Option<Kind> {
    Some(match behaviour {
        "ads_bg"
        | "football_gate"
        | "rentable_space"
        | "step_link"
        | "tile_fxprovider_nfs"
        | "wf_highscore" => special(FLAT),
        "badge_display" | "buildarea" | "clothing" | "love_lock" | "mannequin"
        | "monsterplant_seed" | "mutearea" | "vimeo" | "vote_counter" | "youtube" => special(SOLID),
        "conf_area_hide" | "wf_conf_area_hide" | "crackable_monster" => {
            used_by(Usage::Rights, special(SOLID))
        }
        "crackable" => Kind {
            is_one_high: true,
            ..used_by(Usage::Nobody, special(SOLID))
        },
        "crackable_master" | "crackable_subscription_box" => used_by(Usage::Nobody, special(SOLID)),
        "gift" => Kind {
            extra: 0,
            ..special(SOLID)
        },
        "information_terminal" => used_by(Usage::Everybody, special(SOLID)),
        "background_toner" => used_by(Usage::Rights, special(IDLE)),
        "plants" => special(IDLE),
        "recolorable" => Kind {
            has_heights: true,
            ..special(IDLE)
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
        "colorwheel" | "external_image" | "jukebox" | "wf_link" => SOLID,
        "musicdisc" => Kind { extra: 0, ..SOLID },
        "antenna" | "effect_toggle" | "fireworks" | "fx_box" | "handitem" | "handitem_tile"
        | "mystery_box" | "mystery_key" | "nest" | "room_o_matic" | "sticky_pole" | "tent"
        | "totem_head" | "totem_leg" | "totem_planet" | "viking_cotie" | "water_can"
        | "wf_blob" => IDLE,
        name if name.starts_with("wf_ui_") => SOLID,
        _ => return None,
    })
}
