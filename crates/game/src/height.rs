//! The stacking height of a tile, as the client reads it.
//!
//! One tile of the height map is a 16-bit signed number: -1 where there is no tile, otherwise the
//! height times 256 in the low fifteen bits, with the top bit set where nothing may be stacked. The
//! top bit is the client's own (`room.stacking_blocked_mask_bit=15`); an older build used bit 14,
//! which capped a stack at 64 — below the 80 a stack can reach.
//!
//! This is a wire contract, so it is held to the reference implementation byte for byte by
//! `tools/java-oracle/HeightOracle.java`, which compiles the emulator's own `StackHeightCode.java`
//! unmodified and whose output is checked against `tests/golden/height-oracle.txt` in CI.

/// The code for a square the room has no tile on.
pub const NO_TILE: i16 = -1;

/// The bit that says nothing may be stacked here.
pub const BLOCKED_BIT: u16 = 0x8000;

/// The bits that carry the height.
pub const HEIGHT_MASK: u16 = BLOCKED_BIT - 1;

/// How many of these units make one tile of height.
pub const UNITS_PER_TILE: f64 = 256.0;

/// Turns a height into the code the client reads.
///
/// A height below zero reads as zero, and one too tall to fit is cut down to what fits. A blocked
/// tile is cut one unit further, because the top code of all is `0xFFFF`, which is -1, which means
/// there is no tile at all.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "cutting the fraction off is the wire format itself: a height is sent as a whole \
              number of 256ths, and the oracle holds this to the reference implementation's output"
)]
pub fn encode(height: f64, blocked: bool) -> i16 {
    // `as` on a float truncates towards zero and saturates, which is what the Java's (int) cast
    // does; a height that is not a number comes out as zero in both.
    let mut raw = (height * UNITS_PER_TILE) as i32;

    let ceiling = i32::from(HEIGHT_MASK) - i32::from(blocked);
    if raw < 0 {
        raw = 0;
    }
    if raw > ceiling {
        raw = ceiling;
    }

    // Clamped to 0..=HEIGHT_MASK just above, so nothing is given up here.
    let raw = u16::try_from(raw).unwrap_or(HEIGHT_MASK);
    (if blocked { raw | BLOCKED_BIT } else { raw }).cast_signed()
}

/// The height a code carries, or -1 where there is no tile.
#[must_use]
pub fn decode(code: i16) -> f64 {
    if code == NO_TILE {
        return -1.0;
    }

    f64::from(code.cast_unsigned() & HEIGHT_MASK) / UNITS_PER_TILE
}

/// Whether a code says nothing may be stacked on its tile.
#[must_use]
pub fn is_blocked(code: i16) -> bool {
    code != NO_TILE && (code.cast_unsigned() & BLOCKED_BIT) != 0
}

/// Writes a height as the text a unit's status carries it in.
///
/// The reference implementation joins its heights into the packet as text, so what the client gets
/// is whatever Java writes for a double: `1.0` rather than `1`, and `1.0E-4` below a thousandth or
/// from ten million up. Both languages write the shortest digits that read back as the same number,
/// so only the shape around them differs.
#[must_use]
pub fn text(height: f64) -> String {
    let size = height.abs();
    if size == 0.0 || (1e-3..1e7).contains(&size) {
        return format!("{height:?}");
    }

    let text = format!("{height:E}");
    match text.split_once('E') {
        Some((digits, exponent)) if !digits.contains('.') => format!("{digits}.0E{exponent}"),
        _ => text,
    }
}
