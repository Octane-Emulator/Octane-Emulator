//! What the effects of a stack do to the same number, put together.
//!
//! Effects that go off at once do not change a number one after the other: what each wants done with it is
//! gathered, and done when all have had their turn, in an order that does not depend on how they lie. A
//! number is set first, then raised to a power, then multiplied and so on. Those that lie the same distance
//! along keep the order they lie in.

use super::Place;
use crate::furniture::wired::Operation;

/// What is to be done with a number, and the number it is done with.
type Step = (Operation, i32);

/// All that is gathered so far, by what it is done to, in the order in which each was first.
#[derive(Debug, Default)]
pub(in crate::room::wired) struct Fold(Vec<(Place, Vec<Step>)>);

impl Fold {
    /// Something is to be done with what a variable is for something.
    pub(super) fn add(&mut self, place: Place, step: Step) {
        match self.0.iter_mut().find(|(other, _)| *other == place) {
            Some((_, steps)) => steps.push(step),
            None => self.0.push((place, vec![step])),
        }
    }

    /// Everything that is to be done, in order.
    pub(super) fn sorted(self) -> impl Iterator<Item = (Place, Vec<Step>)> {
        self.0.into_iter().map(|(place, mut steps)| {
            steps.sort_by_key(|&(operation, _)| turn(operation));
            (place, steps)
        })
    }
}

/// When it is an operation's turn.
const fn turn(operation: Operation) -> u8 {
    match operation {
        Operation::Set => 0,
        Operation::Power => 1,
        Operation::Multiply => 2,
        Operation::Divide => 3,
        Operation::Remainder => 4,
        Operation::Add => 5,
        Operation::Subtract => 6,
        _ => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::{Fold, Operation};
    use crate::furniture::ItemId;
    use crate::room::wired::variables::Keeper;

    #[test]
    fn a_number_is_set_before_anything_is_done_with_it() {
        let place = |keeper| (keeper, ItemId::new(1));
        let mut fold = Fold::default();
        fold.add(place(Keeper::Room), (Operation::Add, 1));
        fold.add(place(Keeper::Somebody(1)), (Operation::Add, 1));
        fold.add(place(Keeper::Room), (Operation::AtMost, 9));
        fold.add(place(Keeper::Room), (Operation::Add, 2));
        fold.add(place(Keeper::Room), (Operation::Set, 5));
        let sorted: Vec<_> = fold.sorted().collect();
        let steps = vec![
            (Operation::Set, 5),
            (Operation::Add, 1),
            (Operation::Add, 2),
            (Operation::AtMost, 9),
        ];
        let other = vec![(Operation::Add, 1)];
        let expected = [
            (place(Keeper::Room), steps),
            (place(Keeper::Somebody(1)), other),
        ];
        assert_eq!(sorted, expected);
    }
}
