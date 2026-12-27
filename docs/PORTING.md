# How far the port is

Written by `.claude/skills/port-feature/coverage.py` from the emulator's own list of handlers. Do
not edit it by hand.

A header that is read here is not always a feature that is finished: what a subject leaves out is
under "Not here yet" in [ARCHITECTURE.md](ARCHITECTURE.md). Nor does this count what no client asks
for, such as wired, games and what happens by the clock.

**100 of 719** headers a client may send are read.

| Subject | Read | Of | Still to do |
|---|---:|---:|---|
| rooms/items | 7 | 55 | AdvertisingSave, ChestClose, ChestOpen, ChestRequestLog, ChestSaveNotifications, ChestSaveOptions and 42 more |
| wired | 16 | 49 | GetWiredContractContents, UpdateWiredContract, WiredAddonShareSynchronize, WiredApplySetConditions, WiredArrayInspectionRequest, WiredArrayInspectionUpdate and 27 more |
| users | 3 | 45 | ActivateEffect, AddCustomWordFilterWord, BlockUser, ChangeEmail, ChangeInfostandBg, ChangeNameCheckUsername and 36 more |
| housekeeping | 0 | 34 | HousekeepingBanUser, HousekeepingDeleteRoom, HousekeepingFindRoomById, HousekeepingFindUserById, HousekeepingFindUserByName, HousekeepingForceDisconnectUser and 28 more |
| guilds | 0 | 33 | CancelGroupInvitation, GetGroupInvitationSettings, GetGroupList, GetUserGuildBadgesMessage, GuildAcceptAllMemberships, GuildAcceptMembership and 27 more |
| modtool | 0 | 33 | DeletePendingCallsForHelp, ModToolAlert, ModToolChangeRoomSettings, ModToolCloseTicket, ModToolDefaultSanction, ModToolIssueChangeTopic and 27 more |
| catalog | 0 | 29 | BuildersClubPlaceRoomItem, BuildersClubPlaceWallItem, BuildersClubQueryFurniCount, CatalogBuyClubDiscount, CatalogBuyItem, CatalogBuyItemAsGift and 23 more |
| navigator | 15 | 29 | ConvertGlobalRoomId, RequestHighestScoreRooms, RequestMyRooms, RequestPopularRooms, RequestPublicRooms, RequestTags and 8 more |
| rooms/users | 17 | 26 | ClickUser, RequestRoomUserTags, RoomUserAction, RoomUserDance, RoomUserDropHandItem, RoomUserGiveHandItem and 3 more |
| friends | 0 | 25 | AcceptFriendRequest, AddFriendCategory, ChangeRelation, ConsoleTyping, DeclineFriendRequest, FindNewFriends and 19 more |
| rooms | 16 | 25 | ChangeQueue, HandleDoorbell, RequestRoomWordFilter, RoomBackground, RoomPlacePaint, RoomRemoveBackground and 3 more |
| collectibles | 0 | 23 | ClaimCollectibleRewards, ClaimCollectionBonus, ClaimCollectionReward, GetCollectibleCollections, GetCollectibleRewardClaims, GetCollectibleShop and 17 more |
| rooms/pets | 9 | 21 | BreedMonsterplants, CompostMonsterplant, ConfirmPetBreeding, HorseRemoveSaddle, PetPackageName, PetRide and 6 more |
| catalog/marketplace | 0 | 17 | BuyItem, BuyMarketplaceTokens, BuyNftMarketplaceOffer, CancelAllOwnItems, ClearOwnHistory, GetPrivateMarketplaceOffers and 11 more |
| catalog/catalogadmin | 0 | 16 | CatalogAdminCreateOffer, CatalogAdminCreatePage, CatalogAdminDeleteOffer, CatalogAdminDeletePage, CatalogAdminLoadOffer, CatalogAdminLoadPage and 10 more |
| hotelview | 1 | 14 | GetIsBadgeRequestFulfilled, HotelViewClaimBadge, HotelViewData, HotelViewLandingRequest, HotelViewLandingResetVotes, HotelViewLandingSave and 7 more |
| quests | 0 | 14 | AcceptQuest, ActivateQuest, CancelDailyQuest, ClaimDailyTask, ClaimRewardTrackPrize, GetDailyQuest and 8 more |
| guilds/forums | 0 | 12 | GetUnreadForumsCount, GuildForumGetThread, GuildForumList, GuildForumMarkAsRead, GuildForumModerateMessage, GuildForumModerateThread and 6 more |
| guides | 0 | 11 | GuideCancelHelpRequest, GuideCloseHelpRequest, GuideHandleHelpRequest, GuideInviteUser, GuideRecommendHelper, GuideReportHelper and 5 more |
| inventory | 5 | 10 | RequestInventoryBadgeDelete, RequestInventoryBadges, RequestInventoryItemsDelete, UnseenResetCategory, UnseenResetItems |
| furnieditor | 0 | 9 | FurniEditorBySprite, FurniEditorDelete, FurniEditorDetail, FurniEditorImportText, FurniEditorInteractions, FurniEditorRevertFurnidata and 3 more |
| trading | 0 | 9 | TradeAccept, TradeCancel, TradeCancelOfferItem, TradeClose, TradeConfirm, TradeOfferItem and 3 more |
| gamecenter | 0 | 8 | GameCenter, GameCenterCheckDirectoryStatus, GameCenterJoinGame, GameCenterLeaveGame, GameCenterLoadGame, GameCenterRequestAccountStatus and 2 more |
| habbicons | 0 | 8 | HabbiconRequest, HabbiconRequest, HabbiconRequest, HabbiconRequest, HabbiconRequest, HabbiconRequest and 2 more |
| rooms/competition | 0 | 8 | CompetitionRoomsSearch, ForwardToACompetitionRoom, ForwardToASubmittableRoom, ForwardToRandomCompetitionRoom, GetIsUserPartOfCompetition, RoomCompetitionInit and 2 more |
| catalog/catalogadmin/studio | 0 | 7 | CatalogStudioDocumentApply, CatalogStudioDocumentDryRun, CatalogStudioExport, CatalogStudioLoadHistory, CatalogStudioOpenSession, CatalogStudioUndo and 1 more |
| communitygoals | 0 | 7 | CommunityGoalVote, GetCommunityGoalEarnedPrizes, GetCommunityGoalHallOfFame, HotelViewConcurrentUsersButton, HotelViewRequestCommunityGoal, HotelViewRequestConcurrentUsers and 1 more |
| handshake | 5 | 7 | CompleteDiffieHandshake, InitDiffieHandshake |
| quests/admin | 0 | 7 | DeleteRewardTrackEntity, GetRewardTrackAdminData, SaveRewardTrack, SaveRewardTrackPrize, SaveRewardTrackTask, SaveRewardTrackTexts and 1 more |
| rooms/bots | 5 | 7 | BotDialogueChoose, BotDialogueOpen |
| soundboard | 0 | 7 | SoundboardCatalogReorder, SoundboardCatalogRequest, SoundboardCatalogUpsert, SoundboardPlay, SoundboardRequestSettings, SoundboardSaveVolume and 1 more |
| camera | 0 | 6 | CameraPublishToWeb, CameraPurchase, CameraRoomPicture, CameraRoomThumbnail, PhotoCompetition, RequestCameraConfiguration |
| inventory/prefixes | 0 | 6 | DeletePrefix, PurchaseCatalogPrefix, PurchasePrefix, RequestUserPrefixes, SetActivePrefix, SetDisplayOrder |
| crafting | 0 | 5 | CraftingAddRecipe, CraftingCraftItem, CraftingCraftSecret, RequestCraftingRecipes, RequestCraftingRecipesAvailable |
| rooms/items/jukebox | 0 | 5 | JukeBoxAddSoundTrack, JukeBoxEventOne, JukeBoxEventTwo, JukeBoxRemoveSoundTrack, JukeBoxRequestPlayList |
| wheel | 0 | 5 | WheelAdminGetPrizes, WheelAdminSavePrizes, WheelBuySpin, WheelOpen, WheelSpin |
| catalog/recycler | 0 | 4 | OpenRecycleBox, Recycle, ReloadRecycler, RequestRecyclerLogic |
| helper | 0 | 4 | AppealReport, GetMyReportsStatus, MySanctionStatus, RequestTalentTrack |
| mentions | 0 | 4 | DeleteMention, MarkMentionsRead, RequestMentions, RequestMentionsPage |
| rooms/promotions | 0 | 4 | BuyRoomPromotion, CancelRoomPromotion, RequestPromotionRooms, UpdateRoomPromotion |
| traxeditor | 0 | 4 | TraxEditorBuySong, TraxEditorDeleteSong, TraxEditorRequestSongs, TraxEditorSaveSong |
| wiredofficial | 0 | 4 | CinematicSpeechCompleted, GetWiredGroups, SkipCameraControl, WiredContextMenuClick |
| wiredui | 0 | 4 | WiredUIClose, WiredUIGetConfiguration, WiredUIInput, WiredUIUpdateConfiguration |
| earnings | 0 | 3 | ClaimAllEarningsRewards, ClaimEarningsReward, RequestEarningsCenter |
| floorplaneditor | 0 | 3 | FloorPlanEditorRequestBlockedTiles, FloorPlanEditorRequestDoorSettings, FloorPlanEditorSave |
| guardians | 0 | 3 | GuardianAcceptRequest, GuardianNoUpdatesWanted, GuardianVote |
| inventory/nickicons | 0 | 3 | PurchaseNickIcon, RequestUserNickIcons, SetActiveNickIcon |
| inventory/pets | 1 | 3 | GetPetRetirementPrice, RetirePet |
| polls | 0 | 3 | AnswerPoll, CancelPoll, GetPollData |
| rooms/items/rentable | 0 | 3 | ExtendRentOrBuyoutFurni, ExtendRentOrBuyoutStripItem, GetRentOrBuyoutOffer |
| rooms/items/rentablespace | 0 | 3 | GetRentableSpaceStatus, RentSpace, RentSpaceCancel |
| rooms/items/youtube | 0 | 3 | YoutubeRequestPlaylistChange, YoutubeRequestPlaylists, YoutubeRequestStateChange |
| rooms/youtube | 0 | 3 | YouTubeRoomPlay, YouTubeRoomSettings, YouTubeRoomWatching |
| unknown | 0 | 3 | RequestResolution, ResetResolutionAchievement, UnknownEvent1 |
| ambassadors | 0 | 2 | AmbassadorAlertCommand, AmbassadorVisitCommand |
| catalog/specialitems | 0 | 2 | ClaimFreeProduct, RequestHasClaimedProduct |
| discord | 0 | 2 | GetDiscordPreferences, UpdateDiscordPreferences |
| events/calendar | 0 | 2 | AdventCalendarForceOpen, AdventCalendarOpenDay |
| hotelway | 0 | 2 | GetQuizQuestions, PostQuizAnswers |
| inventory/furni | 0 | 2 | GetFurniRooms, PickUpFurniFromRoom |
| rooms/raidprotection | 0 | 2 | GetRaidProtectionSettings, SaveRaidProtectionSettings |
| translation | 0 | 2 | TranslationLanguagesRequest, TranslationTextRequest |
| users/namechange | 0 | 2 | BuyNameChange, GetNameChangeOffer |
| achievements | 0 | 1 | RequestAchievements |
| hotlooks | 0 | 1 | GetHotLooks |
| notifications | 0 | 1 | ActivateNotifications |
| plugins | 0 | 1 | PluginChannelAction |
| rarevalues | 0 | 1 | RequestRareValues |
| rooms/items/lovelock | 0 | 1 | LoveLockStartConfirm |
| selfdonation | 0 | 1 | SelfDonation |
| users/firstlogin | 0 | 1 | FirstLoginSetupChoose |
