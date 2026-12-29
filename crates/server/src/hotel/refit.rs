//! Changing furniture: who may, and what the hotel and its clients become of it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use polaris_game::furniture::Hues;
use polaris_net::ConnectionId;

use super::housekeeping::later;
use super::{Hotel, Message, Moment};
use crate::clothing::Clothing;
use crate::furniture::Article;
use crate::gamedata::{
    self, Gamedata, Index, Learned, Lookup, Names, Usual, Watcher, look_up, small,
};
use crate::house::House;
use crate::knowledge::{Lesson, Subject, listed};
use crate::refit::{
    Done, Draft, Import, Imports, Odd, Removal, Search, Task, behaviours, changes, edit,
    is_address, packet, revert, take_apart,
};
use crate::session::RefitRequest;
use crate::shop::in_open_map_order;
use crate::store::Store;

/// The key at the desk for all of it, so that one change waits for the other.
const FURNITURE: u64 = u64::MAX - 8;

/// What somebody needs to be allowed.
const PERMISSION: &str = "acc_catalogfurni";

/// How long somebody has to wait before they change the files again.
const BETWEEN_EDITS: Duration = Duration::from_secs(1);

const ODD_PIECE: &str = "Invalid item ID";
const NOT_FOUND: &str = "Item not found";

/// What the hotel knows of the files that clients fetch.
#[derive(Debug, Default)]
pub(super) struct Archive {
    source: Option<PathBuf>,
    downloads: gamedata::Downloads,
    index: Index,
    names: Arc<Names>,
    /// Whether people are told of furniture by those names.
    gives_names: bool,
    usual: Usual,
    /// The colour of what has one, by its name in small letters.
    colours: Arc<HashMap<String, [u8; 3]>>,
    /// The same as rooms know it.
    pub(super) hues: Hues,
    imports: Imports,
    /// When somebody last changed them.
    edited_at: HashMap<i32, Instant>,
    /// Whoever notices when somebody else does.
    _watcher: Watcher,
}

impl Archive {
    pub(super) fn open(
        known: Gamedata,
        house: &House,
        inbox: &Sender<Message>,
    ) -> std::io::Result<Self> {
        let care = &house.gamedata;
        let usual = house.drawings.usual.clone();
        usual.learn(known.learned.ways);
        let watcher = match known.source.clone().filter(|_| care.is_watched) {
            None => Watcher::default(),
            Some(source) => {
                let inbox = inbox.clone();
                Watcher::open(source, (care.settles_in, care.quiet), move |learned| {
                    // The hotel may have closed since.
                    drop(inbox.send(later(move |hotel, _| hotel.notice_gamedata(learned))));
                })?
            }
        };
        Ok(Self {
            source: known.source,
            downloads: known.downloads,
            names: known.learned.names,
            colours: known.learned.colours,
            gives_names: care.gives_names,
            usual,
            _watcher: watcher,
            ..Self::default()
        })
    }
}

impl Hotel {
    /// What people call a piece: as clients do, or as the database does.
    pub(super) fn called(&self, article: &Article) -> String {
        let name = self.archive.names.name(&article.definition.name);
        let name = name
            .filter(|name| self.archive.gives_names && !crate::soundboard::folder::is_blank(name));
        name.unwrap_or(&article.title).to_owned()
    }

    /// Somebody has changed the files, and nobody in the hotel did.
    fn notice_gamedata(&mut self, learned: Learned) {
        let clothing = learned.clothing.clone();
        self.learn_gamedata(learned, false);
        self.ask_then(
            FURNITURE,
            move |store| Ok(listed(store, &clothing)),
            |hotel, clothing, _| hotel.wear(clothing.ok().flatten()),
        );
    }

    fn wear(&mut self, clothing: Option<Clothing>) {
        if let Some(clothing) = clothing {
            self.clothing = clothing;
        }
    }

    /// Has the rooms know which furniture comes in which colours, and what of that can be had on loan.
    pub(super) fn mix_colours(&self) {
        let catalogue = &self.catalogue;
        let articles = catalogue.articles();
        let colours = articles.iter().filter_map(|piece| {
            let colour = self.archive.colours.get(&small(&piece.name)?)?;
            Some((piece.id, *colour))
        });
        // The emulator goes through all furniture in this order, and takes the first of two that are as near.
        let all = in_open_map_order(articles.iter().map(|piece| piece.id));
        let lent = all.into_iter().filter(|&id| self.shop.is_lent(id));
        let lent = lent.filter_map(|id| articles.get(id).map(Arc::clone));
        self.archive.hues.learn(colours.collect(), lent);
    }

    /// The files say this from now on, which clients are told if anything is called otherwise.
    fn learn_gamedata(&mut self, learned: Learned, is_all_new: bool) {
        let renamed = learned.names.since(&self.archive.names);
        self.archive.names = learned.names;
        self.archive.usual.learn(learned.ways);
        self.archive.colours = learned.colours;
        self.mix_colours();
        if !is_all_new && renamed.is_empty() {
            return;
        }
        let packet = if is_all_new || renamed.len() > self.house.gamedata.most_told {
            gamedata::packet::all_is_new()
        } else {
            gamedata::packet::renamed(&renamed)
        };
        match packet {
            Ok(packet) => {
                for id in self.everybody() {
                    self.tell(id, Ok(packet.clone()));
                }
            }
            Err(error) => tracing::error!(%error, "nobody is told what furniture is called"),
        }
    }

