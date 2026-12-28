//! What quests ask people to do.
//!
//! A room knows that somebody dances or has moved a chair, and not who is on a quest for that. It says so by
//! [`Entry::Strove`], and the hotel knows what comes of it.

use super::Room;
use super::ledger::Entry;
use super::visitor::VisitId;
use super::wired::Who;
use crate::furniture::{ItemId, Stage};

/// Names each thing there is to do, in the emulator and among the official clients' own words.
macro_rules! goals {
    ($($(#[$doc:meta])* $goal:ident = $name:literal, $action:literal;)*) => {
        /// Something a quest can ask for.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Goal {
            $($(#[$doc])* $goal,)*
        }

        impl Goal {
            /// All there are.
            pub const ALL: &[Self] = &[$(Self::$goal),*];

            /// What the emulator calls it.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$goal => $name,)*
                }
            }

            /// What official clients call it.
            #[must_use]
            pub const fn action(self) -> &'static str {
                match self {
                    $(Self::$goal => $action,)*
                }
            }
        }
    };
}

goals! {
    /// To say something where somebody hears it.
    Talk = "TALK_IN_ROOM", "chat_with_someone";
    /// To go to a room of somebody else.
    VisitRoom = "VISIT_ROOMS", "enter_other_users_room";
    /// To put something down.
    PlaceFurniture = "PLACE_FURNI", "place_item";
    /// To respect somebody.
    GiveRespect = "GIVE_RESPECT", "give_respect";
    /// To complete a quest.
    CompleteQuest = "COMPLETE_QUEST", "complete_quest";
    /// To take what there is for a task of the day.
    ClaimDailyTask = "CLAIM_DAILY_TASK", "claim_daily_task";
    /// Whatever wired says it is.
    Wired = "WIRED", "wired";
    /// To buy furniture.
    BuyFurniture = "BUY_CATALOG_FURNI", "buy_from_catalogue";
    /// To have another motto.
    ChangeMotto = "CHANGE_MOTTO", "change_motto";
    /// To look different.
    ChangeFigure = "CHANGE_FIGURE", "change_figure";
    /// To lock something together with somebody.
    CloseLoveLock = "CLOSE_LOVE_LOCK", "friend_furni_locked";
    /// To make a room.
    CreateRoom = "CREATE_ROOM", "create_room";
    /// To dance.
    Dance = "DANCE", "dance";
    /// To have a pet that eats.
    FeedPet = "FEED_PET", "pet_eat";
    /// To follow a friend.
    FollowFriend = "FOLLOW_FRIEND", "follow_friend";
    /// To swim.
    Swim = "SWIM", "swim";
    /// To get something to hold.
    GrabHandItem = "GRAB_HAND_ITEM", "find_hand_item";
    /// To have a pet that gets to another level.
    LevelPet = "LEVEL_PET", "pet_level";
    /// To ask somebody to be a friend.
    RequestFriend = "REQUEST_FRIEND", "request_friend";
    /// To put something somewhere else.
    MoveFurniture = "MOVE_FURNI", "move_item";
    /// To turn something.
    RotateFurniture = "ROTATE_FURNI", "rotate_item";
    /// To scratch a pet.
    RespectPet = "RESPECT_PET", "pet_respect";
    /// To put something of the builders' club down.
    PlaceBuildersFurniture = "PLACE_BUILDERS_CLUB_FURNI", "place_builders_club_furni";
    /// To publish a picture.
    PublishPicture = "PUBLISH_PICTURE", "publish_picture";
    /// To buy more respect to give.
    ReplenishRespect = "REPLENISH_RESPECT", "replenish_respect";
    /// To ask friends to come.
    InviteFriends = "SEND_MESSENGER_INVITE", "send_messenger_invite";
    /// To write to a friend.
    WriteToFriend = "SEND_MESSENGER_MESSAGE", "send_messenger_message";
    /// To say what a friend is to somebody.
    SetRelation = "SET_RELATIONSHIP_STATUS", "set_relationship_status";
    /// To use something, so that it changes.
    UseFurniture = "USE_FURNI", "switch_item_state";
    /// To use a picture in place of words.
    UseHabbicon = "USE_HABBICON", "use_habbicon";
    /// To go through a teleporter.
    UseTeleporter = "USE_TELEPORT", "teleport";
    /// To wave.
    Wave = "WAVE", "wave";
    /// To wear other badges.
    WearBadge = "WEAR_BADGE", "wear_badge";
}

impl Goal {
    /// The one of this name, be it the emulator's or that of official clients, however it is written.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        let is_it = |goal: &&Self| {
            goal.name().eq_ignore_ascii_case(name) || goal.action().eq_ignore_ascii_case(name)
        };
        Self::ALL.iter().find(is_it).copied()
    }
}

impl<C> Room<C> {
    /// Somebody in the room has done something that a quest may ask for.
    pub(super) fn strive(&self, visit: VisitId, goal: Goal) {
        if let Some(visitor) = self.visitors.iter().find(|v| v.visit == visit) {
            self.strive_for(visitor.profile.id, goal);
        }
    }

    /// The same for somebody who need not be here, such as whoever has a pet.
    pub(super) fn strive_for(&self, user: i32, goal: Goal) {
        self.ledger.enter(Entry::Strove(user, goal));
    }

    /// The same for whoever this is, if it is no bot or pet.
    pub(super) fn strive_as(&self, who: Who, goal: Goal) {
        if let Who::Visitor(visit) = who {
            self.strive(visit, goal);
        }
    }

    /// How something is, to see later whether it has changed.
    pub(super) fn condition_of(&self, id: ItemId) -> Option<(String, Stage)> {
        let item = self.ground.arrangement.item(id)?;
        Some((item.state.clone(), item.stage))
    }
}

#[cfg(test)]
mod tests {
    use super::Goal;

    #[test]
    fn a_goal_goes_by_either_of_its_names() {
        assert_eq!(Goal::named(" use_furni"), Some(Goal::UseFurniture));
        assert_eq!(Goal::named("Switch_Item_State"), Some(Goal::UseFurniture));
        assert_eq!(Goal::named("fly"), None);
        assert_eq!(Goal::ALL.len(), 33);
    }
}
