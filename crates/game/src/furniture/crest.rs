//! What furniture of a group shows of it.

/// The group a piece of furniture belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crest {
    /// The number of the group.
    pub guild: i32,
    /// What it looks like. `None` when there is no such group any more: its furniture is plain then.
    pub look: Option<CrestLook>,
}

/// What a group looks like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrestLook {
    /// The code of its badge.
    pub badge: String,
    /// Its two colours, as the client writes them.
    pub colours: (String, String),
}
