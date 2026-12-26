//! What a badge is drawn from: the element definitions and the part images.
//!
//! Both are supplied by the caller, so this crate never touches a database or a disk. The
//! `badge-catalogue` crate implements both traits over the hotel's `guilds_elements` rows and its
//! `badgeparts` folder.

use image::RgbaImage;

/// The families of element a hotel defines, the `type` column of `guilds_elements`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ElementKind {
    /// A badge's backing shape. `first`/`second` are part file names.
    Base,
    /// A symbol drawn over a base. `first`/`second` are part file names.
    Symbol,
    /// A tint for a base. `first` is a six digit hex colour.
    BaseColour,
    /// A tint for a symbol. `first` is a six digit hex colour.
    ///
    /// Defined by every hotel, but — see [`crate::compose`] — never read while drawing.
    SymbolColour,
    /// A background colour offered by the badge editor. `first` is a six digit hex colour.
    BackgroundColour,
}

impl ElementKind {
    /// Every kind, for iteration.
    pub const ALL: [Self; 5] = [
        Self::Base,
        Self::Symbol,
        Self::BaseColour,
        Self::SymbolColour,
        Self::BackgroundColour,
    ];

    /// The kind's `type` value in `guilds_elements`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Symbol => "symbol",
            Self::BaseColour => "base_color",
            Self::SymbolColour => "symbol_color",
            Self::BackgroundColour => "background_color",
        }
    }

    /// The kind a `type` value names, ignoring case, or `None` for an unknown one.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| value.eq_ignore_ascii_case(kind.as_str()))
    }

    /// The kind whose elements a code's part kind selects.
    #[must_use]
    pub const fn for_part(kind: crate::PartKind) -> Self {
        match kind {
            crate::PartKind::Base => Self::Base,
            crate::PartKind::Symbol => Self::Symbol,
        }
    }

    /// True when the kind's `first` value is a hex colour rather than a part file name.
    #[must_use]
    pub const fn is_colour(self) -> bool {
        matches!(
            self,
            Self::BaseColour | Self::SymbolColour | Self::BackgroundColour
        )
    }
}

/// One row of `guilds_elements`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The id a badge code refers to.
    pub id: u16,
    /// Which family it belongs to.
    pub kind: ElementKind,
    /// `firstvalue`: a part file name, or a hex colour for a colour kind.
    pub first: String,
    /// `secondvalue`: an overlay part file name, drawn untinted. Usually empty.
    pub second: String,
    /// The `enabled` flag.
    ///
    /// It says whether the badge editor offers the element, **not** whether a badge may use it: the
    /// emulator loads every row and draws with all of them. Composition therefore ignores this, and
    /// a disabled element still renders.
    pub enabled: bool,
}

impl Element {
    /// The overlay part file name, if there is one.
    #[must_use]
    pub fn second(&self) -> Option<&str> {
        (!self.second.is_empty()).then_some(self.second.as_str())
    }
}

/// Where [`crate::compose`] looks element definitions up.
pub trait Catalogue {
    /// The element with this kind and id, or `None` when the hotel defines none.
    fn element(&self, kind: ElementKind, id: u16) -> Option<&Element>;
}

/// Where [`crate::compose`] looks part images up.
pub trait PartImages {
    /// The image a part value names, or `None` when it is missing or was refused.
    ///
    /// The value is as stored in `guilds_elements`, extension and all (`base_basic_1.gif`);
    /// resolving it to a file is the implementation's business.
    fn image(&self, value: &str) -> Option<&RgbaImage>;
}

impl<T: Catalogue + ?Sized> Catalogue for &T {
    fn element(&self, kind: ElementKind, id: u16) -> Option<&Element> {
        (**self).element(kind, id)
    }
}

impl<T: PartImages + ?Sized> PartImages for &T {
    fn image(&self, value: &str) -> Option<&RgbaImage> {
        (**self).image(value)
    }
}
