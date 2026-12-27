//! The variables that are there by themselves, such as where a piece of furniture is.
//!
//! The client knows most of them by numbers of their own, which are fixed.

use super::Holder;

/// The number the client knows a variable by, and what it is called.
type Named = (&'static str, &'static str);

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
const PEOPLE: [Named; 64] = [
    ("-200", "@index"),
    ("-205", "@type"),
    ("-206", "@gender"),
    ("-210", "@level"),
    ("-211", "@achievement_score"),
    ("-220", "@is_hc"),
    ("-221", "@has_rights"),
    ("-222", "@is_group_admin"),
    ("-223", "@is_owner"),
    ("-230", "@position_x"),
    ("-231", "@position_y"),
    ("-232", "@direction"),
    ("-233", "@altitude"),
    ("-234", "@position"),
    ("-237", "@team_score"),
    ("-238", "@team_color"),
    ("-239", "@team_type"),
    ("-240", "@handitem_id"),
    ("-241", "@effect_id"),
    ("-242", "@is_frozen"),
    ("-243", "@is_muted"),
    ("-244", "@is_trading"),
    ("-245", "@habbicon"),
    ("-250", "@favourite_group_id"),
    ("-260", "@dance"),
    ("-261", "@sign"),
    ("-262", "@is_idle"),
    ("-266", "@room_entry.method"),
    ("-267", "@room_entry.teleport_id"),
    ("-270", "@user_id"),
    ("-271", "@pet_id"),
    ("-272", "@bot_id"),
    ("-280", "@pet_owner_id"),
    ("-281", "@transaction.in_trade"),
    ("-282", "@transaction.start_time"),
    ("-283", "@transaction.contract_id"),
    ("-284", "@transaction.state"),
    ("-285", "@transaction.can_accept"),
    ("-286", "@transaction.current_multiplier"),
    ("~400", "~pet.level"),
    ("~401", "~pet.experience"),
    ("~402", "~pet.energy"),
    ("~403", "~pet.happiness"),
    ("~410", "~pet.max_level"),
    ("~411", "~pet.experience_required"),
    ("~412", "~pet.max_energy"),
    ("~413", "~pet.max_happiness"),
    ("~420", "~pet.scratches"),
    ("~430", "~pet.owner_id"),
    ("~431", "~pet.creation_time"),
    ("~500", "~horse.has_saddle"),
    ("~501", "~horse.is_riding"),
    ("~502", "~horse.controller_user_id"),
    ("~600", "~plant.rarity_level"),
    ("~601", "~plant.shape"),
    ("~602", "~plant.color"),
    ("~610", "~plant.can_breed"),
    ("~611", "~plant.can_harvest"),
    ("~612", "~plant.can_revive"),
    ("~613", "~plant.is_dead"),
    ("~614", "~plant.is_growing"),
    ("~615", "~plant.remaining_wellbeing_seconds"),
    ("~616", "~plant.remaining_growing_seconds"),
    ("~617", "~plant.max_wellbeing_seconds"),
];

/// What there is to know of furniture.
const FURNITURE: [Named; 53] = [
    ("-100", "@id"),
    ("-101", "@class_id"),
    ("-102", "@height"),
    ("-110", "@state"),
    ("-120", "@position_x"),
    ("-121", "@position_y"),
    ("-122", "@rotation"),
    ("-123", "@altitude"),
    ("-124", "@is_invisible"),
    ("-125", "@position"),
    ("-126", "@occupation"),
    ("-129", "@type"),
    ("-130", "@is_stackable"),
    ("-131", "@can_stand_on"),
    ("-132", "@can_sit_on"),
    ("-133", "@can_lay_on"),
    ("-140", "@dimensions.x"),
    ("-141", "@dimensions.y"),
    ("-180", "@owner_id"),
    ("-190", "@wallitem_offset"),
    ("-2000", "@can_move_freely"),
    ("-2100", "@projectile.animation.tiles_travelled"),
    ("-2101", "@projectile.animation.user_collisions"),
    ("-2102", "@projectile.animation.furni_collisions"),
    ("-2103", "@projectile.animation.position.x"),
    ("-2104", "@projectile.animation.position.y"),
    ("-2105", "@projectile.animation.position.altitude"),
    ("-2106", "@projectile.animation.is_travelling"),
    ("~100", "~background_color.hue"),
    ("~101", "~background_color.saturation"),
    ("~102", "~background_color.lightness"),
    ("~103", "~teleport.target_id"),
    ("~104", "~walk_helper.is_multi_walk"),
    ("~110", "~area_hide.root_x"),
    ("~111", "~area_hide.root_y"),
    ("~112", "~area_hide.width"),
    ("~113", "~area_hide.length"),
    ("~114", "~area_hide.is_invisible_furni"),
    ("~115", "~area_hide.hiding_wallitems"),
    ("~116", "~area_hide.inverted"),
    ("~120", "~clock.state"),
    ("~121", "~clock.pulse_count"),
    ("~122", "~clock.is_game_aware"),
    ("~130", "~chest.available_amount"),
    ("~131", "~chest.locked"),
    ("~132", "~chest.is_auto_lock"),
    ("~133", "~chest.capacity"),
    ("~134", "~chest.is_open"),
    ("~135", "~chest.is_donatable"),
    ("~140", "~recolorable_furni.color.rgb.red"),
    ("~141", "~recolorable_furni.color.rgb.green"),
    ("~142", "~recolorable_furni.color.rgb.blue"),
    ("~146", "~recolorable_furni.color.rgb"),
];

