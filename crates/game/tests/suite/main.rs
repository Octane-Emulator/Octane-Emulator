//! The tests of `polaris-game`, in the shape of the crate itself.
//!
//! The files that end in `_fidelity` compare with what the reference implementation answered, which
//! `../golden` holds.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod floor;
mod furniture;
mod room;
mod shipped;
mod walking;
