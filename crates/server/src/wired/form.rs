//! The forms people send in to have a box set.

use std::borrow::Cow;

use polaris_game::furniture::wired::{Family, Form};
use polaris_protocol::{PacketReader, ReadError};

/// The most numbers there are on a form.
pub(super) const NUMBERS: i32 = 100;
/// The most pieces of furniture that can be picked on one, whatever box it is for.
pub(super) const PICKS: i32 = 100;
/// The most sources of furniture there are on one. The room takes less for most boxes.
pub(super) const FURNI_SOURCES: i32 = 13;
/// The most sources of people.
pub(super) const USER_SOURCES: i32 = 12;
/// The most variables there are on one.
pub(super) const VARIABLES: i32 = 20;
/// How long the name of one may be, in the client's units.
pub(super) const NAME_LENGTH: usize = 100;
/// How long what is typed may be, in the client's units. Of most boxes the room takes less.
pub(super) const TEXT_LENGTH: usize = 32_768;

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
    let Some(furni_sources) = numbers(body, FURNI_SOURCES)? else {
        return Ok(None);
    };
    let Some(user_sources) = numbers(body, USER_SOURCES)? else {
        return Ok(None);
    };
    let count = body.read_i32()?;
    if !(0..=VARIABLES).contains(&count) {
        return Ok(None);
    }
    let variables = (0..count).map(|_| body.read_string().map(Cow::into_owned));
    let variables = variables.collect::<Result<Vec<String>, _>>()?;
    let is_long = |name: &String| name.encode_utf16().count() > NAME_LENGTH;
    if variables.iter().any(is_long) {
        return Ok(None);
    }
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

#[cfg(test)]
mod tests {
    use polaris_game::furniture::wired::Family;
    use polaris_protocol::{Header, PacketReader, PacketWriter, WriteError};

    use super::read;

    /// Whether a form is read that has so many sources of furniture and of people, and a variable of this name.
    fn is_read(furni: i32, people: i32, name: &str) -> Result<bool, WriteError> {
        let mut form = PacketWriter::new(Header::new(1));
        form.write_i32(0);
        form.write_string("")?;
        form.write_i32(0);
        for count in [furni, people] {
            form.write_i32(count);
            (0..count).for_each(|_| form.write_i32(0));
        }
        form.write_i32(1);
        form.write_string(name)?;
        form.write_i32(0);
        let packet = form.finish()?;
        // The length and the header come before it.
        let body = packet.get(6..).unwrap_or_default();
        Ok(read(&mut PacketReader::new(body), Family::Extra).is_some())
    }

    #[test]
    fn there_is_only_so_much_on_a_form() {
        assert_eq!(is_read(13, 12, &"n".repeat(100)), Ok(true));
        assert_eq!(is_read(14, 12, ""), Ok(false));
        assert_eq!(is_read(13, 13, ""), Ok(false));
        assert_eq!(is_read(13, 12, &"n".repeat(101)), Ok(false));
    }
}
