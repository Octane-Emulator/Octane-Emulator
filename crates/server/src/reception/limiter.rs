//! Who has been guessing, and for how long they are not listened to.
//!
//! Three things are counted, all as the emulator does. Every address has only so many wrong guesses in a
//! while. So has every account from every address, for a login of one's own forgives the first. And every
//! address may only ask so often which names are taken.

use std::collections::HashMap;
use std::hash::Hash;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// The most there is room for. Strangers decide how many there are.
const MOST_COUNTED: usize = 100_000;
/// Every lockout of an account is twice as long as the last, up to this many times.
const MOST_DOUBLINGS: u32 = 4;
const DAY: Duration = Duration::from_secs(86400);

/// So often within so many seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    /// How often.
    pub most: u32,
    /// Within how many seconds.
    pub within: u32,
    /// For how many seconds nobody listens after that.
    pub holds: u32,
}

/// Everything that is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Whether anything is.
    pub are_on: bool,
    /// Wrong guesses from an address.
    pub address: Limit,
    /// Wrong guesses at an account from an address.
    pub account: Limit,
    /// Questions from an address.
    pub probe: Limit,
}

#[derive(Debug, Clone, Copy, Default)]
struct Count {
    times: u32,
    since: Duration,
    locked_until: Duration,
    lockouts: u32,
}

impl Count {
    fn seconds_left(until: Duration, now: Duration) -> Option<u64> {
        let left = until.checked_sub(now).filter(|left| !left.is_zero())?;
        Some(left.as_secs().saturating_add(1))
    }
}

type Counts<K> = Mutex<HashMap<K, Count>>;

/// Counts guesses. `now` is any time that only goes on.
#[derive(Debug)]
pub struct Limiter {
    limits: Limits,
    addresses: Counts<String>,
    accounts: Counts<(String, String)>,
    probes: Counts<String>,
    joined: Counts<String>,
}

impl Limiter {
    /// Nobody has guessed yet.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            addresses: Mutex::default(),
            accounts: Mutex::default(),
            probes: Mutex::default(),
            joined: Mutex::default(),
        }
    }

    /// For how many seconds nobody listens to an address, if that is so.
    #[must_use]
    pub fn locked(&self, address: &str, now: Duration) -> Option<u64> {
        let counts = lock(&self.addresses);
        let count = counts.get(&bucket(address))?;
        Count::seconds_left(count.locked_until, now)
    }

    /// Somebody at this address got something wrong.
    pub fn failed(&self, address: &str, now: Duration) {
        if !self.limits.are_on {
            return;
        }
        let limit = self.limits.address;
        let mut counts = lock(&self.addresses);
        let count = entry(&mut counts, bucket(address), now, limit.within);
        if count.times == 0 || is_over(count, now, limit.within) {
            *count = Count {
                times: 1,
                since: now,
                ..Count::default()
            };
            return;
        }
        count.times = count.times.saturating_add(1);
        count.locked_until = if count.times >= limit.most {
            now.saturating_add(seconds(limit.holds))
        } else {
            Duration::ZERO
        };
    }

    /// For how many seconds nobody listens to guesses at an account from an address, if that is so.
    #[must_use]
    pub fn account_locked(&self, account: &str, address: &str, now: Duration) -> Option<u64> {
        let counts = lock(&self.accounts);
        let count = counts.get(&(key(account), bucket(address)))?;
        Count::seconds_left(count.locked_until, now)
    }

    /// Somebody at this address got the password of an account wrong.
    pub fn account_failed(&self, account: &str, address: &str, now: Duration) {
        let account = key(account);
        if !self.limits.are_on || account.is_empty() {
            return;
        }
        let limit = self.limits.account;
        let mut counts = lock(&self.accounts);
        let count = entry(&mut counts, (account, bucket(address)), now, limit.within);
        if count.times == 0 && count.lockouts == 0 || is_over(count, now, limit.within) {
            count.times = 1;
            count.since = now;
            return;
        }
        count.times = count.times.saturating_add(1);
        if count.times >= limit.most {
            count.lockouts = count.lockouts.min(MOST_DOUBLINGS).saturating_add(1);
            let times = 1_u32 << count.lockouts.saturating_sub(1);
            let holds = seconds(limit.holds).saturating_mul(times);
            count.times = 0;
            count.since = now;
            count.locked_until = now.saturating_add(holds);
        }
    }

    /// Somebody at this address is who they say they are.
    pub fn succeeded(&self, address: &str, account: Option<&str>) {
        let bucket = bucket(address);
        lock(&self.addresses).remove(&bucket);
        if let Some(account) = account {
            let mut counts = lock(&self.accounts);
            // The guesses at a password by whoever was in already count for no address.
            for bucket in [bucket, String::new()] {
                counts.remove(&(key(account), bucket));
            }
        }
    }

    /// Whether somebody at this address may ask something, or in how many seconds.
    ///
    /// # Errors
    ///
    /// How many seconds it is until they may.
    pub fn probe(&self, address: &str, now: Duration) -> Result<(), u64> {
        if !self.limits.are_on {
            return Ok(());
        }
        let limit = self.limits.probe;
        let mut counts = lock(&self.probes);
        let count = entry(&mut counts, bucket(address), now, limit.within);
        if count.times == 0 || is_over(count, now, limit.within) {
            count.times = 0;
            count.since = now;
        }
        count.times = count.times.saturating_add(1);
        if count.times <= limit.most {
            return Ok(());
        }
        let until = count.since.saturating_add(seconds(limit.within));
        Err(Count::seconds_left(until, now).unwrap_or(0))
    }

    /// How many accounts were made from an address since the first of a day.
    #[must_use]
    pub fn joined_from(&self, address: &str, now: Duration) -> u32 {
        let counts = lock(&self.joined);
        let count = counts.get(&bucket(address));
        count
            .filter(|count| now.saturating_sub(count.since) < DAY)
            .map_or(0, |count| count.times)
    }

    /// An account was made from an address.
    pub fn joined(&self, address: &str, now: Duration) {
        const SECONDS: u32 = 86400;
        let mut counts = lock(&self.joined);
        let count = entry(&mut counts, bucket(address), now, SECONDS);
        if count.times == 0 || now.saturating_sub(count.since) >= DAY {
            count.times = 0;
            count.since = now;
        }
        count.times = count.times.saturating_add(1);
    }
}

