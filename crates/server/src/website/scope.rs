//! What a website may have the hotel do.

use crate::rcon::care::plain;

/// What there is to ask, sorted by what it is about.
const GROUPS: [(&str, &[&str]); 8] = [
    (
        "economy",
        &[
            "givecredits",
            "givepixels",
            "givepoints",
            "takecredits",
            "takepoints",
            "sendgift",
            "givefurni",
            "givepet",
            "givebot",
            "giveachievement",
            "givewiredreward",
            "giveroom",
            "givegroupmembership",
            "giveroomrights",
            "giveroomad",
            "givebadgedisplay",
            "givetrophy",
            "givepetitem",
            "giveachievementscore",
            "giveprefix",
            "givehabbicon",
            "giverewardtrackpoints",
            "givewheelspins",
            "givechatstyle",
            "givenickicon",
            "givecollectible",
            "giverecipe",
            "givemarketplacetokens",
            "giveeffect",
            "givecatalogitem",
            "sendroombundle",
            "giveuserclothing",
            "modifysubscription",
        ],
    ),
    (
        "users",
        &[
            "updateuser",
            "setmotto",
            "setrank",
            "givetemporaryrank",
            "changeusername",
            "givebadge",
            "progressachievement",
            "giverespect",
        ],
    ),
    (
        "moderation",
        &[
            "muteuser",
            "disconnect",
            "modticket",
            "executecommand",
            "banuser",
            "unbanuser",
        ],
    ),
    ("housekeeping", &["housekeeping"]),
    (
        "alerts",
        &[
            "alertuser",
            "hotelalert",
            "imagealertuser",
            "imagehotelalert",
            "epicpopup",
            "staffalert",
            "talkuser",
        ],
    ),
    (
        "social",
        &[
            "friendrequest",
            "ignoreuser",
            "stalkuser",
            "forwarduser",
            "changeroomowner",
        ],
    ),
    (
        "cache",
        &[
            "updatecatalog",
            "updateitems",
            "updatewordfilter",
            "updatewheel",
            "updatesoundboard",
            "reloadcontent",
        ],
    ),
    ("livecam", &["livecamticket"]),
];
/// What is never done over HTTP, whoever asks.
const NEVER: [&str; 3] = ["stressstart", "stressstatus", "stressstop"];

/// Whether whoever has these scopes may ask this: `*`, `economy:*`, `economy:givecredits` or `givecredits`.
#[must_use]
pub fn may_ask(scopes: &[String], key: &str) -> bool {
    let key = plain(key);
    if NEVER.contains(&key.as_str()) {
        return false;
    }
    let group = GROUPS.iter().find(|(_, keys)| keys.contains(&&*key));
    scopes.iter().any(|scope| {
        if scope == "*" || *scope == key {
            return true;
        }
        let parts = group.zip(scope.split_once(':'));
        parts.is_some_and(|((group, _), (of, what))| of == *group && (what == "*" || what == key))
    })
}
