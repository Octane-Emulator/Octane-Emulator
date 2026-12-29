//! Changing the client's files, and what goes with that in the database. It takes a while, and is not for the hotel's
//! own thread.

use std::sync::Arc;
use std::time::SystemTime;

use super::{Draft, Note, records::RefitRecords};
use crate::clothing::Clothing;
use crate::gamedata::names::without_odd_signs;
use crate::gamedata::{self, Added, Learned, Names, Reverted, Unwritten, Writer};
use crate::knowledge::{Lesson, Subject, listed};
use crate::store::{Store, StoreError};

/// Whoever changes a piece, and which.
#[derive(Debug, Clone)]
pub struct Task {
    /// Who.
    pub user: i32,
    /// The piece.
    pub item: i32,
    /// The same as the hotel knows it, if it does.
    pub piece: Option<gamedata::Piece>,
    /// Whoever writes in the files. Nothing if it is not known where they are.
    pub writer: Option<Writer>,
    /// The folder that new furniture goes into.
    pub tier: String,
    /// What furniture is called now, unless that does not matter.
    pub names: Option<Arc<Names>>,
}

/// What was done, for the hotel to go by.
#[derive(Debug, Default)]
pub struct Done {
    /// What the files say from now on.
    pub learned: Learned,
    /// The clothing there is, if there is more of it.
    pub clothing: Option<Clothing>,
    /// The furniture, if some of it is called otherwise.
    pub lesson: Option<Lesson>,
    /// Whether clients have to fetch the files again.
    pub is_all_new: bool,
    /// What whoever did it is told.
    pub said: String,
}

const NOT_FOUND: &str = "Item not found";

impl Task {
    fn name_of(&self, classname: &str, names: &Names) -> String {
        let name = self.names.as_ref().and_then(|_| names.name(classname));
        name.unwrap_or_default().to_owned()
    }

    /// The name of the piece and whoever writes, if both are known and something can be written.
    fn begin(&self, store: &dyn Store) -> Result<(String, &Writer), String> {
        let classname = store.classname(self.item).unwrap_or_else(|error| {
            tracing::warn!(item = self.item, %error, "it is not known what a piece is called");
            None
        });
        let classname = classname.ok_or(NOT_FOUND)?;
        let writer = self
            .writer
            .as_ref()
            .ok_or("Furnidata source not configured")?;
        if gamedata::is_fetched(&writer.source) {
            let why = "Furnidata is downloaded from a URL (items.furnidata.path): edit it on the web server";
            return Err(why.to_owned());
        }
        Ok((classname, writer))
    }

    fn note(&self, store: &dyn Store, note: Note) {
        let note = Note {
            user: self.user,
            // Now, and not when it was asked: it is held against when the file was put aside.
            at: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |since| {
                    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
                }),
            ..note
        };
        if let Err(error) = store.note_refit(&note) {
            tracing::error!(%error, "what somebody did with the client's files is not written down");
        }
    }
}

fn unwritten(error: &Unwritten) -> String {
    tracing::error!(%error, "nothing is written in the client's files");
    match error {
        Unwritten::Refused(why) => why.clone(),
        Unwritten::File(_) => "Write failed".to_owned(),
    }
}

/// Changes a piece in the files, or adds it.
///
/// # Errors
///
/// What whoever wanted it is told when it is not done.
pub fn edit(store: &dyn Store, task: &Task, draft: &Draft) -> Result<Done, String> {
    let (classname, writer) = task.begin(store)?;
    let names = task.names.clone().unwrap_or_default();
    let before = task.name_of(&classname, &names);

    let mut is_added = false;
    if draft.has_texts() {
        let (name, description) = (draft.name.as_deref(), draft.description.as_deref());
        let written = writer.write(&classname, name, description);
        if !written.map_err(|error| unwritten(&error))? {
            is_added = add(writer, task, draft)?;
            if !is_added {
                let again = writer.write(&classname, name, description);
                again.map_err(|error| unwritten(&error))?;
            }
        }
    }
    let mut is_all_new = false;
    if !draft.structure.is_empty() {
        let written = writer.write_structure(&classname, &draft.structure);
        is_all_new = written.map_err(|error| unwritten(&error))?;
        if !is_all_new && !draft.has_texts() {
            return Err("No furnidata entry carries those fields, or nothing changed".to_owned());
        }
    }

    let learned = Learned::read(&writer.source);
    let clothing = listed(store, &learned.clothing);
    let title = draft.name.as_deref().map(without_odd_signs);
    let lesson = title
        .as_deref()
        .and_then(|title| entitle(store, task.item, title));
    if draft.has_texts() {
        let description = draft.description.as_deref();
        task.note(
            store,
            Note {
                classname,
                action: if is_added { "create" } else { "edit" },
                after: title.unwrap_or_else(|| before.clone()),
                before,
                description: description.map(without_odd_signs).unwrap_or_default(),
                ..Note::default()
            },
        );
    }
    Ok(Done {
        learned,
        clothing,
        lesson,
        is_all_new,
        said: "Furnidata updated".to_owned(),
    })
}

