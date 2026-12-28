//! The forms of boxes about games: teams, points and clocks.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::game::{
    Choice, ClockCheck, ClockOrder, ClockShift, Contest, Enlisting, GameCheck, GameCheckKind,
    GameFault, HighScoreCheck, Play, PlayKind, Reading as ClockReading, Reward, Side, Sport,
    Standing,
};
use crate::furniture::wired::gift::Wealth;
use crate::furniture::wired::kind::EffectKind;
use crate::furniture::wired::selector::Comparison;
use crate::furniture::wired::setup::Trigger;
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::{Clock, ItemId, Nature};

impl Reading<'_> {
    /// Which clock something is, if it is one that is there.
    fn clock_of(&self, id: ItemId) -> Option<Clock> {
        match self.item(id)?.definition.kind.nature {
            Nature::Clock(clock) => Some(clock),
            _ => None,
        }
    }

    fn are_counters(&self) -> bool {
        let mut picks = self.picks.iter();
        picks.all(|&id| self.clock_of(id) == Some(Clock::Up))
    }

    pub(super) fn scored(&self) -> Result<Trigger, Fault> {
        let score = self.number(0).ok_or_else(|| self.incomplete())?;
        let side = self.number(1).and_then(Side::played);
        Ok(Trigger::Scored {
            score: score.clamp(0, Contest::MOST),
            side: side.unwrap_or(Side::NONE),
        })
    }

    /// The clocks that were picked are only looked at if it goes by them.
    pub(super) fn ticked(&self) -> Result<Trigger, Fault> {
        let number = |index: usize| self.number(index).unwrap_or_default();
        let mut picks = Picks {
            source: self.trigger_source(),
            items: Vec::new(),
        };
        if picks.source == FurniSource::Trigger && !self.picks.is_empty() {
            picks.source = FurniSource::Picked;
        }
        if picks.source == FurniSource::Picked {
            if !self.are_counters() {
                return Err(Fault::Game(GameFault::Clock));
            }
            picks.items.clone_from(&self.picks);
        }
        Ok(Trigger::Ticked {
            picks,
            time: ClockReading::sent(number(0), number(1), number(2)),
        })
    }

    fn too_few(kind: PlayKind) -> Fault {
        Fault::TooFewNumbers(EffectKind::Play(kind))
    }

    pub(super) fn play(&self, kind: PlayKind, terms: &Terms<'_>) -> Result<Play, Fault> {
        match kind {
            PlayKind::Enlist => self.enlisting().map(Play::Enlist),
            PlayKind::Discharge { is_for_all } => Ok(Play::Discharge {
                users: self.users(),
                is_for_all,
            }),
            PlayKind::Reward { .. } | PlayKind::RewardTeam => self.reward(kind),
            PlayKind::OrderClock | PlayKind::ShiftClock => self.play_with_clocks(kind),
            PlayKind::RaiseHighScores => {
                let points = self.typed_amount().ok_or_else(|| self.incomplete())?;
                Ok(Play::RaiseHighScores {
                    points: points.min(terms.limits.gifts.amount),
                    users: self.users(),
                })
            }
            PlayKind::WipeHighScores => Ok(Play::WipeHighScores),
        }
    }

    pub(super) fn game_check(&self, kind: GameCheckKind) -> Result<GameCheck, Fault> {
        Ok(match kind {
            GameCheckKind::Plays { says_who } => self.plays(says_who)?,
            GameCheckKind::Score => GameCheck::Contest(self.score()),
            GameCheckKind::Place => GameCheck::Contest(self.place()),
            GameCheckKind::BanzaiRuns => GameCheck::BanzaiRuns,
            GameCheckKind::Clocks => GameCheck::Clocks(self.clocks()?),
            GameCheckKind::HighScore => GameCheck::HighScore(HighScoreCheck {
                boards: self.picks.clone(),
                order: Wealth::order(self.number(1).unwrap_or(5)),
                points: self.number(0).unwrap_or_default().max(0),
                users: self.users(),
                quantifier: self.quantifier(),
            }),
        })
    }

    fn enlisting(&self) -> Result<Enlisting, Fault> {
        let side = self.number(0).ok_or(Self::too_few(PlayKind::Enlist))?;
        Ok(Enlisting {
            side: Side::played(side).ok_or(Fault::Game(GameFault::Side))?,
            sport: Sport::of(self.number(1).unwrap_or_default()),
            choice: Choice::of(self.number(2).unwrap_or_default()),
            users: self.users(),
        })
    }

    /// Giving points to people or to a team, or taking them, which a number below zero is for.
    fn reward(&self, kind: PlayKind) -> Result<Play, Fault> {
        let numbers = &self.form.numbers;
        let is_for_team = kind == PlayKind::RewardTeam;
        let sum = numbers
            .first()
            .filter(|_| !is_for_team || numbers.len() > 2);
        let sum = *sum.ok_or(Self::too_few(kind))?;
        let points = i32::try_from(sum.unsigned_abs()).ok();
        let points = points.filter(|points| (1..=Reward::MOST).contains(points));
        let points = points.ok_or(Fault::Game(if is_for_team {
            GameFault::TeamScore
        } else {
            GameFault::Score
        }))?;
        let reward = Reward {
            points,
            is_taken: sum < 0,
            times: Reward::times(self.number(1).unwrap_or_default()),
        };
        if is_for_team {
            let side = self.number(2).and_then(Side::played);
            return Ok(Play::RewardTeam {
                reward,
                side: side.ok_or(Fault::Game(GameFault::Side))?,
            });
        }
        Ok(Play::Reward {
            reward,
            users: self.users(),
            says_who: matches!(kind, PlayKind::Reward { says_who: true }),
        })
    }

    /// The clocks an effect is about. What was picked is remembered whatever it is about, and has to be clocks.
    fn clocks_kept(&self, is_fit: impl Fn(Clock) -> bool) -> Result<Picks, Fault> {
        for &id in &self.picks {
            if self.item(id).is_none() {
                return Err(Fault::Missing(id));
            }
            if !self.clock_of(id).is_some_and(&is_fit) {
                return Err(Fault::Game(GameFault::Clock));
            }
        }
        self.furni_kept()
    }

    fn play_with_clocks(&self, kind: PlayKind) -> Result<Play, Fault> {
        if kind == PlayKind::OrderClock {
            let order = self.number(0).ok_or(Self::too_few(kind))?;
            return Ok(Play::OrderClock {
                picks: self.clocks_kept(|_| true)?,
                order: ClockOrder::of(order),
            });
        }
        let &[seconds, minutes, half, shift, ..] = self.form.numbers.as_slice() else {
            return Err(Self::too_few(kind));
        };
        Ok(Play::ShiftClock {
            picks: self.clocks_kept(|clock| clock == Clock::Up)?,
            shift: ClockShift::of(shift),
            by: ClockReading::sent(seconds, minutes, half),
        })
    }

    fn plays(&self, says_who: bool) -> Result<GameCheck, Fault> {
        let side = self.number(0).ok_or_else(|| self.incomplete())?;
        Ok(GameCheck::Plays {
            side: Side::of(side).unwrap_or(Side::RED),
            users: self.users(),
            quantifier: self.quantifier(),
            says_who,
        })
    }

    /// A question about a team. Its form says by its last number where the people come from.
    fn contest(&self, is: Standing, last: usize) -> Contest {
        let users = self.number(last).and_then(UserSource::of);
        Contest {
            side: self.number(0).map_or(Side::RED, Contest::side),
            is,
            users: users.unwrap_or_default(),
            quantifier: self.quantifier(),
        }
    }

    fn score(&self) -> Contest {
        let points = self.number(1).unwrap_or_default();
        let is = Standing::Score {
            comparison: self.number(2).map(Comparison::of).unwrap_or_default(),
            points: points.clamp(0, Contest::MOST),
        };
        self.contest(is, 3)
    }

    fn place(&self) -> Contest {
        // The form counts from zero.
        let place = self.number(1).unwrap_or_default().saturating_add(1);
        self.contest(Standing::Place(Contest::place(place)), 2)
    }

    fn clocks(&self) -> Result<ClockCheck, Fault> {
        let number = |index: usize| self.number(index).unwrap_or_default();
        let source = self.only_source();
        if source == FurniSource::Picked && !self.are_counters() {
            return Err(Fault::Game(GameFault::Clock));
        }
        let halves = number(0).clamp(0, 59) * 2 + number(2).clamp(0, 1);
        Ok(ClockCheck {
            picks: Picks {
                source,
                items: if source == FurniSource::Picked {
                    self.picks.clone()
                } else {
                    Vec::new()
                },
            },
            comparison: self.number(3).map(Comparison::of).unwrap_or_default(),
            with: ClockReading::new(number(1), halves),
            quantifier: self.quantifier(),
        })
    }
}
