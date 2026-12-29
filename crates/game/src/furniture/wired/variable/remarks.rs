//! What clients of the creator tools are told of the variables of a room beside who has them.
//!
//! It is one text at the end of what they are told, which clients that do not know it leave alone.

use serde::Serialize;

use super::{Described, Holder};
use crate::furniture::wired::table::{Listing, written};

/// What the numbers of a variable are called.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Named<'a> {
    item_id: i32,
    variable_type: i32,
    text_connector: Vec<Name<'a>>,
}

#[derive(Debug, Serialize)]
struct Name<'a> {
    key: i32,
    value: &'a str,
}

/// That a variable stands for others while a stack goes off, and for nothing otherwise.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pointing {
    item_id: i32,
    variable_type: i32,
    requires_execution_context: bool,
}

/// One of them. Clients tell them apart by what is said.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Remark<'a> {
    Named(Named<'a>),
    Listed(Listing),
    Pointing(Pointing),
}

impl<'a> Named<'a> {
    /// What is said of the names of a variable, if there are any.
    fn of(variable: &Described<'a>) -> Option<Self> {
        let names = variable
            .is_named_by_boxes()
            .then(|| variable.naming.names());
        let names = names.filter(|names| !names.is_empty())?;
        Some(Self {
            item_id: variable.id().get(),
            variable_type: variable.holder().number_on_a_table(),
            text_connector: names
                .into_iter()
                .map(|(key, value)| Name { key, value })
                .collect(),
        })
    }
}

/// All there is to say of some variables, which are in the order clients are told of them, or nothing if that is nothing.
pub(crate) fn remarks(variables: &[Described<'_>]) -> Option<String> {
    let named = variables.iter().filter_map(Named::of).map(Remark::Named);
    let made: Vec<Described<'_>> = variables
        .iter()
        .filter(|variable| variable.id().get() > 0)
        .cloned()
        .collect();
    let listed = Listing::all(&made).into_iter().map(Remark::Listed);
    let sorts = [Holder::Furni, Holder::Room, Holder::User, Holder::Context];
    let pointing = sorts.into_iter().flat_map(|holder| {
        let own = variables.iter();
        let own = own.filter(move |own| own.is_pointer() && own.holder() == holder);
        own.map(move |own| {
            Remark::Pointing(Pointing {
                item_id: own.id().get(),
                variable_type: holder.number_on_a_table(),
                requires_execution_context: true,
            })
        })
    });
    let all: Vec<Remark<'_>> = named.chain(listed).chain(pointing).collect();
    (!all.is_empty()).then(|| written(&all))
}
