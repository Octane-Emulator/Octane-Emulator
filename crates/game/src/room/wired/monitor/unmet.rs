//! What a stack has looked for and not found.

use crate::furniture::wired::{FurniSource, UserSource};

/// Where a stack has looked for furniture and for people and there was none, each in the order it first did.
#[derive(Debug, Clone, Default)]
pub(in crate::room::wired) struct Unmet {
    furni: Vec<FurniSource>,
    people: Vec<UserSource>,
}

impl Unmet {
    /// There was everything.
    pub(in crate::room::wired) const fn none() -> Self {
        Self {
            furni: Vec::new(),
            people: Vec::new(),
        }
    }

    /// There is no furniture where it was looked for.
    pub(in crate::room::wired) fn no_furni(&mut self, source: FurniSource) {
        if !self.furni.contains(&source) {
            self.furni.push(source);
        }
    }

    /// There is nobody there.
    pub(in crate::room::wired) fn nobody(&mut self, source: UserSource) {
        if !self.people.contains(&source) {
            self.people.push(source);
        }
    }

    /// The same is amiss here as there.
    pub(in crate::room::wired) fn join(&mut self, other: &Self) {
        for &source in &other.furni {
            self.no_furni(source);
        }
        for &source in &other.people {
            self.nobody(source);
        }
    }

    /// What there is to say about it, if anything was missing.
    pub(in crate::room::wired) fn text(&self) -> Option<String> {
        if self.furni.is_empty() && self.people.is_empty() {
            return None;
        }
        let listed = |what: &str, sources: Vec<i32>| {
            if sources.is_empty() {
                return String::new();
            }
            let names: Vec<String> = sources.into_iter().map(name_of).collect();
            format!(" {what} source {}", names.join(", "))
        };
        let furni = self.furni.iter().map(|source| source.number());
        let people = self.people.iter().map(|source| source.number());
        Some(format!(
            "Nothing to act on:{}{}",
            listed("furni", furni.collect()),
            listed("user", people.collect()),
        ))
    }
}

/// What a source is called, by the client's number.
fn name_of(source: i32) -> String {
    const CLICKED: i32 = UserSource::Clicked.number();
    const PICKED: i32 = FurniSource::Picked.number();
    const SELECTOR: i32 = FurniSource::Selector.number();
    const SIGNAL: i32 = FurniSource::Signal.number();
    match source {
        0 => "the triggering item".to_owned(),
        CLICKED => "the clicked user".to_owned(),
        PICKED => "the picked furni".to_owned(),
        SELECTOR => "the selector".to_owned(),
        SIGNAL => "the signal".to_owned(),
        other => format!("source {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::Unmet;
    use crate::furniture::wired::{FurniSource, UserSource};

    #[test]
    fn each_source_that_has_nothing_is_named_once() {
        let mut unmet = Unmet::default();
        assert_eq!(unmet.text(), None);
        unmet.nobody(UserSource::Reached);
        let text = "Nothing to act on: user source source 10";
        assert_eq!(unmet.text().as_deref(), Some(text));

        unmet.no_furni(FurniSource::Selector);
        unmet.no_furni(FurniSource::Trigger);
        unmet.no_furni(FurniSource::Selector);
        let text = "Nothing to act on: furni source the selector, the triggering item user source source 10";
        assert_eq!(unmet.text().as_deref(), Some(text));
    }
}
