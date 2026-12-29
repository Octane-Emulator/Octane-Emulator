//! Pictures that move, on a strip.

#![expect(clippy::unwrap_used, reason = "a test may fail that way")]

use polaris_photo::{NoStrip, Spot, Strip};

const SPOT: Spot = Spot {
    scale: 1.0,
    x: 640.0,
    y: 110.0,
    is_sharp: true,
};

/// One of two pictures, red and then blue, that stay this long.
fn blinking(stays: [u16; 2]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = gif::Encoder::new(&mut file, 2, 2, &[255, 0, 0, 0, 0, 255]).unwrap();
    for (colour, delay) in [0, 1].into_iter().zip(stays) {
        let mut frame = gif::Frame::from_indexed_pixels(2, 2, vec![colour; 4], None);
        frame.delay = delay;
        encoder.write_frame(&frame).unwrap();
    }
    drop(encoder);
    file
}

#[test]
fn a_strip_goes_on_for_ever_and_has_no_picture_that_is_gone_at_once() {
    let strip = Strip::cut(&blinking([1, 7]), SPOT).unwrap();
    let file = strip.gif().unwrap();
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut frames = options.read_info(file.as_slice()).unwrap();
    assert_eq!((frames.width(), frames.height()), (640, 110));
    let mut seen = Vec::new();
    while let Some(frame) = frames.read_next_frame().unwrap() {
        let middle = frame.buffer.iter().skip((55 * 640 + 320) * 4).take(4);
        seen.push((frame.delay, middle.copied().collect::<Vec<u8>>()));
    }
    assert_eq!(
        seen,
        [(10, vec![255, 0, 0, 255]), (7, vec![0, 0, 255, 255])]
    );
    assert_eq!(frames.repeat(), gif::Repeat::Infinite);
}

#[test]
fn what_is_no_gif_or_cut_off_is_no_strip() {
    let whole = blinking([5, 5]);
    let cut_off = whole.get(..whole.len() - 8).unwrap();
    for file in [b"no picture".as_slice(), b"GIF89a", cut_off] {
        assert_eq!(Strip::cut(file, SPOT), Err(NoStrip::Unreadable));
    }
}
