//! How many connections each address has that are not the game's yet.
//!
//! What a visitor may have of the game's is counted once it is known who they are. Before that a connection only takes up
//! room, so one address may not have any number of them.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Who has how many.
#[derive(Debug, Clone, Default)]
pub(crate) struct Callers(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// One of them, which counts until this is dropped.
#[derive(Debug)]
pub(crate) struct Call {
    callers: Callers,
    line: IpAddr,
}

/// What an address is counted as. Whoever has one of the newer addresses has 2⁶⁴ of them, and is counted once.
fn line_of(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(address) => {
            let [a, b, c, d, ..] = address.segments();
            Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0).into()
        }
        address @ IpAddr::V4(_) => address,
    }
}

impl Callers {
    fn counts(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts one more, unless that is more than anybody may have.
    pub(crate) fn let_in(&self, address: IpAddr, most: usize) -> Option<Call> {
        let line = line_of(address);
        let mut counts = self.counts();
        let count = counts.get(&line).copied().unwrap_or(0);
        if count >= most {
            return None;
        }
        counts.insert(line, count.saturating_add(1));
        drop(counts);
        Some(Call {
            callers: self.clone(),
            line,
        })
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        let mut counts = self.callers.counts();
        match counts.get_mut(&self.line) {
            Some(count) if *count > 1 => *count = count.saturating_sub(1),
            _ => drop(counts.remove(&self.line)),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_so_many_and_no_more_until_one_is_over() {
        let callers = Callers::default();
        let one: IpAddr = "192.0.2.1".parse().unwrap();
        let first = callers.let_in(one, 2).unwrap();
        let _second = callers.let_in(one, 2).unwrap();
        assert!(callers.let_in(one, 2).is_none());
        assert!(
            callers
                .let_in("::ffff:192.0.2.1".parse().unwrap(), 2)
                .is_none()
        );
        assert!(callers.let_in("192.0.2.2".parse().unwrap(), 2).is_some());
        drop(first);
        drop(callers.let_in(one, 2).unwrap());
        assert_eq!(callers.counts().len(), 1);
    }

    #[test]
    fn whoever_changes_the_end_of_a_newer_address_is_the_same() {
        let callers = Callers::default();
        let _call = callers
            .let_in("2001:db8:1:2::1".parse().unwrap(), 1)
            .unwrap();
        assert!(
            callers
                .let_in("2001:db8:1:2:ffff::9".parse().unwrap(), 1)
                .is_none()
        );
        assert!(
            callers
                .let_in("2001:db8:1:3::1".parse().unwrap(), 1)
                .is_some()
        );
    }
}
