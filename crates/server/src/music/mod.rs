//! Songs, and the discs they are on.

pub mod packet;
pub(crate) mod table;

use polaris_game::ItemId;

/// A song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// Its number.
    pub id: i32,
    /// The name that the shop and clients know it by.
    pub code: String,
    /// What it is called.
    pub name: String,
    /// Who made it.
    pub author: String,
    /// The notes, as clients read them.
    pub notes: String,
    /// How many seconds it lasts.
    pub lasts: i32,
}

impl Song {
    /// What is written on a disc with it, below who had it made and when.
    pub(crate) fn written(&self, signed: &str) -> String {
        format!("{signed}\n{}\n{}\n{}", self.lasts, self.name, self.id)
    }
}

/// All the songs there are.
#[derive(Debug, Clone, Default)]
pub struct Songs(Vec<Song>);

impl FromIterator<Song> for Songs {
    /// Where two go by the same code, the last counts.
    fn from_iter<I: IntoIterator<Item = Song>>(songs: I) -> Self {
        let mut all = Self::default();
        for song in songs {
            all.put(song);
        }
        all
    }
}

impl Songs {
    /// The song that goes by this code.
    #[must_use]
    pub fn of_code(&self, code: &str) -> Option<&Song> {
        self.0.iter().find(|song| song.code == code)
    }

    /// Puts a song with the others, or in the place of the one with its code.
    pub fn put(&mut self, song: Song) {
        match self.0.iter_mut().find(|other| other.code == song.code) {
            Some(other) => *other = song,
            None => self.0.push(song),
        }
    }

    /// Does away with the song of this number.
    pub fn remove(&mut self, id: i32) {
        self.0.retain(|song| song.id != id);
    }

    /// The song of this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Song> {
        self.0.iter().find(|song| song.id == id)
    }
}

/// The number of the song on a disc with this written on it, or zero.
#[must_use]
pub fn song_on(disc: &str) -> i32 {
    let number = disc.split('\n').nth(6);
    number.and_then(|number| number.parse().ok()).unwrap_or(0)
}

/// Where the music of a room stopped when it closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause {
    /// The jukebox of the room.
    pub jukebox: ItemId,
    /// The disc that played, and how many milliseconds along it was. `None` when none did.
    pub played: Option<(ItemId, u32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_says_which_song_is_on_it() {
        let song = |id, code: &str| Song {
            id,
            code: code.to_owned(),
            name: "Tune".to_owned(),
            author: "Ada".to_owned(),
            notes: String::new(),
            lasts: 90,
        };
        let songs: Songs = [song(1, "a"), song(2, "b"), song(3, "a")]
            .into_iter()
            .collect();
        assert_eq!(songs.of_code("a").map(|song| song.id), Some(3));
        assert_eq!(songs.get(1), None);
        let written = songs.get(2).map(|song| song.written("Ada\n1\n12\n2026"));
        let written = written.unwrap_or_default();
        assert_eq!(written, "Ada\n1\n12\n2026\n90\nTune\n2");
        assert_eq!(song_on(&written), 2);
        assert_eq!([song_on(""), song_on("a\nb\nc\nd\ne\nf\ng")], [0, 0]);
    }
}
