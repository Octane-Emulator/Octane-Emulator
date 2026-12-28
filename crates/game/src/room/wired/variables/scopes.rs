//! Variables that go with an occasion.
//!
//! Every stack that goes off can be given some, and has those of whatever had it go off: of the stack that
//! called it, or of the one that sent it a signal. What waits has a copy of its own of all of them.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Held;
use super::tables::marks::Mark;
use crate::furniture::ItemId;
use crate::furniture::wired::Table;

/// All that a stack has with it.
#[derive(Debug, Clone, Default)]
pub(in crate::room::wired) struct Luggage {
    held: BTreeMap<ItemId, Held>,
    /// The variables that are tables.
    tables: BTreeMap<ItemId, Arc<Table>>,
    /// The rows that were marked, by their names in small letters.
    marks: BTreeMap<String, Mark>,
}

impl Luggage {
    /// Puts a variable in.
    pub(in crate::room::wired) fn insert(&mut self, variable: ItemId, held: Held) {
        self.held.insert(variable, held);
    }
}

/// The variables a stack was given, among those of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room::wired) struct ScopeId(usize);

#[derive(Debug)]
struct Scope {
    /// Those of what had it go off.
    outer: Option<ScopeId>,
    own: Luggage,
}

/// The variables of all the stacks that go off on one occasion.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Scopes(Vec<Scope>);

impl Scopes {
    /// Makes room for those of another stack.
    pub(in crate::room::wired) fn open(&mut self, outer: Option<ScopeId>) -> ScopeId {
        self.unpack(outer, Luggage::default())
    }

    /// The same with some in it already.
    pub(in crate::room::wired) fn unpack(
        &mut self,
        outer: Option<ScopeId>,
        own: Luggage,
    ) -> ScopeId {
        self.0.push(Scope { outer, own });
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
        scopes.find_map(|(_, scope)| scope.own.held.get(&variable))
    }

    /// The nearest that has something, where that can be changed.
    fn owner(
        &mut self,
        scope: Option<ScopeId>,
        has: impl Fn(&Luggage) -> bool,
    ) -> Option<&mut Luggage> {
        let owner = {
            let mut scopes = self.seen_from(scope);
            scopes.find(|(_, scope)| has(&scope.own))?.0
        };
        self.own(Some(owner))
    }

    /// Those of a stack itself.
    fn own(&mut self, scope: Option<ScopeId>) -> Option<&mut Luggage> {
        let scope = self.0.get_mut(scope?.0)?;
        Some(&mut scope.own)
    }

    /// The table a variable is there.
    pub(super) fn table(&self, scope: Option<ScopeId>, variable: ItemId) -> Option<&Arc<Table>> {
        let mut scopes = self.seen_from(scope);
        scopes.find_map(|(_, scope)| scope.own.tables.get(&variable))
    }

    /// Gives a stack a table, which hides any it had from others.
    pub(super) fn give_table(
        &mut self,
        scope: Option<ScopeId>,
        variable: ItemId,
        table: Arc<Table>,
    ) {
        if let Some(own) = self.own(scope) {
            own.tables.insert(variable, table);
        }
    }

    /// The table a variable is there, where it can be changed.
    pub(super) fn table_mut(
        &mut self,
        scope: Option<ScopeId>,
        variable: ItemId,
    ) -> Option<&mut Arc<Table>> {
        let own = self.owner(scope, |own| own.tables.contains_key(&variable));
        own?.tables.get_mut(&variable)
    }

    /// Takes a table away. If it hid another, that is seen again.
    pub(super) fn take_table(&mut self, scope: Option<ScopeId>, variable: ItemId) {
        if let Some(own) = self.owner(scope, |own| own.tables.contains_key(&variable)) {
            own.tables.remove(&variable);
        }
    }

    /// Marks a row for a stack, under a name in small letters.
    pub(super) fn mark(&mut self, scope: Option<ScopeId>, name: &str, mark: Mark) {
        if let Some(own) = self.own(scope) {
            own.marks.insert(name.to_owned(), mark);
        }
    }

    /// The row that is marked under a name.
    pub(super) fn marked(&self, scope: Option<ScopeId>, name: &str) -> Option<&Mark> {
        let mut scopes = self.seen_from(scope);
        scopes.find_map(|(_, scope)| scope.own.marks.get(name))
    }

    /// Gives a stack a variable, and says whether it did. One that had it already only gets it anew if that is
    /// wanted, and what it had is hidden and not changed if it was not its own.
    pub(in crate::room::wired) fn give(
        &mut self,
        scope: Option<ScopeId>,
        variable: ItemId,
        held: Held,
        replaces: bool,
    ) -> bool {
        if !replaces && self.get(scope, variable).is_some() {
            return false;
        }
        self.own(scope).is_some_and(|own| {
            own.held.insert(variable, held);
            true
        })
    }

    /// Changes the number of a variable, if there is one there and it was another.
    pub(super) fn set(&mut self, scope: Option<ScopeId>, variable: ItemId, number: i32, now: i32) {
        let own = self.owner(scope, |own| own.held.contains_key(&variable));
        if let Some(held) = own.and_then(|own| own.held.get_mut(&variable))
            && held.number != Some(number)
        {
            held.number = Some(number);
            held.changed = now;
        }
    }

    /// Takes a variable away, and says whether it was there. If it hid another, that is seen again.
    pub(super) fn take(&mut self, scope: Option<ScopeId>, variable: ItemId) -> bool {
        let own = self.owner(scope, |own| own.held.contains_key(&variable));
        own.is_some_and(|own| own.held.remove(&variable).is_some())
    }

    /// A copy of all that a stack has.
    pub(in crate::room::wired) fn pack(&self, scope: Option<ScopeId>) -> Luggage {
        fn add<K: Ord + Clone, V: Clone>(all: &mut BTreeMap<K, V>, own: &BTreeMap<K, V>) {
            for (key, value) in own {
                all.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }

        let mut all = Luggage::default();
        for (_, scope) in self.seen_from(scope) {
            add(&mut all.held, &scope.own.held);
            add(&mut all.tables, &scope.own.tables);
            add(&mut all.marks, &scope.own.marks);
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
        assert_eq!(scopes.pack(inner).held.get(&VARIABLE), Some(&held(3)));
        assert_eq!(scopes.get(outer, VARIABLE), Some(&held(1)));

        assert!(scopes.take(inner, VARIABLE));
        assert_eq!(scopes.get(inner, VARIABLE), Some(&held(1)));
        assert!(scopes.take(inner, VARIABLE));
        assert!(!scopes.take(inner, VARIABLE));
    }
}
