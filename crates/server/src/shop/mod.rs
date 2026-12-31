//! The shop: its pages, and what they sell.
//!
//! The hotel reads all of it before it opens, and again when somebody asks for that. What is in an
//! offer is looked up in the furniture there is while it is read, so what is told of it later only
//! has to be written.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, RandomState};

mod contents;
pub mod deal;
mod discount;
pub mod notice;
mod offer;
pub mod packet;
mod page;
mod parcel;
mod purchase;
mod reshelving;
pub(crate) mod table;
pub(crate) mod till;

use contents::Contents;
pub use deal::{Bargain, Deal, Dealings, Struck};
pub use discount::Discount;
pub use offer::{Offer, StoredOffer};
use page::Trait;
pub use page::{Layout, Mode, Page, StoredPage, Wing};
pub use parcel::{Addressee, Parcel, Unwrapped};

pub(crate) use purchase::piece;
pub use purchase::{
    Buyer, Effect, ForumWay, Good, GuildMark, NewBadge, Order, Outcome, PetWish, Receipt, Refusal,
    Way, pack,
};

use octane_game::furniture::Limited;

use crate::bundle::PlayersRoom;
use crate::club::{Plan, Plans};
use crate::furniture::Catalogue;
use crate::order::{self, Slots};

/// The page of all pages.
pub const ROOT: i32 = -1;
/// What the page is known by that has what is new.
const NEW_ADDITIONS: &str = "new_additions";
/// What the name of an offer has in it that is not on any page, but given to the club.
const FOR_THE_CLUB: &str = "HABBO_CLUB_";

/// What the hotel has settled for its shop.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
pub struct ShopCare {
    /// Whether pages have their offers in the order the hotel gave them, and not by their numbers.
    pub sorts_by_position: bool,
    /// The page that what is sold out goes to, or 0 when it stays where it is.
    pub sold_out_page: i32,
    /// Whether the numbers of an edition are given out in any order.
    pub shuffles_editions: bool,
    /// Whether there are pages for the recycler.
    pub has_recycler: bool,
    /// Whether there are pages for the marketplace.
    pub has_marketplace: bool,
    /// Whether people are told that there is something new.
    pub announces_the_new: bool,
    /// How many things go into the recycler at once.
    pub recycler_slots: i32,
    /// What it costs to have something wrapped nicely.
    pub wrapping_costs: i32,
    /// The boxes there are.
    pub boxes: Vec<i32>,
    /// The ribbons there are.
    pub ribbons: Vec<i32>,
    /// What many of the same cost.
    pub discount: Discount,
    /// How many seconds there have to be between two purchases of somebody.
    pub pause: i64,
    /// How much may be in the inventory of somebody who buys something.
    pub most_owned: usize,
    /// How many copies of editions anybody may buy in a day, in all and of the same.
    pub daily: Option<(i32, i32)>,
    /// Whether clothing goes straight into somebody's wardrobe as they buy it, and does not come as furniture.
    pub unlocks_clothing: bool,
    /// For how many seconds those are heard who want a copy of an edition, before lots are drawn for
    /// it. `None` when whoever comes first has it.
    pub draws_after: Option<u64>,
    /// Whether the bots in a room come with it when it is sold.
    pub rooms_have_bots: bool,
    /// The deal that is held out when the hotel opens, or 0.
    pub deal: i32,
    /// How long may be what is written on a trophy, in the client's way of counting.
    pub longest_engraving: usize,
    /// How long may be what is written on the card of a gift, in the same way.
    pub longest_card: usize,
}

impl Default for ShopCare {
    fn default() -> Self {
        Self {
            sorts_by_position: false,
            sold_out_page: 0,
            shuffles_editions: true,
            has_recycler: false,
            has_marketplace: false,
            announces_the_new: true,
            recycler_slots: 8,
            wrapping_costs: 2,
            boxes: vec![0, 1, 2, 3, 4, 5, 6, 8],
            ribbons: (0..=10).collect(),
            discount: Discount::default(),
            pause: 1,
            most_owned: 10_000,
            daily: None,
            unlocks_clothing: false,
            draws_after: None,
            rooms_have_bots: false,
            deal: 0,
            longest_engraving: 300,
            longest_card: 300,
        }
    }
}

