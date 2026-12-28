//! What is done to a whole photo in the end.

use polaris_badge::Pixel;

use crate::ink::Ink;
use crate::number::{byte, single, whole};
use crate::picture::Picture;
use crate::scene::Filter;

/// How much of the red, green, blue and opacity that was there goes into a colour, and what is added to that.
type Share = [f32; 5];

/// How a picture is laid over a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlay {
    Multiply,
    HardLight,
    /// It is called an overlay, and adds up.
    Add,
    /// It lies over the photo.
    Over,
    /// It lies over the photo, and there is always all of it.
    Frame,
}

/// How each colour is mixed anew.
#[rustfmt::skip]
fn mixture(name: &str) -> Option<[Share; 3]> {
    Some(match name {
        "dark_sepia" => [[0.4, 0.4, 0.1, 0.0, 110.0], [0.3, 0.4, 0.1, 0.0, 30.0], [0.3, 0.2, 0.1, 0.0, 0.0]],
        "decrease_saturation" => [[0.7, 0.2, 0.2, 0.0, 0.0], [0.2, 0.7, 0.2, 0.0, 0.0], [0.2, 0.2, 0.7, 0.0, 0.0]],
        "increase_saturation" => [[2.0, -0.5, -0.5, 0.0, 0.0], [-0.5, 2.0, -0.5, 0.0, 0.0], [-0.5, -0.5, 2.0, 0.0, 0.0]],
        "decr_conrast" => [[0.5, 0.0, 0.0, 0.0, 50.0], [0.0, 0.5, 0.0, 0.0, 50.0], [0.0, 0.0, 0.5, 0.0, 50.0]],
        "increase_contrast" => [[1.5, 0.0, 0.0, 0.0, -50.0], [0.0, 1.5, 0.0, 0.0, -50.0], [0.0, 0.0, 1.5, 0.0, -50.0]],
        "color_1" => [[0.393, 0.769, 0.189, 0.0, 0.0], [0.349, 0.686, 0.168, 0.0, 0.0], [0.272, 0.534, 0.131, 0.0, 0.0]],
        "color_2" => [[0.333, 0.333, 0.333, 0.0, 0.0], [0.333, 0.333, 0.333, 0.0, 0.0], [0.333, 0.333, 0.333, 0.0, 0.0]],
        "color_3" => [[0.609, 0.609, 0.082, 0.0, 0.0], [0.309, 0.609, 0.082, 0.0, 0.0], [0.309, 0.609, 0.082, 0.0, 0.0]],
        "color_4" => [[0.8, -0.8, 1.0, 0.0, 70.0], [0.8, -0.8, 1.0, 0.0, 70.0], [0.8, -0.8, 1.0, 0.0, 70.0]],
        "hue_bright_sat" => [[1.0, 0.6, 0.2, 0.0, -50.0], [0.2, 1.0, 0.6, 0.0, -50.0], [0.6, 0.2, 1.0, 0.0, -50.0]],
        "night_vision" => [[0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 1.1, 0.0, 0.0, -50.0], [0.0, 0.0, 0.0, 0.0, 0.0]],
        "hypersaturated" => [[2.0, -1.0, 0.0, 0.0, 0.0], [-1.0, 2.0, 0.0, 0.0, 0.0], [0.0, -1.0, 2.0, 0.0, 0.0]],
        "x_ray" => [[0.0, 1.2, 0.0, 0.0, -100.0], [0.0, 2.0, 0.0, 0.0, -120.0], [0.0, 2.0, 0.0, 0.0, -120.0]],
        "color_5" => [[3.309, 0.609, 1.082, 0.2, 0.0], [0.309, 0.609, 0.082, 0.0, 0.0], [1.309, 0.609, 0.082, 0.0, 0.0]],
        "black_white_negative" => [[-0.5, -0.5, -0.5, 0.0, 255.0], [-0.5, -0.5, -0.5, 0.0, 255.0], [-0.5, -0.5, -0.5, 0.0, 255.0]],
        "blue" => [[0.5, 0.5, 0.5, 0.0, -255.0], [0.5, 0.5, 0.5, 0.0, -170.0], [0.5, 0.5, 0.5, 0.0, 0.0]],
        "red" => [[0.5, 0.5, 0.5, 0.0, 0.0], [0.5, 0.5, 0.5, 0.0, -170.0], [0.5, 0.5, 0.5, 0.0, -170.0]],
        "green" => [[0.5, 0.5, 0.5, 0.0, -170.0], [0.5, 0.5, 0.5, 0.0, 0.0], [0.5, 0.5, 0.5, 0.0, -170.0]],
        "green_2" => [[0.5, 0.5, 0.5, 0.0, 0.0], [0.5, 0.5, 0.5, 0.0, 90.0], [0.5, 0.5, 0.5, 0.0, 0.0]],
        "yellow" => [[1.0, 0.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 0.0]],
        _ => return None,
    })
}

