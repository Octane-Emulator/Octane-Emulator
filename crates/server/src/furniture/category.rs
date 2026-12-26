//! What an inventory shows a piece of furniture among.

/// The category a piece of furniture has in the client's inventory. It decides which tab the piece is
/// on and what the client offers to do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Furniture like any other.
    Plain,
    /// Paper for the walls of a room.
    Wallpaper,
    /// Paper for its floor.
    FloorPaper,
    /// What is seen through its windows.
    Landscape,
    /// A note to stick on a wall.
    Note,
    /// A poster, which its state says which one it is.
    Poster,
    /// Sounds for a jukebox.
    SoundSet,
    /// A song for a jukebox.
    Song,
    /// Something wrapped.
    Present,
    /// What a recycler gives out.
    RecyclerBox,
    /// A trophy.
    Trophy,
    /// Furniture that is worth credits.
    Money,
    /// Something that changes a pet's colour.
    PetDye,
    /// A part for a pet.
    PetPart,
    /// Something that changes the colour of a pet's part.
    PetPartDye,
    /// A saddle.
    Saddle,
    /// A group's furniture.
    Group,
    /// A seed.
    Seed,
    /// Something that revives a plant.
    PlantRevival,
    /// Something that lets a plant breed again.
    PlantRebreeding,
    /// Something that makes a plant grow.
    PlantFertilizer,
    /// Clothes.
    Clothes,
    /// A chest for furniture.
    FurnitureChest,
    /// A chest for money.
    MoneyChest,
}

impl Category {
    /// The category of a piece, by the name of its behaviour and what it is called itself.
    #[must_use]
    pub fn of(behaviour: &str, item_name: &str) -> Self {
        Self::by_item_name(item_name)
            .or_else(|| Self::by_behaviour(&behaviour.trim().to_ascii_lowercase()))
            .unwrap_or(Self::Plain)
    }

    fn by_item_name(name: &str) -> Option<Self> {
        let begins = |starts: &[&str]| starts.iter().any(|start| name.starts_with(start));
        Some(match name {
            "wallpaper" => Self::Wallpaper,
            "floor" => Self::FloorPaper,
            "landscape" => Self::Landscape,
            "poster" => Self::Poster,
            "song_disk" => Self::Song,
            "gnome_box" => Self::PetDye,
            "ecotron_box" | "matic_box" => Self::RecyclerBox,
            _ if begins(&["sound_set_"]) => Self::SoundSet,
            _ if begins(&["horse_dye_"]) => Self::PetDye,
            _ if begins(&["horse_hairstyle_"]) => Self::PetPart,
            _ if begins(&["horse_hairdye_"]) => Self::PetPartDye,
            _ if begins(&["horse_saddle"]) => Self::Saddle,
            // Old catalogues do not say of these how they behave.
            _ if begins(&["mnstr_seed"]) => Self::Seed,
            _ if begins(&["mnstr_revival"]) => Self::PlantRevival,
            _ if begins(&["mnstr_rebreed"]) => Self::PlantRebreeding,
            _ if begins(&["mnstr_fert"]) => Self::PlantFertilizer,
            _ if begins(&["CF_", "CFC_"]) => Self::Money,
            _ => return None,
        })
    }

    fn by_behaviour(behaviour: &str) -> Option<Self> {
        Some(match behaviour {
            "clothing" => Self::Clothes,
            "gift" => Self::Present,
            "guild_furni" | "guild_gate" => Self::Group,
            "monsterplant_seed" => Self::Seed,
            "musicdisc" => Self::Song,
            "postit" => Self::Note,
            "trophy" => Self::Trophy,
            "wf_storage_coins1" | "wf_storage_coins2" => Self::MoneyChest,
            "wf_storage_furni1" | "wf_storage_furni2" | "wf_storage_furni_starter" => {
                Self::FurnitureChest
            }
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Plain => 1,
            Self::Wallpaper => 2,
            Self::FloorPaper => 3,
            Self::Landscape => 4,
            Self::Note => 5,
            Self::Poster => 6,
            Self::SoundSet => 7,
            Self::Song => 8,
            Self::Present => 9,
            Self::RecyclerBox => 10,
            Self::Trophy => 11,
            Self::Money => 12,
            Self::PetDye => 13,
            Self::PetPart => 14,
            Self::PetPartDye => 15,
            Self::Saddle => 16,
            Self::Group => 17,
            Self::Seed => 19,
            Self::PlantRevival => 20,
            Self::PlantRebreeding => 21,
            Self::PlantFertilizer => 22,
            Self::Clothes => 23,
            Self::FurnitureChest => 24,
            Self::MoneyChest => 25,
        }
    }
}
