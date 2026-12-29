//! What is wrong with the shop.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::books::References;
use super::{Change, OfferRecord, PageRecord, Side, Sort, Stock};
use crate::order;
use crate::soundboard::folder::is_blank;
use crate::soundboard::trim;

/// How pages can look, as the emulator has it. One of them the database does not know.
const LAYOUTS: [&str; 48] = [
    "default_3x3",
    "guild_furni",
    "guilds",
    "guild_forum",
    "info_duckets",
    "info_rentables",
    "info_loyalty",
    "loyalty_vip_buy",
    "bots",
    "pets",
    "pets2",
    "pets3",
    "club_gift",
    "frontpage",
    "badge_display",
    "spaces_new",
    "spaces",
    "soundmachine",
    "info_pets",
    "club_buy",
    "roomads",
    "trophies",
    "single_bundle",
    "marketplace",
    "marketplace_own_items",
    "recycler",
    "recycler_info",
    "recycler_prizes",
    "sold_ltd_items",
    "plasto",
    "default_3x3_color_grouping",
    "recolorable_furniture",
    "recent_purchases",
    "room_bundle",
    "petcustomization",
    "root",
    "vip_buy",
    "frontpage_featured",
    "productpage1",
    "collectibles",
    "builders_club_addons",
    "builders_club_frontpage",
    "builders_club_loyalty",
    "monkey",
    "niko",
    "mad_money",
    "custom_prefix",
    "page_heading",
];

/// What stands before the number of an offer that is part of another.
const ANOTHER: char = '@';

/// Something that is wrong with a page or an offer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fault {
    /// What sort of fault.
    pub code: &'static str,
    /// What it is about.
    pub sort: Sort,
    /// Which one.
    pub number: i32,
    /// What of it.
    pub field: &'static str,
    /// The fault in words.
    pub message: String,
}

type Key = (Side, i32);

/// The pages and offers that a change can make a difference to.
struct Scope {
    pages: BTreeSet<Key>,
    offers: BTreeSet<Key>,
}

/// Whether a page can look like this.
#[must_use]
pub(super) fn is_layout(name: &str) -> bool {
    LAYOUTS.contains(&name)
}

/// Everything that is wrong.
pub(super) fn faults(stock: &Stock, references: &References) -> Vec<Fault> {
    let mut found = Vec::new();
    let pages: Vec<&PageRecord> = stock.pages.values().collect();
    pages_faults(stock, &pages, &mut found);
    for offer in stock.offers.values() {
        offer_faults(stock, offer, references, &mut found);
    }
    found
}

/// What is wrong after changes that was not before.
pub(super) fn introduced(
    before: &Stock,
    after: &Stock,
    changes: &[Change],
    references: &References,
) -> Vec<Fault> {
    let scope = Scope::of(changes, before, after);
    let old: HashSet<Fault> = scope.faults(before, references).into_iter().collect();
    let mut new = scope.faults(after, references);
    new.retain(|fault| !old.contains(fault));
    new
}

fn include_numbers(page: &PageRecord) -> impl Iterator<Item = (&str, Option<i32>)> {
    let includes = page.draft.includes.as_deref().unwrap_or_default();
    let includes = Some(includes).filter(|includes| !is_blank(includes));
    let parts = includes
        .into_iter()
        .flat_map(|includes| includes.split(';'));
    parts.map(|part| (part, trim(part).parse().ok()))
}

impl Scope {
    fn of(changes: &[Change], before: &Stock, after: &Stock) -> Self {
        let of = |sort| {
            let changes = changes.iter().filter(move |change| change.sort == sort);
            changes.map(|change| (change.side, change.number))
        };
        let seeds: BTreeSet<Key> = of(Sort::Page).collect();
        let mut pages = seeds.clone();
        let mut offers: BTreeSet<Key> = of(Sort::Offer).collect();
        expand(before, &seeds, &mut pages);
        expand(after, &seeds, &mut pages);
        // Only whether a page is there makes a difference to what is on it.
        let turned: BTreeSet<Key> = pages
            .iter()
            .filter(|key| before.pages.contains_key(key) != after.pages.contains_key(key))
            .copied()
            .collect();
        if !turned.is_empty() {
            for stock in [before, after] {
                let on = stock.offers.iter();
                let on =
                    on.filter(|((side, _), offer)| turned.contains(&(*side, offer.draft.page)));
                offers.extend(on.map(|(key, _)| *key));
            }
        }
        Self { pages, offers }
    }