fn overlay(name: &str) -> Option<Overlay> {
    Some(match name {
        "shadow_multiply_02" | "coffee_mpl" | "bluemood_mpl" | "rusty_mpl" | "drops_mpl" => {
            Overlay::Multiply
        }
        "hearts_hardlight_02"
        | "stars_hardlight_02"
        | "security_hardlight"
        | "alien_hrd"
        | "toxic_hrd"
        | "misty_hrd"
        | "shiny_hrd"
        | "glitter_hrd" => Overlay::HardLight,
        "texture_overlay" => Overlay::Add,
        "pinky_nrm" => Overlay::Over,
        "frame_gold" | "frame_gray_4" | "frame_black_2" | "frame_wood_2" | "finger_nrm" => {
            Overlay::Frame
        }
        _ => return None,
    })
}

/// Changes the colours of a photo, if that is what this filter does.
pub(crate) fn recolour(photo: &mut Picture, filter: &Filter) {
    let Some(mixture) = mixture(&filter.name.to_lowercase()) else {
        return;
    };
    let strength = single(f64::from(filter.strength)) / 255.0;
    let weakness = 1.0 - strength;
    for point in &mut photo.points {
        let [red, green, blue, _] = point.map(f32::from);
        let [new_red, new_green, new_blue] =
            mixture.map(|[of_red, of_green, of_blue, of_opacity, more]| {
                of_red * red + of_green * green + of_blue * blue + of_opacity * 255.0 + more
            });
        let mix = |old: f32, new: f32| byte(old * weakness + new * strength);
        *point = [
            mix(red, new_red),
            mix(green, new_green),
            mix(blue, new_blue),
            u8::MAX,
        ];
    }
}

/// Whether this filter lays a picture over a photo.
pub(crate) fn is_overlay(filter: &Filter) -> bool {
    overlay(&filter.name.to_lowercase()).is_some()
}

/// Lays the picture of a filter over a photo.
pub(crate) fn lay(photo: &mut Picture, filter: &Filter, picture: &Picture) {
    let Some(overlay) = overlay(&filter.name.to_lowercase()) else {
        return;
    };
    if overlay == Overlay::Frame {
        return photo.draw(picture, (0, 0), Ink::PLAIN);
    }
    let strength = single(f64::from(filter.strength)) / 255.0;
    let opacity = |alpha: u8| whole((f32::from(alpha) * strength).into()).min(255);
    if overlay == Overlay::Over {
        let points = picture
            .redrawn()
            .points
            .into_iter()
            .map(|[red, green, blue, alpha]| {
                let [alpha, ..] = opacity(alpha).to_le_bytes();
                [red, green, blue, alpha]
            });
        let picture = picture.with(points.collect());
        return photo.draw(&picture, (0, 0), Ink::PLAIN);
    }
    let blend = |below: u8, above: u8| {
        let (below, above) = (i32::from(below), i32::from(above));
        match overlay {
            Overlay::Multiply => (below * above).div_euclid(255),
            Overlay::HardLight if above < 128 => (2 * below * above).div_euclid(255),
            Overlay::HardLight => 255 - (2 * (255 - below) * (255 - above)).div_euclid(255),
            _ => (below + above).min(255),
        }
    };
    let rows = picture.rows().map(<[Pixel]>::to_vec);
    for (y, row) in (0..).zip(rows) {
        for (x, [red, green, blue, alpha]) in (0..).zip(row) {
            let Some(point) = photo.at_mut(x, y).filter(|_| alpha > 0) else {
                continue;
            };
            let share = single(crate::number::real(opacity(alpha))) / 255.0;
            let mix = |below: u8, above: u8| {
                let blend = single(f64::from(blend(below, above)));
                byte(f32::from(below) * (1.0 - share) + blend * share)
            };
            let [own_red, own_green, own_blue, _] = *point;
            *point = [
                mix(own_red, red),
                mix(own_green, green),
                mix(own_blue, blue),
                u8::MAX,
            ];
        }
    }
}
