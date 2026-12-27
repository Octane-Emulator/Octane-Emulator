//! What variables are called.
//!
//! In `tests/golden/wired_variables.txt` a `?` is followed by a name somebody asks for, by what it is stored
//! as when a client has sent it, and by what it is when it is read from the database. A `=` is followed by
//! what one is stored as and by what the client calls it where people have it, furniture, whatever goes on,
//! and the room. `-` is nothing at all, and `\s` a space.

use polaris_game::furniture::wired::{Holder, Variable};

const GOLDEN: &str = include_str!("../golden/wired_variables.txt");

fn unescaped(text: &str) -> String {
    let text = if text == "-" { "" } else { text };
    text.replace("\\s", " ").replace("\\t", "\t")
}

fn stored(variable: Option<Variable>) -> String {
    variable.map_or_else(String::new, |variable| variable.to_string())
}

/// The lines that begin with a word, in their parts.
fn lines(word: &str) -> impl Iterator<Item = Vec<String>> {
    GOLDEN.lines().filter_map(move |line| {
        let (first, rest) = line.split_once(' ')?;
        (first == word).then(|| rest.split(' ').map(unescaped).collect())
    })
}

#[test]
fn a_name_means_the_same_variable() {
    let mut compared = 0;
    for line in lines("?") {
        let [asked, sent, read] = line.as_slice() else {
            panic!("what is this: {line:?}");
        };
        assert_eq!(stored(Variable::sent(asked)), *sent, "sent {asked:?}");
        assert_eq!(stored(Variable::stored(asked)), *read, "stored {asked:?}");
        compared += 1;
    }
    assert!(compared > 700, "{compared}");
}

#[test]
fn a_variable_is_called_the_same() {
    let mut compared = 0;
    for line in lines("=") {
        let (name, called) = line.split_first().unwrap();
        // The emulator stores nothing it cannot read, but for a few names it has always had.
        let Some(variable) = Variable::stored(name) else {
            panic!("no variable is stored as {name:?}");
        };
        for (number, called) in (0..).zip(called) {
            let holder = Holder::of(number);
            assert_eq!(variable.on_the_wire(holder), *called, "{name} {holder:?}");
        }
        compared += 1;
    }
    assert!(compared > 100, "{compared}");
}
