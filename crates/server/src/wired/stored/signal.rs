//! What boxes are written down as that send signals and receive them.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{FurniSource, Listening, Picks, Signal, UserSource};

use super::{Source, Text, numbers};

/// What stands for the antenna that set the trigger off, where there is the number of one otherwise.
const TRIGGERING: i32 = 1;

impl Source<'_> {
    /// Where there are no antennas but the number of one, that is the one.
    pub(super) fn signal(&self) -> Signal {
        let ids = |ids: Option<Vec<i32>>| self.present(ids.unwrap_or_default());
        let antenna = self.field(|text| &text.antenna_source).unwrap_or_default();
        let mut antennas = ids(self.field(|text| &text.item_ids));
        if antennas.is_empty() && antenna > TRIGGERING {
            antennas = self.present([antenna]);
        }
        Signal {
            antennas: Picks {
                source: if antenna == TRIGGERING {
                    FurniSource::Trigger
                } else {
                    FurniSource::Picked
                },
                items: antennas,
            },
            furni: Picks {
                source: self
                    .field(|text| &text.furni_forward)
                    .and_then(FurniSource::of)
                    .filter(|&source| source != FurniSource::SecondPicks)
                    .unwrap_or_default(),
                items: ids(self.field(|text| &text.forward_item_ids)),
            },
            users: self
                .field(|text| &text.user_forward)
                .and_then(UserSource::of)
                .unwrap_or_default(),
            for_each_piece: self.is_ticked(|text| &text.signal_per_furni),
            for_each_person: self.is_ticked(|text| &text.signal_per_user),
            channel: self.field(|text| &text.channel).unwrap_or_default(),
        }
    }

    pub(super) fn listening(&self) -> Listening {
        let source = match self.furni_source() {
            FurniSource::Selector => FurniSource::Selector,
            _ => FurniSource::Picked,
        };
        let items = self.present(self.field(|text| &text.item_ids).unwrap_or_default());
        let channel = self.field(|text| &text.channel).unwrap_or_default();
        Listening {
            channel: match items.first() {
                Some(first) if channel <= 0 && source == FurniSource::Picked => first.get(),
                _ => channel,
            },
            antennas: Picks { source, items },
        }
    }
}

impl Text {
    pub(super) fn of_signal(signal: &Signal) -> Self {
        let first = signal.antennas.items.first().copied().map(ItemId::get);
        Self {
            item_ids: Some(numbers(&signal.antennas.items)),
            forward_item_ids: Some(numbers(&signal.furni.items)),
            antenna_source: Some(if signal.antennas.source == FurniSource::Trigger {
                TRIGGERING
            } else {
                first.unwrap_or_default()
            }),
            furni_forward: Some(signal.furni.source.number()),
            user_forward: Some(signal.users.number()),
            signal_per_furni: Some(signal.for_each_piece),
            signal_per_user: Some(signal.for_each_person),
            channel: Some(signal.channel),
            ..Self::default()
        }
    }

    pub(super) fn of_listening(listening: &Listening) -> Self {
        Self {
            channel: Some(listening.channel),
            ..Self::with(&listening.antennas)
        }
    }
}
