//! What boxes are written down as that find something, leave some of what is found or count it.

use polaris_game::ItemId;
use polaris_game::furniture::wired::{
    Action, Area, BoxKind, Check, Comparison, Filter, FurniSource, Holder, Picks, Relation,
    Selector, SelectorKind, Setup, Sorts, Sought, Source as Around, Surroundings, UserSource,
};

use super::{Source, Text, numbers};

/// The number the client has for waving, which the boxes that wait for people to do something or ask what they do are about
/// where that cannot be made out.
pub(super) const WAVING: i32 = 0;

/// And that for sitting, which one that finds them is.
const SITTING: i32 = 6;

/// What the actions go by since they have the numbers the client has for them.
const ACTION_NUMBERS: i32 = 2;

/// The numbers for what somebody or something is looked around.
const SURROUNDINGS: [Around; 6] = [
    Around::People(UserSource::Trigger),
    Around::People(UserSource::Signal),
    Around::People(UserSource::Clicked),
    Around::Furni(FurniSource::Trigger),
    Around::Furni(FurniSource::Picked),
    Around::Furni(FurniSource::Signal),
];

/// The numbers for the furniture that some of the same kind is sought of.
const MODELS: [FurniSource; 3] = [
    FurniSource::Picked,
    FurniSource::Signal,
    FurniSource::Trigger,
];

impl Source<'_> {
    pub(super) fn selector(&self, kind: SelectorKind) -> Selector {
        let seeks = match (&self.text, kind, Setup::fresh(BoxKind::Selector(kind))) {
            (Some(text), _, _) => self.sought(kind, text),
            (None, SelectorKind::Named, _) => Sought::Named(Sought::names(self.old)),
            (None, _, Setup::Selector(fresh)) => fresh.seeks,
            (None, ..) => Sought::FurniSignalled,
        };
        Selector {
            narrows: self.is_ticked(|text| &text.filter_existing),
            inverts: self.is_ticked(|text| &text.invert),
            seeks,
        }
    }

    fn sought(&self, kind: SelectorKind, text: &Text) -> Sought {
        let number = |number: Option<i32>| number.unwrap_or_default();
        let picked = picked(text);
        match kind {
            SelectorKind::FurniIn => Sought::FurniIn(area(text)),
            SelectorKind::PeopleIn => Sought::PeopleIn(area(text)),
            SelectorKind::FurniNear => Sought::FurniNear(surroundings(text)),
            SelectorKind::PeopleNear => Sought::PeopleNear(surroundings(text)),
            SelectorKind::Alike => Sought::Alike {
                picks: Picks {
                    source: at(&MODELS, text.source_type),
                    items: picked,
                },
                same_state: text.match_state.unwrap_or_default(),
            },
            SelectorKind::High => Sought::High {
                comparison: Comparison::of(number(text.comparison)),
                hundredths: self.height(),
            },
            SelectorKind::OnFurni => Sought::OnFurni {
                relation: Relation::of(number(text.selection_type)),
                picks: self.plain_picks(),
            },
            SelectorKind::PeopleOnFurni => Sought::PeopleOnFurni(self.plain_picks()),
            SelectorKind::These => Sought::These(picked),
            // Those that go by a variable have a text of their own, and are read by it.
            SelectorKind::FurniSignalled
            | SelectorKind::FurniHaving
            | SelectorKind::PeopleHaving => Sought::FurniSignalled,
            SelectorKind::PeopleSignalled => Sought::PeopleSignalled,
            SelectorKind::Sorts => Sought::Sorts(Sorts::of(number(text.entity_type))),
            SelectorKind::Players => Sought::Players(Sought::team(number(text.team_type))),
            SelectorKind::Doing => Sought::Doing(action(text, SITTING)),
            SelectorKind::Named => {
                Sought::Named(Sought::names(text.names.as_deref().unwrap_or_default()))
            }
            SelectorKind::Holding => Sought::Holding(number(text.hand_item_id)),
            SelectorKind::Members => Sought::Members {
                is_other: text.group_type == Some(1),
                group: number(text.selected_group_id).max(0),
            },
            SelectorKind::Elsewhere => Sought::Elsewhere {
                by_all: text.intersect.unwrap_or_default(),
                count: Sought::stacks(number(text.pick_count)),
                items: picked,
            },
        }
    }

    fn height(&self) -> u16 {
        match self.field(|text| &text.altitude) {
            Some(super::Height::Text(height)) => Sought::height(&height),
            _ => 0,
        }
    }

    /// `2\t5\t1\t200` is how the number is compared, the number, and whether it is of furniture and from
    /// where.
    pub(super) fn count(&self) -> Check {
        let old: Vec<i32> = self
            .old
            .split('\t')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        let (usual, old) = if self.text.is_some() {
            (0, [].as_slice())
        } else {
            (Comparison::Equal.number(), &*old)
        };
        let part = |field: Option<i32>, index: usize| field.or_else(|| old.get(index).copied());
        let comparison = part(self.field(|text| &text.comparison), 0).unwrap_or(usual);
        let quantity = part(self.field(|text| &text.quantity), 1);
        let source = part(self.field(|text| &text.source_type), 3).unwrap_or_default();
        let is_furniture = part(self.field(|text| &text.source_group), 2) == Some(1);
        Check::Count {
            comparison: Comparison::of(comparison),
            quantity: Check::quantity(quantity.unwrap_or_default()),
            of: if is_furniture {
                let source = FurniSource::of(source);
                let source = source.filter(|&source| source != FurniSource::SecondPicks);
                Around::Furni(source.unwrap_or_default())
            } else {
                let users = UserSource::of(source);
                let users = users.filter(|&users| users != UserSource::Reached);
                Around::People(users.unwrap_or_default())
            },
            items: self.present(self.field(|text| &text.item_ids).unwrap_or_default()),
        }
    }

    pub(super) fn filter(&self, of_people: bool) -> Filter {
        let Some(text) = &self.text else {
            return Filter {
                amount: Filter::amount(self.old_number().unwrap_or_default()),
                ..Filter::new(of_people)
            };
        };
        let variable = text.amount_variable_id.filter(|&id| id > 0);
        Filter {
            of_people,
            amount: Filter::amount(text.amount.unwrap_or_default()),
            variable: variable
                .filter(|_| text.amount_from_variable == Some(true))
                .map(ItemId::new),
            holder: Holder::counted(text.amount_target.unwrap_or(1)),
            is_random: text.random_pick.unwrap_or(true),
        }
    }
}

