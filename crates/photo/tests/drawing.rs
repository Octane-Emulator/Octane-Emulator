//! Small photos of things whose looks are known.

#![expect(clippy::unwrap_used, reason = "a test may fail that way")]

use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use octane_badge::{Colour, Element, Elements};
use octane_photo::{
    Assets, Brief, Fetch, Fetching, Late, Limits, NotAPicture, NotAScene, Picture, Places, Scene,
};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const BEHIND: [u8; 4] = [1, 2, 3, 255];

const LIMITS: Limits = Limits {
    planes: 2,
    sprites: 3,
    filters: 1,
};

/// Drawings in a folder that goes when this does.
struct Hotel {
    folder: PathBuf,
    assets: Assets,
}

impl Drop for Hotel {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn png(width: u32, points: &[[u8; 4]]) -> Vec<u8> {
    let mut file = Vec::new();
    let height = u32::try_from(points.len()).unwrap().div_euclid(width);
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(points.as_flattened()).unwrap();
    writer.finish().unwrap();
    file
}

impl Hotel {
    /// One with a drawing called `flag`, which is red on the left and blue on the right.
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("octane-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("flag.png"), png(2, &[RED, BLUE])).unwrap();
        fs::write(folder.join("wall_texture.png"), png(1, &[[255; 4]])).unwrap();
        let assets = Assets::new(Places {
            sprites: Some(folder.clone()),
            kept: 1 << 20,
            longest: 1 << 20,
            ..Places::default()
        });
        assert!(assets.is_there());
        Self { folder, assets }
    }

    fn draw(&self, scene: &str, fetching: Option<Fetching<'_>>) -> Result<Picture, Late> {
        let until = Instant::now() + Duration::from_secs(20);
        self.draw_until(scene, fetching, until)
    }

    fn draw_until(
        &self,
        scene: &str,
        fetching: Option<Fetching<'_>>,
        until: Instant,
    ) -> Result<Picture, Late> {
        let brief = Brief {
            size: (4, 2),
            background: [1, 2, 3],
            wallpaper: "",
            largest_texture: 100,
            fetching,
            until,
        };
        let scene = Scene::read(scene, LIMITS).unwrap();
        scene.draw(&self.assets, &brief)
    }
}

#[test]
fn a_drawing_is_where_it_is_said_to_be() {
    let hotel = Hotel::new("place");
    let scene =
        r#"{"sprites":[{"name":"flag","x":1,"y":0},{"name":"flag","x":2,"y":1,"flipH":true}]}"#;
    let photo = hotel.draw(scene, None).unwrap();
    let rows = [[BEHIND, RED, BLUE, BEHIND], [BEHIND, BEHIND, BLUE, RED]];
    assert_eq!(photo.points, rows.as_flattened());
}

#[test]
fn what_is_nearer_covers_what_is_further_away() {
    let hotel = Hotel::new("depth");
    let scene = r#"{"sprites":[{"name":"flag","x":0,"y":0,"z":1},{"name":"flag","x":1,"y":0,"z":2}],
        "zoom":2,"filters":[{"name":"red","alpha":0}]}"#;
    let photo = hotel.draw(&scene.replace("zoom", "other"), None).unwrap();
    assert_eq!(photo.points.get(..4).unwrap(), [RED, BLUE, BLUE, BEHIND]);
    // Of four by two points, the two by one in the middle are shown twice as large.
    let photo = hotel.draw(scene, None).unwrap();
    assert_eq!(photo.points.get(..4).unwrap(), [BLUE; 4]);
}

#[test]
fn a_wall_is_in_its_colour_and_ends_where_its_corners_are() {
    let hotel = Hotel::new("wall");
    let scene = r#"{"planes":[{"color":255,"texCols":[{"assetNames":["wall_texture"]}],
        "cornerPoints":[{"x":1,"y":2},{"x":3,"y":2},{"x":1,"y":0},{"x":3,"y":0}]}]}"#;
    let photo = hotel.draw(scene, None).unwrap();
    assert_eq!(photo.points.get(..4).unwrap(), [BEHIND, BLUE, BLUE, BEHIND]);
}

/// Says what it was asked for, and has one picture.
#[derive(Default)]
struct Web {
    asked: RefCell<Vec<String>>,
}

impl Fetch for Web {
    fn fetch(&self, address: &str, _: Instant) -> Option<Vec<u8>> {
        self.asked.borrow_mut().push(address.to_owned());
        address.ends_with("flag.png").then(|| png(1, &[RED, RED]))
    }
}

