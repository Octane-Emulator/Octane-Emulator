//! Writing out a piece of furniture that the client does not know yet.

use polaris_game::furniture::Mount;

use crate::soundboard::folder::is_blank;

/// What the database says of a piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Its number for the client.
    pub sprite: i32,
    /// What it is called there.
    pub classname: String,
    /// What people call it.
    pub title: String,
    /// Whether it stands or hangs.
    pub mount: Mount,
    /// How wide it is.
    pub width: i32,
    /// How long it is.
    pub length: i32,
    /// What it is set to.
    pub details: String,
    /// Whether people may stand on it.
    pub is_walked_on: bool,
    /// Whether they may sit on it.
    pub is_sat_on: bool,
    /// Whether they may lie on it.
    pub is_lain_on: bool,
}

/// A piece as it is in the files, with this name, or its own if that is blank, and this description.
#[must_use]
pub fn written_out(piece: &Piece, name: &str, description: &str) -> String {
    let names = [name, &piece.title, &piece.classname];
    let name = names.into_iter().find(|name| !is_blank(name));
    let name = name.unwrap_or(&piece.classname);
    format!(
        "{{\"id\":{},\"classname\":\"{}\",\"revision\":0,\"category\":\"unknown\",\"defaultdir\":0,\
         \"xdim\":{},\"ydim\":{},\"partcolors\":{{\"color\":[]}},\"name\":\"{}\",\"description\":\"{}\",\
         \"adurl\":\"\",\"offerid\":-1,\"buyout\":false,\"rentofferid\":-1,\"rentbuyout\":false,\"bc\":false,\
         \"excludeddynamic\":false,\"customparams\":\"{}\",\"specialtype\":1,\"canstandon\":{},\"cansiton\":{},\
         \"canlayon\":{}}}",
        piece.sprite,
        plain(&piece.classname),
        piece.width,
        piece.length,
        plain(name),
        plain(description),
        plain(&piece.details),
        piece.is_walked_on,
        piece.is_sat_on,
        piece.is_lain_on,
    )
}

/// A text as it is in JSON. Ends of lines and steps become blanks.
fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '"' | '\\' => plain.extend(['\\', sign]),
            '\n' | '\r' | '\t' => plain.push(' '),
            _ => plain.push(sign),
        }
    }
    plain
}