/// The one of these with some number, or else the first.
fn at<T: Copy + Default>(these: &[T], number: Option<i32>) -> T {
    let index = number.and_then(|number| usize::try_from(number).ok());
    let found = index.and_then(|index| these.get(index)).or(these.first());
    found.copied().unwrap_or_default()
}

/// The number of one of these.
fn number_in<T: PartialEq>(these: &[T], one: &T) -> i32 {
    let index = these.iter().position(|other| other == one);
    index
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or_default()
}

/// What was picked, be it still there or not.
fn picked(text: &Text) -> Vec<ItemId> {
    let picked = text.picked_furni_ids.iter().flatten();
    picked.map(|&id| ItemId::new(id)).collect()
}

fn area(text: &Text) -> Area {
    Area {
        x: text.root_x.unwrap_or_default(),
        y: text.root_y.unwrap_or_default(),
        width: text.width.unwrap_or_default(),
        height: text.height.unwrap_or_default(),
    }
}

/// What is stored as one that is no square is left out.
fn surroundings(text: &Text) -> Surroundings {
    let squares = text.tile_offsets.iter().flatten();
    Surroundings {
        around: at(&SURROUNDINGS, text.source_type),
        items: picked(text),
        root: (
            text.target_offset_x.unwrap_or_default(),
            text.target_offset_y.unwrap_or_default(),
        ),
        squares: squares
            .filter_map(|square| match **square {
                [x, y, ..] => Some((x, y)),
                _ => None,
            })
            .collect(),
    }
}

/// What people do, or something usual if it is nothing there is. The actions have had other numbers once.
pub(super) fn action(text: &Text, usual: i32) -> Action {
    let number = text.selected_action.unwrap_or_default();
    let number = if text.action_ids.unwrap_or_default() >= ACTION_NUMBERS {
        number
    } else {
        match number {
            1..=3 => number - 1,
            4..=8 => number,
            9 | 10 => number + 1,
            11 => 3,
            _ => 0,
        }
    };
    let number = if Action::is_known(number) {
        number
    } else {
        usual
    };
    let chosen = |is_chosen: Option<bool>, which: Option<u8>, first: u8| {
        is_chosen
            .unwrap_or_default()
            .then(|| which.unwrap_or(first))
    };
    let (sign, dance) = (
        Action::sign(text.sign_id.unwrap_or_default()),
        Action::dance(text.dance_id.unwrap_or_default()),
    );
    Action::of(
        number,
        chosen(text.sign_filter_enabled, sign, 0),
        chosen(text.dance_filter_enabled, dance, 1),
    )
}

