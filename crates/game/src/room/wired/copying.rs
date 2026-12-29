//! Having the boxes of a room built again in another, as they lie and are set.
//!
//! Whoever may set the boxes of a room has all of them [drawn up](Blueprint). In another room, or in the same one, they have a
//! blueprint built. Nothing is made for that: a box is built by setting one of their own that lies where it belongs, or by one
//! of the same sort that they have in no room, if they want that. It is set by its form as if they had filled it in, so that
//! everything holds that does then, from who may give prizes to how much can be picked.
//!
//! Whatever is picked on a form has to be found again. A box is the one that was built for it, and any other piece is one of the
//! same name on the same square, as far from the bottom. What is not there is not picked.
//!
//! First somebody is only told what would become of it. Once they mean it, the hotel words the forms of the boxes that are to
//! be set, hands over what is to come out of their inventory and looks up what the forms go by that the room does not know.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::Sway;
use super::setting::Enquiry;
use crate::floor::{Direction, Position, TileState};
use crate::furniture::placing::Refusal;
use crate::furniture::wired::{
    Blueprint, BoxKind, DrawnBox, DrawnPiece, EffectKind, ExtraKind, Family, Fault, Form,
    GameFault, Neighbour, OwnGuild, Pick,
};
use crate::furniture::{Definition, FloorItem, Item, ItemId, Mount, Nature};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::rights::Rights;
use crate::room::visitor::{Client, VisitId};

/// How long it can take to say why a box is not built, in the client's units.
const LONGEST_REASON: usize = 200;

/// Why a box is not built, by the names of the client's texts.
const WORTHLESS: &str = "wiredmenu.share.import.reason.invalid";
const NO_FLOOR: &str = "wiredmenu.share.import.reason.tile";
const NOT_COPIED: &str = "wiredmenu.share.import.reason.unsupported";
const NO_RIGHTS: &str = "wiredmenu.share.import.reason.rights";
const REFUSED: &str = "wiredmenu.share.import.reason.refused";
const NO_SPACE: &str = "room.error.cant_set_item";

/// The same for a team there is none of, which nobody is told who sets a box by hand: clients have no such choice.
const NO_TEAM: &str = "Team is invalid";

/// A blueprint that somebody wants built.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Construction {
    /// What is to be built.
    pub blueprint: Blueprint,
    /// Whether its corner is to be the square they stand on, and not the one it was drawn up from.
    pub is_at_their_feet: bool,
    /// Whether boxes are to come out of their inventory where there is none in the room.
    pub takes_from_inventory: bool,
    /// Whether they mean it. If not they are only told what would become of it.
    pub is_meant: bool,
    /// The boxes they have in no room, those by the lowest numbers first, as far as any of them would do.
    pub spares: Vec<Spare>,
}

/// Something somebody has in no room.
pub type Spare = (ItemId, Arc<Definition>);

/// What the hotel has to see to before a blueprint is built.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Material {
    /// The boxes that are to come out of the inventory.
    pub boxes: Vec<ItemId>,
    /// The places on the blueprint of all boxes that are to be set, whose forms have to be worded. No other is ever looked
    /// at, and so nobody has the hotel go through more text than boxes of theirs can have.
    pub forms: Vec<usize>,
    /// Whether a form goes by what the other rooms of the owner offer.
    pub asks_around: bool,
    /// Whether one goes by which groups they have.
    pub asks_for_guilds: bool,
}

/// What it has seen to.
#[derive(Debug, Clone, Default)]
pub struct Supplies {
    /// The boxes. Those that are not needed after all go back.
    pub boxes: Vec<Item>,
    /// The forms with what is typed on them as boxes may say it, by their places on the blueprint.
    pub forms: BTreeMap<usize, Form>,
    /// What the other rooms offer.
    pub neighbours: Vec<Neighbour>,
    /// The groups they have.
    pub guilds: Vec<OwnGuild>,
}

/// What becomes of a box on a blueprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// One that lies there is set.
    Set,
    /// One is put there, and set.
    Put,
    /// There is none.
    Missing,
    /// It cannot be set so.
    Refused,
    /// Nothing can be put there.
    Blocked,
    /// It is none that can be copied.
    NotCopied,
    /// One lies there, and there is nothing to set.
    LeftAlone,
}

