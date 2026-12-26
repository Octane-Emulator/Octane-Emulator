//! What a picture has to be to go on a badge.

use polaris_badge::{Picture, SIZE};

const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn a_picture_is_no_larger_than_a_badge() {
    let of_size = |width, height| Picture::new(width, height, vec![RED; width * height]);
    assert!(of_size(1, 1).is_some());
    assert!(of_size(SIZE, SIZE).is_some());
    assert_eq!(of_size(SIZE + 1, 1), None);
    assert_eq!(of_size(1, SIZE + 1), None);
}

#[test]
fn a_picture_has_as_many_pixels_as_its_size_says() {
    assert_eq!(Picture::new(2, 2, vec![RED; 3]), None);
    assert_eq!(Picture::new(2, 2, vec![RED; 5]), None);
    assert_eq!(Picture::new(0, 3, vec![]), None);
    assert_eq!(Picture::new(3, 0, vec![]), None);
}