/// What there is to know of what set a stack off.
const OCCASION: [Named; 21] = [
    ("-400", "@selector_furni_count"),
    ("-401", "@selector_user_count"),
    ("-410", "@signal_furni_count"),
    ("-411", "@signal_user_count"),
    ("-420", "@antenna_id"),
    ("-450", "@chat_type"),
    ("-451", "@chat_style"),
    ("-452", "@event.habbicon"),
    ("-453", "@event.link.source_room_id"),
    ("-459", "@event.variable_update.box_id"),
    ("-460", "@event.variable_update.change_type"),
    ("-461", "@event.variable_update.old_value"),
    ("-462", "@event.variable_update.new_value"),
    ("-463", "@event.variable_update.difference"),
    ("-464", "@event.variable_update.change_origin"),
    ("-470", "@event.transaction_complete.multiplier"),
    ("-471", "@event.transaction_complete.deposit.furni_count"),
    ("-472", "@event.transaction_complete.deposit.coins_count"),
    ("-473", "@event.transaction_complete.withdrawal.furni_count"),
    ("-474", "@event.transaction_complete.withdrawal.coins_count"),
    ("-478", "@event.transaction_failed.reason"),
];

/// What there is to know of the room and the time.
const ROOM: [Named; 24] = [
    ("-300", "@furni_count"),
    ("-301", "@user_count"),
    ("-310", "@wired_timer"),
    ("-320", "@team_red_score"),
    ("-321", "@team_green_score"),
    ("-322", "@team_blue_score"),
    ("-323", "@team_yellow_score"),
    ("-330", "@team_red_size"),
    ("-331", "@team_green_size"),
    ("-332", "@team_blue_size"),
    ("-333", "@team_yellow_size"),
    ("-380", "@room_id"),
    ("-381", "@group_id"),
    ("-1000", "@current_time"),
    ("-1001", "@current_time.milliseconds_of_seconds"),
    ("-1002", "@current_time.seconds_of_minute"),
    ("-1003", "@current_time.minute_of_hour"),
    ("-1004", "@current_time.hour_of_day"),
    ("-1005", "@current_time.day_of_week"),
    ("-1006", "@current_time.day_of_month"),
    ("-1007", "@current_time.day_of_year"),
    ("-1008", "@current_time.week_of_year"),
    ("-1009", "@current_time.month_of_year"),
    ("-1010", "@current_time.year"),
];

const ALL: [&[Named]; 4] = [&PEOPLE, &FURNITURE, &OCCASION, &ROOM];

/// What a variable is called that somebody calls this.
pub(super) fn called(name: &str) -> &str {
    let name = super::trimmed(name);
    let renamed = RENAMED.iter().find(|(before, _)| *before == name);
    renamed.map_or(name, |&(_, now)| now)
}

/// The name of the variable the client knows by this number.
pub(super) fn numbered(number: &str) -> Option<&'static str> {
    let all = ALL.into_iter().flatten();
    let named = all.copied().find(|&(other, _)| other == number);
    named.map(|(_, name)| name)
}

/// What has the variable the client knows by this number.
pub(super) fn holder_of(number: &str) -> Option<Holder> {
    let holders = [Holder::User, Holder::Furni, Holder::Context, Holder::Room];
    let has = |named: &[Named]| named.iter().any(|&(other, _)| other == number);
    let mut all = ALL.into_iter().zip(holders);
    all.find_map(|(named, holder)| has(named).then_some(holder))
}

/// The number the client knows a variable by, if it is one that holds something of that sort.
pub(super) fn number_of(holder: Holder, name: &str) -> Option<&'static str> {
    let named: &[Named] = match holder {
        Holder::User => &PEOPLE,
        Holder::Furni => &FURNITURE,
        Holder::Context => &OCCASION,
        Holder::Room => &ROOM,
    };
    let named = named.iter().find(|(_, other)| *other == name);
    named.map(|&(number, _)| number)
}
