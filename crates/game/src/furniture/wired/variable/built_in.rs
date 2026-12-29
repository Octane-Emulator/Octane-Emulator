//! The variables that are there by themselves, such as where a piece of furniture is.
//!
//! The client knows most of them by numbers of their own, which are fixed.

use super::Holder;

/// What can be done with a variable.
type Uses = u8;

const NOTHING: Uses = 0;
/// Everything of its sort has it at any time.
const ALWAYS: Uses = 1;
/// It can be given and taken.
const GIVEN: Uses = 2;
/// A number goes with it.
const NUMBER: Uses = 4;
/// That can be changed.
const SET: Uses = 8;

/// A variable that is there by itself.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct BuiltIn {
    /// The number the client knows it by, if it is on the client's list.
    number: Option<&'static str>,
    /// What it is called.
    name: &'static str,
    /// What it is called on that list.
    shown: &'static str,
    uses: Uses,
    /// What its numbers are called there, if they are called anything.
    texts: Option<&'static [(i32, &'static str)]>,
}

impl BuiltIn {
    const fn new(number: &'static str, name: &'static str, uses: Uses) -> Self {
        Self {
            number: Some(number),
            name,
            shown: name,
            uses,
            texts: None,
        }
    }

    /// One the client does not know of, though a box can have been set to it.
    const fn unlisted(name: &'static str, uses: Uses) -> Self {
        Self {
            number: None,
            ..Self::new("", name, uses)
        }
    }

    const fn shown_as(self, shown: &'static str) -> Self {
        Self { shown, ..self }
    }

    const fn with_texts(self, texts: &'static [(i32, &'static str)]) -> Self {
        Self {
            texts: Some(texts),
            ..self
        }
    }

    /// What it is called.
    pub(super) const fn name(&self) -> &'static str {
        self.name
    }

    /// What it is called on the client's list.
    pub(super) const fn shown(&self) -> &'static str {
        self.shown
    }

    /// What its numbers are called there, if they are called anything.
    pub(super) const fn texts(&self) -> Option<&'static [(i32, &'static str)]> {
        self.texts
    }

    const fn can(&self, use_: Uses) -> bool {
        self.uses & use_ != 0
    }

    pub(super) const fn is_always_there(&self) -> bool {
        self.can(ALWAYS)
    }

    pub(super) const fn can_be_given(&self) -> bool {
        self.can(GIVEN)
    }

    /// Whether boxes can ask for it. That furniture moves freely only conditions can.
    pub(super) fn can_be_asked_for(&self) -> bool {
        self.name != MOVES_FREELY
    }

    pub(super) const fn has_number(&self) -> bool {
        self.can(NUMBER)
    }

    pub(super) const fn can_be_set(&self) -> bool {
        self.can(SET)
    }

    /// Whether it says who has rights in the room.
    pub(super) fn is_rights(&self) -> bool {
        self.name == RIGHTS
    }

    /// Whether it is about some sort of thing that not every room has.
    pub(super) fn is_special(&self) -> bool {
        self.name.starts_with('~')
    }
}

/// Whether somebody has rights in the room.
pub(super) const RIGHTS: &str = "@has_rights";

/// Whether furniture lets others through.
const MOVES_FREELY: &str = "@can_move_freely";

/// What some variables used to be called, and what they are now.
const RENAMED: [(&str, &str); 27] = [
    (
        "@current_time.millisecond_of_second",
        "@current_time.milliseconds_of_seconds",
    ),
    (
        "~recolorable_furni.color.rgb.r",
        "~recolorable_furni.color.rgb.red",
    ),
    (
        "~recolorable_furni.color.rgb.g",
        "~recolorable_furni.color.rgb.green",
    ),
    (
        "~recolorable_furni.color.rgb.b",
        "~recolorable_furni.color.rgb.blue",
    ),
    (
        "@projectile.animation.is_traveling",
        "@projectile.animation.is_travelling",
    ),
    (
        "@projectile.animation.tiles_traveled",
        "@projectile.animation.tiles_travelled",
    ),
    ("@position.x", "@position_x"),
    ("@position.y", "@position_y"),
    ("@effect", "@effect_id"),
    ("@handitems", "@handitem_id"),
    ("@handitem", "@handitem_id"),
    ("@team.score", "@team_score"),
    ("@player.score", "@player_score"),
    ("@team.color", "@team_color"),
    ("@team.type", "@team_type"),
    ("@event.chat.type", "@chat_type"),
    ("@event.chat.style", "@chat_style"),
    ("@event.signal.antenna_id", "@antenna_id"),
    ("@is_mute", "@is_muted"),
    ("@teams.red.score", "@team_red_score"),
    ("@teams.green.score", "@team_green_score"),
    ("@teams.blue.score", "@team_blue_score"),
    ("@teams.yellow.score", "@team_yellow_score"),
    ("@teams.red.size", "@team_red_size"),
    ("@teams.green.size", "@team_green_size"),
    ("@teams.blue.size", "@team_blue_size"),
    ("@teams.yellow.size", "@team_yellow_size"),
];