    fn faults(&self, stock: &Stock, references: &References) -> Vec<Fault> {
        let mut found = Vec::new();
        let pages = self.pages.iter().filter_map(|key| stock.pages.get(key));
        let pages: Vec<&PageRecord> = pages.collect();
        pages_faults(stock, &pages, &mut found);
        for offer in self.offers.iter().filter_map(|key| stock.offers.get(key)) {
            offer_faults(stock, offer, references, &mut found);
        }
        found
    }
}

/// Adds the pages beside and under those that are changed, and those that sell the same as any of them.
fn expand(stock: &Stock, seeds: &BTreeSet<Key>, pages: &mut BTreeSet<Key>) {
    let mut children: BTreeMap<Key, Vec<i32>> = BTreeMap::new();
    for page in stock.pages.values() {
        let under = children.entry((page.side, page.draft.parent)).or_default();
        under.push(page.id);
    }
    let under = |key: &Key| children.get(key).map(Vec::as_slice).unwrap_or_default();
    for seed in seeds {
        if let Some(page) = stock.pages.get(seed) {
            let beside = under(&(page.side, page.draft.parent));
            pages.extend(beside.iter().map(|&id| (page.side, id)));
        }
    }
    let mut pending: Vec<Key> = seeds.iter().copied().collect();
    while let Some(key) = pending.pop() {
        for &child in under(&key) {
            if pages.insert((key.0, child)) {
                pending.push((key.0, child));
            }
        }
    }
    let mut numbers: BTreeSet<i32> = pages.iter().map(|&(_, id)| id).collect();
    numbers.remove(&0);
    let includes = |page: &&PageRecord| {
        include_numbers(page).any(|(_, id)| id.is_some_and(|id| numbers.contains(&id)))
    };
    let including = stock.pages.values().filter(includes);
    pages.extend(including.map(|page| (page.side, page.id)));
}

fn pages_faults(stock: &Stock, pages: &[&PageRecord], found: &mut Vec<Fault>) {
    let mut places: Vec<((Side, i32, i32), Vec<i32>)> = Vec::new();
    let mut index: BTreeMap<(Side, i32, i32), usize> = BTreeMap::new();
    for page in pages {
        let draft = &page.draft;
        let fault = |code, field, message| Fault {
            code,
            sort: Sort::Page,
            number: page.id,
            field,
            message,
        };
        if draft.parent > 0 && !stock.pages.contains_key(&(page.side, draft.parent)) {
            let message = format!("Parent page {} does not exist", draft.parent);
            found.push(fault("PAGE_PARENT_MISSING", "parentId", message));
        }
        let layout = draft.layout.as_deref();
        if !layout.is_some_and(is_layout) {
            let message = format!("Unsupported page layout: {}", layout.unwrap_or("null"));
            found.push(fault("PAGE_LAYOUT_UNSUPPORTED", "pageLayout", message));
        }
        let place = (page.side, draft.parent, draft.position);
        let at = *index.entry(place).or_insert_with(|| {
            places.push((place, Vec::new()));
            places.len().saturating_sub(1)
        });
        if let Some((_, pages)) = places.get_mut(at) {
            pages.push(page.id);
        }
        for (part, id) in include_numbers(page) {
            match id.filter(|&id| id > 0) {
                Some(id) if stock.pages.contains_key(&(page.side, id)) => {}
                Some(id) => {
                    let message = format!("Included page {id} does not exist");
                    found.push(fault("PAGE_INCLUDE_MISSING", "includes", message));
                }
                None => {
                    let message = format!("Invalid included page ID: {part}");
                    found.push(fault("PAGE_INCLUDE_INVALID", "includes", message));
                }
            }
        }
        if let Some(hidden) = hidden_above(stock, page) {
            let message = format!("Visible page is unreachable: ancestor page {hidden} is hidden");
            found.push(fault("PAGE_ANCESTOR_NOT_AVAILABLE", "parentId", message));
        }
    }
    let hashes = places.iter().map(|(place, _)| hash_of(*place)).collect();
    for at in order::places_of(hashes) {
        let Some(((_, _, position), pages)) = places.get(at).filter(|(_, pages)| pages.len() > 1)
        else {
            continue;
        };
        found.extend(pages.iter().map(|&number| Fault {
            code: "PAGE_SIBLING_ORDER_DUPLICATE",
            sort: Sort::Page,
            number,
            field: "orderNum",
            message: format!("Sibling order {position} is used more than once"),
        }));
    }
    cycles(stock, pages, found);
}

/// The number Java has for a place among pages, which says in which order it comes by them.
fn hash_of((side, parent, position): (Side, i32, i32)) -> i32 {
    let name = side.name().bytes();
    let name = name.fold(0_i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte.into())
    });
    let hash = name.wrapping_mul(31).wrapping_add(parent);
    hash.wrapping_mul(31).wrapping_add(position)
}

