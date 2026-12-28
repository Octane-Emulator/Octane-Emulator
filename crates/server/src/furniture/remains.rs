//! What is left of something that people have broken.

/// Something is broken, and somebody is to have what was in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remains {
    /// Which copy it was.
    pub item: i32,
    /// Whether it is no more, and not whole again. If it is not, it does not matter which one it was.
    pub is_gone: bool,
    /// Who gets what was in it.
    pub finder: i32,
    /// What was in it, by its number in the catalogue, if anything was.
    pub prize: Option<i32>,
    /// The state that begins in.
    pub state: String,
}

/// Two people have opened a box together, and both are to have something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Haul {
    /// The copies that are used up, and whose they are.
    pub spent: [(i32, i32); 2],
    /// What they get, each by its number in the catalogue, in the same order.
    pub prizes: [Vec<i32>; 2],
}