/// The same with where that is, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The square.
    pub at: (i32, i32),
    /// What becomes of it.
    pub fate: Fate,
    /// The box that stands for it, if it is known which.
    pub item: Option<ItemId>,
    /// Why, by the name of a text of the client's or in words.
    pub why: String,
}

/// What has become of a blueprint, or would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appraisal {
    /// Where its corner is.
    pub corner: (i32, i32),
    /// Every box on it.
    pub findings: Vec<Finding>,
}

impl Finding {
    fn no(at: (i32, i32), fate: Fate, why: &str) -> Self {
        let item = None;
        let why = why.to_owned();
        Self {
            at,
            fate,
            item,
            why,
        }
    }

    fn yes(at: (i32, i32), fate: Fate, item: ItemId) -> Self {
        Self {
            item: Some(item),
            ..Self::no(at, fate, "")
        }
    }

    /// The box that is to be set by the form for it, if any is.
    fn is_to_be_set(&self, drawn: &DrawnBox) -> Option<ItemId> {
        let is_set = matches!(self.fate, Fate::Set | Fate::Put) && !drawn.is_fresh;
        self.item.filter(|_| is_set)
    }
}

/// What stands in a room for all that is on a blueprint, by its place there.
struct StandIns {
    boxes: Vec<Option<ItemId>>,
    pieces: Vec<Option<ItemId>>,
}

impl StandIns {
    /// What stands for something that was picked, if anything does.
    fn of(&self, pick: Pick) -> Option<ItemId> {
        match pick {
            Pick::Box(place) => self.boxes.get(place).copied()?,
            Pick::Piece(place) => self.pieces.get(place).copied()?,
        }
    }
}

/// The kind of box something is, if it is one.
fn kind_of(definition: &Definition) -> Option<BoxKind> {
    match definition.kind.nature {
        Nature::Wired(kind) => kind,
        _ => None,
    }
}

/// What clients call the family of something that is drawn up and built, if it is. Chests are, for boxes are about them. The
/// box with keys is not: they are for whoever has it.
fn family_of(definition: &Definition) -> Option<&'static str> {
    match definition.kind.nature {
        Nature::Wired(Some(BoxKind::Extra(ExtraKind::WebApi))) => None,
        Nature::Wired(Some(kind)) => Some(kind.family().title()),
        Nature::Chest(_) => Some(Family::Extra.title()),
        _ => None,
    }
}

/// Why something cannot stand for a box on a blueprint of the same name.
fn mismatch(definition: &Definition, drawn: &DrawnBox) -> Option<&'static str> {
    match family_of(definition) {
        None => Some(NOT_COPIED),
        Some(family) if !drawn.is_fresh && drawn.family != family => Some(WORTHLESS),
        Some(_) => None,
    }
}

/// Puts things in the order they are drawn up in: square by square, and from the floor up.
fn in_order(items: &mut [&FloorItem]) {
    items.sort_by(|one, other| {
        let square = |item: &FloorItem| (item.position.x, item.position.y);
        let height = one.z.total_cmp(&other.z);
        let squares = square(one).cmp(&square(other));
        squares.then(height).then(one.item.id.cmp(&other.item.id))
    });
}

/// As much of why as there is room for.
fn cut(why: String) -> String {
    let mut length = 0;
    let fits = |letter: &char| {
        length += letter.len_utf16();
        length <= LONGEST_REASON
    };
    if why.len() <= LONGEST_REASON {
        why
    } else {
        why.chars().take_while(fits).collect()
    }
}

impl<C: Client> Room<C> {
    /// Somebody wants the boxes of the room drawn up. The hotel tells them, if they may set them.
    pub(super) fn draw_up(&self, visit: VisitId) {
        if self.may_copy(visit) {
            let boxes = self.boxes_to_copy();
            let blueprint = (boxes.len() <= Blueprint::MOST_BOXES).then(|| self.drawn_up(&boxes));
            let count = boxes.len();
            self.ledger
                .enter(Entry::DrawnUp(visit, count, blueprint.map(Box::new)));
        }
    }

