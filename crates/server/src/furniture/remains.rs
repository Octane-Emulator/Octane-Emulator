//! What is left of something that people have broken.

/// Something is broken, and somebody is to have what was in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remains {
    /// Which copy it was.
    pub item: i32,
    /// Whether it is no more, and not whole again.
    pub is_gone: bool,
    /// Who gets what was in it.
    pub finder: i32,
    /// What was in it, by its number in the catalogue, if anything was.
    pub prize: Option<i32>,
}