#[test]
fn a_picture_from_elsewhere_is_asked_for_once_and_not_too_often() {
    let hotel = Hotel::new("web");
    let web = Web::default();
    let until = Instant::now() + Duration::from_secs(20);
    let fetching = |most| Fetching {
        by: &web,
        most,
        largest: 10,
        until,
    };
    let scene = r#"{"sprites":[{"name":"//x/flag.png","x":0,"y":0,"width":1,"height":1},
        {"name":"//x/flag.png","x":3,"y":0,"width":1,"height":2},
        {"name":"https://x/none.png","x":1,"y":0,"width":2,"height":1,"color":255}]}"#;
    let photo = hotel.draw(scene, Some(fetching(2))).unwrap();
    assert_eq!(
        web.asked.take(),
        ["http://x/flag.png", "https://x/none.png"]
    );
    // What is not there is a block in the colour it has on the whole.
    let rows = [[RED, BLUE, BLUE, RED], [BEHIND, BEHIND, BEHIND, RED]];
    assert_eq!(photo.points, rows.as_flattened());
    hotel.draw(scene, Some(fetching(1))).unwrap();
    assert_eq!(web.asked.take(), ["http://x/flag.png"]);
}

#[test]
fn the_badge_of_a_guild_is_drawn_from_what_the_hotel_has_now() {
    let hotel = Hotel::new("badge");
    let mut elements = Elements::default();
    let whole = octane_badge::Picture::new(39, 39, vec![[255; 4]; 39 * 39]);
    let element = Element {
        tinted: whole,
        plain: None,
    };
    elements.bases.insert(1, element);
    let scene = r#"{"sprites":[{"name":"group_badge:b001010","x":0,"y":0,"width":4,"height":2}]}"#;
    for (colour, looks) in [("ff0000", RED), ("0000ff", BLUE)] {
        elements.colours.insert(1, Colour::from_hex(colour));
        hotel.assets.learn_badges(elements.clone());
        assert_eq!(hotel.draw(scene, None).unwrap().points, [looks; 8]);
    }
    // A group from long ago has a code with a digit less.
    let old = scene.replace("b001010", "b01010");
    assert_eq!(hotel.draw(&old, None).unwrap().points, [BLUE; 8]);
}

/// A bundle with one drawing under each of these names, which is a single point of this colour.
fn bundle(colour: [u8; 4], drawings: &[&str]) -> Vec<u8> {
    let names = drawings.iter().map(|name| {
        format!(r#""{name}":{{"frame":{{"x":0,"y":0,"w":1,"h":1}},"sourceSize":{{"w":1,"h":1}}}}"#)
    });
    let names: Vec<String> = names.collect();
    let description = format!(r#"{{"spritesheet":{{"frames":{{{}}}}}}}"#, names.join(","));
    let mut file = 2_u16.to_be_bytes().to_vec();
    for (name, bytes) in [
        ("it.json", description.into_bytes()),
        ("it.png", png(1, &[colour])),
    ] {
        let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(&bytes).unwrap();
        let packed = packed.finish().unwrap();
        file.extend(u16::try_from(name.len()).unwrap().to_be_bytes());
        file.extend(name.as_bytes());
        file.extend(u32::try_from(packed.len()).unwrap().to_be_bytes());
        file.extend(packed);
    }
    file
}

#[test]
fn the_back_of_the_hair_is_found_where_the_front_is() {
    let mut hotel = Hotel::new("hair");
    let folder = &hotel.folder;
    // Some bundles have a copy of what is another's, which is only taken when the map has nothing better.
    let hat = bundle(BLUE, &["h_std_ha_7_2_0", "h_std_hr_7_2_0"]);
    fs::write(folder.join("hat.nitro"), hat).unwrap();
    let both = ["h_std_hr_7_2_0", "h_std_hrb_7_2_0"];
    fs::write(folder.join("hair.nitro"), bundle(RED, &both)).unwrap();
    // Maps of hotels name the front alone for many: whoever has that has all of it.
    let map = r#"{"libraries":[{"id":"hat","parts":[{"id":7,"type":"ha"}]},
        {"id":"hair","parts":[{"id":7,"type":"hr"}]}]}"#;
    fs::write(folder.join("map.json"), map).unwrap();
    hotel.assets = Assets::new(Places {
        figures: Some(folder.clone()),
        figure_map: Some(folder.join("map.json")),
        kept: 1 << 20,
        longest: 1 << 20,
        ..Places::default()
    });
    let scene = r#"{"sprites":[{"name":"h_std_hrb_7_2_0","x":0,"y":0},{"name":"h_std_hr_7_2_0","x":2,"y":0},
        {"name":"h_std_hrb_8_2_0","x":3,"y":0}]}"#;
    let photo = hotel.draw(scene, None).unwrap();
    assert_eq!(photo.points.get(..4).unwrap(), [RED, BEHIND, RED, BEHIND]);
}