/// What there is to know of people.
const PEOPLE: [BuiltIn; 67] = [
    BuiltIn::new("-200", "@index", ALWAYS | NUMBER),
    BuiltIn::new("-205", "@type", ALWAYS | NUMBER).with_texts(&[
        (1, "User"),
        (2, "Pet"),
        (3, "Old bot"),
        (4, "Bot"),
    ]),
    BuiltIn::new("-206", "@gender", ALWAYS | NUMBER).with_texts(&[
        (-1, "Unknown"),
        (0, "M"),
        (1, "F"),
    ]),
    BuiltIn::new("-210", "@level", ALWAYS | NUMBER),
    BuiltIn::new("-211", "@achievement_score", ALWAYS | NUMBER),
    BuiltIn::new("-220", "@is_hc", NOTHING),
    BuiltIn::new("-221", "@has_rights", GIVEN),
    BuiltIn::new("-222", "@is_group_admin", NOTHING),
    BuiltIn::new("-223", "@is_owner", NOTHING),
    BuiltIn::new("-230", "@position_x", ALWAYS | NUMBER | SET).shown_as("@position.x"),
    BuiltIn::new("-231", "@position_y", ALWAYS | NUMBER | SET).shown_as("@position.y"),
    BuiltIn::new("-232", "@direction", ALWAYS | NUMBER | SET).with_texts(&[
        (0, "N"),
        (1, "NE"),
        (2, "E"),
        (3, "SE"),
        (4, "S"),
        (5, "SW"),
        (6, "W"),
        (7, "NW"),
    ]),
    BuiltIn::new("-233", "@altitude", ALWAYS | NUMBER | SET),
    BuiltIn::new("-234", "@position", ALWAYS | NUMBER | SET).with_texts(&[]),
    BuiltIn::new("-237", "@team_score", NUMBER | SET).shown_as("@team.score"),
    BuiltIn::new("-238", "@team_color", NUMBER)
        .shown_as("@team.color")
        .with_texts(&[(1, "Red"), (2, "Green"), (3, "Blue"), (4, "Yellow")]),
    BuiltIn::new("-239", "@team_type", NUMBER)
        .shown_as("@team.type")
        .with_texts(&[
            (0, "Battle Banzai"),
            (1, "Freeze"),
            (2, "Tagging"),
            (3, "Swimming"),
            (4, "Wired"),
        ]),
    BuiltIn::new("-240", "@handitem_id", GIVEN | NUMBER | SET).shown_as("@handitem"),
    BuiltIn::new("-241", "@effect_id", NUMBER | SET).shown_as("@effect"),
    BuiltIn::new("-242", "@is_frozen", NOTHING),
    BuiltIn::new("-243", "@is_muted", NOTHING),
    BuiltIn::new("-244", "@is_trading", NOTHING),
    BuiltIn::new("-245", "@habbicon", GIVEN | NUMBER | SET),
    BuiltIn::new("-246", "@is_camera_controlled", NOTHING),
    BuiltIn::new("-247", "@wired_effect", ALWAYS | NUMBER | SET),
    BuiltIn::new("-250", "@favourite_group_id", NUMBER),
    BuiltIn::new("-260", "@dance", NUMBER).with_texts(&[
        (1, "Dance"),
        (2, "Pogo Mogo"),
        (3, "Duck Funck"),
        (4, "The Rollie"),
    ]),
    BuiltIn::new("-261", "@sign", NUMBER),
    BuiltIn::new("-262", "@is_idle", NOTHING),
    BuiltIn::new("-266", "@room_entry.method", ALWAYS | NUMBER).with_texts(&[
        (0, "Default"),
        (2, "Teleport"),
        (3, "Room Network"),
    ]),
    BuiltIn::new("-267", "@room_entry.teleport_id", NUMBER),
    BuiltIn::new("-270", "@user_id", NUMBER),
    BuiltIn::new("-271", "@pet_id", NUMBER),
    BuiltIn::new("-272", "@bot_id", NUMBER),
    BuiltIn::new("-280", "@pet_owner_id", NUMBER),
    BuiltIn::new("-281", "@transaction.in_trade", NOTHING),
    BuiltIn::new("-282", "@transaction.start_time", NUMBER),
    BuiltIn::new("-283", "@transaction.contract_id", NUMBER),
    BuiltIn::new("-284", "@transaction.state", NUMBER)
        .with_texts(&[(1, "Adding Items"), (2, "Confirmed")]),
    BuiltIn::new("-285", "@transaction.can_accept", NOTHING),
    BuiltIn::new("-286", "@transaction.current_multiplier", NUMBER),
    BuiltIn::new("~400", "~pet.level", NUMBER),
    BuiltIn::new("~401", "~pet.experience", NUMBER),
    BuiltIn::new("~402", "~pet.energy", NUMBER),
    BuiltIn::new("~403", "~pet.happiness", NUMBER),
    BuiltIn::new("~410", "~pet.max_level", NUMBER),
    BuiltIn::new("~411", "~pet.experience_required", NUMBER),
    BuiltIn::new("~412", "~pet.max_energy", NUMBER),
    BuiltIn::new("~413", "~pet.max_happiness", NUMBER),
    BuiltIn::new("~420", "~pet.scratches", NUMBER),
    BuiltIn::new("~430", "~pet.owner_id", NUMBER),
    BuiltIn::new("~431", "~pet.creation_time", NUMBER),
    BuiltIn::new("~500", "~horse.has_saddle", NOTHING),
    BuiltIn::new("~501", "~horse.is_riding", NOTHING),
    BuiltIn::new("~502", "~horse.controller_user_id", NUMBER),
    BuiltIn::new("~600", "~plant.rarity_level", NUMBER),
    BuiltIn::new("~601", "~plant.shape", NUMBER),
    BuiltIn::new("~602", "~plant.color", NUMBER),
    BuiltIn::new("~610", "~plant.can_breed", NOTHING),
    BuiltIn::new("~611", "~plant.can_harvest", NOTHING),
    BuiltIn::new("~612", "~plant.can_revive", NOTHING),
    BuiltIn::new("~613", "~plant.is_dead", NOTHING),
    BuiltIn::new("~614", "~plant.is_growing", NOTHING),
    BuiltIn::new("~615", "~plant.remaining_wellbeing_seconds", NUMBER),
    BuiltIn::new("~616", "~plant.remaining_growing_seconds", NUMBER),
    BuiltIn::new("~617", "~plant.max_wellbeing_seconds", NUMBER),
    BuiltIn::unlisted("@player_score", NUMBER | SET),
];