/// What something the hotel wants to be seen leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leads {
    /// The page of this name.
    ToPageNamed(String),
    /// The page of this number.
    ToPage(i32),
    /// The furniture of this name.
    ToProduct(String),
}

/// Something the hotel wants to be seen, on the front page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Featured {
    /// Its place on the page.
    pub slot: i32,
    /// What it says.
    pub caption: String,
    /// The picture of it.
    pub image: String,
    /// Where it leads.
    pub leads: Leads,
    /// Until when it is there, in seconds since 1970, or less than 1 when that is for good.
    pub until: i64,
}

/// The paper and the boxes that there are for gifts, by how they look, with the furniture each is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wrapping {
    /// What costs something.
    pub paper: Vec<(i32, i32)>,
    /// What does not.
    pub boxes: Vec<(i32, i32)>,
}

/// The numbers of an edition as they are stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredEdition {
    /// How many there are.
    pub total: i32,
    /// Those nobody has yet.
    pub left: Vec<i32>,
}

/// Everything about the shop that is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assortment {
    /// The pages for everybody, by the page they are under and then by their numbers.
    pub pages: Vec<StoredPage>,
    /// The pages for builders.
    pub builders_pages: Vec<StoredPage>,
    /// What is sold, by its number.
    pub offers: Vec<StoredOffer>,
    /// What builders may have.
    pub builders_offers: Vec<StoredOffer>,
    /// What there is an end to, by the numbers of the offers.
    pub editions: HashMap<i32, StoredEdition>,
    /// What the hotel wants to be seen.
    pub featured: Vec<Featured>,
    /// What gifts are wrapped in.
    pub wrapping: Wrapping,
    /// What the clubs offer.
    pub plans: Vec<Plan>,
    /// What the hotel may hold out to everybody.
    pub deals: Vec<Deal>,
    /// The rooms of players that are for sale, which may not be meant.
    pub players_rooms: Vec<PlayersRoom>,
}

/// The pages of one of the two shops, and what they sell.
#[derive(Debug, Clone, Default)]
struct Shelves {
    pages: HashMap<i32, Page>,
    /// Their numbers, in the order the emulator goes through them.
    order: Vec<i32>,
    /// The pages under none.
    top: Vec<i32>,
    offers: BTreeMap<i32, Offer>,
    /// Which offer a client means by a number.
    finds: HashMap<i32, i32>,
}

/// The shop.
#[derive(Debug, Clone, Default)]
pub struct Shop {
    normal: Shelves,
    builders: Shelves,
    /// What is given to the club and on no page.
    club_offers: BTreeMap<i32, Offer>,
    editions: HashMap<i32, VecDeque<i32>>,
    featured: Vec<Featured>,
    wrapping: Wrapping,
    /// What the clubs offer.
    pub plans: Plans,
    deals: HashMap<i32, Deal>,
    /// The furniture that builders can have one by one, on whichever page.
    lent: HashSet<i32>,
}

/// The numbers of these in the order the emulator comes by them.
pub(crate) fn in_map_order(numbers: Vec<i32>) -> Vec<i32> {
    order::put(numbers)
}

/// The same for the maps it keeps offers in, among other things. None of the numbers is 0.
pub(crate) fn in_open_map_order(numbers: impl IntoIterator<Item = i32>) -> Vec<i32> {
    let mut slots = Slots::default();
    for number in numbers {
        slots.put(number);
    }
    slots.all()
}

