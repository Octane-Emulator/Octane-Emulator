//! The window that a client has for contracts.
//!
//! It knows furniture by its pictures, and shows a whole contract at once. Not every contract from an older room fits in it:
//! those that do not, and bespoke ones, have a form like any other box.

use polaris_protocol::{Header, Packet, PacketReader, PacketWriter, ReadError, WriteError};

use super::{
    Clause, Contract, ContractKind, Earnings, Good, LONGEST_PRAISE, LONGEST_REQUEST, Layout,
    MOST_COINS, MOST_PIECES, Wares, merged,
};
use crate::furniture::ItemId;
use crate::furniture::chest::{Sort, Term, write_terms};
use crate::furniture::packet::length;

const EDIT: Header = Header::new(9348);
const CONTENTS: Header = Header::new(9349);
const DRAFTED: Header = Header::new(9352);

/// How many ways to pay fit in it, and how many things each of them.
const MOST_PRICES: usize = 3;
const MOST_TERMS: usize = 5;

/// How long the name of a poster can be, in the client's units.
const LONGEST_POSTER: usize = 20;

/// The name of the text that says that a contract cannot be like that.
const INVALID: &str = "invalid_rules";

/// A contract as the window shows it, or as somebody wants it. Nothing in it has been looked at yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The number of the box.
    pub id: i32,
    /// What it is for, by the client's number.
    kind: i16,
    /// What people give, if it says so. The articles in it are not known, only their pictures.
    prices: Option<Vec<Vec<Term>>>,
    /// What they get, if it says so.
    returns: Option<Vec<Term>>,
    /// What else there is to it.
    rest: Rest,
}

/// What a contract says besides, which is not the same for all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rest {
    Payment {
        mode: i16,
        request: String,
        layout: String,
    },
    Reward {
        earnings: i16,
        is_shown: bool,
        praise: String,
    },
    Trade,
}

/// The number for whoever gives what a contract says. For those who give what they like it is 0.
const SPECIFIC: i16 = 1;

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

impl Draft {
    /// Reads what a client sends. Nothing is what there is not in any contract.
    ///
    /// # Errors
    ///
    /// [`ReadError`] when it ends too early.
    pub fn read(body: &mut PacketReader<'_>) -> Result<Option<Self>, ReadError> {
        let (id, kind) = (body.read_i32()?, body.read_i16()?);
        if !(0..=2).contains(&kind) {
            return Ok(None);
        }
        let prices = if body.read_bool()? {
            let count = usize::try_from(body.read_i32()?).unwrap_or(usize::MAX);
            if count > MOST_PRICES {
                return Ok(None);
            }
            let mut prices = Vec::with_capacity(count);
            for _ in 0..count {
                let Some(price) = read_terms(body)? else {
                    return Ok(None);
                };
                prices.push(price);
            }
            Some(prices)
        } else {
            None
        };
        let returns = if body.read_bool()? {
            let Some(returns) = read_terms(body)? else {
                return Ok(None);
            };
            Some(returns)
        } else {
            None
        };
        let rest = match kind {
            0 => Rest::Payment {
                mode: body.read_i16()?,
                request: body.read_string()?.into_owned(),
                layout: body.read_string()?.into_owned(),
            },
            2 => Rest::Reward {
                earnings: body.read_i16()?,
                is_shown: body.read_bool()?,
                praise: body.read_string()?.into_owned(),
            },
            _ => Rest::Trade,
        };
        let draft = Self {
            id,
            kind,
            prices,
            returns,
            rest,
        };
        Ok((body.remaining() == 0).then_some(draft))
    }