/// What there is to know of furniture.
const FURNITURE: [BuiltIn; 56] = [
    BuiltIn::new("-100", "@id", ALWAYS | NUMBER),
    BuiltIn::new("-101", "@class_id", ALWAYS | NUMBER),
    BuiltIn::new("-102", "@height", ALWAYS | NUMBER),
    BuiltIn::new("-110", "@state", ALWAYS | NUMBER | SET),
    BuiltIn::new("-120", "@position_x", ALWAYS | NUMBER | SET).shown_as("@position.x"),
    BuiltIn::new("-121", "@position_y", ALWAYS | NUMBER | SET).shown_as("@position.y"),
    BuiltIn::new("-122", "@rotation", ALWAYS | NUMBER | SET),
    BuiltIn::new("-123", "@altitude", ALWAYS | NUMBER | SET),
    BuiltIn::new("-124", "@is_invisible", NOTHING),
    BuiltIn::new("-125", "@position", ALWAYS | NUMBER | SET).with_texts(&[]),
    BuiltIn::new("-126", "@occupation", ALWAYS | NUMBER | SET).with_texts(&[]),
    BuiltIn::new("-129", "@type", ALWAYS | NUMBER).with_texts(&[
        (0, "Normal"),
        (1, "BC"),
        (2, "Temp"),
    ]),
    BuiltIn::new("-130", "@is_stackable", NOTHING),
    BuiltIn::new("-131", "@can_stand_on", NOTHING),
    BuiltIn::new("-132", "@can_sit_on", NOTHING),
    BuiltIn::new("-133", "@can_lay_on", NOTHING),
    BuiltIn::new("-140", "@dimensions.x", ALWAYS | NUMBER),
    BuiltIn::new("-141", "@dimensions.y", ALWAYS | NUMBER),
    BuiltIn::new("-180", "@owner_id", ALWAYS | NUMBER),
    BuiltIn::new("-190", "@wallitem_offset", NUMBER),
    BuiltIn::new("-2000", "@can_move_freely", GIVEN),
    BuiltIn::new("-2100", "@projectile.animation.tiles_travelled", NUMBER),
    BuiltIn::new("-2101", "@projectile.animation.user_collisions", NUMBER),
    BuiltIn::new("-2102", "@projectile.animation.furni_collisions", NUMBER),
    BuiltIn::new("-2103", "@projectile.animation.position.x", NUMBER),
    BuiltIn::new("-2104", "@projectile.animation.position.y", NUMBER),
    BuiltIn::new("-2105", "@projectile.animation.position.altitude", NUMBER),
    BuiltIn::new("-2106", "@projectile.animation.is_travelling", NOTHING),
    BuiltIn::new("-2107", "@projectile.animation.position", NUMBER).with_texts(&[]),
    BuiltIn::new("~100", "~background_color.hue", NUMBER),
    BuiltIn::new("~101", "~background_color.saturation", NUMBER),
    BuiltIn::new("~102", "~background_color.lightness", NUMBER),
    BuiltIn::new("~103", "~teleport.target_id", NUMBER),
    BuiltIn::new("~104", "~walk_helper.is_multi_walk", NOTHING),
    BuiltIn::new("~110", "~area_hide.root_x", NUMBER),
    BuiltIn::new("~111", "~area_hide.root_y", NUMBER),
    BuiltIn::new("~112", "~area_hide.width", NUMBER),
    BuiltIn::new("~113", "~area_hide.length", NUMBER),
    BuiltIn::new("~114", "~area_hide.is_invisible_furni", NOTHING),
    BuiltIn::new("~115", "~area_hide.hiding_wallitems", NOTHING),
    BuiltIn::new("~116", "~area_hide.inverted", NOTHING),
    BuiltIn::new("~120", "~clock.state", NUMBER).with_texts(&[
        (0, "Initial"),
        (1, "Running"),
        (2, "Paused"),
    ]),
    BuiltIn::new("~121", "~clock.pulse_count", NUMBER | SET),
    BuiltIn::new("~122", "~clock.is_game_aware", NOTHING),
    BuiltIn::new("~130", "~chest.available_amount", NUMBER),
    BuiltIn::new("~131", "~chest.locked", NOTHING),
    BuiltIn::new("~132", "~chest.is_auto_lock", NOTHING),
    BuiltIn::new("~133", "~chest.capacity", NUMBER),
    BuiltIn::new("~134", "~chest.is_open", NOTHING),
    BuiltIn::new("~135", "~chest.is_donatable", NOTHING),
    BuiltIn::new("~140", "~recolorable_furni.color.rgb.red", NUMBER | SET),
    BuiltIn::new("~141", "~recolorable_furni.color.rgb.green", NUMBER | SET),
    BuiltIn::new("~142", "~recolorable_furni.color.rgb.blue", NUMBER | SET),
    BuiltIn::new("~146", "~recolorable_furni.color.rgb", NUMBER | SET).with_texts(&[]),
    BuiltIn::unlisted("@gravity", NUMBER | SET),
    BuiltIn::unlisted("@opacity", NUMBER | SET),
];

