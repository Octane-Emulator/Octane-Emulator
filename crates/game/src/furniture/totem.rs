//! Totems: a head on legs, with a planet on top. What each is, is in its state.

/// One of the three pieces of a totem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Totem {
    /// The head. It takes the colour of the legs it is on.
    Head,
    /// The legs.
    Legs,
    /// The planet. A whole totem has an effect for its owner, if its pieces go together.
    Planet,
}

/// The kinds of heads and legs there are.
const TROLL: i32 = 1;
const SNAKE: i32 = 2;
const BIRD: i32 = 3;

/// The colours legs come in.
const RED: i32 = 1;
const YELLOW: i32 = 2;
const BLUE: i32 = 3;

/// The planets.
const MOON: i32 = 0;
const SUN: i32 = 1;
const EARTH: i32 = 2;

/// Which effect whole totems have: the planet, the head, the legs and their colour, and the effect.
const EFFECTS: [([i32; 4], i32); 4] = [
    ([SUN, BIRD, BIRD, RED], 25),
    ([EARTH, TROLL, TROLL, YELLOW], 23),
    ([EARTH, SNAKE, BIRD, YELLOW], 26),
    ([MOON, SNAKE, SNAKE, BLUE], 24),
];

/// How many colours legs come in, no colour among them.
const COLOURS: i32 = 4;

fn number(state: &str) -> i32 {
    state.parse().unwrap_or(0)
}

/// A number if it is one of a kind of head or legs, and otherwise zero, which is none.
fn kind(number: i32) -> i32 {
    if (TROLL..=BIRD).contains(&number) {
        number
    } else {
        0
    }
}

/// The number divided by four, rounded up as the emulator does: towards zero below it.
fn quarters(number: i32) -> i32 {
    let whole = number.checked_div(COLOURS).unwrap_or(0);
    whole.saturating_add(i32::from(
        number.checked_rem(COLOURS).is_some_and(|rest| rest > 0),
    ))
}

/// Which head one in this state is.
fn head(state: &str) -> i32 {
    let state = number(state);
    if state < BIRD {
        kind(state.saturating_add(1))
    } else {
        kind(quarters(state.saturating_sub(2)))
    }
}

/// Which legs those in this state are, and their colour.
fn legs(state: &str) -> (i32, i32) {
    let state = number(state);
    let legs = kind(quarters(state.saturating_add(1)));
    let before = legs.saturating_sub(1).saturating_mul(COLOURS);
    (legs, kind(state.saturating_sub(before)))
}

/// The state of a head that is on legs in this state, or on none.
#[must_use]
pub fn set_on(state: &str, on: Option<&str>) -> String {
    let head = head(state);
    let plain = head.saturating_sub(1);
    // Without a colour of its own it is asked again which head it is, which for no head at all is another.
    let Some(on) = on else {
        return plain.to_string();
    };
    let head = self::head(&plain.to_string());
    let (_, colour) = legs(on);
    let state = head.saturating_mul(COLOURS).saturating_add(colour);
    state.saturating_sub(1).to_string()
}

/// The state of the next head after one, before anything is known of what it is on.
#[must_use]
pub fn next_head(state: &str) -> String {
    let next = kind(head(state).saturating_add(1)).max(TROLL);
    next.saturating_sub(1).to_string()
}

/// The effect a whole totem has on its owner, by the states of its planet, head and legs.
#[must_use]
pub fn effect(planet: &str, on: &str, below: &str) -> Option<i32> {
    let planet = Some(number(planet)).filter(|planet| (MOON..=EARTH).contains(planet));
    let (legs, colour) = legs(below);
    let totem = [planet.unwrap_or(MOON), head(on), legs, colour];
    let found = EFFECTS.iter().find(|(pieces, _)| *pieces == totem);
    found.map(|&(_, effect)| effect)
}