impl Shop {
    /// Puts what is stored on its shelves.
    #[must_use]
    pub fn new(assortment: Assortment, catalogue: &Catalogue, care: &ShopCare) -> Self {
        let Assortment {
            pages,
            builders_pages,
            mut offers,
            builders_offers,
            editions,
            mut featured,
            wrapping,
            plans,
            deals,
            // Whoever runs the hotel has been told.
            players_rooms: _,
        } = assortment;

        for offer in &mut offers {
            // What has been made of an edition is not taken back.
            if let Some(edition) = editions.get(&offer.id).filter(|_| offer.edition > 0) {
                offer.edition = offer.edition.max(edition.total);
            }
        }
        let numbered: Vec<i32> = offers.iter().map(|offer| offer.id).collect();
        let (club_offers, offers): (Vec<_>, Vec<_>) = offers
            .into_iter()
            .partition(|offer| offer.name.contains(FOR_THE_CLUB));
        let normal = Shelves::new(pages, offers, None, catalogue, care);
        let alone = |offer: &StoredOffer| crate::soundboard::trim(&offer.contents).parse().ok();
        let on_loan = builders_offers.iter().filter_map(alone).collect();
        // An offer of theirs that names another means one of everybody's.
        let builders = (builders_pages, builders_offers);
        let builders = Shelves::new(builders.0, builders.1, Some(&normal), catalogue, care);
        let club_offers = club_offers
            .into_iter()
            .map(|record| {
                let written = (record.contents.as_str(), record.amount);
                let contents = Contents::read(written, |other| normal.written(other));
                (record.id, Offer::new(record, contents, catalogue))
            })
            .collect();
        let editions = numbered
            .into_iter()
            .filter_map(|offer| Some((offer, editions.get(&offer)?)))
            .map(|(offer, edition)| {
                let mut left = edition.left.clone();
                if care.shuffles_editions {
                    let hash = RandomState::new();
                    left.sort_by_cached_key(|&number| hash.hash_one(number));
                }
                (offer, left.into())
            })
            .collect();
        featured.sort_by_key(|featured| featured.slot);
        Self {
            normal,
            builders,
            club_offers,
            editions,
            lent: on_loan,
            featured,
            wrapping: Wrapping {
                paper: in_order(wrapping.paper),
                boxes: in_order(wrapping.boxes),
            },
            plans: Plans::new(plans),
            deals: deals.into_iter().map(|deal| (deal.id, deal)).collect(),
        }
    }

    /// Has the offer for the room of a page say that this is in it.
    pub(crate) fn look_into(&mut self, page: i32, inside: &[(i32, i64)], catalogue: &Catalogue) {
        let shelves = &mut self.normal;
        let first = shelves.pages.get(&page).and_then(Page::looks_first_at);
        let Some(offer) = first.and_then(|offer| shelves.offers.get_mut(&offer)) else {
            return;
        };
        let mut record = offer.record.clone();
        record.contents = crate::bundle::written(inside, &record.details);
        let contents = Contents::read((&record.contents, record.amount), |_| None);
        *offer = Offer::new(record, contents, catalogue);
    }

    /// Whether there is a page that links know by this.
    #[must_use]
    pub fn has_page_named(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        let mut pages = self.normal.pages.values();
        pages.any(|page| page.record.name.to_lowercase() == name)
    }

    /// The deal of this number.
    #[must_use]
    pub fn deal(&self, deal: i32) -> Option<&Deal> {
        self.deals.get(&deal)
    }

    /// Every deal there is, in the order the emulator lists them.
    pub fn deals(&self) -> impl Iterator<Item = &Deal> {
        let numbers = in_map_order(self.deals.keys().copied().collect());
        numbers
            .into_iter()
            .filter_map(|number| self.deals.get(&number))
    }

    /// Whether builders can have this piece of furniture, and nothing else with it.
    pub(crate) fn is_lent(&self, article: i32) -> bool {
        self.lent.contains(&article)
    }

    const fn shelves(&self, wing: Wing) -> &Shelves {
        match wing {
            Wing::Normal => &self.normal,
            Wing::Builders => &self.builders,
        }
    }