/// What there is to know of what set a stack off.
const OCCASION: [BuiltIn; 30] = [
    BuiltIn::new("-400", "@selector_furni_count", ALWAYS | NUMBER),
    BuiltIn::new("-401", "@selector_user_count", ALWAYS | NUMBER),
    BuiltIn::new("-410", "@signal_furni_count", ALWAYS | NUMBER),
    BuiltIn::new("-411", "@signal_user_count", ALWAYS | NUMBER),
    BuiltIn::new("-420", "@antenna_id", NUMBER).shown_as("@event.signal.antenna_id"),
    BuiltIn::new("-450", "@chat_type", NUMBER)
        .shown_as("@event.chat.type")
        .with_texts(&[(0, "Talk"), (1, "Shout"), (2, "Whisper")]),
    BuiltIn::new("-451", "@chat_style", NUMBER).shown_as("@event.chat.style"),
    BuiltIn::new("-452", "@event.habbicon", NUMBER),
    BuiltIn::new("-453", "@event.link.source_room_id", NUMBER),
    BuiltIn::new("-459", "@event.variable_update.box_id", NUMBER),
    BuiltIn::new("-460", "@event.variable_update.change_type", NUMBER).with_texts(&[
        (0, "Created"),
        (1, "Value changed"),
        (2, "Deleted"),
    ]),
    BuiltIn::new("-461", "@event.variable_update.old_value", NUMBER),
    BuiltIn::new("-462", "@event.variable_update.new_value", NUMBER),
    BuiltIn::new("-463", "@event.variable_update.difference", NUMBER),
    BuiltIn::new("-464", "@event.variable_update.change_origin", NUMBER).with_texts(&[
        (0, "In Room"),
        (1, "Another Room"),
        (2, "Inspection"),
        (3, "External"),
    ]),
    BuiltIn::new("-470", "@event.transaction_complete.multiplier", NUMBER),
    BuiltIn::new(
        "-471",
        "@event.transaction_complete.deposit.furni_count",
        NUMBER,
    ),
    BuiltIn::new(
        "-472",
        "@event.transaction_complete.deposit.coins_count",
        NUMBER,
    ),
    BuiltIn::new(
        "-473",
        "@event.transaction_complete.withdrawal.furni_count",
        NUMBER,
    ),
    BuiltIn::new(
        "-474",
        "@event.transaction_complete.withdrawal.coins_count",
        NUMBER,
    ),
    BuiltIn::new("-478", "@event.transaction_failed.reason", NUMBER),
    BuiltIn::unlisted("@array.change_type", NUMBER),
    BuiltIn::unlisted("@array.index", NUMBER),
    BuiltIn::unlisted("@array.source_index", NUMBER),
    BuiltIn::unlisted("@array.destination_index", NUMBER),
    BuiltIn::unlisted("@array.field_index", NUMBER),
    BuiltIn::unlisted("@array.old_value", NUMBER),
    BuiltIn::unlisted("@array.new_value", NUMBER),
    BuiltIn::unlisted("@array.old_length", NUMBER),
    BuiltIn::unlisted("@array.new_length", NUMBER),
];