fn seconds(seconds: u32) -> Duration {
    Duration::from_secs(u64::from(seconds))
}

fn is_over(count: &Count, now: Duration, within: u32) -> bool {
    now.saturating_sub(count.since) > seconds(within)
}

fn lock<K>(counts: &Counts<K>) -> MutexGuard<'_, HashMap<K, Count>> {
    // Whoever panicked was only counting.
    counts.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The count of somebody, which is new if there was none. When there is no room, those go first that no
/// longer mean anything, and otherwise one of the others.
fn entry<K: Eq + Hash + Clone>(
    counts: &mut HashMap<K, Count>,
    key: K,
    now: Duration,
    within: u32,
) -> &mut Count {
    if counts.len() >= MOST_COUNTED && !counts.contains_key(&key) {
        counts.retain(|_, count| count.locked_until > now || !is_over(count, now, within));
        if counts.len() >= MOST_COUNTED {
            let one = counts.keys().next().cloned();
            one.and_then(|one| counts.remove(&one));
        }
    }
    counts.entry(key).or_default()
}

/// Whoever counts as one: an address, or all those that somebody with a newer one has to choose from.
pub(crate) fn bucket(address: &str) -> String {
    match address
        .parse::<IpAddr>()
        .map(|address| address.to_canonical())
    {
        Ok(IpAddr::V6(address)) => {
            let [one, two, three, four, ..] = address.segments();
            format!("{one:x}:{two:x}:{three:x}:{four:x}::/64")
        }
        Ok(address) => address.to_string(),
        Err(_) => address.to_owned(),
    }
}

/// The two ways in which an address may have been written down: the short one, and with all its zeros, as the emulator
/// does for whoever does not come by way of a proxy. For all but the newer addresses they are the same.
pub(crate) fn spellings(address: &str) -> [String; 2] {
    let in_full = match address.parse::<IpAddr>() {
        Ok(IpAddr::V6(address)) => address.segments().map(|part| format!("{part:x}")).join(":"),
        _ => address.to_owned(),
    };
    [address.to_owned(), in_full]
}