impl Text {
    pub(super) fn of_selector(selector: &Selector) -> Self {
        Self {
            filter_existing: Some(selector.narrows),
            invert: Some(selector.inverts),
            // A selector waits for nothing.
            delay: Some(0),
            ..Self::of_sought(&selector.seeks)
        }
    }

    fn of_sought(sought: &Sought) -> Self {
        match sought {
            Sought::FurniIn(area) | Sought::PeopleIn(area) => Self {
                root_x: Some(area.x),
                root_y: Some(area.y),
                width: Some(area.width),
                height: Some(area.height),
                ..Self::default()
            },
            Sought::FurniNear(around) | Sought::PeopleNear(around) => {
                let squares = around.squares.iter();
                Self {
                    source_type: Some(number_in(&SURROUNDINGS, &around.around)),
                    target_offset_x: Some(around.root.0),
                    target_offset_y: Some(around.root.1),
                    tile_offsets: Some(squares.map(|&(x, y)| vec![x, y]).collect()),
                    picked_furni_ids: Some(numbers(&around.items)),
                    ..Self::default()
                }
            }
            Sought::Alike { picks, same_state } => Self {
                source_type: Some(number_in(&MODELS, &picks.source)),
                match_state: Some(*same_state),
                picked_furni_ids: Some(numbers(&picks.items)),
                ..Self::default()
            },
            Sought::High {
                comparison,
                hundredths,
            } => Self {
                comparison: Some(comparison.number()),
                altitude: Some(super::Height::Text(
                    (f64::from(*hundredths) / 100.0).to_string(),
                )),
                ..Self::default()
            },
            Sought::OnFurni { relation, picks } => Self {
                selection_type: Some(relation.number()),
                ..Self::with(picks)
            },
            Sought::PeopleOnFurni(picks) => Self::with(picks),
            Sought::These(items) => Self {
                picked_furni_ids: Some(numbers(items)),
                ..Self::default()
            },
            // One that goes by a variable has a text of its own.
            Sought::FurniSignalled | Sought::PeopleSignalled | Sought::Having(_) => Self::default(),
            Sought::Sorts(sorts) => Self {
                entity_type: Some(sorts.number()),
                ..Self::default()
            },
            Sought::Players(team) => Self {
                team_type: Some(team.map_or(0, i32::from)),
                ..Self::default()
            },
            Sought::Doing(action) => Self::of_action(*action),
            Sought::Named(names) => Self {
                names: Some(names.clone()),
                ..Self::default()
            },
            Sought::Holding(thing) => Self {
                hand_item_id: Some(*thing),
                ..Self::default()
            },
            Sought::Members { is_other, group } => Self {
                group_type: Some((*is_other).into()),
                selected_group_id: Some(*group),
                ..Self::default()
            },
            Sought::Elsewhere {
                by_all,
                count,
                items,
            } => Self {
                intersect: Some(*by_all),
                pick_count: Some((*count).into()),
                picked_furni_ids: Some(numbers(items)),
                ..Self::default()
            },
        }
    }

    pub(super) fn of_action(action: Action) -> Self {
        let (sign, dance) = match action {
            Action::Sign(sign) => (sign, None),
            Action::Dance(dance) => (None, dance),
            _ => (None, None),
        };
        Self {
            action_ids: Some(ACTION_NUMBERS),
            selected_action: Some(action.number()),
            sign_filter_enabled: Some(sign.is_some()),
            sign_id: Some(sign.unwrap_or(0).into()),
            dance_filter_enabled: Some(dance.is_some()),
            dance_id: Some(dance.unwrap_or(1).into()),
            ..Self::default()
        }
    }

    pub(super) fn of_count(
        comparison: Comparison,
        quantity: u8,
        of: Around,
        items: &[ItemId],
    ) -> Self {
        let (group, source) = match of {
            Around::People(users) => (0, users.number()),
            Around::Furni(source) => (1, source.number()),
        };
        Self {
            comparison: Some(comparison.number()),
            quantity: Some(quantity.into()),
            source_group: Some(group),
            source_type: Some(source),
            item_ids: Some(numbers(items)),
            ..Self::default()
        }
    }

    pub(super) fn of_filter(filter: &Filter) -> Self {
        Self {
            amount: Some(filter.amount.into()),
            amount_from_variable: Some(filter.variable.is_some()),
            amount_target: Some(filter.holder.on_the_wire()),
            amount_variable_id: Some(filter.variable.map_or(0, ItemId::get)),
            random_pick: Some(filter.is_random),
            ..Self::default()
        }
    }
}
