//! Variables that go with an occasion.
//!
//! Every stack that goes off can be given some, and has those of whatever had it go off: of the stack that
//! called it, or of the one that sent it a signal. What waits has a copy of its own of all of them.

use std::collections::BTreeMap;

use super::Held;
use crate::furniture::ItemId;

/// All that a stack has with it.
pub(in crate::room::wired) type Luggage = BTreeMap<ItemId, Held>;

/// The variables a stack was given, among those of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room::wired) struct ScopeId(usize);

#[derive(Debug)]
struct Scope {
    /// Those of what had it go off.
    outer: Option<ScopeId>,
    held: Luggage,
}

/// The variables of all the stacks that go off on one occasion.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Scopes(Vec<Scope>);

impl Scopes {
    /// Makes room for those of another stack.
    pub(in crate::room::wired) fn open(&mut self, outer: Option<ScopeId>) -> ScopeId {
        self.unpack(outer, Luggage::new())
    }

    /// The same with some in it already.
    pub(in crate::room::wired) fn unpack(
        &mut self,
        outer: Option<ScopeId>,
        held: Luggage,
    ) -> ScopeId {
        self.0.push(Scope { outer, held });
        ScopeId(self.0.len() - 1)
    }

    /// Everything is done.
    pub(in crate::room::wired) fn clear(&mut self) {
        self.0.clear();
    }

    /// The scopes a stack sees, its own first.
    fn seen_from(&self, scope: Option<ScopeId>) -> impl Iterator<Item = (ScopeId, &Scope)> {
        let find = |id: Option<ScopeId>| id.and_then(|id| Some((id, self.0.get(id.0)?)));
        std::iter::successors(find(scope), move |(_, scope)| find(scope.outer))
    }

    /// What a variable is there.
    pub(super) fn get(&self, scope: Option<ScopeId>, variable: ItemId) -> Option<&Held> {
        let mut scopes = self.seen_from(scope);
        scopes.find_map(|(_, scope)| scope.held.get(&variable))
    }

    /// The same, where it can be changed.
    fn held(&mut self, scope: Option<ScopeId>, variable: ItemId) -> Option<&mut Luggage> {
        let owner = {
            let mut scopes = self.seen_from(scope);
            scopes
                .find(|(_, scope)| scope.held.contains_key(&variable))?
                .0
        };
        self.0.get_mut(owner.0).map(|scope| &mut scope.held)
    }

    /// Gives a stack a variable, and says whether it did. One that had it already only gets it anew if that is
    /// wanted, and what it had is hidden and not changed if it was not its own.
    pub(super) fn give(
        &mut self,
        scope: Option<ScopeId>,
        variable: ItemId,
        held: Held,
        replaces: bool,
    ) -> bool {
        if !replaces && self.get(scope, variable).is_some() {
            return false;
        }
        let own = scope.and_then(|scope| self.0.get_mut(scope.0));
        own.is_some_and(|own| {
            own.held.insert(variable, held);
            true
        })
    }

    /// Changes the number of a variable, if there is one there and it was another.
    pub(super) fn set(&mut self, scope: Option<ScopeId>, variable: ItemId, number: i32, now: i32) {
        let held = self.held(scope, variable);
        if let Some(held) = held.and_then(|held| held.get_mut(&variable))
            && held.number != Some(number)
        {
            held.number = Some(number);
            held.changed = now;
        }
    }

    /// Takes a variable away, and says whether it was there. If it hid another, that is seen again.
    pub(super) fn take(&mut self, scope: Option<ScopeId>, variable: ItemId) -> bool {
        let held = self.held(scope, variable);
        held.is_some_and(|held| held.remove(&variable).is_some())
    }

    /// A copy of all that a stack has.
    pub(in crate::room::wired) fn pack(&self, scope: Option<ScopeId>) -> Luggage {
        let mut all = Luggage::new();
        for (_, scope) in self.seen_from(scope) {
            for (&variable, &held) in &scope.held {
                all.entry(variable).or_insert(held);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, Scopes};
    use crate::furniture::ItemId;

    const VARIABLE: ItemId = ItemId::new(7);

    fn held(number: i32) -> Held {
        Held {
            number: Some(number),
            ..Held::default()
        }
    }

    #[test]
    fn a_stack_sees_what_had_it_go_off_has() {
        let mut scopes = Scopes::default();
        let outer = Some(scopes.open(None));
        assert!(scopes.give(outer, VARIABLE, held(1), false));
        let inner = Some(scopes.open(outer));
        assert_eq!(scopes.get(inner, VARIABLE), Some(&held(1)));

        scopes.set(inner, VARIABLE, 2, 0);
        assert_eq!(scopes.get(outer, VARIABLE), Some(&held(2)));
        assert!(!scopes.give(inner, VARIABLE, held(3), false));
    }

    #[test]
    fn what_a_stack_is_given_anew_hides_what_was_there() {
        let mut scopes = Scopes::default();
        let outer = Some(scopes.open(None));
        scopes.give(outer, VARIABLE, held(1), false);
        let inner = Some(scopes.open(outer));
        assert!(scopes.give(inner, VARIABLE, held(3), true));
        assert_eq!(scopes.pack(inner).get(&VARIABLE), Some(&held(3)));
        assert_eq!(scopes.get(outer, VARIABLE), Some(&held(1)));

        assert!(scopes.take(inner, VARIABLE));
        assert_eq!(scopes.get(inner, VARIABLE), Some(&held(1)));
        assert!(scopes.take(inner, VARIABLE));
        assert!(!scopes.take(inner, VARIABLE));
    }
}
