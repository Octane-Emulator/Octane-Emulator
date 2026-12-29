//! How much programs may ask, and who is not listened to for a while.
//!
//! Everything is counted from the first time on for as long as the hotel says, and then from the beginning. An address that is
//! wrong about keys too often is not listened to at all, also where nothing else is counted.

use std::collections::HashMap;
use std::hash::Hash;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, PoisonError};

use super::refusal::Refusal;
use super::settings::{Allowance, ApiCare};

/// The most there is room for of each sort. Strangers decide how many there are.
const MOST_COUNTED: usize = 16_384;

/// How many thousandths of a second go by until all variables of a room can be cleared again.
const CLEARING_REST: u64 = 60_000;

/// How much is left to somebody who has just asked something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Left {
    /// How often they may ask.
    pub(super) most: u32,
    /// How often they still may.
    pub(super) more: u32,
    /// In how many seconds that begins anew.
    pub(super) seconds: u64,
}

/// What was asked since some moment.
#[derive(Debug, Clone, Copy)]
struct Count {
    since: u64,
    within: u32,
    used: u32,
}

impl Count {
    fn is_over(&self, now: u64) -> bool {
        now.saturating_sub(self.since) >= u64::from(self.within)
    }
}

type Counts<K> = Mutex<HashMap<K, Count>>;

/// So many thousandths in whole seconds, and never none.
const fn seconds(thousandths: u64) -> u64 {
    let seconds = thousandths.div_ceil(1_000);
    if seconds == 0 { 1 } else { seconds }
}

/// Whoever is at an address: everybody of the same network counts as one where there are so many addresses.
fn who(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(address) => {
            let [one, two, three, four, ..] = address.segments();
            IpAddr::V6(Ipv6Addr::new(one, two, three, four, 0, 0, 0, 0))
        }
        address @ IpAddr::V4(_) => address,
    }
}

/// Counts something more often, if there is room for it. What is over is forgotten once there are too many.
fn count<K: Hash + Eq + Copy>(
    counts: &Counts<K>,
    key: K,
    (allowance, more): (Allowance, u32),
    now: u64,
) -> Result<Left, u64> {
    let mut counts = counts.lock().unwrap_or_else(PoisonError::into_inner);
    if counts.len() >= MOST_COUNTED && !counts.contains_key(&key) {
        counts.retain(|_, count| !count.is_over(now));
        let oldest = counts.iter().min_by_key(|(_, count)| count.since);
        if let Some(oldest) = oldest
            .map(|(&key, _)| key)
            .filter(|_| counts.len() >= MOST_COUNTED)
        {
            counts.remove(&oldest);
        }
    }
    let anew = Count {
        since: now,
        within: allowance.within,
        used: 0,
    };
    let count = counts.entry(key).or_insert(anew);
    count.within = allowance.within;
    if count.is_over(now) {
        *count = anew;
    }
    let over = count.since.saturating_add(allowance.within.into());
    let seconds = seconds(over.saturating_sub(now));
    let used = count.used.saturating_add(more);
    if used > allowance.most {
        return Err(seconds);
    }
    count.used = used;
    Ok(Left {
        most: allowance.most,
        more: allowance.most.saturating_sub(used),
        seconds,
    })
}

/// Counts what programs ask. `now` is any time in thousandths of a second that only goes on.
#[derive(Debug, Default)]
pub(super) struct Limits {
    addresses: Counts<IpAddr>,
    keys: Counts<(i32, [u8; 16])>,
    writes: Counts<i32>,
    failures: Counts<IpAddr>,
    clearings: Counts<i32>,
    /// Until when nobody listens to an address.
    shut_out: Mutex<HashMap<IpAddr, u64>>,
}

impl Limits {
    /// Whether an address is listened to.
    pub(super) fn check(&self, address: IpAddr, now: u64) -> Result<(), Refusal> {
        let mut shut_out = self.shut_out.lock().unwrap_or_else(PoisonError::into_inner);
        let who = who(address);
        match shut_out.get(&who).map(|until| until.saturating_sub(now)) {
            None => Ok(()),
            Some(0) => {
                shut_out.remove(&who);
                Ok(())
            }
            Some(left) => Err(Refusal::TooMany {
                seconds: seconds(left),
                most: None,
            }),
        }
    }