/// An account as the database tells one from another, which has no regard for case or accents.
fn key(account: &str) -> String {
    let bare: String = account
        .trim()
        .nfd()
        .filter(|&c| !is_combining_mark(c))
        .collect();
    let bare: String = bare.to_lowercase();
    bare.nfd().filter(|&c| !is_combining_mark(c)).collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Limit, Limiter, Limits, bucket, key};

    const fn limit(most: u32, within: u32, holds: u32) -> Limit {
        Limit {
            most,
            within,
            holds,
        }
    }

    const LIMITS: Limits = Limits {
        are_on: true,
        address: limit(3, 60, 120),
        account: limit(2, 900, 300),
        probe: limit(2, 60, 0),
    };

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn an_address_that_guesses_too_often_is_not_listened_to() {
        let limiter = Limiter::new(LIMITS);
        limiter.failed("1.1.1.1", at(0));
        limiter.failed("1.1.1.1", at(10));
        assert_eq!(limiter.locked("1.1.1.1", at(10)), None);
        limiter.failed("1.1.1.1", at(20));
        assert_eq!(limiter.locked("1.1.1.1", at(20)), Some(121));
        assert_eq!(limiter.locked("1.1.1.1", at(140)), None);
        assert_eq!(limiter.locked("2.2.2.2", at(20)), None);

        limiter.failed("1.1.1.1", at(20));
        limiter.succeeded("1.1.1.1", None);
        assert_eq!(limiter.locked("1.1.1.1", at(21)), None);
    }

    #[test]
    fn guesses_are_forgotten_after_a_while() {
        let limiter = Limiter::new(LIMITS);
        for time in [0, 50, 111, 120] {
            limiter.failed("1.1.1.1", at(time));
        }
        assert_eq!(limiter.locked("1.1.1.1", at(120)), None);
    }

    #[test]
    fn an_account_is_locked_longer_every_time_but_only_for_who_guessed() {
        let limiter = Limiter::new(LIMITS);
        let mut now = 0;
        for holds in [300, 600, 1200, 2400, 4800, 4800] {
            for _ in 0..2 {
                limiter.account_failed("Ädmin", "1.1.1.1", at(now));
            }
            assert_eq!(
                limiter.account_locked("ADMIN", "1.1.1.1", at(now)),
                Some(holds + 1)
            );
            assert_eq!(limiter.account_locked("admin", "2.2.2.2", at(now)), None);
            now += 700;
        }
        // Somebody else's own login changes nothing about it.
        limiter.succeeded("1.1.1.1", Some("another"));
        assert!(
            limiter
                .account_locked("admin", "1.1.1.1", at(now))
                .is_some()
        );
        for _ in 0..2 {
            limiter.account_failed("admin", "", at(now));
        }
        limiter.succeeded("1.1.1.1", Some("admin"));
        for address in ["1.1.1.1", ""] {
            assert_eq!(limiter.account_locked("admin", address, at(now)), None);
        }
    }

    #[test]
    fn questions_are_answered_only_so_often() {
        let limiter = Limiter::new(LIMITS);
        let ask = |time| limiter.probe("1.1.1.1", at(time));
        assert_eq!([ask(0), ask(0), ask(10)], [Ok(()), Ok(()), Err(51)]);
        assert_eq!(ask(61), Ok(()));
    }

    #[test]
    fn nothing_is_counted_when_that_is_off() {
        let limiter = Limiter::new(Limits {
            are_on: false,
            ..LIMITS
        });
        for _ in 0..9 {
            limiter.failed("1.1.1.1", at(0));
            limiter.account_failed("admin", "1.1.1.1", at(0));
            assert_eq!(limiter.probe("1.1.1.1", at(0)), Ok(()));
        }
        assert_eq!(limiter.locked("1.1.1.1", at(0)), None);
        assert_eq!(limiter.account_locked("admin", "1.1.1.1", at(0)), None);
    }

    #[test]
    fn new_accounts_are_counted_for_a_day() {
        let limiter = Limiter::new(LIMITS);
        limiter.joined("2001:db8:0:1::1", at(0));
        limiter.joined("2001:db8:0:1::2", at(86000));
        assert_eq!(limiter.joined_from("2001:db8:0:1::3", at(86001)), 2);
        assert_eq!(limiter.joined_from("2001:db8:0:1::3", at(86400)), 0);
    }

    #[test]
    fn addresses_and_accounts_count_as_the_emulators_do() {
        for (address, counts_as) in [
            ("2001:db8:0:1:2:3:4:5", "2001:db8:0:1::/64"),
            ("::ffff:1.2.3.4", "1.2.3.4"),
            ("::1", "0:0:0:0::/64"),
            ("1.2.3.4", "1.2.3.4"),
            ("x:y", "x:y"),
        ] {
            assert_eq!(bucket(address), counts_as);
        }
        assert_eq!(
            [key(" Ädmin "), key("ADMIN"), key("  ")],
            ["admin", "admin", ""]
        );
    }
}