    /// How many pages there are, the builders' not among them.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.normal.pages.len()
    }

    /// How many offers there are, the builders' not among them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.normal.offers.len()
    }

    /// Whether it sells nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.normal.offers.is_empty()
    }

    /// A page, by its number.
    #[must_use]
    pub fn page(&self, wing: Wing, id: i32) -> Option<&Page> {
        self.shelves(wing).pages.get(&id)
    }

    /// The pages under another, or under none for [`ROOT`].
    pub(crate) fn under(&self, wing: Wing, parent: i32) -> impl Iterator<Item = &Page> {
        let shelves = self.shelves(wing);
        let children = if parent == ROOT {
            Some(&shelves.top)
        } else {
            shelves.pages.get(&parent).map(|page| &page.children)
        };
        children
            .into_iter()
            .flatten()
            .filter_map(|child| shelves.pages.get(child))
    }

    /// An offer, by its number.
    #[must_use]
    pub fn offer(&self, wing: Wing, id: i32) -> Option<&Offer> {
        self.shelves(wing).offers.get(&id)
    }

    /// The offer of just one copy of a piece, to rent or for good, that somebody of this rank may take, in the club
    /// or not. One a client can look up comes before one it cannot.
    #[must_use]
    pub fn rental(
        &self,
        article: i32,
        is_rent: bool,
        rank: i32,
        is_in_club: bool,
    ) -> Option<&Offer> {
        let shelves = self.shelves(Wing::Normal);
        let pages = shelves.order.iter().filter_map(|id| shelves.pages.get(id));
        let offers = pages
            .filter(|page| page.serves(rank, is_in_club))
            .flat_map(|page| &page.unsorted)
            .filter_map(|id| shelves.offers.get(id));
        let mut hidden = None;
        for offer in offers {
            let record = &offer.record;
            let will_do = (record.rented_for > 0) == is_rent
                && record.amount == 1
                && !offer.is_limited()
                && offer.articles == [article]
                && (!record.is_for_the_club || is_in_club);
            if will_do && record.is_cheaper_by_the_dozen {
                return Some(offer);
            }
            if will_do && hidden.is_none() {
                hidden = Some(offer);
            }
        }
        hidden
    }

    /// An offer that is on no page but is given to the club.
    #[must_use]
    pub fn club_offer(&self, id: i32) -> Option<&Offer> {
        self.club_offers.get(&id)
    }

    /// What the club may choose from as a gift: what is on the first page for that which anybody may
    /// see.
    #[must_use]
    pub fn club_gifts(&self) -> Vec<&Offer> {
        self.gift_page().map_or_else(Vec::new, |page| {
            let offers = page.offers.iter();
            offers.filter_map(|id| self.normal.offers.get(id)).collect()
        })
    }

    /// The gift of this name, whatever its capitals.
    #[must_use]
    pub fn club_gift(&self, name: &str) -> Option<&Offer> {
        let page = self.gift_page()?;
        let mut offers = page
            .unsorted
            .iter()
            .filter_map(|id| self.normal.offers.get(id));
        offers.find(|offer| offer.record.name.eq_ignore_ascii_case(name))
    }

    fn gift_page(&self) -> Option<&Page> {
        let pages = &self.normal.pages;
        let ids = in_map_order(pages.keys().copied().collect());
        ids.iter().filter_map(|id| pages.get(id)).find(|page| {
            let record = &page.record;
            record.is_visible
                && record.is_enabled
                && record.min_rank < 2
                && record.layout.eq_ignore_ascii_case("club_gift")
        })
    }

    /// Whether anything is known of how many there are of an offer.
    #[must_use]
    pub fn has_edition(&self, offer: i32) -> bool {
        self.editions.contains_key(&offer)
    }

    /// How many of an offer are left, if there is an end to them.
    #[must_use]
    pub fn left_of(&self, offer: i32) -> i32 {
        let left = self.editions.get(&offer).map_or(0, VecDeque::len);
        i32::try_from(left).unwrap_or(i32::MAX)
    }

    /// Takes the next number of an edition, which nobody else gets then.
    pub(crate) fn take_copy(&mut self, offer: i32) -> Option<Limited> {
        let of = self.offer(Wing::Normal, offer)?.record.edition;
        let number = self.editions.get_mut(&offer)?.pop_front()?;
        Some(Limited { number, of })
    }

    /// Has a number be somebody's. When the shop was read while it was being sold, it is among those that are left.
    pub(crate) fn count_sold(&mut self, offer: i32, copy: Limited) {
        if let Some(left) = self.editions.get_mut(&offer) {
            left.retain(|&number| number != copy.number);
        }
    }

    /// Puts a number back that nobody has got after all.
    pub(crate) fn return_copy(&mut self, offer: i32, copy: Limited) {
        if let Some(left) = self.editions.get_mut(&offer)
            && !left.contains(&copy.number)
        {
            left.push_back(copy.number);
        }
    }

    /// The offer on a page that somebody means by a number: its own, or else the one it is found by.
    #[must_use]
    pub fn meant(&self, page: &Page, number: i32, care: &ShopCare) -> Option<&Offer> {
        let offers = &self.normal.offers;
        if page.offers.contains(&number) {
            return offers.get(&number);
        }
        let shown = self.on(Wing::Normal, page, care);
        if let Some(offer) = shown.into_iter().find(|offer| offer.record.id == number) {
            return Some(offer);
        }
        let all = page.unsorted.iter().filter_map(|id| offers.get(id));
        all.into_iter().find(|offer| offer.record.finds == number)
    }

    /// Everything on the pages, in the order the emulator goes through it.
    pub(crate) fn on_pages(&self) -> impl Iterator<Item = &Offer> {
        let shelves = &self.normal;
        let pages = shelves.order.iter().filter_map(|id| shelves.pages.get(id));
        let offers = pages.flat_map(|page| &page.unsorted);
        offers.filter_map(|id| shelves.offers.get(id))
    }

    /// Whether a piece is sold with a number on it.
    pub(crate) fn sells_numbered(&self, article: i32) -> bool {
        self.on_pages()
            .any(|offer| offer.is_limited() && offer.articles.contains(&article))
    }

    /// Whether there is an end to an offer, and it has been reached.
    #[must_use]
    pub fn is_sold_out(&self, offer: &Offer) -> bool {
        offer.is_limited()
            && self
                .editions
                .get(&offer.record.id)
                .is_some_and(VecDeque::is_empty)
    }

    /// What a page sells at this moment, in order.
    #[must_use]
    pub fn on(&self, wing: Wing, page: &Page, care: &ShopCare) -> Vec<&Offer> {
        let shelves = self.shelves(wing);
        let mut offers: Vec<&Offer> = page
            .offers
            .iter()
            .filter_map(|id| shelves.offers.get(id))
            .collect();
        if care.sold_out_page <= 0 {
            return offers;
        }
        if page.record.id != care.sold_out_page {
            offers.retain(|offer| !self.is_sold_out(offer));
            return offers;
        }
        let mut limited: Vec<i32> = self.editions.keys().copied().collect();
        limited.sort_unstable();
        for id in order::put(limited) {
            let Some(offer) = self.normal.offers.get(&id) else {
                continue;
            };
            let is_gone = self.editions.get(&id).is_some_and(VecDeque::is_empty);
            if is_gone && offer.record.page != page.record.id && !page.offers.contains(&id) {
                offers.push(offer);
            }
        }
        sort(&mut offers, care);
        offers
    }

    /// The offer a client looks for by this number, which somebody of this rank may be shown.
    #[must_use]
    pub fn find(&self, number: i32, rank: i32, is_in_club: bool) -> Option<&Offer> {
        let shelves = &self.normal;
        let meant = shelves.finds.get(&number).copied();
        let offer = shelves.offers.get(&meant.unwrap_or(number))?;
        let page = shelves.pages.get(&offer.record.page)?;
        if !page.serves(rank, is_in_club) {
            return None;
        }
        if meant.is_none() {
            // What there is an end to is found by the number it has.
            return offer.is_limited().then_some(offer);
        }
        page.unsorted
            .iter()
            .filter_map(|id| shelves.offers.get(id))
            .find(|offer| offer.found_by() == Some(number))
    }

    /// The newest offer on the page for what is new, if there is one and somebody like this is shown
    /// that page.
    #[must_use]
    pub fn newest_for(&self, rank: i32, is_in_club: bool) -> Option<i32> {
        let page = self.new_additions()?;
        let is_open = page.record.is_visible
            && page.serves(rank, is_in_club)
            && page.record.mode.suits(Mode::Normal);
        is_open.then(|| Self::newest_on(page)).flatten()
    }

    /// The newest offer on the page for what is new, whoever sees it.
    #[must_use]
    pub fn newest(&self) -> Option<i32> {
        Self::newest_on(self.new_additions()?)
    }

    fn newest_on(page: &Page) -> Option<i32> {
        page.offers.iter().copied().max()
    }

    fn new_additions(&self) -> Option<&Page> {
        let pages = self.normal.pages.values();
        pages
            .filter(|page| page.record.name.eq_ignore_ascii_case(NEW_ADDITIONS))
            .min_by_key(|page| page.record.id)
    }

    /// What the hotel wants to be seen at this time.
    pub(crate) fn featured(&self, now: i64) -> Vec<&Featured> {
        let is_there = |featured: &&Featured| featured.until <= 0 || featured.until > now;
        self.featured.iter().filter(is_there).collect()
    }

    /// What gifts are wrapped in.
    #[must_use]
    pub const fn wrapping(&self) -> &Wrapping {
        &self.wrapping
    }
}

