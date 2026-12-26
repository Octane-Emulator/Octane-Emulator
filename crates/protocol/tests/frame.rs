//! The frame codec against hand-written bytes.
//!
//! Expected byte strings here are written out by hand from the protocol description, never
//! produced by the code under test, so a change in behaviour shows up as a failure rather than as
//! agreement with itself.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use polaris_protocol::{Header, frame, frame::FrameError};

/// A frame is `[length u32][header u16][body]`, with the length counting all but itself.
#[test]
fn decodes_a_hand_written_frame() {
    // length 6 = header (2) + body (4); header 3005 = 0x0BBD; body is the integer 42.
    let bytes = [0x00, 0x00, 0x00, 0x06, 0x0B, 0xBD, 0x00, 0x00, 0x00, 0x2A];

    let (frame, consumed) = frame::decode(&bytes).unwrap().expect("a whole frame");

    assert_eq!(frame.header, Header::new(3005));
    assert_eq!(frame.body, &[0x00, 0x00, 0x00, 0x2A]);
    assert_eq!(consumed, bytes.len());
}

#[test]
fn encodes_a_hand_written_frame() {
    let mut out = Vec::new();
    frame::encode_into(&mut out, Header::new(3005), &[0x00, 0x00, 0x00, 0x2A]).unwrap();

    assert_eq!(
        out,
        [0x00, 0x00, 0x00, 0x06, 0x0B, 0xBD, 0x00, 0x00, 0x00, 0x2A]
    );
}

#[test]
fn a_frame_may_have_an_empty_body() {
    let bytes = [0x00, 0x00, 0x00, 0x02, 0x27, 0x0F];

    let (frame, consumed) = frame::decode(&bytes).unwrap().expect("a whole frame");

    assert_eq!(frame.header, Header::new(9999));
    assert_eq!(frame.body, b"");
    assert_eq!(consumed, 6);
}

#[test]
fn waits_for_the_length_prefix() {
    for partial in 0..4 {
        let bytes = [0x00, 0x00, 0x00, 0x06];
        assert_eq!(frame::decode(&bytes[..partial]).unwrap(), None, "{partial}");
    }
}

#[test]
fn waits_for_the_body() {
    let whole = [0x00, 0x00, 0x00, 0x06, 0x0B, 0xBD, 0x00, 0x00, 0x00, 0x2A];
    for partial in 4..whole.len() {
        assert_eq!(frame::decode(&whole[..partial]).unwrap(), None, "{partial}");
    }
    assert!(frame::decode(&whole).unwrap().is_some());
}

#[test]
fn decodes_frames_back_to_back() {
    let mut stream = Vec::new();
    frame::encode_into(&mut stream, Header::new(1), b"one").unwrap();
    frame::encode_into(&mut stream, Header::new(2), b"two").unwrap();

    let mut at = 0;
    let mut seen = Vec::new();
    while let Some((frame, consumed)) = frame::decode(&stream[at..]).unwrap() {
        seen.push((frame.header, frame.body.to_vec()));
        at += consumed;
    }

    assert_eq!(at, stream.len());
    assert_eq!(
        seen,
        [
            (Header::new(1), b"one".to_vec()),
            (Header::new(2), b"two".to_vec())
        ]
    );
}

/// Trailing bytes of a following frame must not be swallowed by the one before it.
#[test]
fn reads_only_its_own_bytes() {
    let mut stream = Vec::new();
    frame::encode_into(&mut stream, Header::new(1), b"one").unwrap();
    stream.extend_from_slice(b"leftovers");

    let (frame, consumed) = frame::decode(&stream).unwrap().expect("a whole frame");

    assert_eq!(frame.body, b"one");
    assert_eq!(consumed, 4 + 2 + 3);
}

#[test]
fn refuses_a_frame_with_no_room_for_a_header() {
    for length in 0..2_u32 {
        let mut bytes = length.to_be_bytes().to_vec();
        bytes.resize(4 + length as usize, 0);

        assert_eq!(
            frame::decode(&bytes),
            Err(FrameError::NoHeader {
                length: length as usize
            }),
            "length {length}"
        );
    }
}

/// An over-long frame is refused from its length field alone, so announcing bytes a client never
/// sends cannot make the server buffer them.
#[test]
fn refuses_an_over_long_frame_before_its_body_arrives() {
    let announced = u32::try_from(frame::MAX_FRAME_LENGTH).unwrap();
    let bytes = announced.to_be_bytes();

    assert_eq!(
        frame::decode(&bytes),
        Err(FrameError::TooLong {
            announced: u64::from(announced) + 4
        })
    );
}

#[test]
fn accepts_the_largest_allowed_frame() {
    let body_len = frame::MAX_BODY_LENGTH;
    let mut out = Vec::new();
    frame::encode_into(&mut out, Header::new(7), &vec![0u8; body_len]).unwrap();

    assert_eq!(out.len(), frame::MAX_FRAME_LENGTH);
    let (frame, consumed) = frame::decode(&out).unwrap().expect("a whole frame");
    assert_eq!(frame.body.len(), body_len);
    assert_eq!(consumed, frame::MAX_FRAME_LENGTH);
}

#[test]
fn refuses_to_encode_one_byte_too_many() {
    let mut out = Vec::new();
    let error = frame::encode_into(
        &mut out,
        Header::new(7),
        &vec![0u8; frame::MAX_BODY_LENGTH + 1],
    );

    assert_eq!(
        error,
        Err(FrameError::TooLong {
            announced: frame::MAX_FRAME_LENGTH as u64 + 1
        })
    );
}

/// The length field is unsigned on the wire; a value with the high bit set is over-long, not
/// negative.
#[test]
fn treats_a_high_bit_length_as_over_long() {
    let bytes = [0xFF, 0xFF, 0xFF, 0xFF];

    assert_eq!(
        frame::decode(&bytes),
        Err(FrameError::TooLong {
            announced: u64::from(u32::MAX) + 4
        })
    );
}
