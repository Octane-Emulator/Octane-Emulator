//! What the others see somebody do besides standing and walking: dancing, wearing an effect, holding
//! something.

use polaris_protocol::{Packet, WriteError};

use super::packet;

/// What somebody dances, wears and holds, each by the client's number for it. Zero is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Bearing {
    dance: i32,
    effect: i32,
    item: i32,
    /// For how many cycles they have held it.
    held_for: u32,
    /// The effect a box has last had them wear, and how much it matters. It says nothing once they wear another.
    by_box: Option<(i32, u8)>,
    /// For how many more cycles they wear the effect, or `None` for as long as they get no other.
    worn_for: Option<u32>,
    /// What they wore when their line dropped.
    before: Option<Before>,
    /// What they wore when they began to sing.
    sang_in: i32,
    /// The habbicon they hold up, and the pulse of wired from which it is gone again.
    habbicon: Option<(i32, u64)>,
}

/// What somebody wore before the effect of those whose line has dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Before {
    effect: i32,
    /// For how many more cycles.
    lasts: Option<u32>,
    /// How many have gone by since.
    since: u32,
}

/// The effect of a pirate.
const PIRATE: i32 = 161;
/// The effects of somebody swimming: the two ways to swim, and the ring.
const SWIMMING: [i32; 3] = [29, 30, 185];

impl Bearing {
    /// Somebody who comes in wearing an effect, for some cycles or until there is another.
    pub(super) fn wearing(effect: i32, lasts: Option<u32>) -> Self {
        Self {
            effect,
            worn_for: lasts,
            ..Self::default()
        }
    }

    pub(super) const fn is_dancing(self) -> bool {
        self.dance != 0
    }

    /// What they dance. Zero is nothing.
    pub(super) const fn dancing(self) -> i32 {
        self.dance
    }

    /// Has them dance from the start, which is no news to anybody.
    pub(super) const fn set_dance(&mut self, dance: i32) {
        self.dance = dance;
    }

    /// What they hold. Zero is nothing.
    pub(super) const fn holding(self) -> i32 {
        self.item
    }

    pub(super) const fn is_holding(self) -> bool {
        self.item != 0
    }

    /// The habbicon they hold up at this pulse of wired. Zero is none.
    pub(super) fn habbicon(self, now: u64) -> i32 {
        self.habbicon
            .filter(|&(_, until)| now < until)
            .map_or(0, |(icon, _)| icon)
    }

    /// Has them hold one up until then, or none if it is zero, and gives back what the room is told.
    pub(super) fn show_habbicon(
        &mut self,
        unit: i32,
        icon: i32,
        until: u64,
    ) -> Result<Packet, WriteError> {
        self.habbicon = (icon > 0).then_some((icon, until));
        packet::habbicon(unit, icon)
    }

    pub(super) fn is_swimming(self) -> bool {
        SWIMMING.contains(&self.effect)
    }

    pub(super) const fn effect(self) -> i32 {
        self.effect
    }

    /// How much the effect matters that they wear, if a box has them do so.
    pub(super) fn priority(self) -> Option<u8> {
        let (effect, priority) = self.by_box?;
        (effect != 0 && effect == self.effect).then_some(priority)
    }

    /// The effect a box has them wear. Zero is none, whatever else they wear.
    pub(super) fn worn_by_box(self) -> i32 {
        self.priority().map_or(0, |_| self.effect)
    }

    /// It is a box that has them wear what they do, and it matters so much.
    pub(super) const fn mark(&mut self, priority: u8) {
        self.by_box = Some((self.effect, priority));
    }

    /// It is no box any more that has them wear what they do.
    pub(super) const fn unmark(&mut self) {
        self.by_box = None;
    }

    /// Has them wear an effect the room is told of some other time.
    pub(super) const fn set_effect(&mut self, effect: i32) {
        self.effect = effect;
    }

    /// Has them dance, and gives back what the room is told.
    pub(super) fn dance(&mut self, unit: i32, dance: i32) -> Result<Packet, WriteError> {
        self.dance = dance;
        packet::dance(unit, dance)
    }

    /// Has them stop dancing. There is nothing to tell if they were not.
    pub(super) fn stop_dancing(&mut self, unit: i32) -> Option<Result<Packet, WriteError>> {
        self.is_dancing().then(|| self.dance(unit, 0))
    }

    /// Has them wear an effect.
    pub(super) fn wear(&mut self, unit: i32, effect: i32) -> Result<Packet, WriteError> {
        self.wear_for(unit, effect, None)
    }

    /// Puts on an effect for some cycles, or until there is another.
    pub(super) fn wear_for(
        &mut self,
        unit: i32,
        effect: i32,
        lasts: Option<u32>,
    ) -> Result<Packet, WriteError> {
        self.effect = effect;
        self.worn_for = lasts;
        packet::effect(unit, effect)
    }

