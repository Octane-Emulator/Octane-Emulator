//! The forms of effects about how furniture and people look, and of those that adjust something about the room.

use super::{Fault, Reading};
use crate::furniture::wired::look::{Appearance, Audience, Glow, Look, LookFault, LookKind, Veil};
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::tuning::{Tuning, TuningKind};

impl Reading<'_> {
    pub(super) fn look(&self, kind: LookKind) -> Result<Look, Fault> {
        let few = || Fault::Look(LookFault::Numbers(kind));
        // Who sees it comes first on either form.
        let (becomes, is_of_people) = match (kind, self.form.numbers.as_slice()) {
            (LookKind::Veil, &[_, transparency, _, easing, ..]) => {
                let veil = Veil::new(transparency, self.is_ticked(2), easing);
                let seconds = Appearance::seconds(self.number(5).unwrap_or_default());
                (Appearance::Veiled { veil, seconds }, self.is_ticked(4))
            }
            (LookKind::Glow, &[_, style, strength, colour, pulse, easing, ..]) => {
                let glow = Glow::new([style, strength, colour, pulse, easing]);
                (Appearance::Glows(glow), self.is_ticked(6))
            }
            _ => return Err(few()),
        };
        if self.picks.iter().any(|&id| self.item(id).is_none()) {
            return Err(Fault::Look(LookFault::Missing));
        }
        let mut furni = self.furni_remembered();
        if furni.source == FurniSource::Trigger && !furni.items.is_empty() {
            furni.source = FurniSource::Picked;
        }
        Ok(Look {
            becomes,
            furni,
            seen_by: Audience {
                is_everybody: self.is_ticked(0),
                users: self.users_of(0),
            },
            is_of_people,
            people: self.users_of(1),
        })
    }

    pub(super) fn tuning(&self, kind: TuningKind) -> Tuning {
        match kind {
            TuningKind::Height => Tuning::Height {
                picks: self.furni(),
                thousandths: Tuning::thousandths(self.number(0).unwrap_or_default()),
                is_back: self.is_ticked(1),
            },
            TuningKind::Rollers => Tuning::pace(self.number(0).unwrap_or(Tuning::USUAL_PACE)),
            TuningKind::Dice => Tuning::Dice(self.dice()),
            TuningKind::Music => Tuning::music(
                self.number(0).unwrap_or(1),
                self.number(1).unwrap_or_default(),
            ),
        }
    }

    /// The dice that are rolled. What was picked is remembered whatever dice those are. Clients fill in the form of
    /// what toggles furniture for that, which says where furniture comes from as other forms do, and has a choice
    /// between the next state and the last as its number. Some have been set by that number.
    fn dice(&self) -> Picks {
        let source = if self.furni_sources.is_empty() {
            let number = self.number(0).and_then(FurniSource::of);
            number
                .filter(|&source| source != FurniSource::SecondPicks)
                .unwrap_or(FurniSource::Picked)
        } else {
            self.only_source()
        };
        let items = self.present(&self.picks);
        Picks {
            source: match source {
                FurniSource::Trigger if !items.is_empty() => FurniSource::Picked,
                source => source,
            },
            items,
        }
    }
}
