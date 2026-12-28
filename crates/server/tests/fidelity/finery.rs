//! What names are dressed up with, held to the emulator's own classes.

use polaris_server::chat::{Word, WordFilter};
use polaris_server::finery::rules::{
    Buyer, Cost, Refusal, Wish, fold, from_shop, given, icon_costs, made_up,
};
use polaris_server::finery::{Finery, IconOffer, NickIcon, Offers, Prefix, order, packet};
use polaris_server::purse::{Currency, Purse};

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let pairs = (0..digits.len()).step_by(2);
    let bytes = pairs.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn each(written: &str) -> impl Iterator<Item = &str> {
    written.split(';').filter(|part| *part != "-")
}

fn number(written: &str) -> i32 {
    written.parse().unwrap()
}

fn own(written: &str) -> Prefix {
    let parts: Vec<&str> = written.split(',').collect();
    Prefix {
        id: number(parts[0]),
        name: text(parts[1]),
        text: text(parts[2]),
        colour: text(parts[3]),
        icon: text(parts[4]),
        effect: text(parts[5]),
        font: text(parts[6]),
        points: number(parts[7]),
        currency: number(parts[8]),
        offer: number(parts[9]),
        is_own: parts[10] == "1",
        is_worn: parts[11] == "1",
    }
}

fn offered(written: &str) -> Prefix {
    let (offer, rest) = written.split_once(',').unwrap();
    Prefix {
        offer: number(offer),
        ..own(&format!("0,{rest},{offer},0,0"))
    }
}

fn icon(written: &str) -> IconOffer {
    let parts: Vec<&str> = written.split(',').collect();
    IconOffer {
        key: parts[0].to_owned(),
        name: text(parts[1]),
        points: number(parts[2]),
        currency: number(parts[3]),
    }
}

fn worn_icon(written: &str) -> NickIcon {
    let parts: Vec<&str> = written.split(',').collect();
    NickIcon {
        id: number(parts[0]),
        key: parts[1].to_owned(),
        is_worn: parts[2] == "1",
    }
}

fn wish(row: &[&str]) -> Wish {
    Wish {
        text: text(row[0]),
        colour: text(row[1]),
        icon: text(row[2]),
        effect: text(row[3]),
        font: row.get(4).map(|font| text(font)).unwrap_or_default(),
    }
}

/// The same line as the emulator has written.
fn told(outcome: Result<(Prefix, Vec<Cost>), Refusal>, names: (&str, &str)) -> String {
    let hidden = |text: &str| {
        text.bytes()
            .fold(".".to_owned(), |all, byte| format!("{all}{byte:02x}"))
    };
    let (prefix, costs) = match outcome {
        Ok(made) => made,
        Err(Refusal::Said(why)) => return format!("FAILURE\t{}\t-\t-", hidden(&why)),
        Err(Refusal::Theirs) => return "REFRESH\t.\t-\t-".to_owned(),
        Err(Refusal::Unavailable) => return "UNAVAILABLE\t.\t-\t-".to_owned(),
    };
    let looks = [
        &prefix.name,
        &prefix.text,
        &prefix.colour,
        &prefix.icon,
        &prefix.effect,
        &prefix.font,
    ];
    let looks: Vec<String> = looks.map(|text| hidden(text)).into();
    let line = format!(
        "SUCCESS\t.\t0,{},{},{},{},{},0",
        looks.join(","),
        prefix.points,
        prefix.currency,
        prefix.offer,
        i32::from(prefix.is_own)
    );
    format!("{line}\t{}", paid(&costs, names))
}

fn paid(costs: &[Cost], (what, why): (&str, &str)) -> String {
    let costs = costs.iter();
    let costs: Vec<String> = costs
        .map(|(currency, amount, _)| format!("{}:-{amount}:{what}:{why}", currency.get()))
        .collect();
    if costs.is_empty() {
        "-".to_owned()
    } else {
        costs.join(";")
    }
}

const MADE: (&str, &str) = ("prefix_purchase", "inventory.prefix.purchase");
const SHOP: (&str, &str) = (
    "catalog_prefix_purchase",
    "inventory.catalog_prefix.purchase",
);
const ICON: (&str, &str) = ("nick_icon_purchase", "inventory.nick_icon.purchase");