/// The first page above one in the list that is not in it.
fn hidden_above(stock: &Stock, page: &PageRecord) -> Option<i32> {
    if !page.draft.is_visible {
        return None;
    }
    let mut seen = HashSet::new();
    let mut parent = page.draft.parent;
    while parent > 0 && seen.insert(parent) {
        let above = stock.pages.get(&(page.side, parent))?;
        if !above.draft.is_visible {
            return Some(above.id);
        }
        parent = above.draft.parent;
    }
    None
}

fn cycles(stock: &Stock, pages: &[&PageRecord], found: &mut Vec<Fault>) {
    let mut told: HashSet<Key> = HashSet::new();
    for page in pages {
        let mut path: Vec<i32> = Vec::new();
        let mut at = BTreeMap::new();
        let mut now = page.id;
        while let Some(on) = stock.pages.get(&(page.side, now)).filter(|_| now > 0) {
            if let Some(&start) = at.get(&now) {
                for &number in path.iter().skip(start) {
                    if told.insert((page.side, number)) {
                        found.push(Fault {
                            code: "PAGE_CYCLE",
                            sort: Sort::Page,
                            number,
                            field: "parentId",
                            message: "Page hierarchy contains a cycle".to_owned(),
                        });
                    }
                }
                break;
            }
            at.insert(now, path.len());
            path.push(now);
            now = on.draft.parent;
        }
    }
}

fn offer_faults(
    stock: &Stock,
    offer: &OfferRecord,
    references: &References,
    found: &mut Vec<Fault>,
) {
    let draft = &offer.draft;
    let fault = |code, field, message| Fault {
        code,
        sort: Sort::Offer,
        number: offer.id,
        field,
        message,
    };
    if !stock.pages.contains_key(&(offer.side, draft.page)) {
        let message = format!("Offer page {} does not exist", draft.page);
        found.push(fault("OFFER_PAGE_MISSING", "pageId", message));
    }
    contents_faults(offer, references, found);
    let is_song = draft
        .name
        .as_deref()
        .unwrap_or_default()
        .starts_with("SONG ");
    if is_song && (draft.song <= 0 || draft.details.as_deref().is_none_or(is_blank)) {
        let message = "Sound offers require both a song ID and soundtrack code".to_owned();
        found.push(fault("OFFER_SOUND_REFERENCE_MISSING", "songId", message));
    }
    if draft.credits < 0 || draft.points < 0 || draft.amount <= 0 {
        let message =
            "Credits and points cannot be negative and amount must be positive".to_owned();
        found.push(fault("OFFER_PRICE_INVALID", "price", message));
    }
    if draft.points > 0 && !references.currencies.contains(&draft.currency) {
        let message = format!("Unsupported points currency: {}", draft.currency);
        found.push(fault("OFFER_CURRENCY_UNSUPPORTED", "pointsType", message));
    }
    let sold = references.sold.get(&offer.id).copied().unwrap_or(0);
    if draft.edition < sold {
        let message = format!(
            "Limited stack {} is lower than the live sold count {sold}",
            draft.edition
        );
        found.push(fault(
            "OFFER_LIMITED_STACK_BELOW_SALES",
            "limitedStack",
            message,
        ));
    }
}

fn contents_faults(offer: &OfferRecord, references: &References, found: &mut Vec<Fault>) {
    let mut add = |code, message| {
        found.push(Fault {
            code,
            sort: Sort::Offer,
            number: offer.id,
            field: "itemIds",
            message,
        });
    };
    let contents = offer.draft.contents.as_deref().unwrap_or_default();
    if is_blank(contents) {
        let message = "Offer must contain at least one item definition".to_owned();
        add("OFFER_ITEM_INVALID", message);
        return;
    }
    for token in contents.split(';') {
        let other = trim(token).strip_prefix(ANOTHER);
        let Some(number) = number_in(other.unwrap_or_else(|| trim(token))) else {
            add("OFFER_ITEM_INVALID", format!("Invalid item token: {token}"));
            continue;
        };
        if other.is_some() {
            if number == offer.id {
                add("OFFER_ITEM_INVALID", format!("Invalid item token: {token}"));
            }
        } else if !references.articles.contains(&number) {
            let message = format!("Item definition {number} does not exist");
            add("OFFER_ITEM_MISSING", message);
        }
    }
}

/// The number in one part of an offer, if it is a good one, and so is how many of it.
fn number_in(token: &str) -> Option<i32> {
    let is_good = |number: &i32| *number > 0;
    let mut parts = token.split(':');
    let number = parts.next()?.parse().ok().filter(is_good)?;
    if let Some(amount) = parts.next() {
        amount.parse().ok().filter(is_good)?;
    }
    parts.next().is_none().then_some(number)
}
