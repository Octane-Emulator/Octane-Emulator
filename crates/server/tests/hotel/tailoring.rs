//! Clothes that are made over, so that nobody wears what is not for them.

use std::sync::Arc;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::club::ClubCare;
use polaris_server::club::Membership;
use polaris_server::looks::pattern::Pattern;
use polaris_server::looks::{Fitting, LooksCare, Tailor};

use crate::adorning::{furnished, inside, use_it};
use crate::looks::{keep, wear};
use crate::memory::Tables;
use crate::people::{grant, rooms, talk, text, together, with};
use crate::world::World;

const LOOKS: u16 = 3920;
const LOOKS_LIKE: u16 = 2429;

/// Everybody has a head, of which only one has a colour for all. There is a coat for the club, and one that is sold.
const PATTERN: &str = r#"<figuredata><colors><palette id="1">
<color id="1" index="0" club="0" selectable="1">FFF</color><color id="2" index="1" club="2" selectable="1">AAA</color>
</palette></colors><sets>
<settype type="hd" paletteid="1" mand_m_0="1" mand_f_0="1" mand_m_1="1" mand_f_1="1">
<set id="180" gender="U" club="0" colorable="1" selectable="1" sellable="0"/></settype>
<settype type="ch" paletteid="1" mand_m_0="0" mand_f_0="0" mand_m_1="0" mand_f_1="0">
<set id="1" gender="U" club="0" colorable="1" selectable="1" sellable="0"/>
<set id="10" gender="U" club="2" colorable="1" selectable="1" sellable="0"/>
<set id="20" gender="U" club="0" colorable="1" selectable="1" sellable="1"/></settype>
</sets></figuredata>"#;

fn house(when: Fitting) -> House {
    let tailor = Tailor {
        pattern: Arc::new(Pattern::read(PATTERN).unwrap()),
        when: vec![when],
    };
    House {
        looks: LooksCare {
            checks_sold: false,
            tailor: Some(tailor),
            ..LooksCare::default()
        },
        club: ClubCare {
            looks_every: Some(1),
            ..ClubCare::default()
        },
        ..World::house()
    }
}

fn worn(tables: &Tables) -> Option<String> {
    tables.looks.get(&(1, 0)).map(|look| look.figure.clone())
}

#[tokio::test]
async fn whoever_comes_in_has_only_what_is_for_them() {
    let world = World::open(house(Fitting::Arrival), |tables| {
        with(tables, 1, |one| {
            "ch-10-1.hd-180-2".clone_into(&mut one.figure);
        });
    })
    .await;
    let _one = world.log_in(1).await;
    world.keeps(worn, Some("hd-180-1".to_owned())).await;
}

#[tokio::test]
async fn what_somebody_puts_on_or_keeps_is_made_over() {
    let world = World::open(house(Fitting::Change), rooms).await;
    let mut one = world.log_in(1).await;
    wear(&mut one, "F", "ch-20-2.hd-180-2").await;
    assert_eq!(text(&mut one, LOOKS_LIKE).await, "hd-180-1");
    keep(&mut one, 3, "ch-1-2").await;
    let kept = |tables: &Tables| tables.looks.get(&(1, 3)).map(|look| look.figure.clone());
    world.keeps(kept, Some("ch-1-1.hd-180-1".to_owned())).await;
}

#[tokio::test]
async fn whoever_copies_somebody_does_not_have_all_of_it() {
    let world = World::open(house(Fitting::Copy), |tables| {
        rooms(tables);
        with(tables, 1, |one| grant(one, "cmd_mimic"));
        with(tables, 2, |two| {
            "ch-10-1.hd-180-2".clone_into(&mut two.figure);
        });
    })
    .await;
    let [mut one, _two] = together(&world).await;
    talk(&mut one, ":mimic user-2").await;
    world.keeps(worn, Some("hd-180-1".to_owned())).await;
}

#[tokio::test]
async fn a_mannequin_and_a_gate_have_things_that_are_not_for_everybody() {
    for (when, kind, state, right) in [
        (Fitting::Mannequin, "mannequin", "M:ch-10-2:Red", "hd-180-1"),
        (
            Fitting::Kit,
            "football_gate",
            "ch-1-2;ch-1-2",
            "ch-1-1.hd-180-1",
        ),
    ] {
        let world = World::open(house(when), furnished(kind, state)).await;
        let mut two = inside(&world, 2).await;
        if when == Fitting::Kit {
            two.walk(2, 2).await;
        } else {
            use_it(&mut two).await;
        }
        let told = two.until(LOOKS).await;
        let mut body = PacketReader::new(&told);
        body.read_i32().unwrap();
        assert_eq!(body.read_string().unwrap(), right, "{kind}");
    }
}

#[tokio::test]
async fn whoever_is_out_of_the_club_is_out_of_its_clothes() {
    let world = World::open(house(Fitting::ClubOver), |tables| {
        with(tables, 1, |one| {
            "ch-10-2.hd-180-2".clone_into(&mut one.figure);
            one.club = Membership {
                until: 5,
                is_open: true,
                ..one.club
            };
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(text(&mut one, LOOKS_LIKE).await, "hd-180-1");
    world.keeps(worn, Some("hd-180-1".to_owned())).await;
}
