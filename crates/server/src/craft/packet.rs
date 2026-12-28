//! What clients are told at a table that things are made on.

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use super::Recipe;

const PRODUCTS: Header = Header::new(1000);
const RECIPE: Header = Header::new(2774);
const RESULT: Header = Header::new(618);
const WITHIN_REACH: Header = Header::new(2124);

fn count(packet: &mut PacketWriter, of: usize) {
    packet.write_i32(i32::try_from(of).unwrap_or(i32::MAX));
}

/// What can be made on a table, as far as somebody knows, and all that goes into what is made there.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn products(recipes: &[&Recipe], ingredients: &[&str]) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(PRODUCTS);
    count(&mut packet, recipes.len());
    for recipe in recipes {
        packet.write_string(&recipe.name)?;
        packet.write_string(&recipe.reward_name)?;
    }
    count(&mut packet, ingredients.len());
    for ingredient in ingredients {
        packet.write_string(ingredient)?;
    }
    Packet::seal(packet)
}

/// What something is made of.
///
/// # Errors
///
/// [`WriteError`] when it is too much to send.
pub fn recipe(recipe: &Recipe) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RECIPE);
    count(&mut packet, recipe.ingredients.len());
    for ingredient in &recipe.ingredients {
        packet.write_i32(ingredient.amount);
        packet.write_string(&ingredient.name)?;
    }
    Packet::seal(packet)
}

/// Something is made, or it is not.
///
/// # Errors
///
/// [`WriteError`] when it is called more than fits in a packet.
pub fn result(made: Option<&Recipe>) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(RESULT);
    packet.write_bool(made.is_some());
    if let Some(recipe) = made {
        packet.write_string(&recipe.name)?;
        packet.write_string(&recipe.reward_name)?;
    }
    Packet::seal(packet)
}

/// How many recipes what lies on the table is a start of, and whether it is all of one. That one is not counted then.
///
/// # Errors
///
/// Never.
pub fn within_reach(recipes: usize, is_one: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(WITHIN_REACH);
    count(&mut packet, recipes.saturating_sub(usize::from(is_one)));
    packet.write_bool(is_one);
    Packet::seal(packet)
}