/// Adds a piece to the files. Whether it was not there after all.
fn add(writer: &Writer, task: &Task, draft: &Draft) -> Result<bool, String> {
    let piece = task.piece.as_ref().ok_or(NOT_FOUND)?;
    let text = |text: &Option<String>| text.as_deref().map(without_odd_signs).unwrap_or_default();
    let entry = gamedata::written_out(piece, &text(&draft.name), &text(&draft.description));
    let added = writer.add(
        &piece.classname,
        piece.sprite,
        piece.mount,
        &entry,
        &task.tier,
    );
    match added {
        Added::Added => Ok(true),
        Added::Known => Ok(false),
        Added::NumberTaken => Err("Sprite id already used by another classname".to_owned()),
        Added::Failed => Err("Failed to create furnidata entry".to_owned()),
    }
}

/// The database calls a piece what the files do. Without that it still is what it is there.
fn entitle(store: &dyn Store, item: i32, title: &str) -> Option<Lesson> {
    let entitled = store.entitle_piece(item, title);
    let lesson = entitled.and_then(|()| Subject::Furniture.learn(store));
    lesson
        .inspect_err(
            |error| tracing::warn!(item, %error, "a piece is called otherwise in the database"),
        )
        .ok()
}

/// Takes the last change of a piece in the files back.
///
/// # Errors
///
/// What whoever wanted it is told when it is not done.
pub fn revert(store: &dyn Store, task: &Task) -> Result<Done, String> {
    let (classname, writer) = task.begin(store)?;
    let names = task.names.clone().unwrap_or_default();
    let before = task.name_of(&classname, &names);
    let mount = task.piece.as_ref().map(|piece| piece.mount);
    let added = |classname: &str| {
        store.piece_added_at(classname).unwrap_or_else(|error| {
            tracing::warn!(classname, %error, "it is not known whether a piece was added");
            None
        })
    };
    let reverted = writer.revert(&classname, mount, added);
    let said = match reverted.map_err(|error| unwritten(&error))? {
        Reverted::Reverted => "Furnidata reverted",
        Reverted::Removed => "Furnidata entry removed (it was not in the backup)",
        Reverted::NotFound => return Err("No furnidata entry or backup for this furni".to_owned()),
        Reverted::OtherNumber => {
            return Err("The backup holds this furni under another id: revert refused".to_owned());
        }
        Reverted::Nothing => {
            return Err("No backup holds an older value for this furni".to_owned());
        }
    };
    let learned = Learned::read(&writer.source);
    let clothing = listed(store, &learned.clothing);
    let after = task.name_of(&classname, &learned.names);
    task.note(
        store,
        Note {
            classname,
            action: "revert",
            before,
            after,
            ..Note::default()
        },
    );
    Ok(Done {
        learned,
        clothing,
        said: said.to_owned(),
        ..Done::default()
    })
}

/// Is rid of a piece in the database.
///
/// # Errors
///
/// [`StoreError`] when that cannot be done.
pub fn take_apart(
    store: &dyn Store,
    item: i32,
) -> Result<(super::Removal, Option<Lesson>), StoreError> {
    let removal = RefitRecords::remove_piece(store, item)?;
    let is_gone = removal == super::Removal::Gone;
    let lesson = is_gone
        .then(|| Subject::Furniture.learn(store))
        .transpose()?;
    Ok((removal, lesson))
}
