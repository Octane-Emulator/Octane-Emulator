//! The forms of boxes about bots and pets.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::bot::{Act, ActKind, Cast, CastSource, Cue, CueFault, Speech, called};
use crate::furniture::wired::letters::length;
use crate::furniture::wired::setup::Message;
use crate::furniture::wired::source::{Picks, UserSource};

impl Reading<'_> {
    /// The bots a trigger waits for.
    pub(super) fn awaited_bots(&self) -> Cast {
        let source = self.form.user_sources.first();
        Cast {
            source: source.map_or(CastSource::Named, |&source| CastSource::of_awaited(source)),
            name: self.form.text.clone(),
        }
    }

    /// The bots by the name on the form, or from where it says.
    fn bots(&self, name: &str, terms: &Terms<'_>) -> Cast {
        let source = self.form.user_sources.first();
        Cast {
            source: source.map_or(CastSource::Named, |&source| CastSource::of_bots(source)),
            name: called(name, terms.limits.names),
        }
    }

    /// The people bots do something for, which are the second lot on their forms.
    fn guests(&self) -> UserSource {
        let source = self.form.user_sources.get(1).copied();
        source.and_then(UserSource::of).unwrap_or_default()
    }

    /// Whether something is to be done the second of two ways.
    fn is_other_way(&self, unsaid: CueFault) -> Result<bool, Fault> {
        match self.number(0) {
            None => Err(Fault::Cue(unsaid)),
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            Some(_) => Err(Fault::Cue(CueFault::Mode)),
        }
    }

    fn speech(&self, unsaid: CueFault) -> Result<Speech, Fault> {
        Ok(Speech {
            text: self.form.line.clone(),
            is_other_way: self.is_other_way(unsaid)?,
            width: self.number(1).and_then(Message::width_of),
            is_anonymous: self.is_ticked(2),
        })
    }

    /// The pets by the name on the form, or from where it says.
    fn pets(&self) -> Result<Cast, Fault> {
        if self.form.delay < 0 {
            return Err(Fault::Cue(CueFault::Delay));
        }
        let name = self.form.text.trim();
        if length(name) > Cast::LONGEST_PET_NAME {
            return Err(Fault::Cue(CueFault::PetName));
        }
        let source = self.form.user_sources.first();
        Ok(Cast {
            source: source.map_or(CastSource::Named, |&source| CastSource::of_pets(source)),
            name: name.to_owned(),
        })
    }

    /// What bots are called and what they are to wear, with a tab between the two.
    fn outfit(&self) -> Result<(&str, &str), Fault> {
        let typed = self.form.text.split_once('\t');
        let (name, figure) = typed.ok_or(Fault::Cue(CueFault::NoFigure))?;
        if figure.contains('\t') {
            return Err(Fault::Cue(CueFault::ManyFigures));
        }
        if !figure.is_empty() && !Act::is_figure(figure) {
            return Err(Fault::Cue(CueFault::Figure));
        }
        Ok((name, figure))
    }

    /// What bots are to do, or pets.
    pub(super) fn cue(&self, kind: ActKind, terms: &Terms<'_>) -> Result<Cue, Fault> {
        let typed = &self.form.text;
        let without_tabs = typed.replace('\t', "");
        let (name, act) = match kind {
            ActKind::Teleport => (typed.as_str(), Act::Teleport(self.furni_present()?)),
            ActKind::Walk => (typed.as_str(), Act::Walk(self.furni_present()?)),
            ActKind::Speak => {
                let speech = self.speech(CueFault::Mode)?;
                (Speech::on_form(typed).0, Act::Speak(speech))
            }
            ActKind::Address => {
                let speech = self.speech(CueFault::NoMode)?;
                let act = Act::Address(speech, self.guests());
                (Speech::on_form(typed).0, act)
            }
            ActKind::Bring => {
                let item = self.number(0).ok_or(Fault::Cue(CueFault::NoItem))?;
                let act = Act::Bring {
                    item: item.max(0),
                    users: self.guests(),
                };
                (typed.as_str(), act)
            }
            ActKind::Follow => {
                let act = Act::Follow {
                    users: self.guests(),
                    is_on: self.is_other_way(CueFault::Mode)?,
                };
                (without_tabs.as_str(), act)
            }
            ActKind::Dress => {
                let (name, figure) = self.outfit()?;
                (name, Act::Dress(figure.to_owned()))
            }
            ActKind::Dance => {
                let dance = Act::dance(self.number(0).unwrap_or_default());
                // Its form does not say where they come from.
                let cast = Cast {
                    source: CastSource::Named,
                    ..self.bots(&without_tabs, terms)
                };
                let act = Act::Dance(dance);
                return Ok(Cue { cast, act });
            }
            ActKind::Roam => {
                return Ok(Cue {
                    cast: self.pets()?,
                    act: Act::Roam(Picks {
                        source: self.furni_source(0),
                        items: self.present(&self.picks),
                    }),
                });
            }
        };
        Ok(Cue {
            cast: self.bots(name, terms),
            act,
        })
    }
}
