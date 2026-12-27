//! What a unit is seen doing: walking, sitting, waving, a plant growing.
//!
//! The client is told a unit's statuses as short keys with a value each. The keys, and which of them
//! end when the unit takes a step, are held to the reference implementation's own list by
//! `tests/suite/walking/unit_fidelity.rs`.

/// Writes the statuses out as one table, so a key cannot be listed in one place and forgotten in
/// another.
macro_rules! statuses {
    (@ends) => { false };
    (@ends steps) => { true };
    ($($name:ident = $key:literal $(, until it $steps:ident)?;)+) => {
        /// Something a unit is seen doing.
        ///
        /// In a unit's status text they come in the order they are declared here. The reference
        /// implementation has no order: it walks a hash map whose order changes from one run to the
        /// next, so no client can depend on one.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Status {
            $(
                #[doc = concat!("`", $key, "` to the client.")]
                $name,
            )+
        }

        impl Status {
            /// Every status.
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// What the client calls it.
            #[must_use]
            pub const fn key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)+
                }
            }

            /// The status the client calls this, in capitals or not.
            #[must_use]
            pub fn named(key: &str) -> Option<Self> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|status| status.key().eq_ignore_ascii_case(key))
            }

            /// Whether it ends when the unit takes a step.
            #[must_use]
            pub const fn ends_on_step(self) -> bool {
                match self {
                    $(Self::$name => statuses!(@ends $($steps)?),)+
                }
            }
        }
    };
}

statuses! {
    Move = "mv", until it steps;
    SitIn = "sit-in";
    Sit = "sit", until it steps;
    SitOut = "sit-out";
    LayIn = "lay-in";
    Lay = "lay", until it steps;
    LayOut = "lay-out";
    FlatControl = "flatctrl";
    Sign = "sign";
    Gesture = "gst";
    Wave = "wav";
    Trading = "trd";
    Dip = "dip";
    EatIn = "eat-in";
    Eat = "eat";
    EatOut = "eat-out";
    Beg = "beg", until it steps;
    DeadIn = "ded-in";
    Dead = "ded", until it steps;
    DeadOut = "ded-out";
    JumpIn = "jmp-in";
    Jump = "jmp", until it steps;
    JumpOut = "jmp-out";
    PlayIn = "pla-in";
    Play = "pla", until it steps;
    PlayOut = "pla-out";
    Speak = "spk";
    Croak = "crk";
    Relax = "rlx";
    Wings = "wng", until it steps;
    Flame = "flm";
    Rip = "rip";
    Grow = "grw";
    Grow1 = "grw1";
    Grow2 = "grw2";
    Grow3 = "grw3";
    Grow4 = "grw4";
    Grow5 = "grw5";
    Grow6 = "grw6";
    Grow7 = "grw7";
    Kick = "kck";
    WagTail = "wag";
    Dance = "dan";
    RingOfFire = "rng";
    Swing = "swg";
    Hang = "hg";
    Roll = "rll";
    Flat = "flt";
    Ams = "ams";
    Swim = "swm";
    Turn = "trn";
    Srp = "srp";
    SrpIn = "srp-in";
    SleepIn = "slp-in";
    Sleep = "slp", until it steps;
    SleepOut = "slp-out";
}