    fn may_copy(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.wired.may_set != Sway::Nothing)
    }

    /// The boxes there are to copy and the chests, whoever has them, in order.
    fn boxes_to_copy(&self) -> Vec<&FloorItem> {
        let items = self.ground.arrangement.floor_items();
        let boxes = items.filter(|item| {
            let is_double = item.item.id.is_double();
            !is_double && family_of(&item.item.definition).is_some()
        });
        let mut boxes: Vec<&FloorItem> = boxes.collect();
        in_order(&mut boxes);
        boxes
    }

    fn drawn_up(&self, boxes: &[&FloorItem]) -> Blueprint {
        let square = |item: &FloorItem| (i32::from(item.position.x), i32::from(item.position.y));
        let squares = || boxes.iter().map(|item| square(item));
        let corner = (
            squares().map(|(x, _)| x).min().unwrap_or_default(),
            squares().map(|(_, y)| y).min().unwrap_or_default(),
        );
        let offset = |item: &FloorItem| {
            let (x, y) = square(item);
            (x - corner.0, y - corner.1)
        };
        let place = |id: i32| boxes.iter().position(|item| item.item.id.get() == id);
        let mut pieces: Vec<(i32, DrawnPiece)> = Vec::new();
        let mut picks = |ids: &mut Vec<i32>| {
            let picks = std::mem::take(ids).into_iter().filter_map(|id| {
                if let Some(place) = place(id) {
                    return Some(Pick::Box(place));
                }
                if let Some(known) = pieces.iter().position(|(piece, _)| *piece == id) {
                    return Some(Pick::Piece(known));
                }
                let is_full = pieces.len() >= Blueprint::MOST_PIECES;
                let item = self.ground.arrangement.floor_item(ItemId::new(id));
                let item = item.filter(|item| !is_full && !item.item.id.is_double())?;
                let name = &item.item.definition.name;
                let alike = self.alike_on(square(item), name);
                let below = alike
                    .iter()
                    .take_while(|other| other.item.id != item.item.id);
                pieces.push((
                    id,
                    DrawnPiece {
                        name: name.clone(),
                        offset: offset(item),
                        below: below.count(),
                    },
                ));
                Some(Pick::Piece(pieces.len() - 1))
            });
            picks.collect()
        };
        let known = self.known_variables();
        let drawn = boxes.iter().filter_map(|item| {
            let family = family_of(&item.item.definition)?;
            // Of a chest it is nobody's business how it is set and what is in it.
            let (mut form, is_fresh) = self
                .form_of(item, &known)
                .unwrap_or((Form::default(), true));
            form.draw(place);
            Some(DrawnBox {
                name: item.item.definition.name.clone(),
                family: family.to_owned(),
                offset: offset(item),
                rotation: item.rotation.rotation().into(),
                is_fresh,
                picks: picks(&mut form.picks),
                second_picks: picks(&mut form.second_picks),
                form: Some(form),
            })
        });
        Blueprint {
            corner,
            boxes: drawn.collect(),
            pieces: pieces.into_iter().map(|(_, piece)| Some(piece)).collect(),
        }
    }

    /// The furniture of one name that begins on a square, from the floor up. What is only a double is not there the next time.
    fn alike_on(&self, (x, y): (i32, i32), name: &str) -> Vec<&FloorItem> {
        let (Ok(x), Ok(y)) = (x.try_into(), y.try_into()) else {
            return Vec::new();
        };
        let square = Position::new(x, y);
        let there = self.ground.arrangement.at(square);
        let mut alike: Vec<&FloorItem> = there
            .filter(|item| item.position == square && item.item.definition.name == name)
            .filter(|item| !item.item.id.is_double())
            .collect();
        in_order(&mut alike);
        alike
    }

    /// Somebody wants a blueprint built. They are told what would become of it, or if they mean it the hotel hands over what it
    /// takes.
    pub(super) fn plan_copy(&mut self, visit: VisitId, construction: Box<Construction>) {
        let Some(appraisal) = self.appraise(visit, &construction) else {
            self.ledger.enter(Entry::Built(visit, construction, None));
            return;
        };
        if !construction.is_meant {
            let appraisal = Some(Box::new(appraisal));
            self.ledger
                .enter(Entry::Built(visit, construction, appraisal));
            return;
        }
        let mut material = Material::default();
        let findings = appraisal.findings.iter().enumerate();
        for ((place, finding), drawn) in findings.zip(&construction.blueprint.boxes) {
            let Some(id) = finding.item else {
                continue;
            };
            if finding.fate == Fate::Put {
                material.boxes.push(id);
            }
            if finding.is_to_be_set(drawn).is_none() {
                continue;
            }
            let mut spares = construction.spares.iter();
            let spare = spares.find(|(spare, _)| *spare == id);
            let kind = spare.and_then(|(_, definition)| kind_of(definition));
            let kind = kind.or_else(|| Some(self.wired.setup(id)?.kind()));
            // There is nothing about a chest to set, and nothing to word on a form that is too long.
            let kind =
                kind.filter(|kind| drawn.form.as_ref().is_some_and(|form| form.can_fit(*kind)));
            let Some(kind) = kind else {
                continue;
            };
            material.forms.push(place);
            material.asks_around |=
                matches!(kind, BoxKind::Reference | BoxKind::Extra(ExtraKind::Notice));
            material.asks_for_guilds |= matches!(kind, BoxKind::Effect(EffectKind::Enrol(_)));
        }
        if material == Material::default() {
            self.build_copy(visit, construction, Supplies::default());
        } else {
            self.ledger
                .enter(Entry::MaterialAsked(visit, construction, material));
        }
    }

    /// What would become of a blueprint. It is nothing if whoever wants it built is gone or may not set the boxes of the room.
    fn appraise(&self, visit: VisitId, construction: &Construction) -> Option<Appraisal> {
        let visitor = self.visitor(visit).filter(|_| self.may_copy(visit))?;
        let corner = if construction.is_at_their_feet {
            let square = visitor.unit.position();
            (i32::from(square.x), i32::from(square.y))
        } else {
            construction.blueprint.corner
        };
        let may_put = visitor.rights != Rights::None && !visitor.wired.is_testing;
        let user = visitor.profile.id;
        let mut own = self.boxes_to_copy();
        own.retain(|item| item.item.owner.id == user);
        let mut taken = BTreeSet::new();
        let findings = construction.blueprint.boxes.iter().map(|drawn| {
            if drawn.form.is_none() {
                return Finding::no((0, 0), Fate::Refused, WORTHLESS);
            }
            let at = (
                corner.0.saturating_add(drawn.offset.0),
                corner.1.saturating_add(drawn.offset.1),
            );
            let Some(square) = self.floor_at(at) else {
                return Finding::no(at, Fate::Blocked, NO_FLOOR);
            };
            let there = own.iter().find(|item| {
                let is_free = !taken.contains(&item.item.id);
                item.position == square && is_free && item.item.definition.name == drawn.name
            });
            if let Some(item) = there {
                let id = item.item.id;
                taken.insert(id);
                return match mismatch(&item.item.definition, drawn) {
                    Some(why) => Finding::no(at, Fate::NotCopied, why),
                    None if drawn.is_fresh || item.item.chest.is_some() => {
                        Finding::yes(at, Fate::LeftAlone, id)
                    }
                    None => Finding::yes(at, Fate::Set, id),
                };
            }
            let spares = construction.spares.iter();
            let mut spares = spares.filter(|_| construction.takes_from_inventory);
            let spare = spares.find(|(id, definition)| {
                let is_box = matches!(
                    definition.kind.nature,
                    Nature::Wired(Some(_)) | Nature::Chest(_)
                );
                let is_it = definition.mount == Mount::Floor && definition.name == drawn.name;
                is_box && is_it && !taken.contains(id)
            });
            let Some((id, definition)) = spare else {
                return Finding::no(at, Fate::Missing, "");
            };
            if !may_put {
                return Finding::no(at, Fate::Blocked, NO_RIGHTS);
            }
            if let Some(why) = mismatch(definition, drawn) {
                return Finding::no(at, Fate::NotCopied, why);
            }
            taken.insert(*id);
            Finding::yes(at, Fate::Put, *id)
        });
        let findings = findings.collect();
        Some(Appraisal { corner, findings })
    }

    /// The square at some numbers, if there is floor.
    fn floor_at(&self, (x, y): (i32, i32)) -> Option<Position> {
        let square = Position::new(x.try_into().ok()?, y.try_into().ok()?);
        let tile = self.ground.layout.tile(square)?;
        (tile.state() != TileState::Invalid).then_some(square)
    }

    /// The hotel has seen to what it takes to build a blueprint. It is looked again what becomes of it, for the room may be
    /// another by now.
    pub(super) fn build_copy(
        &mut self,
        visit: VisitId,
        construction: Box<Construction>,
        supplies: Supplies,
    ) {
        let Supplies {
            boxes,
            forms,
            neighbours,
            guilds,
        } = supplies;
        let all: Vec<ItemId> = boxes.iter().map(|item| item.id).collect();
        let appraisal = self.appraise(visit, &construction);
        let appraisal = appraisal.map(|mut appraisal| {
            let left = self.put_all(visit, &construction, &mut appraisal, boxes);
            self.hand_back(visit, &left);
            let enquiry = Enquiry {
                neighbours: &neighbours,
                guilds: &guilds,
            };
            self.set_all(visit, (&construction, &forms), &mut appraisal, enquiry);
            Box::new(appraisal)
        });
        if appraisal.is_none() {
            self.hand_back(visit, &all);
        }
        self.ledger
            .enter(Entry::Built(visit, construction, appraisal));
    }

    fn hand_back(&self, visit: VisitId, items: &[ItemId]) {
        for &id in items {
            self.ledger.enter(Entry::Refused(visit, id));
        }
    }

    /// Puts down what comes out of the inventory, and says what of it is not in the room.
    fn put_all(
        &mut self,
        visit: VisitId,
        construction: &Construction,
        appraisal: &mut Appraisal,
        mut boxes: Vec<Item>,
    ) -> Vec<ItemId> {
        let drawn = construction.blueprint.boxes.iter();
        for (finding, drawn) in appraisal.findings.iter_mut().zip(drawn) {
            if finding.fate != Fate::Put {
                continue;
            }
            let item = boxes.iter().find(|item| Some(item.id) == finding.item);
            let square = self.floor_at(finding.at);
            let Some((item, square)) = item.zip(square) else {
                // It is not theirs to put down any more.
                finding.fate = Fate::Blocked;
                NO_RIGHTS.clone_into(&mut finding.why);
                continue;
            };
            let id = item.id;
            let rotation = Direction::from_rotation(drawn.rotation);
            match self.put_by_hand(visit, item, square, rotation) {
                Ok(placed) => {
                    self.count_furniture(&placed.item);
                    boxes.retain(|item| item.id != id);
                }
                Err(why) => {
                    let has_no_rights = why == Refusal::NoRights;
                    let why = if has_no_rights { NO_RIGHTS } else { NO_SPACE };
                    finding.fate = Fate::Blocked;
                    why.clone_into(&mut finding.why);
                }
            }
        }
        boxes.iter().map(|item| item.id).collect()
    }

    /// Sets all boxes there are by the forms the hotel has worded, those that others go by first. One that is refused has
    /// another try after the rest, for it may go by one that was not set yet.
    fn set_all(
        &mut self,
        visit: VisitId,
        (construction, worded): (&Construction, &BTreeMap<usize, Form>),
        appraisal: &mut Appraisal,
        enquiry: Enquiry<'_>,
    ) {
        let drawn = &construction.blueprint.boxes;
        let built = appraisal.findings.iter().map(|finding| {
            let is_there = matches!(finding.fate, Fate::Set | Fate::Put | Fate::LeftAlone);
            finding.item.filter(|_| is_there)
        });
        let pieces = construction.blueprint.pieces.iter();
        let pieces = pieces.map(|piece| self.found_again(piece.as_ref()?, appraisal.corner));
        let stand_ins = StandIns {
            boxes: built.collect(),
            pieces: pieces.collect(),
        };
        let mut waiting = Vec::new();
        let findings = appraisal.findings.iter_mut().enumerate();
        for ((place, finding), drawn) in findings.zip(drawn) {
            // There is nothing about a chest to set.
            let setup = |id| Some((id, self.wired.setup(id)?.kind()));
            let Some((id, kind)) = finding.is_to_be_set(drawn).and_then(setup) else {
                continue;
            };
            if let Some(form) = worded.get(&place) {
                waiting.push((finding, (drawn, form), id));
                continue;
            }
            // It is too long, or there was no box there yet when the hotel was asked.
            let can_fit = drawn.form.as_ref().is_some_and(|form| form.can_fit(kind));
            finding.fate = Fate::Refused;
            if can_fit { REFUSED } else { WORTHLESS }.clone_into(&mut finding.why);
        }
        waiting.sort_by_key(|&(.., id)| {
            let setup = self.wired.setup(id);
            setup.map(|setup| setup.kind().family().turn())
        });
        for is_last in [false, true] {
            let mut refused = Vec::new();
            for (finding, drawn, id) in waiting {
                let form = self.form_here(drawn, &stand_ins);
                match self.set_one(visit, id, &form, enquiry) {
                    Ok(()) => finding.why.clear(),
                    Err(why) => {
                        finding.why = cut(why);
                        if is_last {
                            finding.fate = Fate::Refused;
                        }
                        refused.push((finding, drawn, id));
                    }
                }
            }
            waiting = refused;
        }
    }

    /// Sets a box, or says why it cannot be set so.
    fn set_one(
        &mut self,
        visit: VisitId,
        id: ItemId,
        form: &Form,
        enquiry: Enquiry<'_>,
    ) -> Result<(), String> {
        let Some(kind) = self.wired.setup(id).map(|setup| setup.kind()) else {
            return Err(REFUSED.to_owned());
        };
        if !form.is_short_enough(kind) {
            return Err(WORTHLESS.to_owned());
        }
        let form = (kind.family(), Some(form));
        match self.setup_from(visit, id, form, enquiry) {
            Ok(Some(setup)) => {
                self.settle_box(id, setup);
                Ok(())
            }
            // These only say that it is not right, which is all there is to say of it here as well.
            Ok(None) | Err(Fault::Incomplete(_)) => Err(REFUSED.to_owned()),
            Err(Fault::Game(GameFault::Side)) => Err(NO_TEAM.to_owned()),
            Err(fault) => {
                let why = fault.text().filter(|why| !why.trim().is_empty());
                Err(why.unwrap_or_else(|| REFUSED.to_owned()))
            }
        }
    }

    /// The worded form of a box with the numbers that everything on it has in this room.
    fn form_here(&self, (drawn, form): (&DrawnBox, &Form), stand_ins: &StandIns) -> Form {
        let mut form = form.clone();
        form.build(|place| Some(stand_ins.of(Pick::Box(place))?.get()));
        form.shorten_delay(&self.settings.wired.limits);
        let most = self.settings.wired.limits.picks.max(1);
        let picks = |picks: &[Pick]| {
            let mut here: Vec<i32> = Vec::new();
            for &pick in picks {
                let id = stand_ins.of(pick).map(ItemId::get);
                here.extend(id.filter(|id| here.len() < most && !here.contains(id)));
            }
            here
        };
        form.picks = picks(&drawn.picks);
        form.second_picks = picks(&drawn.second_picks);
        form
    }

    /// The piece that stands for one on a blueprint.
    fn found_again(&self, piece: &DrawnPiece, corner: (i32, i32)) -> Option<ItemId> {
        let square = (
            corner.0.checked_add(piece.offset.0)?,
            corner.1.checked_add(piece.offset.1)?,
        );
        let alike = self.alike_on(square, &piece.name);
        alike.get(piece.below).map(|item| item.item.id)
    }
}
