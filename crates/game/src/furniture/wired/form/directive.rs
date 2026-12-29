//! The forms of effects that tell people something, or have them say or do it.

use super::{Fault, Reading};
use crate::furniture::wired::directive::{
    Clicks, Dictation, Directive, DirectiveKind, Hearers, Mute,
};
use crate::furniture::wired::kind::EffectKind;
use crate::furniture::wired::setup::Message;

impl Reading<'_> {
    pub(super) fn directive(&self, kind: DirectiveKind) -> Result<Directive, Fault> {
        let users = self.users();
        let effect = EffectKind::Direct(kind);
        Ok(match kind {
            DirectiveKind::Alert => Directive::Alert(self.message()),
            DirectiveKind::Utter => Directive::Utter(Message {
                bubble: self.form.own_bubble,
                ..self.message()
            }),
            DirectiveKind::Command => {
                let line = self.form.text.trim_matches(|c| c <= ' ');
                let author = self.form.commander.filter(|_| !line.is_empty());
                Directive::Command(Dictation {
                    line: line.to_owned(),
                    users,
                    author: author.ok_or_else(|| self.incomplete())?,
                })
            }
            DirectiveKind::Mute => Directive::Mute(Mute {
                minutes: Mute::chosen(self.number(0).ok_or(Fault::TooFewNumbers(effect))?),
                message: self.form.hush.clone(),
                users,
            }),
            DirectiveKind::Audience => {
                let colour = self.number(0).unwrap_or_default();
                if !Hearers::is_colour(colour) {
                    return Err(Fault::Colour);
                }
                Directive::Audience(Hearers { users, colour })
            }
            DirectiveKind::Clicks => {
                let [on_people, on_furniture] = self.demand_numbers(effect, 2)?;
                Directive::Clicks(Clicks::of(on_people, on_furniture, users))
            }
        })
    }
}