#[test]
fn clothes_that_come_while_the_hotel_is_open_are_on_photos() {
    let mut hotel = Hotel::new("clothes");
    let folder = &hotel.folder;
    let map = folder.join("map.json");
    fs::write(folder.join("old.nitro"), bundle(BLUE, &["h_std_ch_1_2_0"])).unwrap();
    let old = r#"{"id":"old","parts":[{"id":1,"type":"ch"}]}"#;
    fs::write(&map, format!(r#"{{"libraries":[{old}]}}"#)).unwrap();
    hotel.assets = Assets::new(Places {
        figures: Some(folder.clone()),
        figure_map: Some(map.clone()),
        kept: 1 << 20,
        longest: 1 << 20,
        ..Places::default()
    });
    let shirt = |number: i32| {
        let scene = format!(r#"{{"sprites":[{{"name":"h_std_ch_{number}_2_0","x":0,"y":0}}]}}"#);
        hotel.draw(&scene, None).unwrap().points.first().copied()
    };
    assert_eq!(shirt(1), Some(BLUE));
    fs::write(folder.join("new.nitro"), bundle(RED, &["h_std_ch_2_2_0"])).unwrap();
    let new = r#"{"id":"new","parts":[{"id":2,"type":"ch"}]}"#;
    fs::write(&map, format!(r#"{{"libraries":[{old},{new}]}}"#)).unwrap();
    assert_eq!(shirt(2), Some(RED));
}

#[test]
fn there_is_no_photo_when_the_time_is_up() {
    let hotel = Hotel::new("late");
    let scene = r#"{"sprites":[{"name":"flag","x":0,"y":0}]}"#;
    let past = Instant::now();
    std::thread::sleep(Duration::from_millis(2));
    assert_eq!(hotel.draw_until(scene, None, past), Err(Late));
}

#[test]
fn a_scene_is_read_as_clients_may_write_it() {
    let read = |scene: &str| Scene::read(scene, LIMITS);
    let plain = read(r#"{"roomid":7,"zoom":2,"timestamp":9}"#).unwrap();
    assert_eq!((plain.room, plain.zoom, plain.time), (7, 2, 9));
    assert_eq!(
        read(r#"{"roomid":"7","zoom":2.0,"timestamp":"9","new":[]}"#),
        Ok(plain)
    );
    for scene in [
        "",
        "[]",
        "{",
        r#"{"roomid":-1}"#,
        r#"{"roomid":1.5}"#,
        r#"{"roomid":[]}"#,
        r#"{"planes":{}}"#,
        r#"{"sprites":[1]}"#,
        r#"{"sprites":[{"x":"a"}]}"#,
    ] {
        assert_eq!(read(scene), Err(NotAScene::Malformed), "{scene}");
    }
    let many = read(r#"{"sprites":[{},{},{},{}]}"#);
    assert_eq!(many, Err(NotAScene::TooMany("sprites")));
}

#[test]
fn a_gif_is_as_large_as_it_says_and_not_as_what_is_in_it() {
    let mut file = Vec::new();
    let mut encoder = gif::Encoder::new(&mut file, 3, 2, &[255, 0, 0, 0, 0, 255]).unwrap();
    let mut frame = gif::Frame::from_indexed_pixels(2, 1, vec![0, 1], None);
    (frame.left, frame.top) = (1, 1);
    encoder.write_frame(&frame).unwrap();
    drop(encoder);
    let picture = Picture::read(&file, |_, _| true).unwrap();
    assert_eq!((picture.width, picture.height), (3, 2));
    let rows = [[[0; 4]; 3], [[0; 4], RED, BLUE]];
    assert_eq!(picture.points, rows.as_flattened());
    let refused = Picture::read(&file, |width, _| width < 3);
    assert!(matches!(refused, Err(NotAPicture::Size(3, 2))));
}

#[test]
fn pictures_are_read_of_three_kinds_and_not_when_they_are_too_large() {
    let mut moving = Vec::new();
    let mut encoder = gif::Encoder::new(&mut moving, 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
    for points in [vec![0, 1], vec![1, 1]] {
        let frame = gif::Frame::from_indexed_pixels(2, 1, points, None);
        encoder.write_frame(&frame).unwrap();
    }
    drop(encoder);
    let read = |file: &[u8]| Picture::read(file, |_, _| true).unwrap();
    assert_eq!(read(&moving).points, [RED, BLUE]);
    assert_eq!(read(&png(2, &[RED, BLUE])).points, [RED, BLUE]);
    for (file, size, looks) in [
        (
            "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wAARCAAFAAkDASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD53ooornP9MD//2Q==",
            (9, 5),
            [200, 40, 90],
        ),
        (
            "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/wAALCAACAAMBAREA/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/9oACAEBAAA/APhev//Z",
            (3, 2),
            [70; 3],
        ),
    ] {
        let file = STANDARD.decode(file).unwrap();
        let picture = read(&file);
        assert_eq!((picture.width, picture.height), size);
        for [red, green, blue, opacity] in picture.points {
            let is_near = |(own, right): (u8, u8)| own.abs_diff(right) <= 2;
            assert!([red, green, blue].into_iter().zip(looks).all(is_near));
            assert_eq!(opacity, 255);
        }
        let refused = Picture::read(&file, |width, _| width < 3);
        assert!(matches!(refused, Err(NotAPicture::Size(..))));
    }
    assert!(matches!(
        Picture::read(b"BM", |_, _| true),
        Err(NotAPicture::Unknown)
    ));
}