/// What there is to know of the room and the time.
const ROOM: [BuiltIn; 26] = [
    BuiltIn::new("-300", "@furni_count", ALWAYS | NUMBER),
    BuiltIn::new("-301", "@user_count", ALWAYS | NUMBER),
    BuiltIn::new("-310", "@wired_timer", ALWAYS | NUMBER),
    BuiltIn::new("-320", "@team_red_score", ALWAYS | NUMBER | SET).shown_as("@teams.red.score"),
    BuiltIn::new("-321", "@team_green_score", ALWAYS | NUMBER | SET).shown_as("@teams.green.score"),
    BuiltIn::new("-322", "@team_blue_score", ALWAYS | NUMBER | SET).shown_as("@teams.blue.score"),
    BuiltIn::new("-323", "@team_yellow_score", ALWAYS | NUMBER | SET)
        .shown_as("@teams.yellow.score"),
    BuiltIn::new("-330", "@team_red_size", ALWAYS | NUMBER).shown_as("@teams.red.size"),
    BuiltIn::new("-331", "@team_green_size", ALWAYS | NUMBER).shown_as("@teams.green.size"),
    BuiltIn::new("-332", "@team_blue_size", ALWAYS | NUMBER).shown_as("@teams.blue.size"),
    BuiltIn::new("-333", "@team_yellow_size", ALWAYS | NUMBER).shown_as("@teams.yellow.size"),
    BuiltIn::new("-380", "@room_id", ALWAYS | NUMBER),
    BuiltIn::new("-381", "@group_id", ALWAYS | NUMBER),
    BuiltIn::new("-1000", "@current_time", ALWAYS | NUMBER),
    BuiltIn::new(
        "-1001",
        "@current_time.milliseconds_of_seconds",
        ALWAYS | NUMBER,
    ),
    BuiltIn::new("-1002", "@current_time.seconds_of_minute", ALWAYS | NUMBER),
    BuiltIn::new("-1003", "@current_time.minute_of_hour", ALWAYS | NUMBER),
    BuiltIn::new("-1004", "@current_time.hour_of_day", ALWAYS | NUMBER),
    BuiltIn::new("-1005", "@current_time.day_of_week", ALWAYS | NUMBER).with_texts(&[
        (1, "Monday"),
        (2, "Tuesday"),
        (3, "Wednesday"),
        (4, "Thursday"),
        (5, "Friday"),
        (6, "Saturday"),
        (7, "Sunday"),
    ]),
    BuiltIn::new("-1006", "@current_time.day_of_month", ALWAYS | NUMBER),
    BuiltIn::new("-1007", "@current_time.day_of_year", ALWAYS | NUMBER),
    BuiltIn::new("-1008", "@current_time.week_of_year", ALWAYS | NUMBER),
    BuiltIn::new("-1009", "@current_time.month_of_year", ALWAYS | NUMBER).with_texts(&[
        (1, "January"),
        (2, "February"),
        (3, "March"),
        (4, "April"),
        (5, "May"),
        (6, "June"),
        (7, "July"),
        (8, "August"),
        (9, "September"),
        (10, "October"),
        (11, "November"),
        (12, "December"),
    ]),
    BuiltIn::new("-1010", "@current_time.year", ALWAYS | NUMBER),
    BuiltIn::unlisted("@timezone_server", NUMBER),
    BuiltIn::unlisted("@timezone_client", NUMBER),
];

