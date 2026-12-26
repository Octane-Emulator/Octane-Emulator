//! What a hotel makes its badges of.

use std::collections::HashMap;

use crate::{BadgeCode, Colour, Family, Picture};

/// A shape that a part of a badge can be: up to two pictures, one over the other.
///
/// Either can be missing, because the hotel names none or has not got it, and the other is drawn
/// all the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
    /// The picture at the back, which takes on the colour of the part.
    ///
    /// Tinting leaves no pixel half solid: whatever can be seen at all can no longer be seen
    /// through, in white too.
    pub tinted: Option<Picture>,
    /// The picture over it, which is drawn as it is.
    pub plain: Option<Picture>,
}

/// Everything a hotel makes its badges of, by the numbers that badge codes use.
///
/// It belongs here whether or not the hotel still offers it to somebody who makes a badge: badges
/// that already have it are drawn with it.
#[derive(Debug, Clone, Default)]
pub struct Elements {
    /// The shapes for the back.
    pub bases: HashMap<u16, Element>,
    /// What goes on them.
    pub symbols: HashMap<u16, Element>,
    /// The colours of bases, which are those of symbols too.
    ///
    /// A hotel has a longer list for symbols, and drawing does not look at it: a symbol in a colour
    /// that only that list has is white.
    pub colours: HashMap<u16, Colour>,
}

impl Elements {
    /// The badge that a code stands for, [`SIZE`](crate::SIZE) pixels each way.
    ///
    /// Parts the hotel has nothing for are left out. If that is all of them there is no badge.
    #[must_use]
    pub fn draw(&self, code: &BadgeCode) -> Option<Picture> {
        let mut badge = Picture::blank();
        let mut is_drawn = false;
        for part in code.parts() {
            let family = match part.family {
                Family::Base => &self.bases,
                Family::Symbol => &self.symbols,
            };
            let Some(element) = family.get(&part.element) else {
                continue;
            };
            if let Some(layer) = &element.tinted {
                let colour = self.colours.get(&part.colour).copied();
                let colour = colour.unwrap_or(Colour::WHITE);
                badge.lay(layer, part.place, |pixel| colour.tint(pixel));
                is_drawn = true;
            }
            if let Some(layer) = &element.plain {
                badge.lay(layer, part.place, |pixel| pixel);
                is_drawn = true;
            }
        }
        is_drawn.then_some(badge)
    }
}
