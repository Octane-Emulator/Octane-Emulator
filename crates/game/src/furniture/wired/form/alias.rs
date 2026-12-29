//! The forms of boxes that have a variable go by another name.

use serde::Deserialize;

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::variable::{Echo, Holder, Maker, Pointer, Variable};

/// What older clients have typed for an echo.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Described {
    variable_name: Option<String>,
    source_target_type: i32,
    source_variable_token: Option<String>,
    source_variable_item_id: i32,
}

/// What stands before the number of a box where a variable is stored.
const MADE: &str = "custom:";

/// Whether whatever is empty comes first in a text, and then this.
fn starts_with(text: &str, start: &str) -> bool {
    text.trim_matches(|character| character <= ' ')
        .starts_with(start)
}

impl Reading<'_> {
    /// Which variable is to go by one more name, and by which.
    ///
    /// It has to be one that is there by itself, or worked out of another, and what its numbers are called has to lie with
    /// the box.
    pub(super) fn echo(&self, terms: &Terms<'_>) -> Result<Echo, Fault> {
        let (typed, holder, variable) = self.echoed(terms)?;
        let variable = variable.ok_or(Fault::NoVariable)?;
        if let Variable::Made(id) = variable {
            if terms.is_pointer(id) {
                return Err(Fault::NotOutOfStacks);
            }
            if terms.is_echo(id) {
                return Err(Fault::EchoOfEcho);
            }
        }
        let called = terms.called(holder, &variable).ok_or(Fault::Variable)?;
        let can_be = matches!(variable, Variable::BuiltIn(_)) || called.contains('.');
        if !can_be || !terms.has_captions() {
            return Err(Fault::Variable);
        }
        let name = Maker::tidied(&typed);
        let name = if name.is_empty() {
            Echo::name_after(&called)
        } else {
            name
        };
        Maker::typed_name(&name, terms.names()).map_err(Fault::Name)?;
        Ok(Echo {
            name_there: called.into_owned(),
            ..Echo::new(holder, name, Some(variable))
        })
    }

    /// What was typed for the name, what has the variable that was chosen, and which that is.
    fn echoed(&self, terms: &Terms<'_>) -> Result<(String, Holder, Option<Variable>), Fault> {
        let text = &self.form.text;
        if starts_with(text, "{") {
            let typed: Described = serde_json::from_str(text).unwrap_or_default();
            let token = typed.source_variable_token.unwrap_or_default();
            let variable = Echo::stored(&token, typed.source_variable_item_id);
            if variable.is_none() && starts_with(&token, MADE) {
                return Err(Fault::Variable);
            }
            return Ok((
                typed.variable_name.unwrap_or_default(),
                Holder::of(typed.source_target_type),
                variable,
            ));
        }
        let chosen = self.form.variables.first().map_or("", String::as_str);
        let variable = Variable::sent(chosen);
        let holder = Holder::named(chosen).or_else(|| match &variable {
            Some(Variable::Made(id)) => terms.holder_of(*id),
            _ => None,
        });
        Ok((text.clone(), holder.unwrap_or_default(), variable))
    }

    /// What a box is called that stands for whichever variable is called for, and what says which that is.
    pub(super) fn pointer(&self, terms: &Terms<'_>) -> Result<Pointer, Fault> {
        let name = Maker::typed_name(&self.form.text, terms.names()).map_err(Fault::Name)?;
        let chosen = self.form.variables.first().map_or("", String::as_str);
        let chosen = chosen.trim_matches(|character| character <= ' ');
        let chosen = chosen.strip_prefix(MADE).unwrap_or(chosen);
        let by = chosen.parse().ok().filter(|&number: &i32| number > 0);
        let by = ItemId::new(by.ok_or(Fault::NoVariable)?);
        if !terms.makes(Holder::Context, by) {
            return Err(if terms.is_pointer(by) {
                Fault::NotOutOfStacks
            } else {
                Fault::Variable
            });
        }
        let holder = match self.number(0) {
            Some(number @ (1 | -10 | -20)) => Holder::sent(number),
            _ => Holder::Furni,
        };
        Ok(Pointer::new(holder, name, Some(by)))
    }
}