    /// A contract as the window shows it, if all it says fits in there.
    #[must_use]
    pub fn of(id: ItemId, contract: &Contract, wares: &Wares) -> Option<Self> {
        let kind = contract.kind;
        let is_payment = kind == ContractKind::Payment;
        let is_reward = kind == ContractKind::Reward;
        if kind == ContractKind::Bespoke {
            return None;
        }
        let prices: Vec<_> = contract
            .prices
            .iter()
            .filter(|price| !price.is_empty())
            .collect();
        let has_too_much =
            (is_reward && !prices.is_empty()) || (is_payment && !contract.returns.is_empty());
        if has_too_much || prices.len() > MOST_PRICES {
            return None;
        }
        let prices: Option<Vec<Vec<Term>>> = prices
            .into_iter()
            .map(|price| shown(price, wares))
            .collect();
        let (prices, returns) = (prices?, shown(&contract.returns, wares)?);
        Some(Self {
            id: id.shown(),
            kind: kind.number(),
            prices: (!is_reward).then_some(prices),
            returns: (!is_payment).then_some(returns),
            rest: match kind {
                ContractKind::Payment => Rest::Payment {
                    mode: i16::from(!contract.is_donation),
                    request: contract.request.clone(),
                    layout: contract.layout.name().to_owned(),
                },
                ContractKind::Reward => Rest::Reward {
                    earnings: i16::try_from(contract.earnings.number()).unwrap_or_default(),
                    is_shown: contract.is_shown,
                    praise: contract.praise.clone(),
                },
                ContractKind::Trade | ContractKind::Bespoke => Rest::Trade,
            },
        })
    }

    /// The contract as somebody wants it, if it can be like that.
    #[must_use]
    pub fn settle(&self, before: &Contract, wares: &Wares) -> Option<Contract> {
        if before.kind == ContractKind::Bespoke || self.kind != before.kind.number() {
            return None;
        }
        let mut contract = before.clone();
        let is_right = match (&self.rest, &self.prices, &self.returns) {
            (
                Rest::Payment {
                    mode,
                    request,
                    layout,
                },
                Some(prices),
                None,
            ) => {
                contract.is_donation = *mode != SPECIFIC;
                contract.request.clone_from(request);
                contract.layout = Layout::of(layout)?;
                let is_mode = *mode == 0 || (*mode == SPECIFIC && !prices.is_empty());
                is_mode && units(request) <= LONGEST_REQUEST
            }
            (
                Rest::Reward {
                    earnings,
                    is_shown,
                    praise,
                },
                None,
                Some(_),
            ) => {
                contract.earnings = Earnings::of((*earnings).into());
                contract.is_shown = *is_shown;
                contract.praise.clone_from(praise);
                contract.earnings.number() == i32::from(*earnings)
                    && units(praise) <= LONGEST_PRAISE
            }
            (Rest::Trade, Some(prices), Some(_)) => !prices.is_empty(),
            _ => false,
        };
        if !is_right {
            return None;
        }
        let prices = self.prices.iter().flatten();
        let prices: Option<Vec<Vec<Clause>>> =
            prices.map(|price| meant(price, before, wares)).collect();
        contract.prices = prices?;
        if contract.prices.is_empty() {
            contract.prices.push(Vec::new());
        }
        contract.returns = match &self.returns {
            Some(returns) => meant(returns, before, wares)?,
            None => Vec::new(),
        };
        Some(contract)
    }
}

fn read_terms(body: &mut PacketReader<'_>) -> Result<Option<Vec<Term>>, ReadError> {
    let count = usize::try_from(body.read_i32()?).unwrap_or(usize::MAX);
    if count > MOST_TERMS {
        return Ok(None);
    }
    let mut terms = Vec::with_capacity(count);
    for _ in 0..count {
        let (kind, amount) = (body.read_u8()?, body.read_i32()?);
        terms.push(match kind {
            0 => Term::Coins(amount),
            1 => {
                let sort = Sort {
                    is_wall: body.read_bool()?,
                    article: 0,
                    sprite: body.read_i32()?,
                    poster: body.read_string()?.into_owned(),
                };
                if units(&sort.poster) > LONGEST_POSTER {
                    return Ok(None);
                }
                Term::Furniture(sort, amount)
            }
            _ => return Ok(None),
        });
    }
    Ok(Some(terms))
}