/// What gifts are wrapped in, in the order the emulator tells of it.
fn in_order(wrapping: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    let mut looks: Vec<i32> = Vec::with_capacity(wrapping.len());
    for &(look, _) in &wrapping {
        if !looks.contains(&look) {
            looks.push(look);
        }
    }
    // Of two that look the same, the last counts.
    let furniture: HashMap<i32, i32> = wrapping.into_iter().collect();
    order::copied(looks)
        .into_iter()
        .filter_map(|look| Some((look, *furniture.get(&look)?)))
        .collect()
}

/// Puts offers in the order of a page. Those on the same place stay in the order they are in.
fn sort(offers: &mut [&Offer], care: &ShopCare) {
    offers.sort_by_key(|offer| {
        if care.sorts_by_position {
            offer.record.position
        } else {
            offer.record.id
        }
    });
}

impl Shelves {
    fn new(
        pages: Vec<StoredPage>,
        offers: Vec<StoredOffer>,
        named: Option<&Self>,
        catalogue: &Catalogue,
        care: &ShopCare,
    ) -> Self {
        let mut shelves = Self::default();
        let order = shelves.put_up(pages, care);
        let mut on_pages = shelves.fill(offers, named, catalogue);

        for &id in &order {
            let Some(page) = shelves.pages.get(&id) else {
                continue;
            };
            for other in &page.record.includes {
                let included = on_pages.get(other).map(Slots::all).unwrap_or_default();
                if shelves.pages.contains_key(other) {
                    on_pages.entry(id).or_default().put_all(&included);
                }
            }
        }
        for (id, slots) in on_pages {
            let Some(page) = shelves.pages.get_mut(&id) else {
                continue;
            };
            page.unsorted = slots.all();
            let mut sold: Vec<&Offer> = page
                .unsorted
                .iter()
                .filter_map(|id| shelves.offers.get(id))
                .collect();
            sort(&mut sold, care);
            page.offers = sold.iter().map(|offer| offer.record.id).collect();
        }
        // Once they are up they are in a map of another kind.
        let mut up = Slots::default();
        up.put_all(&order);
        shelves.order = up.all();
        shelves
    }

