//! How a new copy of a piece of furniture is made.

/// The colours there are for what may be had in any, as Habbo has them.
const PALETTES: &str = include_str!("palettes.properties");
const PALETTE: &str = "recolorable_bc.palette.";
const PALETTE_OF: &str = "recolorable_bc.palette_to_furni=";

/// What is special about making a copy of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Make {
    /// Nothing.
    #[default]
    Plain,
    /// What somebody wants to have written on it is.
    Engraved,
    /// A badge of theirs is in it.
    BadgeDisplay,
    /// There are two, and one leads to the other.
    Pair,
    /// It leads to any other of its kind.
    Hopper,
    /// It shows the colours of a guild.
    Guild,
    /// There is a song on it.
    Disc,
    /// It comes in the colour somebody chooses.
    Coloured,
}

impl Make {
    /// How a piece is made that has this behaviour and this name.
    #[must_use]
    pub fn of(behaviour: &str, name: &str) -> Self {
        let behaviour = behaviour.trim().to_ascii_lowercase();
        match behaviour.as_str() {
            "trophy" => Self::Engraved,
            "badge_display" => Self::BadgeDisplay,
            "teleport" | "teleporttile" | "club_teleporttile" | "arrow" | "wf_room_linker" => {
                Self::Pair
            }
            "hopper" => Self::Hopper,
            "guild_furni" | "guild_gate" => Self::Guild,
            "musicdisc" => Self::Disc,
            "recolorable" => Self::Coloured,
            "" | "default"
                if name
                    .trim()
                    .to_ascii_lowercase()
                    .starts_with("badge_display") =>
            {
                Self::BadgeDisplay
            }
            _ => Self::Plain,
        }
    }
}

/// The state of a new copy of a piece that comes in colours, given what somebody asked for: a colour,
/// or a state and a colour. A colour it does not come in is the first that it does.
#[must_use]
pub fn coloured(name: &str, asked: &str) -> String {
    let (state, colour) = match asked.split_once('|') {
        Some((state, colour)) => {
            let is_number =
                (1..=9).contains(&state.len()) && state.bytes().all(|sign| sign.is_ascii_digit());
            (if is_number { state } else { "0" }, colour)
        }
        None => ("0", asked),
    };
    let palette = palette(name);
    let colour = rgb(colour).filter(|colour| palette.contains(colour));
    let Some([red, green, blue]) = colour.or_else(|| palette.first().copied()) else {
        return state.to_owned();
    };
    let colour = format!("{red},{green},{blue}");
    if state == "0" {
        colour
    } else {
        format!("{state}|{colour}")
    }
}

/// `255,0,10` is a colour.
fn rgb(text: &str) -> Option<[u8; 3]> {
    let part = |part: &str| {
        let part = part.trim_matches(|sign: char| sign.is_ascii_whitespace());
        let is_number = (1..=3).contains(&part.len()) && part.bytes().all(|s| s.is_ascii_digit());
        is_number.then(|| part.parse().ok()).flatten()
    };
    let mut parts = text.split(',').map(part);
    let colour = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(colour)
}

/// The colours a piece comes in.
#[must_use]
pub fn palette(name: &str) -> Vec<[u8; 3]> {
    let lines = || PALETTES.lines().map(str::trim);
    let name = name.to_lowercase();
    // When it is listed twice, the last counts.
    let which = lines()
        .find_map(|line| line.strip_prefix(PALETTE_OF))
        .and_then(|groups| {
            let groups = groups.split(';').filter_map(|group| group.split_once('='));
            let mut listing = groups.filter(|(_, names)| {
                names
                    .split(',')
                    .any(|other| other.trim().to_lowercase() == name)
            });
            listing.next_back().map(|(palette, _)| palette.trim())
        })
        .unwrap_or("default");
    let colours = lines().find_map(|line| {
        line.strip_prefix(PALETTE)?
            .strip_prefix(which)?
            .strip_prefix('=')
    });
    let colour = |text: &str| {
        let number = u32::from_str_radix(text.trim(), 16).ok()?;
        let [_, red, green, blue] = number.to_be_bytes();
        (text.trim().len() == 6).then_some([red, green, blue])
    };
    colours
        .unwrap_or_default()
        .split(',')
        .filter_map(colour)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Make, coloured};

    #[test]
    fn a_piece_comes_in_the_colours_it_has() {
        assert_eq!(
            coloured("bc_block_0_recolorable", "174,240,216"),
            "174,240,216"
        );
        assert_eq!(coloured("bc_block_0_recolorable", "1,2,3"), "255,255,255");
        assert_eq!(coloured("anything", ""), "255,255,255");
        assert_eq!(coloured("anything", "2| 174, 240,216"), "2|174,240,216");
        assert_eq!(coloured("anything", "x|300,0,0"), "255,255,255");
    }

    #[test]
    fn a_behaviour_says_how_it_is_made() {
        assert_eq!(Make::of(" Trophy", ""), Make::Engraved);
        assert_eq!(
            Make::of("default", "badge_display_gold"),
            Make::BadgeDisplay
        );
        assert_eq!(Make::of("gate", "badge_display_gold"), Make::Plain);
    }

    #[test]
    fn whatever_leads_to_one_of_its_own_comes_in_twos() {
        for behaviour in [
            "teleport",
            "teleporttile",
            "club_teleporttile",
            "arrow",
            "wf_room_linker",
        ] {
            assert_eq!(Make::of(behaviour, ""), Make::Pair, "{behaviour}");
        }
        assert_eq!(Make::of("hopper", ""), Make::Hopper);
        assert_eq!(Make::of("club_hopper", ""), Make::Plain);
    }
}