/// What the window shows for some of what a contract says, if it can.
fn shown(clauses: &[Clause], wares: &Wares) -> Option<Vec<Term>> {
    let clauses = merged(clauses);
    if clauses.len() > MOST_TERMS {
        return None;
    }
    let terms = clauses.into_iter().map(|clause| match clause.what {
        Good::Money(super::CREDITS) if clause.amount <= MOST_COINS => {
            Some(Term::Coins(clause.amount))
        }
        Good::Furniture {
            is_wall,
            article,
            poster,
        } if clause.amount <= MOST_PIECES && wares.is_fit(article) => {
            let sort = Sort {
                is_wall,
                article: 0,
                sprite: wares.sprite(article),
                poster,
            };
            Some(Term::Furniture(sort, clause.amount))
        }
        _ => None,
    });
    terms.collect()
}

/// What somebody means by some of what they want a contract to say, if there is such a thing.
fn meant(terms: &[Term], before: &Contract, wares: &Wares) -> Option<Vec<Clause>> {
    if terms.is_empty() {
        return None;
    }
    let clauses = terms.iter().map(|term| match term {
        Term::Coins(amount) => (1..=MOST_COINS).contains(amount).then_some(Clause {
            what: Good::Money(super::CREDITS),
            amount: *amount,
        }),
        Term::Furniture(sort, amount) => {
            // Where several articles look the same, it is still about the one it was about.
            let preferred = before.clauses().find_map(|clause| match clause.what {
                Good::Furniture {
                    is_wall, article, ..
                } if is_wall == sort.is_wall && wares.sprite(article) == sort.sprite => {
                    Some(article)
                }
                _ => None,
            });
            let article =
                wares.article(sort.is_wall, sort.sprite, preferred.unwrap_or_default())?;
            let is_right = (1..=MOST_PIECES).contains(amount) && wares.is_fit(article);
            is_right.then(|| Clause {
                what: Good::Furniture {
                    is_wall: sort.is_wall,
                    article,
                    poster: if sort.is_wall {
                        sort.poster.clone()
                    } else {
                        String::new()
                    },
                },
                amount: *amount,
            })
        }
    });
    clauses.collect()
}

/// Has a client open the window. It asks for what is in there.
///
/// # Errors
///
/// Never.
pub fn edit(contract: ItemId) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(EDIT, 4);
    packet.write_i32(contract.shown());
    Packet::seal(packet)
}

/// What the window shows.
///
/// # Errors
///
/// [`WriteError`] when a text is too long to send.
pub fn contents(draft: &Draft) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::new(CONTENTS);
    packet.write_i32(draft.id);
    packet.write_i16(draft.kind);
    packet.write_bool(draft.prices.is_some());
    if let Some(prices) = &draft.prices {
        packet.write_i32(length(prices.len()));
        for price in prices {
            write_terms(&mut packet, price)?;
        }
    }
    packet.write_bool(draft.returns.is_some());
    if let Some(returns) = &draft.returns {
        write_terms(&mut packet, returns)?;
    }
    match &draft.rest {
        Rest::Payment {
            mode,
            request,
            layout,
        } => {
            packet.write_i16(*mode);
            packet.write_string(request)?;
            packet.write_string(layout)?;
        }
        Rest::Reward {
            earnings,
            is_shown,
            praise,
        } => {
            packet.write_i16(*earnings);
            packet.write_bool(*is_shown);
            packet.write_string(praise)?;
        }
        Rest::Trade => {}
    }
    Packet::seal(packet)
}

/// A contract is as somebody wants it now, or cannot be like that.
///
/// # Errors
///
/// Never.
pub fn drafted(contract: ItemId, is_done: bool) -> Result<Packet, WriteError> {
    let mut packet = PacketWriter::with_capacity(DRAFTED, 32);
    packet.write_i32(contract.shown());
    packet.write_bool(is_done);
    packet.write_string(if is_done { "" } else { INVALID })?;
    Packet::seal(packet)
}
