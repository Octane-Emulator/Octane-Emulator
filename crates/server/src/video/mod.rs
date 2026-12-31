//! Videos of `YouTube` for the screens in rooms.
//!
//! Which playlists there are for which screens is in the database. What is in them only `YouTube` knows, which is
//! asked with a key of the hotel's own. Without one no screen shows anything.

pub(crate) mod table;

mod duration;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use octane_game::{Playlist, Playlists, Video};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

use crate::reception::care::Secret;

const ADDRESS: &str = "https://youtube.googleapis.com/youtube/v3";
const PATIENCE: Duration = Duration::from_secs(15);
const PATIENCE_TO_CONNECT: Duration = Duration::from_secs(5);
/// How long it may take to read all playlists.
const PATIENCE_WITH_ALL: Duration = Duration::from_secs(60);
/// How many playlists are read at the same time.
const AT_ONCE: usize = 10;
/// How many videos are told at a time, which is as many as `YouTube` tells.
const PAGE: &str = "50";

/// Why a playlist is not known.
#[derive(Debug, Error)]
pub enum VideoError {
    /// The hotel has no key to ask with.
    #[error("there is no youtube.apikey")]
    NoKey,
    /// There is no such playlist.
    #[error("there is no such playlist")]
    NoSuchPlaylist,
    /// There is nothing in it that anybody may see.
    #[error("there are no videos in it")]
    NoVideos,
    /// `YouTube` could not be asked, or did not want to say.
    #[error("YouTube does not say: {0}")]
    Refused(#[from] ureq::Error),
    /// What it said is not what it should be.
    #[error("YouTube says something else: {0}")]
    Unreadable(#[from] serde_json::Error),
}

/// What there is to know of `YouTube`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YouTube {
    /// What the hotel asks it with.
    pub key: Secret,
    /// Where it is asked. No setting changes it.
    pub address: String,
}

impl Default for YouTube {
    fn default() -> Self {
        Self::new(Secret::default())
    }
}

#[derive(Deserialize)]
struct Page<T> {
    items: Vec<T>,
    #[serde(rename = "nextPageToken")]
    next: Option<String>,
}

#[derive(Deserialize)]
struct Described {
    snippet: Description,
}

#[derive(Deserialize)]
struct Description {
    title: String,
    description: String,
}

#[derive(Deserialize)]
struct Listed {
    snippet: ListedVideo,
    status: Status,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedVideo {
    resource_id: Resource,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resource {
    video_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    privacy_status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timed {
    id: String,
    content_details: Length,
}

#[derive(Deserialize)]
struct Length {
    duration: Option<String>,
}

impl YouTube {
    /// This one, where it always is.
    #[must_use]
    pub fn new(key: Secret) -> Self {
        Self {
            key,
            address: ADDRESS.to_owned(),
        }
    }

    /// Whether it can be asked at all.
    #[must_use]
    pub const fn has_key(&self) -> bool {
        !self.key.0.is_empty()
    }

    /// Asks what is in a playlist, which takes as long as `YouTube` does.
    ///
    /// # Errors
    ///
    /// [`VideoError`] when there is nothing in it, or that is not known.
    pub fn playlist(&self, id: &str) -> Result<Playlist, VideoError> {
        if !self.has_key() {
            return Err(VideoError::NoKey);
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_connect(Some(PATIENCE_TO_CONNECT))
            .timeout_global(Some(PATIENCE))
            .build()
            .into();
        let asked = [("part", "snippet"), ("id", id), ("maxResults", "1")];
        let found: Page<Described> = self.ask(&agent, "playlists", &asked)?;
        let about = found.items.into_iter().next();
        let about = about.ok_or(VideoError::NoSuchPlaylist)?.snippet;

        let mut videos = Vec::new();
        let mut next = None;
        loop {
            let mut asked = vec![
                ("part", "snippet,status"),
                ("playlistId", id),
                ("maxResults", PAGE),
            ];
            asked.extend(next.as_deref().map(|next| ("pageToken", next)));
            let page: Page<Listed> = self.ask(&agent, "playlistItems", &asked)?;
            // What has been taken away is still listed.
            let public = page.items.into_iter();
            let public = public.filter(|video| video.status.privacy_status == "public");
            let public: Vec<String> = public.map(|v| v.snippet.resource_id.video_id).collect();
            if !public.is_empty() {
                videos.extend(self.lengths(&agent, &public.join(","))?);
            }
            next = page.next;
            if next.is_none() {
                break;
            }
        }
        if videos.is_empty() {
            return Err(VideoError::NoVideos);
        }
        Ok(Playlist {
            id: id.to_owned(),
            name: about.title,
            description: about.description,
            videos,
        })
    }

    /// Some videos and how long they last. Those that do not last any time, such as what is live, are left out.
    fn lengths(&self, agent: &ureq::Agent, videos: &str) -> Result<Vec<Video>, VideoError> {
        let asked = [
            ("part", "contentDetails"),
            ("id", videos),
            ("maxResults", PAGE),
        ];
        let page: Page<Timed> = self.ask(agent, "videos", &asked)?;
        let videos = page.items.into_iter().filter_map(|video| {
            let lasts = duration::seconds(video.content_details.duration.as_deref()?)?;
            (lasts > 0).then_some(Video {
                id: video.id,
                lasts,
            })
        });
        Ok(videos.collect())
    }

    fn ask<T: DeserializeOwned>(
        &self,
        agent: &ureq::Agent,
        what: &str,
        asked: &[(&str, &str)],
    ) -> Result<Page<T>, VideoError> {
        let question = agent
            .get(format!("{}/{what}", self.address))
            .query_pairs(asked.iter().copied())
            .query("key", &self.key.0);
        let said = question.call()?.body_mut().read_to_string()?;
        Ok(serde_json::from_str(&said)?)
    }

    /// Asks what is in all of these playlists, each with the number of what it is for. Those that nothing is known of
    /// are left out. Those that `YouTube` does not say anything of now, or that nobody has got to after a minute, are as they are
    /// `known` if they are.
    #[must_use]
    pub fn playlists(&self, listed: Vec<(i32, String)>, known: &Playlists) -> Playlists {
        let until = Instant::now().checked_add(PATIENCE_WITH_ALL);
        let threads = listed.len().min(AT_ONCE);
        let found: Mutex<Vec<(usize, i32, Arc<Playlist>)>> = Mutex::default();
        let waiting = Mutex::new(listed.into_iter().enumerate());
        let keep = |place, number, playlist| {
            found
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((place, number, playlist));
        };
        let read = || {
            loop {
                let next = waiting
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .next();
                let Some((place, (number, id))) = next else {
                    return;
                };
                let is_late = until.is_some_and(|until| Instant::now() >= until);
                let asked = (!is_late).then(|| self.playlist(&id));
                let is_gone = matches!(
                    asked,
                    Some(Err(VideoError::NoSuchPlaylist | VideoError::NoVideos))
                );
                match asked {
                    Some(Ok(playlist)) => {
                        keep(place, number, Arc::new(playlist));
                        continue;
                    }
                    Some(Err(error)) => {
                        tracing::error!(playlist = %id, %error, "a playlist is not known");
                    }
                    None => tracing::error!(playlist = %id, "there was no time for a playlist"),
                }
                if let Some(before) = known.get(&id).filter(|_| !is_gone) {
                    keep(place, number, Arc::clone(before));
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(read);
            }
        });
        let mut found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
        found.sort_unstable_by_key(|&(place, ..)| place);
        let mut playlists = Playlists::default();
        for (_, number, playlist) in found {
            playlists.add(number, playlist);
        }
        playlists
    }
}