    /// Somebody at an address was wrong about a key.
    pub(super) fn failed(&self, address: IpAddr, care: &ApiCare, now: u64) {
        let who = who(address);
        if count(&self.failures, who, (care.failures, 1), now).is_ok() {
            return;
        }
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        failures.remove(&who);
        drop(failures);
        let mut shut_out = self.shut_out.lock().unwrap_or_else(PoisonError::into_inner);
        if shut_out.len() >= MOST_COUNTED {
            shut_out.retain(|_, until| *until > now);
        }
        if shut_out.len() < MOST_COUNTED {
            shut_out.insert(who, now.saturating_add(care.shuts_out.into()));
        }
    }

    /// Somebody at an address asks something.
    pub(super) fn ask(
        &self,
        address: IpAddr,
        care: &ApiCare,
        now: u64,
    ) -> Result<Option<Left>, Refusal> {
        limited(&self.addresses, who(address), (care.address, 1), care, now)
    }

    /// Somebody asks something with a key, which goes by the room and the beginning of its digest.
    pub(super) fn ask_with(
        &self,
        key: (i32, [u8; 16]),
        care: &ApiCare,
        now: u64,
    ) -> Result<Option<Left>, Refusal> {
        limited(&self.keys, key, (care.key, 1), care, now)
    }

    /// So much is to be changed in a room.
    pub(super) fn write(
        &self,
        room: i32,
        times: usize,
        care: &ApiCare,
        now: u64,
    ) -> Result<(), Refusal> {
        let times = u32::try_from(times).unwrap_or(u32::MAX);
        if times == 0 {
            return Ok(());
        }
        limited(&self.writes, room, (care.writes, times), care, now).map(|_| ())
    }

    /// Variables of a room are to be taken from everybody.
    pub(super) fn clear(&self, room: i32, now: u64) -> Result<(), Refusal> {
        let once = Allowance {
            most: 1,
            within: u32::try_from(CLEARING_REST).unwrap_or(u32::MAX),
        };
        let cleared = count(&self.clearings, room, (once, 1), now);
        cleared.map(|_| ()).map_err(|seconds| Refusal::TooMany {
            seconds,
            most: Some(1),
        })
    }
}

/// Counts something, if anything is counted.
fn limited<K: Hash + Eq + Copy>(
    counts: &Counts<K>,
    key: K,
    how: (Allowance, u32),
    care: &ApiCare,
    now: u64,
) -> Result<Option<Left>, Refusal> {
    if !care.is_counted {
        return Ok(None);
    }
    let left = count(counts, key, how, now);
    left.map(Some).map_err(|seconds| Refusal::TooMany {
        seconds,
        most: Some(how.0.most),
    })
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "the tests are to fail then")]
mod tests {
    use super::{ApiCare, Limits, MOST_COUNTED};
    use crate::house::Settings;

    #[test]
    fn everybody_of_a_network_shares_what_they_may_ask() {
        let (limits, care) = (Limits::default(), ApiCare::new(&Settings::default()));
        let at = |end: u32| format!("2001:db8:7:7::{end:x}").parse().unwrap();
        for end in 1..=care.address.most {
            assert!(limits.ask(at(end), &care, 1_000).is_ok());
        }
        assert!(limits.ask(at(0xffff), &care, 1_000).is_err());
        let other = "2001:db8:7:8::1".parse().unwrap();
        assert!(limits.ask(other, &care, 1_000).is_ok());

        for end in 1..=care.failures.most {
            limits.failed(at(end), &care, 1_000);
            assert!(limits.check(at(1), 1_000).is_ok());
        }
        limits.failed(at(1), &care, 1_000);
        assert!(limits.check(at(0xbeef), 1_000).is_err());
        assert!(limits.check(at(0xbeef), 301_000).is_ok(), "not for ever");
    }

    #[test]
    fn there_is_only_so_much_room_for_strangers() {
        let (limits, care) = (Limits::default(), ApiCare::new(&Settings::default()));
        for number in 0..u32::try_from(MOST_COUNTED).unwrap() + 50 {
            let address = std::net::Ipv4Addr::from(number).into();
            assert!(limits.ask(address, &care, 1_000).is_ok());
        }
        assert_eq!(limits.addresses.lock().unwrap().len(), MOST_COUNTED);
    }
}
