//! The stacking height code, held to the reference implementation's own output.
//!
//! `tests/golden/height-oracle.txt` is produced by `tools/java-oracle/HeightOracle.java`, which
//! calls the emulator's own `StackHeightCode` -- vendored unmodified under
//! `tools/java-oracle/polaris/hotel/rooms/` -- so what is compared here is this port against that
//! class, not against a reading of it. Regenerate from the repository root with:
//!
//! ```text
//! javac -d /tmp/oracle tools/java-oracle/HeightOracle.java \
//!     tools/java-oracle/polaris/hotel/rooms/StackHeightCode.java
//! java -cp /tmp/oracle HeightOracle > crates/game/tests/golden/height-oracle.txt
//! ```
//!
//! CI regenerates it and fails on any difference, so a golden file edited by hand -- which would
//! let this pass against nothing -- is caught.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_game::height;

const GOLDEN: &str = include_str!("golden/height-oracle.txt");

#[test]
fn every_case_matches_the_java_oracle() {
    let mut checked = 0;

    for line in GOLDEN.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }

        let fields: Vec<&str> = line.split('\t').collect();
        let [name, bits, blocked, code, decoded, decoded_blocked] = fields[..] else {
            panic!(
                "the golden file has a line of {} fields: {line}",
                fields.len()
            );
        };

        let code: i16 = code
            .parse()
            .unwrap_or_else(|_| panic!("{name}: `{code}` is not a code"));

        // `no_tile` is the one code that answers no question, so there is nothing to encode.
        if bits != "-" {
            let raw = u64::from_str_radix(bits, 16)
                .unwrap_or_else(|_| panic!("{name}: `{bits}` is not raw bits"));
            let height = f64::from_bits(raw);
            let blocked: bool = blocked
                .parse()
                .unwrap_or_else(|_| panic!("{name}: `{blocked}` is not a flag"));

            assert_eq!(
                height::encode(height, blocked),
                code,
                "{name}: encoding {height} (blocked: {blocked})"
            );
        }

        assert_eq!(
            format!("{:.8}", height::decode(code)),
            decoded,
            "{name}: decoding {code}"
        );
        assert_eq!(
            height::is_blocked(code).to_string(),
            decoded_blocked,
            "{name}: whether {code} reads as blocked"
        );

        checked += 1;
    }

    // A golden file that lost its cases would otherwise pass without comparing anything.
    assert!(checked >= 25, "only {checked} cases were compared");
}

/// The fidelity decision the oracle settles, stated as a test so it cannot be undone by accident.
///
/// Stacking heights are kept as they are in the reference implementation, in floating point, rather
/// than counted in the 256ths the wire format uses. Counting in 256ths would be exact and would make
/// comparisons exact, and it was rejected for one reason: the heights come from furniture data as
/// decimals, and the reference implementation adds them up as decimals. Three items of 0.3 come to
/// 0.899999... there, which the client is told is 230; added up in exact 256ths they would come to
/// 228. Two 256ths is a visible difference when furniture is meant to line up, and nothing about
/// being more exact makes a hotel's furniture sit where its builder put it.
#[test]
fn heights_add_up_as_the_reference_implementation_adds_them() {
    let three_decimals = 0.3 + 0.3 + 0.3;

    assert_eq!(height::encode(three_decimals, false), 230);
    assert_ne!(
        height::encode(three_decimals, false),
        height::encode(0.3, false) * 3,
        "if these were equal the exact representation would have been the better choice"
    );
}