/// What a variable is called that somebody calls this.
pub(super) fn called(name: &str) -> &str {
    let name = super::trimmed(name);
    let renamed = RENAMED.iter().find(|(before, _)| *before == name);
    renamed.map_or(name, |&(_, now)| now)
}

/// The variables that something of some sort can have.
const fn of(holder: Holder) -> &'static [BuiltIn] {
    match holder {
        Holder::User => &PEOPLE,
        Holder::Furni => &FURNITURE,
        Holder::Context => &OCCASION,
        Holder::Room => &ROOM,
    }
}

/// The variable that something of some sort can have and that is called this.
pub(super) fn find(holder: Holder, name: &str) -> Option<&'static BuiltIn> {
    of(holder).iter().find(|variable| variable.name == name)
}

/// All that are on the client's list, by what has them and their number, in the order they stand there.
///
/// Those about something that not every room has come last.
pub(super) fn listed() -> impl Iterator<Item = (Holder, &'static str, &'static BuiltIn)> {
    let holders = [Holder::Furni, Holder::User, Holder::Room, Holder::Context];
    [false, true].into_iter().flat_map(move |is_special| {
        holders.into_iter().flat_map(move |holder| {
            let all = of(holder).iter();
            let all = all.filter(move |variable| variable.is_special() == is_special);
            all.filter_map(move |variable| Some((holder, variable.number?, variable)))
        })
    })
}

/// The one the client knows by this number, and what has it.
fn by_number(number: &str) -> Option<(Holder, &'static BuiltIn)> {
    Holder::ALL.into_iter().find_map(|holder| {
        let mut all = of(holder).iter();
        let found = all.find(|variable| variable.number == Some(number))?;
        Some((holder, found))
    })
}

/// The name of the variable the client knows by this number.
pub(super) fn numbered(number: &str) -> Option<&'static str> {
    by_number(number).map(|(_, variable)| variable.name)
}

/// What has the variable the client knows by this number.
pub(super) fn holder_of(number: &str) -> Option<Holder> {
    by_number(number).map(|(holder, _)| holder)
}

/// The number the client knows a variable by, if it is one that something of that sort can have.
pub(super) fn number_of(holder: Holder, name: &str) -> Option<&'static str> {
    find(holder, name)?.number
}
