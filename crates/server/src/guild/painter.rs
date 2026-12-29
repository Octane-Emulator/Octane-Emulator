//! Pictures of the badges of groups, put where a website gives them to clients.
//!
//! One thread draws them, one after the other. A badge that has its picture is not drawn again, so whoever puts
//! other parts in throws the pictures away. The hotel's thread only ever says what is to be drawn.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::Builder;

use polaris_badge::{BadgeCode, Elements, SIZE};

use super::badge::{Parts, is_badge};
use crate::camera::darkroom::elements;
use crate::camera::picture::{Picture, PictureError, write};

/// How a hotel draws the badges of its groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PainterCare {
    /// Whether it does.
    pub is_on: bool,
    /// The folder with the pictures of what they are made of.
    pub parts: String,
    /// The folder they are put in.
    pub folder: String,
    /// How many wait to be drawn at most.
    pub queue: usize,
    /// Whether those that have no picture yet are drawn as the hotel opens, and as it has other parts.
    pub fills_in: bool,
}

impl Default for PainterCare {
    fn default() -> Self {
        Self {
            is_on: false,
            parts: String::new(),
            folder: String::new(),
            queue: 500,
            fills_in: true,
        }
    }
}

/// What there is to draw.
#[derive(Debug, Default)]
struct Work {
    /// What somebody has just made.
    new: VecDeque<String>,
    /// Those there have long been, which wait for those.
    old: VecDeque<String>,
    /// Which wait among the new.
    waiting: HashSet<String>,
    /// What badges are made of, if that is otherwise since the last was drawn.
    parts: Option<Parts>,
    is_over: bool,
}

#[derive(Debug, Default)]
struct Easel {
    work: Mutex<Work>,
    has_more: Condvar,
}

impl Easel {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whoever draws them, if anybody does.
#[derive(Debug, Default)]
pub struct Painter {
    easel: Option<Arc<Easel>>,
    folder: PathBuf,
    most: usize,
    fills_in: bool,
}

impl Painter {
    /// Has somebody draw badges of these parts, if the hotel wants that and says where everything is.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub fn open(care: &PainterCare, parts: &Parts) -> std::io::Result<Self> {
        if !care.is_on {
            return Ok(Self::default());
        }
        let source = PathBuf::from(care.parts.trim());
        if source.as_os_str().is_empty() || !source.is_dir() {
            tracing::error!(
                folder = care.parts,
                "no badges are drawn, as there is no such folder (imager.location.badgeparts)"
            );
            return Ok(Self::default());
        }
        let painter = Self {
            easel: Some(Arc::default()),
            folder: PathBuf::from(care.folder.trim()),
            most: care.queue.max(1),
            fills_in: care.fills_in,
        };
        painter.learn(parts.clone());
        if let Some(easel) = painter.easel.clone() {
            let folder = painter.folder.clone();
            Builder::new()
                .name("painter".to_owned())
                .spawn(move || paint_all(&easel, &source, &folder))?;
        }
        Ok(painter)
    }

    /// Whether badges that have no picture are to be drawn.
    #[must_use]
    pub fn fills_in(&self) -> bool {
        self.fills_in && self.easel.is_some() && self.is_ready()
    }

    /// Badges are made of this from now on.
    pub fn learn(&self, parts: Parts) {
        if let Some(easel) = &self.easel {
            easel.work().parts = Some(parts);
        }
    }

    /// Has a badge drawn that somebody has just made. When too many wait it is left to the client.
    pub fn draw(&self, badge: &str) {
        let Some(easel) = self.easel.as_ref().filter(|_| self.is_ready()) else {
            return;
        };
        let mut work = easel.work();
        if work.waiting.contains(badge) {
            return;
        }
        if work.new.len() >= self.most {
            tracing::warn!(badge, "too many badges wait to be drawn");
            return;
        }
        work.waiting.insert(badge.to_owned());
        work.new.push_back(badge.to_owned());
        easel.has_more.notify_one();
    }

    /// Has all of these drawn that have no picture, whenever there is nothing else to draw.
    pub fn fill_in(&self, badges: Vec<String>) {
        if let Some(easel) = &self.easel {
            easel.work().old = badges.into();
            easel.has_more.notify_one();
        }
    }

    fn is_ready(&self) -> bool {
        let is_there = !self.folder.as_os_str().is_empty() && self.folder.is_dir();
        if !is_there {
            tracing::error!(
                folder = %self.folder.display(),
                "no badge is drawn, as there is no such folder (imager.location.output.badges)"
            );
        }
        is_there
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        if let Some(easel) = &self.easel {
            easel.work().is_over = true;
            easel.has_more.notify_one();
        }
    }
}

/// Draws whatever there is, until the hotel is closed.
fn paint_all(easel: &Easel, source: &Path, folder: &Path) {
    let mut parts = Parts::default();
    let mut known = Elements::default();
    loop {
        let mut work = easel.work();
        let badge = loop {
            if work.is_over {
                return;
            }
            if let Some(badge) = work.new.pop_front() {
                work.waiting.remove(&badge);
                break badge;
            }
            if let Some(badge) = work.old.pop_front() {
                break badge;
            }
            work = easel
                .has_more
                .wait(work)
                .unwrap_or_else(PoisonError::into_inner);
        };
        let new = work.parts.take();
        drop(work);
        if let Some(new) = new {
            known = elements(&new, source);
            parts = new;
        }
        match paint(&badge, (&parts, &known), folder) {
            Ok(true) => {}
            Ok(false) => tracing::warn!(badge, "this badge cannot be drawn"),
            Err(error) => tracing::error!(badge, %error, "a badge is not where it belongs"),
        }
    }
}

/// Draws one, unless it has its picture. Whether it has one now.
fn paint(
    badge: &str,
    (parts, elements): (&Parts, &Elements),
    folder: &Path,
) -> Result<bool, PictureError> {
    // What is no badge could lead out of the folder.
    let Some(code) = badge
        .parse::<BadgeCode>()
        .ok()
        .filter(|_| is_badge(badge, parts))
    else {
        return Ok(false);
    };
    let file = folder.join(format!("{badge}.png"));
    if file.is_file() {
        return Ok(true);
    }
    let Some(picture) = elements.draw(&code) else {
        return Ok(false);
    };
    let side = u32::try_from(SIZE).unwrap_or_default();
    let picture = Picture {
        width: side,
        height: side,
        points: picture.pixels().to_vec(),
    };
    // Nobody is given half of it.
    let aside = folder.join(format!(".{badge}.tmp"));
    let done = write(&picture, &aside).and_then(|()| Ok(fs::rename(&aside, &file)?));
    if done.is_err() {
        // There may be nothing to take away.
        let _ = fs::remove_file(&aside);
    }
    done.map(|()| true)
}