    /// Puts on the effect of somebody whose line has dropped, and remembers what they had on.
    pub(super) fn lose_line(
        &mut self,
        unit: i32,
        effect: i32,
        lasts: Option<u32>,
    ) -> Result<Packet, WriteError> {
        self.before = Some(Before {
            effect: self.effect,
            lasts: self.worn_for,
            since: 0,
        });
        self.wear_for(unit, effect, lasts)
    }

    /// Puts on again what they had on before that, if they still wear this.
    pub(super) fn find_line(
        &mut self,
        unit: i32,
        effect: i32,
    ) -> Option<Result<Packet, WriteError>> {
        let before = self.before.take()?;
        let lasts = before.lasts.map(|lasts| lasts.saturating_sub(before.since));
        (self.effect == effect).then(|| self.wear_for(unit, before.effect, lasts))
    }

    /// Puts on what pirates wear, and remembers what they had on.
    pub(super) fn begin_to_sing(&mut self, unit: i32) -> Result<Packet, WriteError> {
        self.sang_in = self.effect;
        self.wear(unit, PIRATE)
    }

    /// Puts on again what they had on before they sang, whatever they have come to wear since.
    pub(super) fn stop_singing(&mut self, unit: i32) -> Result<Packet, WriteError> {
        self.wear(unit, self.sang_in)
    }

    /// Lets some cycles go by. An effect that is to be over is.
    pub(super) fn pass_effect(
        &mut self,
        unit: i32,
        cycles: u32,
    ) -> Option<Result<Packet, WriteError>> {
        if let Some(before) = &mut self.before {
            before.since = before.since.saturating_add(cycles);
        }
        let left = self.worn_for?.saturating_sub(cycles);
        self.worn_for = Some(left);
        (left == 0).then(|| self.wear(unit, 0))
    }

    /// Puts something in their hand.
    pub(super) fn hold(&mut self, unit: i32, item: i32) -> Result<Packet, WriteError> {
        self.item = item;
        self.held_for = 0;
        packet::hand_item(unit, item)
    }

    /// Empties their hand, which the room is told of some other time.
    pub(super) const fn put_away(&mut self) {
        self.item = 0;
        self.held_for = 0;
    }

    /// Lets some cycles go by. What they hold is gone once they have held it for longer than people
    /// do in this hotel, if there is an end to it.
    pub(super) fn pass(
        &mut self,
        unit: i32,
        cycles: u32,
        hold_for: Option<u32>,
    ) -> Option<Result<Packet, WriteError>> {
        if self.item <= 0 {
            return None;
        }
        self.held_for = self.held_for.saturating_add(cycles);
        (self.held_for > hold_for?).then(|| self.hold(unit, 0))
    }

    /// How it dances, if it does.
    pub(super) fn dances(self, unit: i32) -> Option<Result<Packet, WriteError>> {
        (self.dance > 0).then(|| packet::dance(unit, self.dance))
    }

    /// What somebody who comes in later has to be told.
    pub(super) fn describe(self, unit: i32) -> impl Iterator<Item = Result<Packet, WriteError>> {
        let told = |number: i32, tell: fn(i32, i32) -> Result<Packet, WriteError>| {
            (number > 0).then(|| tell(unit, number))
        };
        [
            told(self.dance, packet::dance),
            told(self.item, packet::hand_item),
            told(self.effect, packet::effect),
        ]
        .into_iter()
        .flatten()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::Bearing;

    #[test]
    fn what_is_held_is_held_for_a_while() {
        let mut bearing = Bearing::default();
        assert!(bearing.pass(1, 100, Some(4)).is_none(), "nothing to lose");

        bearing.hold(1, 5).unwrap();
        assert!(bearing.pass(1, 4, Some(4)).is_none());
        assert!(bearing.pass(1, 1, Some(4)).is_some());
        assert!(bearing.pass(1, 100, Some(4)).is_none(), "it is gone once");

        bearing.hold(1, 5).unwrap();
        assert!(bearing.pass(1, u32::MAX, None).is_none(), "or for good");
    }

    #[test]
    fn a_habbicon_is_over_a_head_until_its_time_is_up() {
        let mut bearing = Bearing::default();
        assert_eq!(bearing.habbicon(0), 0);
        bearing.show_habbicon(1, 61, 129).unwrap();
        assert_eq!([9, 128, 129].map(|now| bearing.habbicon(now)), [61, 61, 0]);

        bearing.show_habbicon(1, 62, 240).unwrap();
        assert_eq!(bearing.habbicon(239), 62, "the next begins anew");
        bearing.show_habbicon(1, 0, 359).unwrap();
        assert_eq!(bearing.habbicon(239), 0);
    }

    #[test]
    fn taking_something_else_starts_the_time_again() {
        let mut bearing = Bearing::default();
        bearing.hold(1, 5).unwrap();
        bearing.pass(1, 4, Some(4));
        bearing.hold(1, 6).unwrap();
        assert!(bearing.pass(1, 4, Some(4)).is_none());
    }
}
