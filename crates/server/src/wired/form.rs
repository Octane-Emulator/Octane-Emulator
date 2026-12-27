//! The forms people send in to have a box set.

use std::borrow::Cow;

use polaris_game::furniture::wired::{Family, Form};
use polaris_protocol::{PacketReader, ReadError};

/// The most numbers there are on a form.
const NUMBERS: i32 = 100;
/// The most pieces of furniture that can be picked on one, whatever box it is for.
const PICKS: i32 = 100;
/// The most sources there are on one.
const SOURCES: i32 = 12;
/// The most variables there are on one.
const VARIABLES: i32 = 20;
/// How long what is typed may be, in the client's units. Of most boxes the room takes less.
const TEXT_LENGTH: usize = 32_768;

/// Reads the rest of a form for a box of some family. It is nothing if there is less of it than there
/// should be, or more of anything on it than any form of the client's has.
#[must_use]
pub fn read(body: &mut PacketReader<'_>, family: Family) -> Option<Form> {
    read_all(body, family).ok().flatten()
}

fn read_all(body: &mut PacketReader<'_>, family: Family) -> Result<Option<Form>, ReadError> {
    let Some(chosen) = numbers(body, NUMBERS)? else {
        return Ok(None);
    };
    let text = body.read_string()?.into_owned();
    if text.encode_utf16().count() > TEXT_LENGTH {
        return Ok(None);
    }
    let Some(picks) = numbers(body, PICKS)? else {
        return Ok(None);
    };
    let (mut delay, mut quantifier) = (0, 0);
    let (mut narrows, mut inverts) = (false, false);
    match family {
        Family::Effect => delay = body.read_i32()?,
        Family::Condition => quantifier = body.read_i32()?,
        Family::Selector => (narrows, inverts) = (body.read_bool()?, body.read_bool()?),
        Family::Trigger | Family::Extra | Family::Maker => {}
    }
    let Some(furni_sources) = numbers(body, SOURCES)? else {
        return Ok(None);
    };
    let Some(user_sources) = numbers(body, SOURCES)? else {
        return Ok(None);
    };
    let count = body.read_i32()?;
    if !(0..=VARIABLES).contains(&count) {
        return Ok(None);
    }
    let variables = (0..count).map(|_| body.read_string().map(Cow::into_owned));
    let variables = variables.collect::<Result<_, _>>()?;
    let Some(second_picks) = numbers(body, PICKS)? else {
        return Ok(None);
    };
    let real = |ids: Vec<i32>| {
        let ids = ids.into_iter();
        ids.filter(|&id| id != 0 && id != i32::MIN).collect()
    };
    Ok(Some(Form {
        numbers: chosen,
        text,
        picks: real(picks),
        second_picks: real(second_picks),
        furni_sources,
        user_sources,
        variables,
        delay,
        quantifier,
        narrows,
        inverts,
        ..Form::default()
    }))
}

/// A list of numbers, or nothing if there are more of them than there may be.
fn numbers(body: &mut PacketReader<'_>, most: i32) -> Result<Option<Vec<i32>>, ReadError> {
    let count = body.read_i32()?;
    if !(0..=most).contains(&count) {
        return Ok(None);
    }
    let numbers = (0..count).map(|_| body.read_i32());
    numbers.collect::<Result<_, _>>().map(Some)
}
