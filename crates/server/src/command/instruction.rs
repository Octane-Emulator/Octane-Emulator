/// What somebody can have the hotel do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "each is named after what is typed for it")]
pub enum Verb {
    AllowTrading,
    About,
    GivePrefix,
    ListPrefixes,
    RemovePrefix,
    Afk,
    Alert,
    Ban,
    BanAddress,
    BanEverywhere,
    BanMachine,
    BlockAlerts,
    Bots,
    ChatColour,
    Commands,
    Coordinates,
    Credits,
    Dance,
    Diagonal,
    DisableMassMentions,
    DisableMentions,
    Disconnect,
    Duckets,
    EjectAll,
    Empty,
    EmptyBots,
    EmptyPets,
    Enable,
    FastWalk,
    Freeze,
    FreezeBots,
    HandItem,
    HotelAlert,
    HotelAlertLink,
    Lie,
    MassCredits,
    MassDuckets,
    MassPoints,
    Moonwalk,
    Multi,
    Mute,
    MuteBots,
    MutePets,
    Pay,
    PetInfo,
    PickAll,
    /// Everything on loan from the builders' club is out of the room.
    PickAllLent,
    Ping,
    Points,
    PromoteDeal,
    Pull,
    Push,
    Redeem,
    ReloadRoom,
    GiveCollectible,
    TrackPoints,
    RoomAlert,
    RoomCredits,
    RoomDance,
    RoomDuckets,
    RoomEffect,
    RoomItem,
    RoomKick,
    RoomMute,
    RoomPoints,
    SayAll,
    Say,
    SellRoom,
    SetMax,
    SetPoll,
    SetSpeed,
    ShoutAll,
    Shout,
    Shutdown,
    Maintenance,
    Sit,
    SitDown,
    SoftKick,
    StaffAlert,
    StaffOnline,
    Stalk,
    Stand,
    Summon,
    SummonRank,
    SuperPull,
    Teleport,
    Unban,
    UnloadRoom,
    Unmute,
    UpdateAchievements,
    UpdateBots,
    UpdateBubbles,
    UpdateCatalogue,
    UpdateConfig,
    UpdateFurniture,
    UpdateGuildParts,
    UpdateAll,
    Calendar,
    UpdateCalendar,
    UpdateFront,
    UpdateNavigator,
    UpdatePermissions,
    UpdatePetData,
    UpdatePolls,
    UpdateTracks,
    UpdateTexts,
    UpdateWordFilter,
    UpdatePlaylists,
    UpdateSoundboard,
    AddPlaylist,
    UserInfo,
    WordQuiz,
    EpicPopup,
    Event,
    FilterWord,
    GiveBadge,
    GiveGift,
    GiveRank,
    HappyHour,
    MassBadge,
    RoomBadge,
    MassGift,
    Plugins,
    RoomGift,
    RoomSpecialEffect,
    TakeBadge,
    ProfilePicture,
    UpdatePlugins,
    Subscription,
    PoweredBy,
    Stats,
    Control,
    CopyRoom,
    Faceless,
    FurniData,
    HideWired,
    Invisible,
    Mimic,
    SetRoomTemplate,
    Habnam,
    Transform,
    Perm,
    Wired,
    Test,
    DebugLoad,
    Errors,
}

/// Something that can be typed, and who may.
#[derive(Debug, PartialEq, Eq)]
pub struct Instruction {
    /// What it does.
    pub verb: Verb,
    /// The permission it takes, or `None` when it is for everybody.
    pub permission: Option<&'static str>,
    /// The name of the text that has the words for it, with a `;` between each and the next. `None`
    /// when a hotel cannot choose them.
    pub words_text: Option<&'static str>,
    /// The words for it in a hotel that has not chosen any.
    pub words: &'static str,
    /// What the log calls it, which is what housekeeping looks for.
    pub logged_as: &'static str,
}

const fn anybody(
    verb: Verb,
    words_text: Option<&'static str>,
    words: &'static str,
    logged_as: &'static str,
) -> Instruction {
    Instruction {
        verb,
        permission: None,
        words_text,
        words,
        logged_as,
    }
}