    /// Somebody would like to change furniture, or know something of it.
    pub(super) fn attend_refit(&mut self, id: ConnectionId, request: RefitRequest, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if !guest.account.rank.holds(PERMISSION) {
            return self.refuse_refit(id, "No permission");
        }
        match request {
            RefitRequest::Search {
                text,
                sort,
                page,
                order,
            } => {
                let page = page.max(1);
                let mut search = Search::new(&text, sort, page, order);
                search.called = self.archive.names.like(&search.text);
                self.search_furniture(id, search, page);
            }
            RefitRequest::Behaviours => self.tell(id, packet::behaviours(behaviours())),
            RefitRequest::BySprite(sprite) if sprite <= 0 => {
                self.refuse_refit(id, "Invalid sprite ID");
            }
            RefitRequest::BySprite(sprite) => self.look_at_piece(id, Whom::Sprite(sprite)),
            RefitRequest::Edit(piece, text) => self.edit_piece(id, piece, &text, now),
            RefitRequest::Details(piece)
            | RefitRequest::Change(piece, _)
            | RefitRequest::Remove(piece)
            | RefitRequest::Revert(piece)
            | RefitRequest::Import(piece)
                if piece <= 0 =>
            {
                self.refuse_refit(id, ODD_PIECE);
            }
            RefitRequest::Details(piece) => self.look_at_piece(id, Whom::Piece(piece)),
            RefitRequest::Change(piece, text) => self.change_piece(id, piece, &text),
            RefitRequest::Remove(piece) => self.remove_piece(id, piece),
            RefitRequest::Revert(piece) => {
                let Some(task) = self.task(id, piece) else {
                    return;
                };
                self.work_on_files(id, piece, move |store| revert(store, &task));
            }
            RefitRequest::Import(piece) => self.import_names(id, piece),
        }
    }

    fn refuse_refit(&self, id: ConnectionId, why: &str) {
        self.tell(id, packet::result(false, why, None));
    }

    fn search_furniture(&self, id: ConnectionId, search: Search, page: i32) {
        self.ask_then(
            FURNITURE,
            move |store| store.search_furniture(&search),
            move |hotel, found, _| match found {
                Ok((pieces, total)) => hotel.tell(id, packet::found(&pieces, total, page)),
                Err(error) => tracing::error!(%error, "furniture cannot be looked for"),
            },
        );
    }

    fn look_at_piece(&self, id: ConnectionId, whom: Whom) {
        let care = self.house.gamedata.clone();
        let (downloads, index) = (self.archive.downloads.clone(), self.archive.index.clone());
        let question = move |store: &dyn Store| {
            let piece = match whom {
                Whom::Piece(piece) => piece,
                Whom::Sprite(sprite) => match store.piece_with_sprite(sprite)?.filter(|&id| id > 0)
                {
                    Some(piece) => piece,
                    None => return Ok(Err(format!("No item found with sprite_id: {sprite}"))),
                },
            };
            let Some(dossier) = store.piece_dossier(piece)? else {
                return Ok(Err(format!("{NOT_FOUND}: {piece}")));
            };
            let source = gamedata::find(&care, &downloads);
            let lookup: Lookup = look_up(&source, &index, piece, Some(&dossier.piece.name));
            Ok(Ok((dossier, lookup)))
        };
        self.ask_then(FURNITURE, question, move |hotel, found, _| match found {
            Ok(Ok((dossier, lookup))) => hotel.tell(id, packet::dossier(&dossier, &lookup)),
            Ok(Err(why)) => hotel.refuse_refit(id, &why),
            Err(error) => tracing::error!(%error, "a piece cannot be looked at"),
        });
    }

    fn change_piece(&self, id: ConnectionId, piece: i32, text: &str) {
        let changes = match changes(text, behaviours()) {
            Ok(changes) => changes,
            Err(Odd::Told(why)) => return self.refuse_refit(id, &why),
            Err(Odd::Unheard) => return,
        };
        let question = move |store: &dyn Store| {
            let is_there = store.refit_piece(piece, &changes)?;
            is_there
                .then(|| Subject::Furniture.learn(store))
                .transpose()
        };
        self.ask_then(
            FURNITURE,
            question,
            move |hotel, answer, now| match answer {
                Ok(None) => hotel.refuse_refit(id, &format!("{NOT_FOUND}: {piece}")),
                Ok(Some(lesson)) => {
                    hotel.take_in_furniture(Some(lesson), now);
                    hotel.tell(id, packet::result(true, "Item updated", Some(piece)));
                }
                Err(error) => tracing::error!(piece, %error, "a piece is not changed"),
            },
        );
    }