/// What there is in a hotel.
fn opened(row: &[&str]) -> (Offers, WordFilter) {
    let setting = |setting: &str| {
        let (name, value) = setting.split_once('=').unwrap();
        Some((name.to_owned(), value.parse().ok()?))
    };
    let offers = Offers {
        settings: each(row[1]).filter_map(setting).collect(),
        reserved: each(row[2]).map(text).collect(),
        icons: each(row[4]).map(icon).collect(),
        prefixes: each(row[5]).map(offered).collect(),
    };
    let words = WordFilter::new(
        each(row[3]).map(|word| Word {
            text: text(word),
            ..Word::default()
        }),
        true,
    );
    (offers, words)
}

/// What somebody has.
fn somebody(row: &[&str]) -> (Finery, Buyer) {
    let finery = Finery {
        prefixes: each(row[1]).map(own).collect(),
        icons: each(row[2]).map(worn_icon).collect(),
        order: row[3].to_owned(),
    };
    let of = [(0, row[7]), (5, row[8])];
    let of = of.map(|(currency, amount)| (Currency::new(currency), number(amount)));
    let buyer = Buyer {
        rank: number(row[4]),
        is_locked: row[5] == "1",
        purse: Purse::new(of.into_iter().chain([(Currency::CREDITS, number(row[6]))])),
    };
    (finery, buyer)
}

#[test]
#[ignore = "finery.txt is made, and is still to be put into tests/golden by hand"]
fn names_are_dressed_up_as_the_emulator_dresses_them() {
    let path = std::env::var("POLARIS_FINERY_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/finery.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut held = 0;
    let (mut finery, mut offers) = (Finery::default(), Offers::default());
    let mut words = WordFilter::new([], true);
    let mut buyer = Buyer {
        rank: 1,
        is_locked: false,
        purse: Purse::default(),
    };
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let row: Vec<&str> = line.split('\t').collect();
        held += 1;
        match row[0] {
            "fold" => assert_eq!(fold(&text(row[1])), text(row[2]), "{line}"),
            "order" => assert_eq!(order(&text(row[1])), text(row[2]), "{line}"),
            "hotel" => (offers, words) = opened(&row),
            "own" => (finery, buyer) = somebody(&row),
            "all" => assert_eq!(
                super::hex(&packet::everything(&finery, &offers).unwrap()),
                row[1]
            ),
            "prefixes" => assert_eq!(
                super::hex(&packet::prefixes(&finery.prefixes).unwrap()),
                row[1]
            ),
            "worn" => assert_eq!(super::hex(&packet::worn(finery.worn()).unwrap()), row[1]),
            "received" => {
                assert_eq!(
                    super::hex(&packet::received(finery.worn().unwrap()).unwrap()),
                    row[1]
                );
            }
            "made" => {
                let made = made_up(&wish(&row[1..6]), (&finery, &offers), &words, &buyer);
                assert_eq!(told(made, MADE), row[6..].join("\t"), "{line}\n{offers:?}");
            }
            "given" => {
                let why = given(&wish(&row[1..5]), (&finery, &offers), &words).err();
                let expected = Some(row[5]).filter(|why| *why != "-").map(text);
                assert_eq!(why, expected, "{line}\n{offers:?}");
            }
            "shop" => {
                let bought = from_shop(number(row[1]), (&finery, &offers), Some(&buyer));
                assert_eq!(
                    told(bought, SHOP),
                    row[2..].join("\t"),
                    "{line}\n{offers:?}"
                );
            }
            "grant" => {
                let bought = from_shop(number(row[1]), (&finery, &offers), None);
                assert_eq!(
                    told(bought, SHOP),
                    row[2..].join("\t"),
                    "{line}\n{offers:?}"
                );
            }
            "icon" => match icon_costs(row[1], (&finery.icons, &offers), &buyer) {
                Ok(costs) => assert_eq!(["SUCCESS", ".", "-", &paid(&costs, ICON)], row[2..]),
                Err(why) => assert_eq!(("FAILURE", why), (row[2], text(row[3]).as_str()), "{line}"),
            },
            "odd" => {
                let wish = Wish {
                    text: text(row[1]),
                    colour: "#ffffff".to_owned(),
                    ..Wish::default()
                };
                let none = WordFilter::new([], true);
                let why = given(&wish, (&Finery::default(), &Offers::default()), &none).err();
                assert_eq!(why.is_some(), row[2] == "1", "{line}");
            }
            other => panic!("nobody knows what {other} is"),
        }
    }
    assert!(held > 5_000, "{held}");
}
