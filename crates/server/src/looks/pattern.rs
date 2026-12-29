//! What the hotel makes people's clothes over by: the client's older `figuredata.xml`, which says of which sets a
//! figure can be made, who they are for and which nobody goes without.

use std::collections::BTreeMap;
use std::fs;
use std::time::Duration;

use roxmltree::{Document, Node, ParsingOptions};

use crate::gamedata::download;
use crate::order;

/// How large that file may be.
const LONGEST: u64 = 64 << 20;
/// How long it may take to come.
const PATIENCE: Duration = Duration::from_secs(20);

/// Why there is none.
#[derive(Debug, thiserror::Error)]
pub enum Fault {
    /// It is not there.
    #[error(transparent)]
    Missing(#[from] std::io::Error),
    /// It is somewhere else, and does not come.
    #[error(transparent)]
    Unfetched(#[from] ureq::Error),
    /// There is too much of it.
    #[error("it is larger than {LONGEST} bytes")]
    TooLong,
    /// It is no such file.
    #[error("it is not what figures are made of: {0}")]
    Odd(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Colour {
    is_for_club: bool,
    is_offered: bool,
}

/// Who a set is held out to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Offer {
    Nobody,
    Everybody,
    /// Only those who have it.
    Owners,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Set {
    gender: String,
    is_for_club: bool,
    has_colours: bool,
    offer: Offer,
}

/// Whether somebody has to wear something of a sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Needs {
    otherwise: bool,
    in_club: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sort {
    palette: i32,
    men: Needs,
    women: Needs,
    sets: BTreeMap<i32, Set>,
}

/// Who something is made over for.
#[derive(Debug, Clone, Copy)]
pub struct Wearer<'a> {
    /// `M` or `F`.
    pub gender: &'a str,
    /// Whether they are in the club.
    pub is_in_club: bool,
    /// The sets that are sold and that they have.
    pub owns: &'a [i32],
}

/// What figures are made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    palettes: BTreeMap<i32, BTreeMap<i32, Colour>>,
    sorts: BTreeMap<String, Sort>,
}

impl Pattern {
    /// Reads it from a file, or from an address on the web.
    ///
    /// # Errors
    ///
    /// [`Fault`] when it cannot be had or is something else.
    pub fn open(place: &str) -> Result<Self, Fault> {
        let is_on_web = ["http://", "https://"]
            .iter()
            .any(|begin| place.starts_with(begin));
        let text = if is_on_web {
            download::get(place, PATIENCE, LONGEST)?.ok_or(Fault::TooLong)?
        } else {
            let path = place.strip_prefix("file://").unwrap_or(place);
            if fs::metadata(path)?.len() > LONGEST {
                return Err(Fault::TooLong);
            }
            fs::read(path)?
        };
        Self::read(&String::from_utf8_lossy(&text))
    }

    /// Reads what is in such a file.
    ///
    /// # Errors
    ///
    /// [`Fault::Odd`] when it is something else.
    pub fn read(text: &str) -> Result<Self, Fault> {
        let odd = |what: &str| Fault::Odd(what.to_owned());
        let options = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let text = text.trim_start_matches('\u{feff}');
        let file = Document::parse_with_options(text, options)
            .map_err(|error| Fault::Odd(error.to_string()))?;
        if !file
            .root_element()
            .tag_name()
            .name()
            .eq_ignore_ascii_case("figuredata")
        {
            return Err(odd("it begins otherwise"));
        }
        let list = |name: &str| file.descendants().find(|node| node.has_tag_name(name));
        let colours = list("colors").ok_or_else(|| odd("it has no colours"))?;
        let sets = list("sets").ok_or_else(|| odd("it has no sets"))?;
        let palettes = colours.children().filter(Node::is_element).map(|palette| {
            let colours = palette.children().filter(Node::is_element).map(|colour| {
                // Only those that say where they stand are any.
                number(colour, "index")?;
                let known = Colour {
                    is_for_club: said(colour, "club") != "0",
                    is_offered: is_on(colour, "selectable"),
                };
                Ok::<_, Fault>((number(colour, "id")?, known))
            });
            Ok((number(palette, "id")?, colours.collect::<Result<_, _>>()?))
        });
        let sorts = sets
            .children()
            .filter(Node::is_element)
            .map(|sort| Ok((said(sort, "type").to_owned(), sort_in(sort)?)));
        Ok(Self {
            palettes: palettes.collect::<Result<_, Fault>>()?,
            sorts: sorts.collect::<Result<_, Fault>>()?,
        })
    }

    /// Makes a figure over, so that it has nothing in it that is not for somebody, and everything they have to wear.
    /// The parts come in the order the emulator goes through them, which is not the one they were in.
    #[must_use]
    pub fn make_over(&self, figure: &str, wearer: Wearer<'_>) -> String {
        if self.palettes.is_empty() || self.sorts.is_empty() {
            return figure.to_owned();
        }
        let mut parts: Vec<(&str, Vec<&str>)> = Vec::new();
        for part in figure.split('.').filter(|part| part.contains('-')) {
            let mut pieces: Vec<&str> = part.split('-').collect();
            while pieces.pop_if(|piece| piece.is_empty()).is_some() {}
            let Some(&sort) = pieces.first() else {
                continue;
            };
            if !self.sorts.contains_key(sort) {
                continue;
            }
            // Of two of a sort it is the later that counts, in the place of the first.
            match parts.iter_mut().find(|(known, _)| *known == sort) {
                Some((_, known)) => *known = pieces,
                None => parts.push((sort, pieces)),
            }
        }
        for (name, sort) in &self.sorts {
            if sort.is_needed_by(wearer) && !parts.iter().any(|(known, _)| known == name) {
                parts.push((name, vec![name]));
            }
        }
        let hashes = parts.iter().map(|(sort, _)| order::hash_of(sort)).collect();
        let worn: Vec<String> = order::places_of(hashes)
            .into_iter()
            .filter_map(|at| parts.get(at))
            .filter_map(|(sort, pieces)| self.part(sort, pieces, wearer))
            .collect();
        worn.join(".")
    }

    /// What becomes of one part. Nothing when it is left off, or cannot be made out.
    fn part(&self, name: &str, pieces: &[&str], wearer: Wearer<'_>) -> Option<String> {
        let sort = self.sorts.get(name)?;
        let palette = self.palettes.get(&sort.palette)?;
        let mut id: i32 = pieces.get(1).map_or(Some(-1), |set| set.parse().ok())?;
        let theirs = sort.sets.get(&id).filter(|set| set.is_for(id, wearer));
        let set = if let Some(set) = theirs {
            set
        } else {
            if !sort.is_needed_by(wearer) {
                return None;
            }
            let (&usual, set) = sort.usual(wearer.gender)?;
            id = usual;
            set
        };
        let colour = |at: usize| -> Option<i32> {
            let colour = pieces
                .get(at)
                .map_or(Some(-1), |colour| colour.parse().ok())?;
            let is_theirs = palette
                .get(&colour)
                .is_some_and(|colour| wearer.is_in_club || !colour.is_for_club);
            if is_theirs {
                return Some(colour);
            }
            let usual = palette
                .iter()
                .find(|(_, colour)| !colour.is_for_club && colour.is_offered);
            usual.or_else(|| palette.iter().next()).map(|(&id, _)| id)
        };
        let mut part = format!("{name}-{id}");
        if set.has_colours {
            let second = (pieces.len() >= 4).then_some(3);
            let mut colours = Vec::new();
            for at in std::iter::once(2).chain(second) {
                colours.push(colour(at)?);
            }
            for colour in colours.into_iter().filter(|&colour| colour > -1) {
                part.push('-');
                part.push_str(&colour.to_string());
            }
        }
        Some(part)
    }
}

impl Sort {
    fn is_needed_by(&self, wearer: Wearer<'_>) -> bool {
        let needs = if wearer.gender.eq_ignore_ascii_case("F") {
            self.women
        } else {
            self.men
        };
        if wearer.is_in_club {
            needs.in_club
        } else {
            needs.otherwise
        }
    }

    /// What somebody wears who has to wear something of this: the last that is for everybody, or else the last that
    /// is not sold, or else the last there is.
    fn usual(&self, gender: &str) -> Option<(&i32, &Set)> {
        let fits = |set: &Set| set.suits(gender) && set.offer == Offer::Everybody;
        let last = |may_be_for_club: bool| {
            self.sets
                .iter()
                .rev()
                .find(|(_, set)| fits(set) && (may_be_for_club || !set.is_for_club))
        };
        last(false)
            .or_else(|| last(true))
            .or_else(|| self.sets.iter().next_back())
    }
}

impl Set {
    fn suits(&self, gender: &str) -> bool {
        self.gender.eq_ignore_ascii_case("U") || self.gender.eq_ignore_ascii_case(gender)
    }

    fn is_for(&self, id: i32, wearer: Wearer<'_>) -> bool {
        (wearer.is_in_club || !self.is_for_club)
            && match self.offer {
                Offer::Nobody => false,
                Offer::Everybody => true,
                Offer::Owners => wearer.owns.contains(&id),
            }
            && self.suits(wearer.gender)
    }
}

fn sort_in(sort: Node<'_, '_>) -> Result<Sort, Fault> {
    let needs = |otherwise, in_club| Needs {
        otherwise: is_on(sort, otherwise),
        in_club: is_on(sort, in_club),
    };
    let sets = sort.children().filter(Node::is_element).map(|set| {
        let known = Set {
            gender: said(set, "gender").to_owned(),
            is_for_club: said(set, "club") != "0",
            has_colours: is_on(set, "colorable"),
            offer: match (is_on(set, "selectable"), is_on(set, "sellable")) {
                (false, _) => Offer::Nobody,
                (true, false) => Offer::Everybody,
                (true, true) => Offer::Owners,
            },
        };
        Ok((number(set, "id")?, known))
    });
    Ok(Sort {
        palette: number(sort, "paletteid")?,
        men: needs("mand_m_0", "mand_m_1"),
        women: needs("mand_f_0", "mand_f_1"),
        sets: sets.collect::<Result<_, Fault>>()?,
    })
}

fn said<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.attribute(name).unwrap_or_default()
}

fn is_on(node: Node<'_, '_>, name: &str) -> bool {
    said(node, name) == "1"
}

fn number(node: Node<'_, '_>, name: &str) -> Result<i32, Fault> {
    let text = said(node, name);
    text.parse()
        .map_err(|_| Fault::Odd(format!("{name} is {text:?}")))
}
