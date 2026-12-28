//! Photos of made-up rooms, held to what the emulator's own camera drew of them.

#![expect(clippy::unwrap_used, reason = "a test may fail that way")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use polaris_photo::{Assets, Brief, Limits, Picture, Places, Scene, is_sealed};

const LIMITS: Limits = Limits {
    planes: 64,
    sprites: 1024,
    filters: 16,
};

/// A folder with the drawings, which goes when this does.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn put(&self, name: &str, file: &[u8]) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }

    fn assets(&self) -> Assets {
        let at = |name: &str| Some(self.0.join(name));
        let places = Places {
            sprites: at("sprites"),
            overlays: at("overlays"),
            furniture: at("furni"),
            figures: at("figure"),
            figure_map: at("figuremap.json"),
            effects: at("effects"),
            effect_map: at("effectmap.json"),
            pets: at("pets"),
            room: at("room.nitro"),
            wall_colours: at("walls.properties"),
            kept: 128 << 20,
            longest: 64 << 20,
        };
        Assets::new(places)
    }
}

fn sum(picture: &Picture) -> String {
    let mut sum = flate2::Crc::new();
    sum.update(picture.points.as_flattened());
    format!("{:08x}", sum.sum())
}

/// Where a photo is not what the emulator drew, if its photos are at hand.
fn differing(name: usize, picture: &Picture) -> String {
    let Ok(folder) = std::env::var("POLARIS_PHOTOS") else {
        return String::new();
    };
    let file = fs::read(Path::new(&folder).join(format!("java{name}.png"))).unwrap();
    let other = Picture::read(&file, |_, _| true).unwrap();
    let points = picture.points.iter().zip(&other.points).enumerate();
    let wrong: Vec<_> = points.filter(|(_, (own, other))| own != other).collect();
    format!("{} points, {:?}", wrong.len(), wrong.first())
}

#[test]
#[ignore = "scenes.txt is still to be put into tests/golden by hand"]
fn photos_are_what_the_emulator_draws() {
    let path = std::env::var("POLARIS_SCENES_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/scenes.txt").into());
    let golden = fs::read_to_string(path).unwrap();
    let folder = std::env::temp_dir().join(format!("polaris-scenes-{}", std::process::id()));
    let folder = Folder(folder);
    let lines: Vec<Vec<&str>> = golden
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();
    for line in &lines {
        if let ["file", name, file] = line[..] {
            folder.put(name, &STANDARD.decode(file).unwrap());
        }
    }
    let assets = folder.assets();
    assert!(assets.is_there());
    let mut wrong = Vec::new();
    let mut count = 0;
    for line in &lines {
        let ["scene", size, background, wallpaper, text, right] = line[..] else {
            continue;
        };
        assert!(is_sealed(text, 7), "{text}");
        let scene = Scene::read(text, LIMITS).unwrap();
        let size = size.parse().unwrap();
        let [_, red, green, blue] = background.parse::<i32>().unwrap().to_be_bytes();
        let brief = Brief {
            size: (size, size),
            background: [red, green, blue],
            wallpaper,
            largest_texture: 1 << 20,
            fetching: None,
            until: Instant::now() + Duration::from_secs(60),
        };
        let picture = scene.draw(&assets, &brief).unwrap();
        if sum(&picture) != right {
            wrong.push(format!("{count}: {}", differing(count, &picture)));
        }
        count += 1;
    }
    assert!(
        wrong.is_empty(),
        "{} of {count} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
