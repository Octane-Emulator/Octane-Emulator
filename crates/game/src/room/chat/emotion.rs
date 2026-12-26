/// The face somebody makes while they say something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Emotion {
    /// No face in particular.
    #[default]
    None,
    /// Smiling.
    Happy,
    /// Frowning.
    Angry,
    /// Open-mouthed.
    Surprised,
    /// Looking down.
    Sad,
}

impl Emotion {
    /// The smileys that make each face. The first found decides, in this order.
    const SMILEYS: [(Self, &[&str]); 4] = [
        (Self::Happy, &[":)", ":-)", ":]"]),
        (Self::Angry, &[":@", ">:("]),
        (Self::Surprised, &[":o", ":O", ":0", "O.o", "o.O", "O.O"]),
        (Self::Sad, &[":(", ":-(", ":["]),
    ];

    /// The face that goes with a text, by the smileys in it.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self::SMILEYS
            .iter()
            .find(|(_, smileys)| smileys.iter().any(|smiley| text.contains(smiley)))
            .map_or(Self::None, |(emotion, _)| *emotion)
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Happy => 1,
            Self::Angry => 2,
            Self::Surprised => 3,
            Self::Sad => 4,
        }
    }
}
