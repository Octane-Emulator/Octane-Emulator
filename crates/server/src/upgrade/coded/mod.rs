//! The migrations that are no statements, as what they do depends on what they find.

mod chests;
mod levels;
mod permissions;

use mysql::Conn;

use super::UpgradeError;

type Code = fn(&mut Conn) -> Result<(), UpgradeError>;

/// All of them, by the names of the emulator's classes.
pub(super) const ALL: [(&str, Code); 3] = [
    (
        "V20260518000400__normalize_legacy_permissions",
        permissions::take_apart,
    ),
    ("V20261017200000__wired_chest_air_storage", chests::move_in),
    ("V20261020130000__wired_log_air_levels", levels::renumber),
];
