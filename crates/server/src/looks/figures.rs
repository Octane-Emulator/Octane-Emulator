//! What the client's data says of the parts figures are made of: which of them are free, and which are for the club.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::SystemTime;

use serde_json::Value;

use super::LooksCare;
use crate::gamedata::download::Downloads;

/// How large that data may be.
const LARGEST: u64 = 64 << 20;

/// What is said in it.
#[derive(Debug, Default)]
struct Parts {
    free: HashSet<i32>,
    club: HashSet<i32>,
    /// The colours that are for the club, by the sort of clothing.
    club_colours: HashMap<String, HashSet<i32>>,
}

#[derive(Debug, Default)]
struct Read {
    parts: Parts,
    /// When the file was written that this was read from, and how long it was.
    file: Option<(SystemTime, u64)>,
}

/// The data of figures. It is read again once it has changed, by whoever asks, so the hotel's thread must not.
#[derive(Debug, Default)]
pub struct Figures {
    care: Option<LooksCare>,
    /// Found by whoever is the first to ask.
    path: OnceLock<Option<PathBuf>>,
    read: Mutex<Read>,
}

impl Figures {
    /// Finds it, if the hotel looks at what people wear.
    #[must_use]
    pub fn open(care: &LooksCare) -> Arc<Self> {
        if !care.checks_sold && !care.checks_club {
            return Arc::default();
        }
        let figures = Arc::new(Self {
            care: Some(care.clone()),
            ..Self::default()
        });
        if care.is_on_the_web() {
            // The hotel opens meanwhile. Whoever wants something from it before that waits.
            let figures = Arc::clone(&figures);
            thread::spawn(move || figures.prepare());
        } else {
            figures.prepare();
        }
        figures
    }

    fn prepare(&self) {
        let known = self.ask(|parts| {
            tracing::info!(free = parts.free.len(), "the parts of figures are known");
        });
        if known.is_none() {
            tracing::warn!(
                "there is no FigureData.json, so clothing that some furniture holds has to be somebody's own even where \
                 the client offers it to everybody; items.figuredata.path says where it is"
            );
        }
    }

    /// Whether everybody may wear this set.
    #[must_use]
    pub fn is_free(&self, set: i32) -> bool {
        self.ask(|parts| parts.free.contains(&set)).unwrap_or(false)
    }

    /// Whether there is something in this figure that is for the club.
    #[must_use]
    pub fn needs_club(&self, figure: &str) -> bool {
        self.ask(|parts| parts.need_club(figure)).unwrap_or(false)
    }

    fn ask<T>(&self, what: impl FnOnce(&Parts) -> T) -> Option<T> {
        let care = self.care.as_ref()?;
        let path = self
            .path
            .get_or_init(|| care.find_figures(&Downloads::default()))
            .as_deref()?;
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let file = fs::metadata(path).and_then(|file| Ok((file.modified()?, file.len())));
        if let Ok(file) = file
            && read.file != Some(file)
        {
            read.file = Some(file);
            // What cannot be read leaves what is known, and is tried again once it changes.
            match parts_in(path, file.1) {
                Ok(parts) => read.parts = parts,
                Err(error) => {
                    tracing::warn!(path = %path.display(), error, "no figures can be read from this");
                }
            }
        }
        Some(what(&read.parts))
    }
}

fn parts_in(path: &Path, size: u64) -> Result<Parts, String> {
    if size > LARGEST {
        return Err(format!("it is larger than {LARGEST} bytes"));
    }
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let data: Value = serde_json::from_str(&plain(&text)).map_err(|error| error.to_string())?;
    if !data.is_object() {
        return Err("it is no object".to_owned());
    }
    Ok(Parts::from(&data))
}

/// A text with every comment in it turned into blanks, and without commas behind the last of a list.
fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut comma = None;
    let mut signs = text.chars().peekable();
    while let Some(sign) = signs.next() {
        match (sign, signs.peek()) {
            ('"', _) => {
                comma = None;
                plain.push(sign);
                while let Some(sign) = signs.next() {
                    plain.push(sign);
                    match sign {
                        '\\' => plain.extend(signs.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ('/', Some('/')) => {
                while signs.next_if(|sign| !matches!(sign, '\r' | '\n')).is_some() {}
                plain.push(' ');
            }
            ('/', Some('*')) => {
                signs.next();
                let mut before = ' ';
                loop {
                    match signs.next() {
                        Some('/') if before == '*' => break,
                        Some(sign) => before = sign,
                        // It never ends, and what is left of the text is none that can be read.
                        None => return plain + "/*",
                    }
                }
                plain.push(' ');
            }
            _ => {
                if matches!(sign, '}' | ']')
                    && let Some(at) = comma
                {
                    plain.replace_range(at..=at, " ");
                }
                if sign == ',' {
                    comma = Some(plain.len());
                } else if !sign.is_whitespace() {
                    comma = None;
                }
                plain.push(sign);
            }
        }
    }
    plain
}

fn list<'a>(of: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    let list = of.get(name).and_then(Value::as_array);
    list.into_iter().flatten().filter(|one| one.is_object())
}

fn number(value: Option<&Value>) -> Option<i32> {
    match value? {
        Value::Number(number) => number.as_i64().and_then(|number| number.try_into().ok()),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn is_on(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(is_on)) => *is_on,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => {
            let text = text.trim();
            text == "1" || text.eq_ignore_ascii_case("true")
        }
        _ => false,
    }
}

/// The numbers of those in a list that are for the club.
fn for_club(of: &Value, name: &str) -> HashSet<i32> {
    let is_club = |one: &&Value| number(one.get("club")).is_some_and(|club| club > 0);
    let club = list(of, name).filter(is_club);
    club.filter_map(|one| number(one.get("id")).filter(|&id| id >= 0))
        .collect()
}

impl From<&Value> for Parts {
    fn from(data: &Value) -> Self {
        let mut parts = Self::default();
        let mut sold = HashSet::new();
        let palettes: HashMap<Option<i32>, HashSet<i32>> = list(data, "palettes")
            .map(|palette| (number(palette.get("id")), for_club(palette, "colors")))
            .collect();
        for sort in list(data, "setTypes") {
            for set in list(sort, "sets") {
                let to = if is_on(set.get("sellable")) {
                    &mut sold
                } else {
                    &mut parts.free
                };
                to.extend(number(set.get("id")));
            }
            parts.club.extend(for_club(sort, "sets"));
            if let Some(name) = sort.get("type").and_then(Value::as_str)
                && let Some(colours) = palettes.get(&number(sort.get("paletteId")))
            {
                parts.club_colours.insert(name.to_owned(), colours.clone());
            }
        }
        parts.free.retain(|set| !sold.contains(set));
        parts
    }
}

impl Parts {
    fn need_club(&self, figure: &str) -> bool {
        figure.split('.').any(|part| {
            let mut pieces = part.split('-');
            let colours = self.club_colours.get(pieces.next().unwrap_or_default());
            let mut numbers = pieces.map_while(|piece| piece.parse::<i32>().ok());
            let Some(set) = numbers.next() else {
                return false;
            };
            let is_colour = |colour| colours.is_some_and(|colours| colours.contains(&colour));
            self.club.contains(&set) || numbers.any(is_colour)
        })
    }
}