/// An instruction that takes a permission. The text with the words for it is named after that.
macro_rules! permitted {
    ($verb:ident, $permission:literal, $words:literal, $logged_as:literal) => {
        Instruction {
            verb: Verb::$verb,
            permission: Some($permission),
            words_text: Some(concat!("commands.keys.", $permission)),
            words: $words,
            logged_as: $logged_as,
        }
    };
}

/// Every instruction there is. Where a hotel uses a word twice, the later one has it.
pub(super) static ALL: [Instruction; 146] = [
    permitted!(
        GivePrefix,
        "cmd_give_prefix",
        "giveprefix",
        "GivePrefixCommand"
    ),
    permitted!(
        ListPrefixes,
        "cmd_list_prefixes",
        "listprefixes",
        "ListPrefixesCommand"
    ),
    permitted!(
        RemovePrefix,
        "cmd_remove_prefix",
        "removeprefix",
        "RemovePrefixCommand"
    ),
    anybody(
        Verb::About,
        None,
        "about;info;online;server",
        "AboutCommand",
    ),
    anybody(
        Verb::Afk,
        Some("commands.keys.cmd_afk"),
        "afk;absent;away",
        "AfkCommand",
    ),
    permitted!(Alert, "cmd_alert", "alert;warning", "AlertCommand"),
    permitted!(Ban, "cmd_ban", "ban", "BanCommand"),
    permitted!(
        BanAddress,
        "cmd_ip_ban",
        "ipban;banip;ip_ban;ban_ip",
        "IPBanCommand"
    ),
    permitted!(
        BanMachine,
        "cmd_machine_ban",
        "machineban;banmachine;banmac;macban",
        "MachineBanCommand"
    ),
    permitted!(
        BanEverywhere,
        "cmd_super_ban",
        "superban;megaban",
        "SuperbanCommand"
    ),
    permitted!(Unban, "cmd_unban", "unban", "UnbanCommand"),
    permitted!(
        UserInfo,
        "cmd_userinfo",
        "userinfo;user_info",
        "UserInfoCommand"
    ),
    permitted!(
        AllowTrading,
        "cmd_allow_trading",
        "tradelock;blocktrading;disabletrade",
        "AllowTradingCommand"
    ),
    permitted!(
        BlockAlerts,
        "cmd_blockalert",
        "blockalerts;blockalert;ignorealerts;ignore_alerts",
        "BlockAlertCommand"
    ),
    permitted!(Bots, "cmd_bots", "bots", "BotsCommand"),
    permitted!(
        ChatColour,
        "cmd_chatcolor",
        "chat;chatcolor",
        "ChatTypeCommand"
    ),
    permitted!(Commands, "cmd_commands", "commands;cmds", "CommandsCommand"),
    permitted!(
        Coordinates,
        "cmd_coords",
        "coords;cordinates;coordinates;position",
        "CoordsCommand"
    ),
    permitted!(Credits, "cmd_credits", "credits;coins", "CreditsCommand"),
    permitted!(Dance, "cmd_dance", "dance", "DanceCommand"),
    permitted!(
        Diagonal,
        "cmd_diagonal",
        "diagonal;disablediagonal;diagonally",
        "DiagonalCommand"
    ),
    permitted!(
        DisableMassMentions,
        "cmd_disablemassmentions",
        "disablemassmentions;togglemassmentions",
        "DisableMassMentionsCommand"
    ),
    permitted!(
        DisableMentions,
        "cmd_disablementions",
        "disablementions;togglementions",
        "DisableMentionsCommand"
    ),
    permitted!(
        Disconnect,
        "cmd_disconnect",
        "dc;disconnect;kill",
        "DisconnectCommand"
    ),
    permitted!(
        EjectAll,
        "cmd_ejectall",
        "ejectall;ejectfurni",
        "EjectAllCommand"
    ),
    permitted!(
        EmptyBots,
        "cmd_empty_bots",
        "emptybots;empty_bots;deletebots",
        "EmptyBotsInventoryCommand"
    ),
    permitted!(Empty, "cmd_empty", "empty", "EmptyInventoryCommand"),
    permitted!(
        EmptyPets,
        "cmd_empty_pets",
        "emptypets;empty_pets;deletepets",
        "EmptyPetsInventoryCommand"
    ),
    permitted!(Enable, "cmd_enable", "enable;effect", "EnableCommand"),
    permitted!(
        FastWalk,
        "cmd_fastwalk",
        "fastwalk;supersonic",
        "FastwalkCommand"
    ),
    permitted!(Freeze, "cmd_freeze", "freeze", "FreezeCommand"),
    permitted!(
        FreezeBots,
        "cmd_freeze_bots",
        "freeze_bot;freezebot;freezebots;freeze_bots",
        "FreezeBotsCommand"
    ),
    permitted!(
        HandItem,
        "cmd_hand_item",
        "handitem;item;hand",
        "HandItemCommand"
    ),
    permitted!(HotelAlert, "cmd_ha", "hotelalert;ha", "HotelAlertCommand"),
    permitted!(
        HotelAlertLink,
        "cmd_hal",
        "hal;halink",
        "HotelAlertLinkCommand"
    ),
    anybody(
        Verb::Lie,
        Some("commands.keys.cmd_lay"),
        "lay",
        "LayCommand",
    ),
    permitted!(
        MassCredits,
        "cmd_masscredits",
        "mass_credits;masscredits",
        "MassCreditsCommand"
    ),
    permitted!(
        MassDuckets,
        "cmd_massduckets",
        "mass_duckets;massduckets;mass_pixels;masspixels",
        "MassPixelsCommand"
    ),
    permitted!(
        MassPoints,
        "cmd_masspoints",
        "mass_points;masspoints",
        "MassPointsCommand"
    ),
    permitted!(
        Moonwalk,
        "cmd_moonwalk",
        "moonwalk;mj;moon_walk",
        "MoonwalkCommand"
    ),
    permitted!(Mute, "cmd_mute", "mute;shutup", "MuteCommand"),
    anybody(
        Verb::MuteBots,
        Some("commands.keys.cmd_mute_bots"),
        "mutebots;ignorebots;mute_bots;ignore_bots",
        "MuteBotsCommand",
    ),
    anybody(
        Verb::MutePets,
        Some("commands.keys.cmd_mute_pets"),
        "mutepets;ignorepets;mute_pets;ignore_pets",
        "MutePetsCommand",
    ),
    Instruction {
        verb: Verb::Pay,
        permission: Some("cmd_pay"),
        words_text: Some("essentials.cmd_pay.keys"),
        words: "pay;transfer",
        logged_as: "PayCommand",
    },
    permitted!(
        PetInfo,
        "cmd_pet_info",
        "pet;pet_info;petinfo",
        "PetInfoCommand"
    ),
    permitted!(
        PickAll,
        "cmd_pickall",
        "pickall;pickupall",
        "PickallCommand"
    ),
    // The client sends it by itself, so that it is not up to the hotel what it is called.
    Instruction {
        verb: Verb::PickAllLent,
        permission: Some("cmd_pickall"),
        words_text: None,
        words: "pickallbc",
        logged_as: "PickallBuildersClubCommand",
    },
    permitted!(Multi, "cmd_multi", "multi", "MultiCommand"),
    permitted!(Ping, "cmd_ping", "ping", "PingCommand"),
    permitted!(Duckets, "cmd_duckets", "pixels;duckets", "PixelCommand"),
    permitted!(Points, "cmd_points", "diamonds;points", "PointsCommand"),
    permitted!(
        PromoteDeal,
        "cmd_promote_offer",
        "promoteoffer;promotetargetoffer;promote_offer",
        "PromoteTargetOfferCommand"
    ),
    permitted!(Pull, "cmd_pull", "pull", "PullCommand"),
    permitted!(Push, "cmd_push", "push", "PushCommand"),
    permitted!(Redeem, "cmd_redeem", "redeem;exchange", "RedeemCommand"),
    permitted!(
        ReloadRoom,
        "cmd_reload_room",
        "reload_room;reload;reloadroom",
        "ReloadRoomCommand"
    ),
    permitted!(
        GiveCollectible,
        "cmd_give_collectible",
        "givecollectible;givenft",
        "GiveCollectibleCommand"
    ),
    permitted!(
        TrackPoints,
        "cmd_reward_points",
        "rewardpoints;rtpoints",
        "RewardTrackPointsCommand"
    ),
    permitted!(
        RoomAlert,
        "cmd_roomalert",
        "roomalert;room_alert;ra",
        "RoomAlertCommand"
    ),
    permitted!(
        SellRoom,
        "cmd_bundle",
        "bundle;roombundle",
        "RoomBundleCommand"
    ),
    permitted!(
        RoomCredits,
        "cmd_roomcredits",
        "roomcredits;room_credits;roomcoins;room_coins",
        "RoomCreditsCommand"
    ),
    permitted!(
        RoomDance,
        "cmd_danceall",
        "danceall;room_dance;roomdance",
        "RoomDanceCommand"
    ),
    permitted!(
        RoomEffect,
        "cmd_roomeffect",
        "roomeffect;room_effect",
        "RoomEffectCommand"
    ),
    permitted!(
        RoomItem,
        "cmd_roomitem",
        "roomitem;room_item",
        "RoomItemCommand"
    ),
    permitted!(
        RoomKick,
        "cmd_kickall",
        "room_kick;kickall;roomkick;kick_all",
        "RoomKickCommand"
    ),
    permitted!(
        RoomMute,
        "cmd_roommute",
        "roommute;room_mute",
        "RoomMuteCommand"
    ),
    permitted!(
        RoomDuckets,
        "cmd_roompixels",
        "roompixels;room_pixels;roomduckets;room_duckets",
        "RoomPixelsCommand"
    ),
    permitted!(
        RoomPoints,
        "cmd_roompoints",
        "roompoints;room_points",
        "RoomPointsCommand"
    ),
    permitted!(SayAll, "cmd_say_all", "sayall;say_all", "SayAllCommand"),
    permitted!(Say, "cmd_say", "say;makesay", "SayCommand"),
    permitted!(SetMax, "cmd_setmax", "setmax;set_max", "SetMaxCommand"),
    permitted!(
        SetPoll,
        "cmd_set_poll",
        "setpoll;set_poll",
        "SetPollCommand"
    ),
    permitted!(
        SetSpeed,
        "cmd_setspeed",
        "speed;setspeed",
        "SetSpeedCommand"
    ),
    permitted!(
        ShoutAll,
        "cmd_shout_all",
        "shoutall;shout_all;roomshout;room_shout",
        "ShoutAllCommand"
    ),
    permitted!(Shout, "cmd_shout", "makeshout", "ShoutCommand"),
    permitted!(
        Maintenance,
        "cmd_maintenance",
        "maintenance;maintenancemode",
        "MaintenanceCommand"
    ),
    permitted!(Shutdown, "cmd_shutdown", "stop;shutdown", "ShutdownCommand"),
    anybody(
        Verb::Sit,
        Some("commands.keys.cmd_sit"),
        "sit",
        "SitCommand",
    ),
    anybody(
        Verb::Stand,
        Some("commands.keys.cmd_stand"),
        "stand",
        "StandCommand",
    ),
    permitted!(SitDown, "cmd_sitdown", "sitall;sitdown", "SitDownCommand"),
    permitted!(
        StaffAlert,
        "cmd_staffalert",
        "sa;staffalert",
        "StaffAlertCommand"
    ),
    permitted!(
        StaffOnline,
        "cmd_staffonline",
        "staffonline;staffs",
        "StaffOnlineCommand"
    ),
    permitted!(Stalk, "cmd_stalk", "stalk;follow", "StalkCommand"),
    permitted!(Summon, "cmd_summon", "summon", "SummonCommand"),
    permitted!(
        SummonRank,
        "cmd_summonrank",
        "summonrank;summonall",
        "SummonRankCommand"
    ),
    permitted!(
        SuperPull,
        "cmd_superpull",
        "spull;superpull",
        "SuperPullCommand"
    ),
    permitted!(Teleport, "cmd_teleport", "tele;teleport", "TeleportCommand"),
    permitted!(
        UnloadRoom,
        "cmd_unload",
        "crash;unload",
        "UnloadRoomCommand"
    ),
    permitted!(Unmute, "cmd_unmute", "unmute", "UnmuteCommand"),
    permitted!(
        UpdateAchievements,
        "cmd_update_achievements",
        "uach;update_achievements",
        "UpdateAchievementsCommand"
    ),
    permitted!(
        UpdateBots,
        "cmd_update_bots",
        "update_bots;updatebots",
        "UpdateBotsCommand"
    ),
    permitted!(
        UpdateCatalogue,
        "cmd_update_catalogue",
        "reload_catalogue;reload_cata;update_catalogue;update_cata;update_catalog;update_shop",
        "UpdateCatalogCommand"
    ),
    permitted!(
        UpdateConfig,
        "cmd_update_config",
        "update_config;update_configuration",
        "UpdateConfigCommand"
    ),
    permitted!(
        UpdateFurniture,
        "cmd_update_items",
        "update_items;reload_items",
        "UpdateItemsCommand"
    ),
    permitted!(
        UpdateGuildParts,
        "cmd_update_guildparts",
        "update_guildparts;update_guild_parts",
        "UpdateGuildPartsCommand"
    ),
    permitted!(
        UpdateAll,
        "cmd_update_all",
        "update_all",
        "UpdateAllCommand"
    ),
    permitted!(Calendar, "cmd_calendar", "calendar", "CalendarCommand"),
    permitted!(
        UpdateCalendar,
        "cmd_update_calendar",
        "update_calendar",
        "UpdateCalendarCommand"
    ),
    permitted!(
        UpdateFront,
        "cmd_update_hotel_view",
        "update_view;update_hotel_view;update_hotelview",
        "UpdateHotelViewCommand"
    ),
    permitted!(
        UpdateNavigator,
        "cmd_update_navigator",
        "update_navigator;update_nav",
        "UpdateNavigatorCommand"
    ),
    permitted!(
        UpdatePermissions,
        "cmd_update_permissions",
        "update_permissions;update_perms",
        "UpdatePermissionsCommand"
    ),
    permitted!(
        UpdatePetData,
        "cmd_update_pet_data",
        "update_pet_data;update_petdata",
        "UpdatePetDataCommand"
    ),
    permitted!(
        UpdatePolls,
        "cmd_update_polls",
        "update_polls;reload_polls",
        "UpdatePollsCommand"
    ),
    permitted!(
        UpdateTracks,
        "cmd_update_reward_tracks",
        "reloadrewards;updaterewards;update_reward_tracks",
        "UpdateRewardTracksCommand"
    ),
    permitted!(
        UpdateTexts,
        "cmd_update_texts",
        "update_texts;reload_texts",
        "UpdateTextsCommand"
    ),
    permitted!(
        WordQuiz,
        "cmd_word_quiz",
        "wordquiz;quiz",
        "WordQuizCommand"
    ),
    permitted!(
        UpdatePlaylists,
        "cmd_update_youtube_playlists",
        "update_youtube;update_youtube_playlists",
        "UpdateYoutubePlaylistsCommand"
    ),
    permitted!(
        UpdateSoundboard,
        "cmd_update_soundboard",
        "update_soundboard;reload_soundboard",
        "UpdateSoundboardCommand"
    ),
    permitted!(
        AddPlaylist,
        "cmd_add_youtube_playlist",
        "add_youtube;add_playlist;add_youtube_playlist",
        "AddYoutubePlaylistCommand"
    ),
    Instruction {
        verb: Verb::UpdateWordFilter,
        permission: Some("cmd_update_wordfilter"),
        // The one text that is not named after its permission.
        words_text: Some("commands.keys.update_wordfilter"),
        words: "update_wordfilter;update_filter;update_word_filter",
        logged_as: "UpdateWordFilterCommand",
    },
    permitted!(SoftKick, "cmd_softkick", "softkick", "SoftKickCommand"),
    permitted!(
        UpdateBubbles,
        "cmd_update_chat_bubbles",
        "update_chat_bubbles",
        "UpdateChatBubblesCommand"
    ),
    permitted!(
        EpicPopup,
        "cmd_epic_popup",
        "epicpopup;epic",
        "EpicPopupCommand"
    ),
    permitted!(Event, "cmd_event", "event;roomevent", "EventCommand"),
    permitted!(
        FilterWord,
        "cmd_filterword",
        "filter;banword;filterword",
        "FilterWordCommand"
    ),
    permitted!(GiveBadge, "cmd_badge", "badge;givebadge", "BadgeCommand"),
    permitted!(GiveGift, "cmd_gift", "gift", "GiftCommand"),
    permitted!(
        GiveRank,
        "cmd_give_rank",
        "giverank;setrank;give_rank;set_rank",
        "GiveRankCommand"
    ),
    permitted!(
        HappyHour,
        "cmd_happyhour",
        "happyhour;happy_hour",
        "HappyHourCommand"
    ),
    permitted!(
        MassBadge,
        "cmd_massbadge",
        "massbadge;hotelbadge",
        "MassBadgeCommand"
    ),
    permitted!(RoomBadge, "cmd_roombadge", "roombadge", "RoomBadgeCommand"),
    permitted!(MassGift, "cmd_massgift", "massgift", "MassGiftCommand"),
    permitted!(Plugins, "cmd_plugins", "plugins", "PluginsCommand"),
    permitted!(
        RoomGift,
        "cmd_roomgift",
        "roomgift;room_gift",
        "RoomGiftCommand"
    ),
    permitted!(
        RoomSpecialEffect,
        "cmd_roomfx",
        "roomfx",
        "RoomSpecialEffectCommand"
    ),
    permitted!(
        ProfilePicture,
        "cmd_profileimage",
        "profileimage;profilepicture",
        "ProfileImageCommand"
    ),
    permitted!(
        TakeBadge,
        "cmd_take_badge",
        "takebadge;take_badge;remove_badge;removebadge",
        "TakeBadgeCommand"
    ),
    permitted!(
        UpdatePlugins,
        "cmd_update_plugins",
        "update_plugins;updateplugins",
        "UpdatePluginsCommand"
    ),
    permitted!(
        Subscription,
        "cmd_subscription",
        "subscription;sub",
        "SubscriptionCommand"
    ),
    anybody(
        Verb::PoweredBy,
        None,
        "arcturus;emulator",
        "ArcturusCommand",
    ),
    Instruction {
        verb: Verb::Stats,
        permission: Some("acc_modtool_room_info"),
        words_text: None,
        words: "emustats",
        logged_as: "EmuStatsCommand",
    },
    permitted!(Control, "cmd_control", "control", "ControlCommand"),
    permitted!(CopyRoom, "cmd_copyroom", "copyroom", "CopyRoomCommand"),
    permitted!(Faceless, "cmd_faceless", "faceless;face", "FacelessCommand"),
    permitted!(FurniData, "cmd_furnidata", "furnidata", "FurniDataCommand"),
    permitted!(
        HideWired,
        "cmd_hidewired",
        "hidewired;hidemywired;wiredbegone",
        "HideWiredCommand"
    ),
    permitted!(
        Invisible,
        "cmd_invisible",
        "invisible;hideme",
        "InvisibleCommand"
    ),
    permitted!(Mimic, "cmd_mimic", "mimic;copy", "MimicCommand"),
    permitted!(
        SetRoomTemplate,
        "cmd_setroom_template",
        "setroom_template;set_room_template",
        "SetRoomTemplateCommand"
    ),
    anybody(Verb::Habnam, None, "habnam;gangnam", "HabnamCommand"),
    Instruction {
        verb: Verb::Transform,
        permission: Some("cmd_transform"),
        words_text: None,
        words: "transform",
        logged_as: "TransformCommand",
    },
    Instruction {
        verb: Verb::Perm,
        permission: Some("cmd_perm"),
        words_text: None,
        words: "perm",
        logged_as: "PermissionCommand",
    },
    anybody(Verb::Wired, None, "wired", "WiredCommand"),
    Instruction {
        verb: Verb::Test,
        permission: Some("acc_debug"),
        words_text: None,
        words: "test",
        logged_as: "TestCommand",
    },
    permitted!(DebugLoad, "cmd_debug_load", "debugload", "DebugLoadCommand"),
    permitted!(Errors, "cmd_errors", "errors", "ErrorsCommand"),
];