    /// Puts up the pages and what is under what, and says in which order the emulator goes through
    /// them.
    fn put_up(&mut self, pages: Vec<StoredPage>, care: &ShopCare) -> Vec<i32> {
        let mut numbers = vec![ROOT];
        for record in pages {
            let layout = Layout::named(&record.layout).filter(|layout| {
                (care.has_recycler || !layout.is_of_the_recycler())
                    && (care.has_marketplace || !layout.is_of_the_marketplace())
            });
            let Some(layout) = layout else {
                tracing::info!(page = record.id, layout = %record.layout, "a page is left out");
                continue;
            };
            numbers.push(record.id);
            self.pages.insert(
                record.id,
                Page {
                    record,
                    layout,
                    children: Vec::new(),
                    offers: Vec::new(),
                    unsorted: Vec::new(),
                    finds: Vec::new(),
                },
            );
        }
        let order = order::put(numbers);

        for &id in &order {
            let Some(child) = self.pages.get(&id) else {
                continue;
            };
            let parent = child.record.parent;
            if parent == ROOT {
                self.top.push(id);
            } else if parent != id {
                let Some(page) = self.pages.get_mut(&parent) else {
                    tracing::info!(page = id, parent, "a page is under one that is not there");
                    continue;
                };
                page.children.push(id);
                // A page whose turn comes before that of the one above it does not know yet what
                // that will take, which is the emulator's as well.
                let least = page.record.min_rank;
                if let Some(child) = self.pages.get_mut(&id) {
                    child.record.min_rank = child.record.min_rank.max(least);
                }
            }
        }
        let positions: HashMap<i32, i32> = self
            .pages
            .iter()
            .map(|(&id, page)| (id, page.record.position))
            .collect();
        let place = |id: &i32| (positions.get(id).copied(), *id);
        self.top.sort_by_key(place);
        for page in self.pages.values_mut() {
            page.children.sort_by_key(place);
        }
        order
    }

