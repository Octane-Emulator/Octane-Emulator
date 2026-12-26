//! The Flash cross-domain policy probe.
//!
//! Before a Flash client opens a socket it asks for a cross-domain policy by sending
//! `<policy-file-request/>`, which is not a packet and has no length prefix. The reference
//! implementation looks at the first byte of a connection: `<` means a policy request, is answered
//! with the policy and the connection is closed; anything else removes the probe from the pipeline
//! for good and the connection carries on as a game connection.
//!
//! Modern clients never send this. It costs one byte to keep, and dropping it would silently break
//! any hotel still serving a Flash client, so it stays.

/// The policy served to a client that asks for one, byte for byte as the reference implementation
/// writes it — including the trailing NUL, which is how Flash knows the document has ended.
pub const CROSS_DOMAIN_POLICY: &[u8] = concat!(
    "<?xml version=\"1.0\"?>\n",
    "  <!DOCTYPE cross-domain-policy SYSTEM \"/xml/dtds/cross-domain-policy.dtd\">\n",
    "  <cross-domain-policy>\n",
    "  <allow-access-from domain=\"*\" to-ports=\"1-31111\" />\n",
    "  </cross-domain-policy>\0"
)
.as_bytes();

/// What the first byte of a connection says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstByte {
    /// A cross-domain policy request: answer with [`CROSS_DOMAIN_POLICY`], then close.
    PolicyRequest,
    /// Anything else: a game connection. Stop probing; the byte belongs to the first frame.
    Game,
}

/// Reads the first byte of a connection.
///
/// The byte is **not** consumed by this decision: on [`FirstByte::Game`] it is the first byte of
/// the first frame's length prefix and the framing layer must still see it.
#[must_use]
pub const fn classify(first: u8) -> FirstByte {
    if first == b'<' {
        FirstByte::PolicyRequest
    } else {
        FirstByte::Game
    }
}
