//! Who a connection counts as.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use polaris_session::Visitor;

fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(a, b, c, d))
}

fn v6(text: &str) -> IpAddr {
    IpAddr::V6(text.parse::<Ipv6Addr>().expect("a valid address"))
}

#[test]
fn an_ipv4_client_is_counted_on_its_own() {
    assert_eq!(
        Visitor::of(v4(203, 0, 113, 7)),
        Visitor::of(v4(203, 0, 113, 7))
    );
    assert_ne!(
        Visitor::of(v4(203, 0, 113, 7)),
        Visitor::of(v4(203, 0, 113, 8))
    );
}

/// The property the whole bucketing exists for: an IPv6 line comes with a /64, so moving within it
/// must not give a client a clean slate.
#[test]
fn an_ipv6_client_cannot_escape_within_its_own_prefix() {
    let first = Visitor::of(v6("2001:db8:1234:5678::1"));
    let far = Visitor::of(v6("2001:db8:1234:5678:ffff:ffff:ffff:ffff"));

    assert_eq!(first, far, "the whole /64 is one client");
}

#[test]
fn a_different_prefix_is_a_different_client() {
    assert_ne!(
        Visitor::of(v6("2001:db8:1234:5678::1")),
        Visitor::of(v6("2001:db8:1234:5679::1")),
        "the 64th bit is the boundary"
    );
}

/// A dual-stack socket reports an IPv4 client as `::ffff:a.b.c.d`. It must count as the same client
/// either way, or the same person would be counted twice depending on how the server listens.
#[test]
fn an_ipv4_client_behind_a_dual_stack_socket_is_the_same_client() {
    assert_eq!(
        Visitor::of(v6("::ffff:203.0.113.7")),
        Visitor::of(v4(203, 0, 113, 7))
    );
}

#[test]
fn a_forwarded_address_is_who_the_client_is() {
    let visitor = Visitor::identify(Some(v4(203, 0, 113, 7)), v4(10, 0, 0, 1), true);

    assert_eq!(visitor, Some(Visitor::of(v4(203, 0, 113, 7))));
}

/// A trusted proxy that forwarded nothing leaves the connection unattributable. Counting it as the
/// proxy would cut the hotel off from everyone behind it at once, so it is not counted at all.
#[test]
fn a_trusted_proxy_that_forwarded_nothing_is_not_counted() {
    assert_eq!(Visitor::identify(None, v4(10, 0, 0, 1), true), None);
}

#[test]
fn an_ordinary_peer_is_counted_as_itself() {
    assert_eq!(
        Visitor::identify(None, v4(203, 0, 113, 7), false),
        Some(Visitor::of(v4(203, 0, 113, 7)))
    );
}

/// A client cannot promote itself by sending a header: whether a forwarded address is believed is
/// the caller's decision about the peer, not the client's claim. This only records that `identify`
/// takes the trust as given rather than deciding it.
#[test]
fn a_forwarded_address_is_believed_only_because_the_caller_passed_it() {
    let claimed = Some(v4(198, 51, 100, 1));

    assert_eq!(
        Visitor::identify(claimed, v4(203, 0, 113, 7), false),
        Some(Visitor::of(v4(198, 51, 100, 1))),
        "the caller is responsible for only passing a header it trusts"
    );
}