    fn remove_piece(&self, id: ConnectionId, piece: i32) {
        self.ask_then(
            FURNITURE,
            move |store| take_apart(store, piece),
            move |hotel, answer, now| {
                let (removal, lesson) = match answer {
                    Ok(answer) => answer,
                    Err(error) => {
                        return tracing::error!(piece, %error, "a piece is not removed");
                    }
                };
                hotel.take_in_furniture(lesson, now);
                let why = match removal {
                    Removal::Gone => {
                        return hotel.tell(id, packet::result(true, "Item deleted", None));
                    }
                    Removal::NotFound => format!("{NOT_FOUND}: {piece}"),
                    Removal::InUse(copies) => {
                        format!("Cannot delete: {copies} instances exist in the game")
                    }
                    Removal::Offered(offers) => {
                        format!("Cannot delete: item is referenced by {offers} catalog entries")
                    }
                };
                hotel.refuse_refit(id, &why);
            },
        );
    }

    fn take_in_furniture(&mut self, lesson: Option<Lesson>, now: Moment) {
        if let Some(lesson) = lesson {
            self.go_by(lesson, now);
        }
    }

    fn edit_piece(&mut self, id: ConnectionId, piece: i32, text: &str, now: Moment) {
        let Some(user) = self.guest(id).map(|guest| guest.account.id) else {
            return;
        };
        let last = self.archive.edited_at.get(&user);
        if last.is_some_and(|&last| now.instant.duration_since(last) < BETWEEN_EDITS) {
            return self.refuse_refit(id, "Too many requests");
        }
        self.archive.edited_at.insert(user, now.instant);
        let draft = match Draft::read(piece, text) {
            Ok(draft) => draft,
            Err(Odd::Told(why)) => return self.refuse_refit(id, &why),
            Err(Odd::Unheard) => return,
        };
        if let Some(task) = self.task(id, piece) {
            self.work_on_files(id, piece, move |store| edit(store, &task, &draft));
        }
    }

    /// Everything that is needed to work on a piece in the files.
    fn task(&self, id: ConnectionId, item: i32) -> Option<Task> {
        let archive = &self.archive;
        let care = &self.house.gamedata;
        let piece = self.catalogue.article(item).map(|article| {
            let definition = &article.definition;
            gamedata::Piece {
                sprite: definition.sprite,
                classname: definition.name.clone(),
                title: article.title.clone(),
                mount: definition.mount,
                width: definition.width.into(),
                length: definition.length.into(),
                details: article.details.clone(),
                is_walked_on: definition.allows_walking,
                is_sat_on: definition.allows_sitting,
                is_lain_on: definition.allows_lying,
            }
        });
        Some(Task {
            user: self.guest(id)?.account.id,
            item,
            piece,
            writer: archive.source.clone().map(|source| care.writer(source)),
            tier: care.tier.clone(),
            names: archive.gives_names.then(|| Arc::clone(&archive.names)),
        })
    }

    fn work_on_files(
        &self,
        id: ConnectionId,
        piece: i32,
        work: impl FnOnce(&dyn Store) -> Result<Done, String> + Send + 'static,
    ) {
        self.ask_then(
            FURNITURE,
            move |store| Ok(work(store)),
            move |hotel, done, now| match done {
                Ok(Ok(done)) => {
                    hotel.learn_gamedata(done.learned, done.is_all_new);
                    hotel.wear(done.clothing);
                    hotel.take_in_furniture(done.lesson, now);
                    hotel.tell(id, packet::result(true, &done.said, Some(piece)));
                }
                Ok(Err(why)) => hotel.refuse_refit(id, &why),
                Err(error) => tracing::error!(piece, %error, "nobody has worked on the files"),
            },
        );
    }

    fn import_names(&self, id: ConnectionId, piece: i32) {
        self.ask_then(
            FURNITURE,
            move |store| store.classname(piece),
            move |hotel, classname, _| {
                let Some(classname) = classname.ok().flatten() else {
                    return hotel.refuse_refit(id, NOT_FOUND);
                };
                let care = &hotel.house.gamedata;
                if !is_address(&care.import) {
                    return hotel.refuse_refit(id, "Import source not configured");
                }
                let (address, keeps) = (care.import.clone(), care.import_keeps);
                let (inbox, imports) = (hotel.inbox.clone(), hotel.archive.imports.clone());
                let find = move || {
                    let found = imports.find(&address, keeps, &classname);
                    // The hotel may have closed since.
                    drop(inbox.send(later(move |hotel, _| {
                        hotel.tell_imported(id, &found, &classname);
                    })));
                };
                let started = std::thread::Builder::new()
                    .name("import".to_owned())
                    .spawn(find);
                if let Err(error) = started {
                    tracing::error!(%error, "nobody can fetch the names of the real hotel");
                }
            },
        );
    }

    fn tell_imported(&self, id: ConnectionId, found: &Import, classname: &str) {
        let found = match found {
            Import::Found(name, description) => Some((name.as_str(), description.as_str())),
            Import::NotFound => None,
            Import::Nothing => {
                return self.refuse_refit(id, "Could not fetch Habbo furnidata");
            }
            Import::Odd => return,
        };
        self.tell(id, packet::imported(found, classname));
    }
}

/// By what a piece is looked for.
#[derive(Debug, Clone, Copy)]
enum Whom {
    Piece(i32),
    Sprite(i32),
}