    /// Takes in the offers, and says which are on which page. Those they name are among `named`, or else among
    /// themselves.
    fn fill(
        &mut self,
        offers: Vec<StoredOffer>,
        named: Option<&Self>,
        catalogue: &Catalogue,
    ) -> HashMap<i32, Slots> {
        let mut on_pages: HashMap<i32, Slots> = HashMap::new();
        let mut sold: BTreeMap<i32, StoredOffer> = BTreeMap::new();
        for offer in offers {
            if let Some(problem) = offer.problem() {
                tracing::error!(offer = offer.id, problem, "an offer is left out");
            } else if (offer.contents != "0" || offer.icon > 0)
                && self.pages.contains_key(&offer.page)
            {
                sold.insert(offer.id, offer);
            }
        }
        let contents: Vec<Contents> = sold
            .values()
            .map(|offer| {
                Contents::read((&offer.contents, offer.amount), |other| {
                    if other == offer.id {
                        return None;
                    }
                    if let Some(named) = named {
                        return named.written(other);
                    }
                    let other = sold.get(&other)?;
                    Some((other.contents.as_str(), other.amount))
                })
            })
            .collect();
        for (record, contents) in sold.into_values().zip(contents) {
            let offer = Offer::new(record, contents, catalogue);
            let id = offer.record.id;
            if let Some(page) = self.pages.get_mut(&offer.record.page) {
                on_pages.entry(page.record.id).or_default().put(id);
                if let Some(number) = offer.found_by() {
                    page.finds.push(number);
                    self.finds.insert(number, id);
                }
            }
            self.offers.insert(id, offer);
        }
        on_pages
    }

    /// What is written for an offer.
    fn written(&self, id: i32) -> Option<contents::Written<'_>> {
        let offer = &self.offers.get(&id)?.record;
        Some((offer.contents.as_str(), offer.amount))
    }
}

/// Whether a page is only there for those under it.
pub(crate) fn is_heading(page: &Page) -> bool {
    page.layout.is == Trait::Heading
}

/// Whether a page has what somebody bought before.
pub(crate) fn has_recent(page: &Page) -> bool {
    page.layout.is == Trait::Recent
}
