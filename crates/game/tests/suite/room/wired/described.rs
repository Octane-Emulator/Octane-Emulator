//! Working out the variables of a room, all of them or one.

use std::cell::Cell;
use std::collections::BTreeMap;

use polaris_game::furniture::wired::{
    Aim, Calendar, Captions, Described, Echo, Extra, Holder, Ladder, Lasting, Levels, Maker,
    Occasion, Offers, Pointer, Pursuit, Setup, Variable,
};
use polaris_game::{Arrangement, ItemId};

use super::super::stage::at;
use super::piece;

const HOLDERS: [Holder; 4] = [Holder::User, Holder::Furni, Holder::Room, Holder::Context];

/// The first box; the others have the numbers after it.
const FIRST: i32 = 100;

/// Boxes on the squares of a row, and how often somebody has looked at what one is set to.
struct Row {
    arrangement: Arrangement,
    setups: BTreeMap<ItemId, Setup>,
    offers: Offers,
    looks: Cell<usize>,
}

impl Row {
    fn of(stacks: &[Vec<Setup>]) -> Self {
        let mut setups = BTreeMap::new();
        let mut floor = Vec::new();
        let mut ids = FIRST..;
        for (stack, x) in stacks.iter().zip(0..) {
            for (setup, z) in stack.iter().zip(0..) {
                let id = ids.next().unwrap();
                floor.push(piece(id, "default", 1, at(x, 0), f64::from(z)));
                setups.insert(ItemId::new(id), setup.clone());
            }
        }
        Self {
            arrangement: Arrangement::new(floor, [], false),
            setups,
            offers: Offers::default(),
            looks: Cell::new(0),
        }
    }

    fn look(&self, id: ItemId) -> Option<&Setup> {
        self.looks.set(self.looks.get() + 1);
        self.setups.get(&id)
    }

    fn all(&self) -> Vec<Described<'_>> {
        let boxes = self.setups.keys().copied();
        Described::all(boxes, &self.arrangement, &self.offers, |id| self.look(id))
    }

    fn one(&self, id: ItemId, of: Holder) -> Option<Described<'_>> {
        Described::one((id, of), &self.arrangement, &self.offers, |id| {
            self.look(id)
        })
    }

    /// How often anybody has looked since the last time.
    fn looks(&self) -> usize {
        self.looks.take()
    }
}

fn makes(of: Holder, name: &str, has_value: bool) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: name.to_owned(),
        has_value,
        lasts: Lasting::Visit,
    })
}

fn echo(of: Holder, name: &str, variable: Option<Variable>) -> Setup {
    Setup::Echo(Echo::new(of, name.to_owned(), variable))
}

/// An echo of what people have by a number.
fn echoes(id: i32) -> Setup {
    echo(Holder::User, "echo", Some(Variable::Made(ItemId::new(id))))
}

/// What makes many variables out of each that lies with it.
fn trims() -> Vec<Setup> {
    let ladder = Ladder::default();
    vec![
        Setup::Extra(Extra::Calendar(Calendar::new(Occasion::Got, -1, 1))),
        Setup::Extra(Extra::Levels(Levels::new(ladder, u8::MAX))),
        Setup::Extra(Extra::Captions(Captions::new("1=one", 0))),
    ]
}

#[test]
fn one_variable_is_what_it_is_among_all() {
    const LEVEL_OF_FIRST: i32 = 700_000_000 + FIRST * 16 + 1;
    let mut trimmed = vec![
        makes(Holder::User, "points", true),
        makes(Holder::User, "sign", false),
        makes(Holder::Room, "score", true),
        makes(Holder::Context, "row", true),
        makes(Holder::User, "", true),
    ];
    trimmed.extend(trims());
    let built_in = |name: &str| Some(Variable::BuiltIn(name.to_owned()));
    let row = Row::of(&[
        trimmed,
        // 108 to 115: each stands for the one after it, and the last for part of another.
        vec![
            echoes(109),
            echoes(110),
            echoes(LEVEL_OF_FIRST),
            echoes(112),
            echo(Holder::User, "place", built_in("@position_x")),
            echoes(114),
            echoes(100),
            echoes(101),
        ],
        // 116 to 122: round in a circle, on the way into it, and what stands for nothing.
        vec![
            echoes(117),
            echoes(116),
            echoes(116),
            echoes(119),
            echoes(5),
            echoes(120),
            echo(Holder::User, "unset", None),
        ],
        // 123 to 128: for what something else has, nothing by name, and boxes that are not made like the others.
        vec![
            echoes(102),
            echo(Holder::User, "", built_in("@position_x")),
            Setup::Pointer(Pointer::new(Holder::User, "pointer".to_owned(), None)),
            Setup::Pursuit(Pursuit::new(Aim::Quest, "far", "WALK", 0)),
            Setup::Pursuit(Pursuit::new(Aim::Quest, "", "", 4)),
            echoes(125),
        ],
    ]);
    let all = row.all();
    let named = |id| all.iter().filter(move |known| known.id().get() == id);
    for id in 108..=123 {
        assert_eq!(named(id).count(), 1, "{id}");
    }
    assert!(all.len() > 60, "there are many parts: {}", all.len());
    for known in &all {
        let one = row.one(known.id(), known.holder());
        assert_eq!(one.as_ref(), Some(known), "{}", known.name());
    }
    // Nor is there any that is not among them.
    let parts = all.iter().map(|known| known.id().get());
    let near = parts.flat_map(|id| [id - 1, id, id + 1]);
    for id in near.chain(90..140).map(ItemId::new) {
        for of in HOLDERS {
            let is_there = |known: &&Described<'_>| known.id() == id && known.holder() == of;
            let known = all.iter().find(is_there);
            assert_eq!(row.one(id, of).as_ref(), known, "{id:?} {of:?}");
        }
    }
}

#[test]
fn what_boxes_are_set_to_is_not_looked_at_over_and_over() {
    let points = |count| (0..count).map(|_| makes(Holder::User, "points", true));
    let mut stack: Vec<Setup> = points(297).collect();
    stack.extend(trims());
    // Each stands for the next, so that nobody knows the first before the last.
    let mut chain: Vec<Setup> = (1..300).map(|next| echoes(FIRST + next)).collect();
    chain.extend(points(1));
    for boxes in [stack, chain] {
        let row = Row::of(&[boxes]);
        assert!(row.all().len() >= 300);
        assert_eq!(row.looks(), 600, "each by itself and once for its square");
        let last = ItemId::new(FIRST + 299);
        assert!(row.one(last, Holder::Room).is_none());
        assert!(row.looks() < 610, "one takes no more than its square");
    }
}
