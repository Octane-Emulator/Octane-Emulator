//! Who is on duty.

use std::fmt::Debug;

use super::{Effect, Effects, Guides, News, Who};

impl<K: Copy + Eq + Debug> Guides<K> {
    fn duty(&self, is_on: bool) -> News<K> {
        News::Duty {
            is_on,
            guides: self.on_duty.len(),
            guardians: self.panel.guardians.len(),
        }
    }

    pub(super) fn tell_duty(&self, key: K, is_on: bool, effects: &mut Effects<K>) {
        effects.push(Effect::Tell(key, self.duty(is_on)));
    }

    pub(super) fn set_guide(&mut self, who: Who<K>, is_busy: bool) {
        match self
            .on_duty
            .iter_mut()
            .find(|(guide, _)| guide.key == who.key)
        {
            Some((_, busy)) => *busy = is_busy,
            None => self.on_duty.push((who, is_busy)),
        }
    }

    /// Somebody goes on duty, to show people around, to help them, or to judge.
    pub fn go_on_duty(
        &mut self,
        who: Who<K>,
        (shows, helps): (bool, bool),
        judges: bool,
    ) -> Vec<Effect<K>> {
        if shows || helps {
            self.only_tours.retain(|&guide| guide != who.key);
            if !helps {
                self.only_tours.push(who.key);
            }
            if !self.on_duty.iter().any(|(guide, _)| guide.key == who.key) {
                self.on_duty.push((who, false));
            }
        }
        if judges {
            // Somebody who was judging something is no longer asked about it, as in the reference implementation.
            self.panel.set_case(who, None);
        }
        vec![Effect::Tell(who.key, self.duty(true))]
    }

    /// Somebody goes off duty. Whoever is helping somebody stays a guide until they do so again afterwards.
    pub fn go_off_duty(&mut self, who: Who<K>) -> Vec<Effect<K>> {
        if self.session_of(who.key).is_none() {
            self.on_duty.retain(|(guide, _)| guide.key != who.key);
            self.only_tours.retain(|&guide| guide != who.key);
        }
        let mut effects = Vec::new();
        self.leave_panel(who, &mut effects);
        self.tell_duty(who.key, false, &mut effects);
        effects
    }
}
